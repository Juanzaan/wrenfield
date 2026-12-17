//! Locate a Java runtime: explicit path, Mojang launcher runtimes, JAVA_HOME, PATH.
//!
//! 1.8.9 is pinned to Java 8 (`jre-legacy`). [`find_bundled_java`] is what the launch path
//! prefers before falling back to a system runtime; [`is_java8`] tells the launcher whether a
//! discovered runtime is compatible or whether `jre-legacy` should be installed instead.

use std::env;
use std::path::{Path, PathBuf};

use crate::{Error, Result};

fn java_exe() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

/// Breadth-first search for `bin/<java>` under `dir`, bounded depth.
fn find_under(dir: &Path, max_depth: usize) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let mut frontier = vec![dir.to_path_buf()];
    for _ in 0..=max_depth {
        let mut next = Vec::new();
        for current in frontier {
            let candidate = current.join("bin").join(java_exe());
            if candidate.is_file() {
                return Some(candidate);
            }
            if let Ok(entries) = std::fs::read_dir(&current) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        next.push(path);
                    }
                }
            }
        }
        frontier = next;
    }
    None
}

/// The Java 8 runtime the launcher installs and prefers for 1.8.9.
pub const LEGACY_COMPONENT: &str = "jre-legacy";

/// Find a bundled Java 8 under `<mc_root>/runtime/jre-legacy` (the component
/// [`crate::runtime::ensure_jre_legacy`] installs), if present.
pub fn find_bundled_java(mc_root: &Path) -> Option<PathBuf> {
    find_under(&mc_root.join("runtime").join(LEGACY_COMPONENT), 5)
}

/// Major Java version of `java`, read from the JDK `release` file next to `bin/` and falling
/// back to `java -version`. Returns `None` when the version cannot be determined.
pub fn java_major(java: &Path) -> Option<u32> {
    if let Some(home) = java.parent().and_then(Path::parent) {
        if let Ok(text) = std::fs::read_to_string(home.join("release")) {
            if let Some(major) = parse_release_major(&text) {
                return Some(major);
            }
        }
    }
    let output = std::process::Command::new(java).arg("-version").output().ok()?;
    parse_version_output(&String::from_utf8_lossy(&output.stderr))
}

/// True when `java` is a Java 8 runtime, the version Mojang pins for 1.8.9.
pub fn is_java8(java: &Path) -> bool {
    java_major(java) == Some(8)
}

/// Parse `JAVA_VERSION="1.8.0_51"` (or `"17.0.1"`) from a JDK `release` file.
pub fn parse_release_major(text: &str) -> Option<u32> {
    let value = text.lines().find_map(|line| {
        line.strip_prefix("JAVA_VERSION=")
            .map(|rest| rest.trim().trim_matches('"').to_string())
    })?;
    version_major(&value)
}

/// Parse `java version "1.8.0_51"` / `openjdk version "21.0.1"` output.
pub fn parse_version_output(text: &str) -> Option<u32> {
    let start = text.find("version \"")? + "version \"".len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    version_major(&rest[..end])
}

/// `1.8.0_51` -> 8, `21.0.1` -> 21, `1.7.0_80` -> 7.
fn version_major(value: &str) -> Option<u32> {
    let mut parts = value.trim().split('.');
    let first: u32 = parts.next()?.trim().parse().ok()?;
    if first == 1 {
        // Legacy form: 1.<major>.<minor>_<build>
        parts.next()?.trim().parse().ok()
    } else {
        Some(first)
    }
}

/// Find Java for launching. Order:
/// 1. `explicit` (must exist),
/// 2. `mc_root/runtime/<component>` (Mojang launcher runtimes, jre-legacy first),
/// 3. `JAVA_HOME/bin/java`,
/// 4. `java` on `PATH`.
///
/// The launch path prefers [`find_bundled_java`] and [`is_java8`] so 1.8.9 never silently runs
/// on an incompatible system JDK; this function remains the explicit/fallback resolver.
pub fn find_java(explicit: Option<&Path>, mc_root: &Path) -> Result<PathBuf> {
    if let Some(path) = explicit {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        return Err(Error::Missing(format!(
            "--java path does not exist: {}",
            path.display()
        )));
    }

    let runtime = mc_root.join("runtime");
    for component in [
        LEGACY_COMPONENT,
        "java-runtime-gamma",
        "java-runtime-delta",
        "java-runtime-beta",
        "java-runtime-alpha",
    ] {
        if let Some(found) = find_under(&runtime.join(component), 5) {
            return Ok(found);
        }
    }

    if let Ok(home) = env::var("JAVA_HOME") {
        let candidate = Path::new(&home).join("bin").join(java_exe());
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(java_exe());
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    Err(Error::Missing(format!(
        "no Java runtime found. Install a Java 8 runtime for 1.8.9, let the official launcher populate {}/runtime, or pass --java <path>",
        mc_root.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_missing_is_reported() {
        let missing = Path::new("C:/definitely/not/here/java.exe");
        let err = find_java(Some(missing), Path::new("C:/mc")).unwrap_err();
        assert!(matches!(err, Error::Missing(_)));
    }

    #[test]
    fn finds_runtime_component_layout() {
        let root = env::temp_dir().join(format!("ojbs-jre-test-{}", std::process::id()));
        let bin = root
            .join("runtime")
            .join("jre-legacy")
            .join("windows-x64")
            .join("jre-legacy")
            .join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake = bin.join(java_exe());
        std::fs::write(&fake, b"stub").unwrap();
        let found = find_java(None, &root).unwrap();
        assert_eq!(found, fake);
        assert_eq!(find_bundled_java(&root), Some(fake));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_release_and_version_majors() {
        assert_eq!(parse_release_major("JAVA_VERSION=\"1.8.0_51\"\n"), Some(8));
        assert_eq!(parse_release_major("JAVA_VERSION=\"21.0.12\"\n"), Some(21));
        assert_eq!(parse_release_major("JAVA_VERSION=\"17\"\n"), Some(17));
        assert_eq!(parse_release_major("JAVA_VERSION=\"1.7.0_80\"\n"), Some(7));
        assert_eq!(parse_release_major("JAVA_VERSION=\"\"\n"), None);
        assert_eq!(parse_release_major("OS_NAME=\"Windows\"\n"), None);

        assert_eq!(
            parse_version_output("java version \"1.8.0_51\"\nJava(TM) SE Runtime"),
            Some(8)
        );
        assert_eq!(
            parse_version_output("openjdk version \"21.0.1\" 2023-10-17"),
            Some(21)
        );
        assert_eq!(parse_version_output("no version here"), None);
    }

    #[test]
    fn java8_check_reads_release_file() {
        let root = env::temp_dir().join(format!("ojbs-jre-major-{}", std::process::id()));
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake = bin.join(java_exe());
        std::fs::write(&fake, b"stub").unwrap();
        std::fs::write(root.join("release"), "JAVA_VERSION=\"1.8.0_51\"\n").unwrap();
        assert!(is_java8(&fake));
        std::fs::write(root.join("release"), "JAVA_VERSION=\"21.0.12\"\n").unwrap();
        assert!(!is_java8(&fake));
        let _ = std::fs::remove_dir_all(&root);
    }
}
