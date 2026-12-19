//! `decompile` subcommand: drive a local Vineflower jar over a class, jar or directory.
//!
//! ```text
//! ojbs-decomp decompile <class|jar|dir> --out DIR [--vineflower JAR] [--java PATH]
//!                       [--keep-names] [--no-comments] [--max-classes N]
//! ```
//!
//! Nothing here executes Java in-process: the work is a child `java -jar
//! vineflower.jar ...` with every argument passed as its own argv entry, so no
//! shell ever sees a path. [`quote_arg`] renders the same argv as a printable
//! command line for logs and error messages, using the Windows quoting rules
//! the launcher targets.
//!
//! Tool discovery:
//! - the jar is `--vineflower <jar>` when given, otherwise
//!   `%TEMP%\lunar-tools\vineflower.jar`;
//! - java is `--java <path>` when given, otherwise [`find_java`]: `JAVA_HOME`,
//!   then this machine's JDK under `C:\Users\jpzan\tools`, then `PATH`.
//!
//! Inputs are bounded before anything runs: jar entries or a directory walk
//! (depth and entry ceilings) are counted against `--max-classes`
//! (default [`DEFAULT_MAX_CLASSES`], hard ceiling [`MAX_CLASSES`]).
//!
//! `--keep-names` passes `--rename-members=false` (Vineflower's renamer is off,
//! so class/field/method names stay as they are in the artifact);
//! `--no-comments` passes `--decompiler-comments=false` (no decompiler notes in
//! the emitted source).

use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::zip::ZipArchive;

/// Class-file ceiling when `--max-classes` is not given.
pub const DEFAULT_MAX_CLASSES: usize = 20_000;
/// Hard ceiling on `--max-classes`; a bigger decompile is a batch job.
pub const MAX_CLASSES: usize = 65_536;

/// This machine's JDK, checked after `JAVA_HOME` and before `PATH`.
pub const KNOWN_JDK_HOME: &str = r"C:\Users\jpzan\tools\jdk-21.0.12.1+1";

/// Depth bound for the source directory walk.
const MAX_DIR_DEPTH: usize = 64;
/// Entry bound for the source directory walk.
const MAX_DIR_ENTRIES: usize = 1_000_000;

pub const USAGE: &str = "usage:
  ojbs-decomp decompile <class|jar|dir> --out DIR [--vineflower JAR] [--java PATH]
                        [--keep-names] [--no-comments] [--max-classes N]";

// ------------------------------------------------------------------- errors

/// Everything that can go wrong while planning or running a decompile.
#[derive(Debug)]
pub enum DecompError {
    Usage(String),
    MissingJava(String),
    MissingVineflower(String),
    MissingSource(String),
    UnsupportedSource(String),
    Limit(String),
    Io(String),
    Failed(String),
}

impl fmt::Display for DecompError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecompError::Usage(message) => write!(f, "{message}"),
            DecompError::MissingJava(message) => write!(f, "java: {message}"),
            DecompError::MissingVineflower(message) => write!(f, "vineflower: {message}"),
            DecompError::MissingSource(message) => write!(f, "source: {message}"),
            DecompError::UnsupportedSource(message) => write!(f, "source: {message}"),
            DecompError::Limit(message) => write!(f, "limit: {message}"),
            DecompError::Io(message) => write!(f, "{message}"),
            DecompError::Failed(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for DecompError {}

pub type DecompResult<T> = Result<T, DecompError>;

// ---------------------------------------------------------------- discovery

fn java_exe() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

/// Where the decompiler jar is looked for when `--vineflower` is not given.
pub fn default_vineflower_jar() -> PathBuf {
    env::temp_dir().join("lunar-tools").join("vineflower.jar")
}

/// Resolves the Vineflower jar: the explicit path must exist, otherwise the
/// temp-dir default is used. A missing jar names both ways to fix it.
pub fn resolve_vineflower(explicit: Option<&Path>) -> DecompResult<PathBuf> {
    match explicit {
        Some(path) => {
            if path.is_file() {
                Ok(path.to_path_buf())
            } else {
                Err(DecompError::MissingVineflower(format!(
                    "--vineflower path does not exist: {}",
                    path.display()
                )))
            }
        }
        None => {
            let path = default_vineflower_jar();
            if path.is_file() {
                Ok(path)
            } else {
                Err(DecompError::MissingVineflower(format!(
                    "Vineflower jar not found at {}; put it there or pass --vineflower <jar>",
                    path.display()
                )))
            }
        }
    }
}

/// Every java executable candidate, in search order. Used by [`find_java`]
/// and by its error message, so the two cannot drift.
fn java_candidates() -> Vec<PathBuf> {
    let exe = java_exe();
    let mut candidates = Vec::new();
    if let Some(home) = env::var_os("JAVA_HOME") {
        candidates.push(PathBuf::from(home).join("bin").join(exe));
    }
    if cfg!(windows) {
        candidates.push(Path::new(KNOWN_JDK_HOME).join("bin").join(exe));
    }
    if let Some(path_var) = env::var_os("PATH") {
        candidates.extend(env::split_paths(&path_var).map(|dir| dir.join(exe)));
    }
    candidates
}

/// Finds a java executable: `JAVA_HOME`, this machine's JDK, then `PATH`.
pub fn find_java() -> DecompResult<PathBuf> {
    let candidates = java_candidates();
    if let Some(found) = candidates.iter().find(|path| path.is_file()) {
        return Ok(found.clone());
    }
    let mut checked: Vec<String> = candidates
        .iter()
        .take(6)
        .map(|path| path.display().to_string())
        .collect();
    if candidates.len() > 6 {
        checked.push(format!("and {} more PATH entries", candidates.len() - 6));
    }
    let checked = if checked.is_empty() {
        "no candidates".to_string()
    } else {
        checked.join(", ")
    };
    Err(DecompError::MissingJava(format!(
        "no java executable found (checked {checked}); pass --java <path>"
    )))
}

// -------------------------------------------------------------- class count

fn is_class_file(path: &Path) -> bool {
    path.extension()
        .map(|ext| ext.eq_ignore_ascii_case("class"))
        .unwrap_or(false)
}

fn count_dir_classes(dir: &Path) -> DecompResult<usize> {
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    let mut entries = 0usize;
    let mut classes = 0usize;
    while let Some((current, depth)) = stack.pop() {
        if depth > MAX_DIR_DEPTH {
            return Err(DecompError::Limit(format!(
                "directory walk went deeper than {MAX_DIR_DEPTH} levels at {}",
                current.display()
            )));
        }
        let read = fs::read_dir(&current)
            .map_err(|e| DecompError::Io(format!("{}: {e}", current.display())))?;
        for entry in read {
            entries += 1;
            if entries > MAX_DIR_ENTRIES {
                return Err(DecompError::Limit(format!(
                    "directory walk exceeded {MAX_DIR_ENTRIES} entries under {}",
                    dir.display()
                )));
            }
            let entry =
                entry.map_err(|e| DecompError::Io(format!("{}: {e}", current.display())))?;
            let file_type = entry
                .file_type()
                .map_err(|e| DecompError::Io(format!("{}: {e}", entry.path().display())))?;
            if file_type.is_dir() {
                stack.push((entry.path(), depth + 1));
            } else if file_type.is_file() && is_class_file(&entry.path()) {
                classes += 1;
            }
        }
    }
    Ok(classes)
}

fn count_jar_classes(path: &Path) -> DecompResult<usize> {
    let archive = ZipArchive::open(path).map_err(|e| {
        DecompError::UnsupportedSource(format!(
            "{}: not a class file, jar or directory ({e})",
            path.display()
        ))
    })?;
    Ok(archive.entries().iter().filter(|entry| entry.is_class()).count())
}

/// Counts the class files an input holds, refusing empty inputs and anything
/// above `max`. A jar costs one central-directory read; a directory walk is
/// bounded by depth and total entries.
pub fn count_class_files(source: &Path, max: usize) -> DecompResult<usize> {
    let count = if source.is_dir() {
        count_dir_classes(source)?
    } else if is_class_file(source) {
        1
    } else {
        count_jar_classes(source)?
    };
    if count == 0 {
        return Err(DecompError::UnsupportedSource(format!(
            "{} contains no class files",
            source.display()
        )));
    }
    if count > max {
        return Err(DecompError::Limit(format!(
            "{} holds {count} class files; the limit is {max} (pass --max-classes N to raise it, up to {MAX_CLASSES})",
            source.display()
        )));
    }
    Ok(count)
}

// --------------------------------------------------------------- arguments

/// Options for one decompile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecompileOptions {
    pub vineflower: Option<PathBuf>,
    pub java: Option<PathBuf>,
    pub keep_names: bool,
    pub no_comments: bool,
    pub max_classes: usize,
}

impl Default for DecompileOptions {
    fn default() -> Self {
        Self {
            vineflower: None,
            java: None,
            keep_names: false,
            no_comments: false,
            max_classes: DEFAULT_MAX_CLASSES,
        }
    }
}

/// The argv entries after `java`: `-jar <jar> [options] <source> <output>`.
///
/// Kept free of process state so the exact command can be asserted without
/// touching the filesystem.
pub fn vineflower_args(
    jar: &Path,
    source: &Path,
    output: &Path,
    keep_names: bool,
    no_comments: bool,
) -> Vec<String> {
    let mut args = vec![
        "-jar".to_string(),
        jar.to_string_lossy().into_owned(),
    ];
    if keep_names {
        args.push("--rename-members=false".to_string());
    }
    if no_comments {
        args.push("--decompiler-comments=false".to_string());
    }
    args.push(source.to_string_lossy().into_owned());
    args.push(output.to_string_lossy().into_owned());
    args
}

/// Renders one argv entry for display.
///
/// Execution never uses this: arguments go to [`Command`] separately, so
/// spaces and quotes in a path are already safe. The rules here are the
/// Windows `CommandLineToArgvW` ones so the printed line is what a shell would
/// need to reproduce the same argv: quote when the entry is empty or holds
/// whitespace/quote/CMD metacharacters, escape `"` as `\"`, and double a run of
/// backslashes that precedes a quote or the closing quote.
pub fn quote_arg(arg: &str) -> String {
    fn plain(arg: &str) -> bool {
        !arg.is_empty()
            && arg.chars().all(|c| {
                !c.is_whitespace() && !matches!(c, '"' | '&' | '|' | '<' | '>' | '^' | '(' | ')')
            })
    }
    if plain(arg) {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat('\\').take(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            other => {
                out.extend(std::iter::repeat('\\').take(backslashes));
                out.push(other);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat('\\').take(backslashes * 2));
    out.push('"');
    out
}

/// Parses the `decompile` subcommand's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecompileCli {
    pub source: PathBuf,
    pub output: PathBuf,
    pub options: DecompileOptions,
}

impl DecompileCli {
    pub fn parse(raw: &[String]) -> DecompResult<Self> {
        let mut source: Option<PathBuf> = None;
        let mut output: Option<PathBuf> = None;
        let mut options = DecompileOptions::default();
        let mut iter = raw.iter();

        fn next_value<'a>(
            iter: &mut std::slice::Iter<'a, String>,
            flag: &str,
        ) -> DecompResult<&'a str> {
            iter.next()
                .map(String::as_str)
                .ok_or_else(|| DecompError::Usage(format!("{flag} needs a value\n{USAGE}")))
        }

        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--out" => output = Some(PathBuf::from(next_value(&mut iter, "--out")?)),
                "--vineflower" => {
                    options.vineflower =
                        Some(PathBuf::from(next_value(&mut iter, "--vineflower")?))
                }
                "--java" => options.java = Some(PathBuf::from(next_value(&mut iter, "--java")?)),
                "--keep-names" => options.keep_names = true,
                "--no-comments" => options.no_comments = true,
                "--max-classes" => {
                    let text = next_value(&mut iter, "--max-classes")?;
                    let value: usize = text.parse().map_err(|_| {
                        DecompError::Usage(format!(
                            "--max-classes needs a number, got {text:?}\n{USAGE}"
                        ))
                    })?;
                    if value == 0 || value > MAX_CLASSES {
                        return Err(DecompError::Usage(format!(
                            "--max-classes must be 1..={MAX_CLASSES}, got {value}\n{USAGE}"
                        )));
                    }
                    options.max_classes = value;
                }
                other if other.starts_with("--") => {
                    return Err(DecompError::Usage(format!(
                        "unknown decompile option {other}\n{USAGE}"
                    )))
                }
                other => {
                    if source.is_some() {
                        return Err(DecompError::Usage(format!(
                            "decompile takes one class, jar or directory\n{USAGE}"
                        )));
                    }
                    source = Some(PathBuf::from(other));
                }
            }
        }

        let source = source
            .ok_or_else(|| DecompError::Usage(format!("decompile needs a source\n{USAGE}")))?;
        let output = output
            .ok_or_else(|| DecompError::Usage(format!("decompile needs --out DIR\n{USAGE}")))?;
        Ok(Self {
            source,
            output,
            options,
        })
    }
}

// -------------------------------------------------------------------- plan

/// A validated decompile: tools resolved, input counted, command ready.
#[derive(Debug, Clone)]
pub struct DecompilePlan {
    pub java: PathBuf,
    pub vineflower: PathBuf,
    pub source: PathBuf,
    pub output: PathBuf,
    pub class_files: usize,
    pub options: DecompileOptions,
}

/// What one completed decompile did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecompileReport {
    pub class_files: usize,
    pub output: PathBuf,
}

impl DecompilePlan {
    /// Validates the input and resolves the tools. Nothing is written and
    /// nothing runs; a missing source, jar or java is reported here.
    pub fn build(
        source: &Path,
        output: &Path,
        options: &DecompileOptions,
    ) -> DecompResult<Self> {
        if !source.exists() {
            return Err(DecompError::MissingSource(format!(
                "{} does not exist",
                source.display()
            )));
        }
        if output.exists() && !output.is_dir() {
            return Err(DecompError::Usage(format!(
                "{} is a file; decompile writes a directory",
                output.display()
            )));
        }
        let class_files = count_class_files(source, options.max_classes)?;
        let vineflower = resolve_vineflower(options.vineflower.as_deref())?;
        let java = match options.java.as_deref() {
            Some(path) if path.is_file() => path.to_path_buf(),
            Some(path) => {
                return Err(DecompError::MissingJava(format!(
                    "--java path does not exist: {}",
                    path.display()
                )))
            }
            None => find_java()?,
        };
        Ok(Self {
            java,
            vineflower,
            source: source.to_path_buf(),
            output: output.to_path_buf(),
            class_files,
            options: options.clone(),
        })
    }

    /// The argv entries after the java executable.
    pub fn args(&self) -> Vec<String> {
        vineflower_args(
            &self.vineflower,
            &self.source,
            &self.output,
            self.options.keep_names,
            self.options.no_comments,
        )
    }

    /// The child process, unstarted.
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.java);
        command.args(self.args());
        command
    }

    /// The command as a printable line.
    pub fn command_line(&self) -> String {
        let mut parts = vec![quote_arg(&self.java.to_string_lossy())];
        parts.extend(self.args().iter().map(|arg| quote_arg(arg)));
        parts.join(" ")
    }

    /// Creates the output directory and runs Vineflower. A non-zero exit is
    /// an error carrying the exact command line.
    pub fn run(&self) -> DecompResult<DecompileReport> {
        fs::create_dir_all(&self.output)
            .map_err(|e| DecompError::Io(format!("{}: {e}", self.output.display())))?;
        let status = self.command().status().map_err(|e| {
            DecompError::Failed(format!(
                "could not run {}: {e}",
                self.java.display()
            ))
        })?;
        if !status.success() {
            return Err(DecompError::Failed(format!(
                "Vineflower exited with {status} (command: {})",
                self.command_line()
            )));
        }
        Ok(DecompileReport {
            class_files: self.class_files,
            output: self.output.clone(),
        })
    }
}

// --------------------------------------------------------------------- cli

/// Runs the `decompile` subcommand and prints the summary line.
pub fn run_cli(raw: &[String]) -> Result<(), String> {
    let cli = DecompileCli::parse(raw).map_err(|e| e.to_string())?;
    let plan =
        DecompilePlan::build(&cli.source, &cli.output, &cli.options).map_err(|e| e.to_string())?;
    let report = plan.run().map_err(|e| e.to_string())?;
    println!(
        "decompiled {} class files -> {}",
        report.class_files,
        report.output.display()
    );
    Ok(())
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(tag: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = env::temp_dir().join(format!(
                "ojbs-decomp-vf-{}-{tag}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn default_jar_lives_under_the_temp_lunar_tools_dir() {
        assert!(default_vineflower_jar().ends_with(Path::new("lunar-tools").join("vineflower.jar")));
    }

    #[test]
    fn args_are_jar_then_paths_with_no_extra_flags() {
        assert_eq!(
            vineflower_args(
                Path::new("vf.jar"),
                Path::new("in.jar"),
                Path::new("out"),
                false,
                false
            ),
            strings(&["-jar", "vf.jar", "in.jar", "out"])
        );
    }

    #[test]
    fn keep_names_and_no_comments_map_to_vineflower_options() {
        assert_eq!(
            vineflower_args(
                Path::new("vf.jar"),
                Path::new("in.jar"),
                Path::new("out"),
                true,
                true
            ),
            strings(&[
                "-jar",
                "vf.jar",
                "--rename-members=false",
                "--decompiler-comments=false",
                "in.jar",
                "out"
            ])
        );
    }

    #[test]
    fn quote_arg_quotes_only_what_needs_it() {
        assert_eq!(quote_arg("plain/path.jar"), "plain/path.jar");
        assert_eq!(quote_arg(r"C:\Users\jpzan\tools"), r"C:\Users\jpzan\tools");
        assert_eq!(
            quote_arg(r"C:\Program Files\vf.jar"),
            r#""C:\Program Files\vf.jar""#
        );
        assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
        // Unquoted, a trailing backslash escapes nothing and stays as-is.
        assert_eq!(quote_arg(r"ends\"), r"ends\");
        // Once quoted, a trailing backslash would escape the closing quote
        // if it were not doubled.
        assert_eq!(
            quote_arg(r"C:\Program Files\"),
            r#""C:\Program Files\\""#
        );
        assert_eq!(quote_arg(""), r#""""#);
        // Shell metacharacters are quoted even without whitespace.
        assert_eq!(quote_arg("a&b"), r#""a&b""#);
    }

    #[test]
    fn command_line_quotes_the_java_path_and_args() {
        let plan = DecompilePlan {
            java: PathBuf::from(r"C:\Program Files\Java\bin\java.exe"),
            vineflower: PathBuf::from("vf.jar"),
            source: PathBuf::from("in.jar"),
            output: PathBuf::from("out"),
            class_files: 3,
            options: DecompileOptions::default(),
        };
        assert_eq!(
            plan.command_line(),
            r#""C:\Program Files\Java\bin\java.exe" -jar vf.jar in.jar out"#
        );
    }

    #[test]
    fn parse_reads_the_flags_and_booleans() {
        let cli = DecompileCli::parse(&strings(&[
            "in.jar",
            "--out",
            "out",
            "--keep-names",
            "--no-comments",
            "--max-classes",
            "10",
            "--vineflower",
            "vf.jar",
            "--java",
            "java.exe",
        ]))
        .expect("parse");
        assert_eq!(cli.source, PathBuf::from("in.jar"));
        assert_eq!(cli.output, PathBuf::from("out"));
        assert!(cli.options.keep_names);
        assert!(cli.options.no_comments);
        assert_eq!(cli.options.max_classes, 10);
        assert_eq!(cli.options.vineflower, Some(PathBuf::from("vf.jar")));
        assert_eq!(cli.options.java, Some(PathBuf::from("java.exe")));
    }

    #[test]
    fn parse_rejects_bad_arguments() {
        assert!(DecompileCli::parse(&strings(&["in.jar"])).is_err());
        assert!(DecompileCli::parse(&strings(&["--out", "out"])).is_err());
        assert!(DecompileCli::parse(&strings(&["in.jar", "--out"])).is_err());
        assert!(DecompileCli::parse(&strings(&["in.jar", "--out", "out", "--bogus"])).is_err());
        assert!(DecompileCli::parse(&strings(&["a.jar", "b.jar", "--out", "out"])).is_err());
        assert!(DecompileCli::parse(&strings(&[
            "in.jar",
            "--out",
            "out",
            "--max-classes",
            "0"
        ]))
        .is_err());
        assert!(DecompileCli::parse(&strings(&[
            "in.jar",
            "--out",
            "out",
            "--max-classes",
            "many"
        ]))
        .is_err());
    }

    #[test]
    fn missing_source_is_reported_before_tools_are_resolved() {
        let tmp = TempDir::new("missing-source");
        let err = DecompilePlan::build(
            &tmp.path().join("nope.jar"),
            &tmp.path().join("out"),
            &DecompileOptions::default(),
        )
        .unwrap_err();
        assert!(matches!(err, DecompError::MissingSource(_)), "{err}");
    }

    #[test]
    fn missing_vineflower_jar_is_reported() {
        let tmp = TempDir::new("missing-jar");
        let source = tmp.path().join("in");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("A.class"), b"stub").unwrap();
        let options = DecompileOptions {
            vineflower: Some(tmp.path().join("nope.jar")),
            ..Default::default()
        };
        let err = DecompilePlan::build(&source, &tmp.path().join("out"), &options).unwrap_err();
        assert!(matches!(err, DecompError::MissingVineflower(_)), "{err}");
        assert!(err.to_string().contains("--vineflower path does not exist"));
    }

    #[test]
    fn missing_java_is_reported() {
        let tmp = TempDir::new("missing-java");
        let source = tmp.path().join("in");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("A.class"), b"stub").unwrap();
        let jar = tmp.path().join("vineflower.jar");
        fs::write(&jar, b"stub").unwrap();
        let options = DecompileOptions {
            vineflower: Some(jar),
            java: Some(tmp.path().join("nope").join("java.exe")),
            ..Default::default()
        };
        let err = DecompilePlan::build(&source, &tmp.path().join("out"), &options).unwrap_err();
        assert!(matches!(err, DecompError::MissingJava(_)), "{err}");
        assert!(err.to_string().contains("--java path does not exist"));
    }

    #[test]
    fn class_count_is_bounded_and_ignores_non_classes() {
        let tmp = TempDir::new("limit");
        let source = tmp.path().join("in");
        fs::create_dir_all(source.join("pkg")).unwrap();
        for name in ["A.class", "B.class", "pkg/C.class", "notes.txt"] {
            fs::write(source.join(name), b"stub").unwrap();
        }
        assert_eq!(count_class_files(&source, 3).unwrap(), 3);
        let err = count_class_files(&source, 2).unwrap_err();
        assert!(matches!(err, DecompError::Limit(_)), "{err}");

        let single = source.join("A.class");
        assert_eq!(count_class_files(&single, 1).unwrap(), 1);
    }

    #[test]
    fn empty_source_is_refused() {
        let tmp = TempDir::new("empty");
        let source = tmp.path().join("in");
        fs::create_dir_all(&source).unwrap();
        let err = count_class_files(&source, DEFAULT_MAX_CLASSES).unwrap_err();
        assert!(matches!(err, DecompError::UnsupportedSource(_)), "{err}");
    }
}
