//! `ojbs-decomp` — command line front end for the JVM decompiler.
//!
//! ```text
//! ojbs-decomp list   <jar> [--filter S] [--limit N]
//! ojbs-decomp stat   <jar>
//! ojbs-decomp verify <jar|dir> <claims.json> [--json] [--limit N]
//! ojbs-decomp dump   <jar> <class> [--no-insns]
//! ojbs-decomp json   <jar> [--filter S] [--limit N] [--insns] [-o FILE]
//! ojbs-decomp gen    <jar> --out DIR [--filter S] [--limit N]
//! ojbs-decomp types  <descriptor>
//! ojbs-decomp graph  --dir DIR [--max N] [--query KIND] [--name NAME] [--json]
//! ojbs-decomp graph  --dir DIR [--focus CLASS] [--hops N] [--dot|--svg]
//! ojbs-decomp calls  <jar|dir> --query callers|callees|path|hot|unused [ARGS] [--json] [--limit N]
//! ojbs-decomp mappings <mappings.kin> [--format tsrg|tiny|tiny1|srg] [--out FILE]
//! ojbs-decomp remap  <input.jar|dir> <mappings.kin> --out <path> [--format tsrg|tiny|srg]
//! ojbs-decomp srcmap <src-dir> <mappings.kin> --out <dir> [--report report.json] [--dry-run]
//! ojbs-decomp slap   <slap-root> --out <mappings.tsrg> [--installed FILE]... [--current FILE]...
//!                                               [--report FILE] [--bridge-only]
//! ojbs-decomp export <jar> [--entry NAME] [--format tsrg|tiny|srg] [--out FILE]
//! ojbs-decomp diff   <a.jar|dir> <b.jar|dir> [--json] [--only added|removed|changed]
//!                                              [--filter S] [--methods]
//! ojbs-decomp search <jar|dir> [--string S]... [--class REGEX] [--member NAME]
//!                                              [--descriptor SUBSTR] [--method-body REGEX]
//!                                              [--limit N] [--json]
//! ojbs-decomp index  [<src-dir>] [--out FILE] [--rebuild]
//! ojbs-decomp search --index FILE [--string S]... [--class REGEX] [--member NAME]
//!                                              [--ref CLASS] [--limit N] [--json]
//! ojbs-decomp roles  [--maps FILE|DIR]... [--corpus DIR] [--asar PATH]...
//!                                              [--min-confidence high|medium|low] [-o FILE]
//! ojbs-decomp decompile <class|jar|dir> --out DIR [--vineflower JAR] [--java PATH]
//!                                              [--keep-names] [--no-comments] [--max-classes N]
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ojbs_decomp::classfile::ClassFile;
use ojbs_decomp::emit;
use ojbs_decomp::mappings::{detect_format, MappingFormat, Mappings};
use ojbs_decomp::remap::{export_jar, remap_directory, remap_jar};
use ojbs_decomp::zip::ZipArchive;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ojbs-decomp: {message}");
            ExitCode::FAILURE
        }
    }
}

struct Args {
    positional: Vec<String>,
    flags: BTreeMap<String, String>,
}

impl Args {
    fn parse(raw: Vec<String>) -> Result<Self, String> {
        let mut positional = Vec::new();
        let mut flags = BTreeMap::new();
        let mut iter = raw.into_iter();
        while let Some(arg) = iter.next() {
            if let Some(name) = arg.strip_prefix("--") {
                if name == "insns" || name == "no-insns" {
                    flags.insert(name.to_string(), "true".to_string());
                    continue;
                }
                let value = iter
                    .next()
                    .ok_or_else(|| format!("--{name} needs a value"))?;
                flags.insert(name.to_string(), value);
            } else if arg == "-o" {
                // The usage block documents `-o FILE` for `json`; it is the one
                // single-dash option the CLI accepts.
                let value = iter.next().ok_or_else(|| "-o needs a value".to_string())?;
                flags.insert("-o".to_string(), value);
            } else {
                positional.push(arg);
            }
        }
        Ok(Self { positional, flags })
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.contains_key(name)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.flags.get(name).map(String::as_str)
    }

    fn limit(&self) -> Option<usize> {
        self.value("limit").and_then(|v| v.parse().ok())
    }
}

fn run(raw: Vec<String>) -> Result<(), String> {
    // `graph` has its own flag set (`--json` is boolean, `--name` takes several
    // tokens), and the mapping commands take more than one positional, so they
    // parse their arguments before the jar-shaped parser runs.
    match raw.first().map(String::as_str) {
        Some("graph") => return ojbs_decomp::graph_cli::run(&raw[1..]),
        Some("calls") => return ojbs_decomp::calls::run_cli(&raw[1..]),
        Some("diff") => return ojbs_decomp::jardiff::run_cli(&raw[1..]),
        Some("remap") => return remap_command(&raw[1..]),
        Some("srcmap") => return ojbs_decomp::srcmap::run_cli(&raw[1..]),
        Some("slap") => return ojbs_decomp::slap::run_cli(&raw[1..]),
        Some("mappings") => return mappings_command(&raw[1..]),
        Some("export") => return export_command(&raw[1..]),
        Some("decompile") => return ojbs_decomp::vineflower::run_cli(&raw[1..]),
        Some("index") => return ojbs_decomp::index::run_index_cli(&raw[1..]),
        Some("search") => return ojbs_decomp::search::run_cli(&raw[1..]),
        Some("roles") => return ojbs_decomp::roles::run_cli(&raw[1..]),
        Some("verify") => return ojbs_decomp::verify::run_cli(&raw[1..]),
        _ => {}
    }
    let args = Args::parse(raw)?;
    let Some(command) = args.positional.first().cloned() else {
        return Err(usage());
    };
    let Some(jar_path) = args.positional.get(1).cloned() else {
        return Err(usage());
    };
    let path = PathBuf::from(&jar_path);

    match command.as_str() {
        "list" => list(&path, &args),
        "stat" => stat(&path, &args),
        "dump" => dump(&path, &args),
        "json" => json(&path, &args),
        "gen" => gen(&path, &args),
        "types" => {
            let descriptor = args
                .positional
                .get(1)
                .ok_or_else(|| "types needs a descriptor".to_string())?;
            println!("field: {}", emit::descriptor_to_rust(descriptor));
            let (args, ret) = emit::method_types_rust(descriptor);
            println!("method: ({}) -> {ret}", args.join(", "));
            println!("java: {}", emit::descriptor_to_java(descriptor));
            Ok(())
        }
        other => Err(format!("unknown command {other}\n{}", usage())),
    }
}

fn usage() -> String {
    "usage:
  ojbs-decomp list   <jar> [--filter S] [--limit N]
  ojbs-decomp stat   <jar>
  ojbs-decomp verify <jar|dir> <claims.json> [--json] [--limit N]
  ojbs-decomp dump   <jar> <class> [--no-insns]
  ojbs-decomp json   <jar> [--filter S] [--limit N] [--insns] [-o FILE]
  ojbs-decomp gen    <jar> --out DIR [--filter S] [--limit N]
  ojbs-decomp types  <descriptor>
  ojbs-decomp graph  --dir DIR [--max N] [--query KIND] [--name NAME] [--json]
  ojbs-decomp graph  --dir DIR [--focus CLASS] [--hops N] [--dot|--svg]
  ojbs-decomp calls  <jar|dir> --query callers|callees|path|hot|unused [ARGS] [--json] [--limit N]
  ojbs-decomp mappings <mappings.kin> [--format tsrg|tiny|tiny1|srg] [--out FILE]
  ojbs-decomp remap  <input.jar|dir> <mappings.kin> --out <path> [--format tsrg|tiny|srg]
  ojbs-decomp srcmap <src-dir> <mappings.kin> --out <dir> [--report report.json] [--dry-run]
  ojbs-decomp slap   <slap-root> --out <mappings.tsrg> [--installed FILE]... [--current FILE]...
                                [--report FILE] [--bridge-only]
  ojbs-decomp export <jar> [--entry NAME] [--format tsrg|tiny|srg] [--out FILE]
  ojbs-decomp diff   <a.jar|dir> <b.jar|dir> [--json] [--only added|removed|changed] [--filter S] [--methods]
  ojbs-decomp search <jar|dir> [--string S]... [--class REGEX] [--member NAME] [--descriptor SUBSTR]
                              [--method-body REGEX] [--limit N] [--json]
  ojbs-decomp index  [<src-dir>] [--out FILE] [--rebuild]
  ojbs-decomp search --index FILE [--string S]... [--class REGEX] [--member NAME] [--ref CLASS]
                              [--limit N] [--json]
  ojbs-decomp roles  [--maps FILE|DIR]... [--corpus DIR] [--asar PATH]...
                              [--min-confidence high|medium|low] [-o FILE]
  ojbs-decomp decompile <class|jar|dir> --out DIR [--vineflower JAR] [--java PATH]
                        [--keep-names] [--no-comments] [--max-classes N]"
        .to_string()
}

fn parse_mapping_format(value: Option<&str>) -> Result<Option<MappingFormat>, String> {
    match value {
        None => Ok(None),
        Some(text) => MappingFormat::parse(text)
            .map(Some)
            .ok_or_else(|| format!("unknown mapping format {text} (tsrg, tiny, tiny1, srg)")),
    }
}

fn load_mappings(path: &Path, format: Option<MappingFormat>) -> Result<Mappings, String> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // A binary .kin payload is recognised by its magic even when a text format
    // was named on the command line: the content is the authority.
    let detected = detect_format(path, &data);
    let format = if detected == MappingFormat::Kin {
        MappingFormat::Kin
    } else {
        format.unwrap_or(detected)
    };
    if format == MappingFormat::Kin {
        return Mappings::from_kin_bytes(&data).map_err(|e| format!("{}: {e}", path.display()));
    }
    let text = std::str::from_utf8(&data)
        .map_err(|e| format!("{}: mapping file is not UTF-8: {e}", path.display()))?;
    Mappings::parse_text(text, format).map_err(|e| format!("{}: {e}", path.display()))
}

fn mappings_command(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw.to_vec())?;
    let input = args
        .positional
        .first()
        .ok_or_else(|| "mappings needs <mappings.kin>".to_string())?;
    if args.positional.len() > 1 {
        return Err("mappings takes one input file".to_string());
    }
    let path = PathBuf::from(input);
    let format = parse_mapping_format(args.value("format"))?.unwrap_or(MappingFormat::Tsrg);
    let mappings = load_mappings(&path, None)?;
    let text = mappings.render(format).map_err(|e| e.to_string())?;
    match args.value("out") {
        Some(file) => {
            fs::write(file, &text).map_err(|e| format!("{file}: {e}"))?;
            eprintln!(
                "wrote {file} ({format}, {} classes, {} fields, {} methods, {} clashes)",
                mappings.class_count(),
                mappings.field_count(),
                mappings.method_count(),
                mappings.clashes().len()
            );
        }
        None => print!("{text}"),
    }
    Ok(())
}

fn remap_command(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw.to_vec())?;
    let input = args
        .positional
        .first()
        .ok_or_else(|| "remap needs <input.jar|dir>".to_string())?;
    let mapping_path = args
        .positional
        .get(1)
        .ok_or_else(|| "remap needs <mappings.kin>".to_string())?;
    if args.positional.len() > 2 {
        return Err("remap takes an input artifact and one mapping file".to_string());
    }
    let out = args
        .value("out")
        .ok_or_else(|| "remap needs --out <path>".to_string())?;
    let format = parse_mapping_format(args.value("format"))?;
    let mappings = load_mappings(Path::new(mapping_path), format)?;
    let input_path = Path::new(input);
    let output_path = Path::new(out);
    let report = if input_path.is_dir() {
        if output_path.exists() && !output_path.is_dir() {
            return Err(format!("{} is a file; a directory input needs a directory output", output_path.display()));
        }
        remap_directory(input_path, &mappings, output_path).map_err(|e| e.to_string())?
    } else {
        if output_path.is_dir() {
            return Err(format!("{} is a directory; a jar input needs a jar output", output_path.display()));
        }
        remap_jar(input_path, &mappings, output_path).map_err(|e| e.to_string())?
    };
    println!(
        "remapped {} entries -> {} ({} classes, {} renamed, {} fields, {} methods, {} skipped, {} collisions)",
        report.entries_read,
        output_path.display(),
        report.classes_remapped,
        report.classes_renamed,
        report.fields_renamed,
        report.methods_renamed,
        report.entries_skipped,
        report.collisions
    );
    Ok(())
}

fn export_command(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw.to_vec())?;
    let input = args
        .positional
        .first()
        .ok_or_else(|| "export needs <jar>".to_string())?;
    if args.positional.len() > 1 {
        return Err("export takes one jar".to_string());
    }
    let format = parse_mapping_format(args.value("format"))?.unwrap_or(MappingFormat::Tsrg);
    let text = export_jar(Path::new(input), args.value("entry"), format)
        .map_err(|e| e.to_string())?;
    match args.value("out") {
        Some(file) => {
            fs::write(file, &text).map_err(|e| format!("{file}: {e}"))?;
            eprintln!("wrote {file} ({format})");
        }
        None => print!("{text}"),
    }
    Ok(())
}

fn matches(name: &str, args: &Args) -> bool {
    match args.value("filter") {
        Some(filter) => name.contains(filter),
        None => true,
    }
}

fn list(path: &Path, args: &Args) -> Result<(), String> {
    let archive = ZipArchive::open(path).map_err(|e| e.to_string())?;
    let mut shown = 0usize;
    let limit = args.limit().unwrap_or(usize::MAX);
    for entry in archive.entries() {
        let Some(name) = entry.class_name() else {
            continue;
        };
        if !matches(&name, args) {
            continue;
        }
        if shown >= limit {
            break;
        }
        println!("{name}  ({} bytes)", entry.uncompressed_size);
        shown += 1;
    }
    eprintln!("{shown} classes shown of {}", archive.len());
    Ok(())
}

fn stat(path: &Path, args: &Args) -> Result<(), String> {
    let mut archive = ZipArchive::open(path).map_err(|e| e.to_string())?;
    let entries = archive.entries().to_vec();
    let class_count = entries.iter().filter(|e| e.is_class()).count();
    let mut total_bytes = 0u64;
    let mut packages: BTreeMap<String, usize> = BTreeMap::new();
    let mut failed = 0usize;
    let mut methods = 0usize;
    let mut instructions = 0usize;
    let mut fields = 0usize;
    let mut limit = args.limit().unwrap_or(usize::MAX);

    for (index, entry) in entries.iter().enumerate() {
        if !entry.is_class() {
            continue;
        }
        if limit == 0 {
            break;
        }
        limit -= 1;
        total_bytes += entry.uncompressed_size;
        let data = archive.read_index(index).map_err(|e| e.to_string())?;
        match ClassFile::parse(&data) {
            Ok(class) => {
                *packages.entry(class.package().to_string()).or_insert(0) += 1;
                methods += class.methods.len();
                fields += class.fields.len();
                instructions += class.instruction_count();
            }
            Err(_) => failed += 1,
        }
    }

    println!("archive     {}", path.display());
    println!("members     {}", entries.len());
    println!("classes     {class_count} ({total_bytes} uncompressed bytes)");
    println!("parse fails {failed}");
    println!("fields      {fields}");
    println!("methods     {methods}");
    println!("insns       {instructions}");
    println!("packages    {}", packages.len());
    let mut top: Vec<(&String, &usize)> = packages.iter().collect();
    top.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (package, count) in top.into_iter().take(15) {
        let label = if package.is_empty() { "<default>" } else { package };
        println!("  {count:6}  {label}");
    }
    Ok(())
}

fn load_class(path: &Path, name: &str) -> Result<ClassFile, String> {
    let mut archive = ZipArchive::open(path).map_err(|e| e.to_string())?;
    let internal = name.replace('.', "/");
    let candidates = [format!("{internal}.class"), format!("{name}.class")];
    for candidate in candidates {
        if archive.find(&candidate).is_some() {
            let data = archive.read_named(&candidate).map_err(|e| e.to_string())?;
            return ClassFile::parse(&data).map_err(|e| e.to_string());
        }
    }
    // Fall back to suffix matching so an obfuscated package can be addressed by tail.
    let entries = archive.entries().to_vec();
    let needle = format!("{internal}.class");
    let hit = entries
        .iter()
        .position(|e| e.name == needle || e.name.ends_with(&format!("/{needle}")));
    let Some(index) = hit else {
        return Err(format!("class {name} not found in {}", path.display()));
    };
    let data = archive.read_index(index).map_err(|e| e.to_string())?;
    ClassFile::parse(&data).map_err(|e| e.to_string())
}

fn dump(path: &Path, args: &Args) -> Result<(), String> {
    let name = args
        .positional
        .get(2)
        .ok_or_else(|| "dump needs a class name".to_string())?;
    let class = load_class(path, name)?;
    let text = emit::disassemble(&class);
    if args.flag("no-insns") {
        // The header and member lists are the useful part for a quick look.
        for line in text.lines() {
            if line.starts_with("      ") && !line.contains("catch ") && !line.contains("line ") {
                continue;
            }
            println!("{line}");
        }
    } else {
        print!("{text}");
    }
    Ok(())
}

fn json(path: &Path, args: &Args) -> Result<(), String> {
    let mut archive = ZipArchive::open(path).map_err(|e| e.to_string())?;
    let entries = archive.entries().to_vec();
    let mut out = String::from("[\n");
    let mut written = 0usize;
    let limit = args.limit().unwrap_or(usize::MAX);
    let include_insns = args.flag("insns");
    let mut first = true;
    for (index, entry) in entries.iter().enumerate() {
        let Some(name) = entry.class_name() else {
            continue;
        };
        if !matches(&name, args) {
            continue;
        }
        if written >= limit {
            break;
        }
        let data = archive.read_index(index).map_err(|e| e.to_string())?;
        let class = ClassFile::parse(&data).map_err(|e| e.to_string())?;
        if !first {
            out.push_str(",\n");
        }
        out.push_str("  ");
        out.push_str(&emit::class_to_json(&class, include_insns));
        first = false;
        written += 1;
    }
    out.push_str("\n]\n");

    match args.value("-o") {
        Some(file) => {
            fs::write(file, out).map_err(|e| format!("{file}: {e}"))?;
            eprintln!("wrote {file} ({written} classes)");
        }
        None => print!("{out}"),
    }
    Ok(())
}

fn gen(path: &Path, args: &Args) -> Result<(), String> {
    let out_dir = args
        .value("out")
        .ok_or_else(|| "gen needs --out DIR".to_string())?;
    let out_dir = PathBuf::from(out_dir);
    fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;

    let mut archive = ZipArchive::open(path).map_err(|e| e.to_string())?;
    let entries = archive.entries().to_vec();
    let limit = args.limit().unwrap_or(usize::MAX);
    let mut modules: Vec<(String, String)> = Vec::new();
    let mut taken = reserved_module_names();
    let mut written = 0usize;
    let mut failed = 0usize;

    for (index, entry) in entries.iter().enumerate() {
        let Some(name) = entry.class_name() else {
            continue;
        };
        if !matches(&name, args) {
            continue;
        }
        if written >= limit {
            break;
        }
        let data = match archive.read_index(index) {
            Ok(data) => data,
            Err(_) => {
                failed += 1;
                continue;
            }
        };
        let class = match ClassFile::parse(&data) {
            Ok(class) => class,
            Err(_) => {
                failed += 1;
                continue;
            }
        };
        let base = emit::sanitize_ident(&class.name.replace('.', "_"));
        let module = next_module_name(&base, &mut taken);

        let source = emit::class_to_rust(&class);
        let file = out_dir.join(format!("{module}.rs"));
        fs::write(&file, source).map_err(|e| format!("{}: {e}", file.display()))?;
        modules.push((module, class.name.clone()));
        written += 1;
    }

    let model = out_dir.join("model.rs");
    fs::write(&model, emit::MODEL_RS).map_err(|e| format!("{}: {e}", model.display()))?;
    let index_file = out_dir.join("mod.rs");
    fs::write(&index_file, emit::index_rs(&modules))
        .map_err(|e| format!("{}: {e}", index_file.display()))?;
    let manifest = out_dir.join("manifest.json");
    fs::write(&manifest, emit::manifest_json(&modules))
        .map_err(|e| format!("{}: {e}", manifest.display()))?;

    println!(
        "wrote {written} class modules, {} parse failures, to {}",
        failed,
        out_dir.display()
    );
    let mut stdout = std::io::stdout();
    let _ = stdout.flush();
    Ok(())
}

/// Module names the generator writes itself; a class module may never take one.
fn reserved_module_names() -> BTreeMap<String, usize> {
    // `model.rs` is emitted after every class module, so a class named `model`
    // would be overwritten and `mod.rs` would declare `pub mod model;` twice.
    BTreeMap::from([("model".to_string(), 1)])
}

/// Allocates the next unique module name for an already-sanitized class name.
fn next_module_name(base: &str, taken: &mut BTreeMap<String, usize>) -> String {
    let counter = taken.entry(base.to_string()).or_insert(0);
    let module = if *counter == 0 {
        base.to_string()
    } else {
        format!("{base}_{counter}")
    };
    *counter += 1;
    module
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_o_is_a_flag_not_a_positional() {
        let args = Args::parse(
            ["json", "a.jar", "-o", "out.json"]
                .map(str::to_string)
                .to_vec(),
        )
        .expect("parse");
        assert_eq!(args.value("-o"), Some("out.json"));
        assert_eq!(args.positional, vec!["json".to_string(), "a.jar".to_string()]);
    }

    #[test]
    fn dash_o_without_a_value_is_an_error() {
        assert!(Args::parse(["json", "a.jar", "-o"].map(str::to_string).to_vec()).is_err());
    }

    #[test]
    fn mapping_format_flag_accepts_the_documented_names() {
        assert_eq!(parse_mapping_format(None).unwrap(), None);
        assert_eq!(
            parse_mapping_format(Some("tiny")).unwrap(),
            Some(MappingFormat::TinyV2)
        );
        assert_eq!(
            parse_mapping_format(Some("tiny1")).unwrap(),
            Some(MappingFormat::TinyV1)
        );
        assert_eq!(
            parse_mapping_format(Some("tsrg")).unwrap(),
            Some(MappingFormat::Tsrg)
        );
        assert_eq!(
            parse_mapping_format(Some("srg")).unwrap(),
            Some(MappingFormat::Srg)
        );
        assert!(parse_mapping_format(Some("nope")).is_err());
    }

    #[test]
    fn class_module_names_never_take_the_generated_model_module() {
        let mut taken = reserved_module_names();
        assert_eq!(next_module_name("model", &mut taken), "model_1");
        assert_eq!(next_module_name("model", &mut taken), "model_2");
        assert_eq!(next_module_name("Foo", &mut taken), "Foo");
        assert_eq!(next_module_name("Foo", &mut taken), "Foo_1");
    }
}
