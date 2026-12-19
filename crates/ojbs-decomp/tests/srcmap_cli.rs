//! Integration tests for `ojbs-decomp srcmap` and the source-tree rewriter.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use ojbs_decomp::mappings::Mappings;
use ojbs_decomp::srcmap::{report_json, srcmap_directory};

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "ojbs-srcmap-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn write(root: &PathBuf, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn fixture() -> Mappings {
    let mut m = Mappings::new();
    m.add_class("a/b/C", "x/y/Alpha");
    m.add_class("a/b/C$D", "x/y/Alpha$Beta");
    m.add_field("a/b/C", "fa", "I", "meaning");
    m.add_method("a/b/C", "ma", "()V", "run");
    m.add_field("a/b/C", "amb", "I", "one");
    m.add_field("a/b/C$D", "amb", "I", "two");
    m
}

const C_SOURCE: &str = r#"package a.b;

import a.b.C$D;
import a.b.C.D;
import a.b.*;

public class C {
    private int fa;
    int amb;

    void ma() {
        String s = "a.b.C fa ma amb";
        char ch = 'C';
        // a.b.C fa ma amb
        /* a.b.C fa ma amb */
    }

    a.b.C$D inner;
    a.b.C.D dottedInner;

    void use(C other, C$D nested) {
        other.fa = this.fa;
        other.ma();
        other.amb = 1;
        nested.amb = 2;
    }
}
"#;

const INNER_SOURCE: &str = r#"package a.b;

public class C$D {
    int amb;
    a.b.C owner;
}
"#;

#[test]
fn rewrites_tree_and_source_and_keeps_strings_comments() {
    let root = scratch_dir("tree");
    let src = root.join("src");
    write(&src, "a/b/C.java", C_SOURCE);
    write(&src, "a/b/C$D.java", INNER_SOURCE);
    write(&src, "a/b/Unmapped.java", "package a.b;\nclass Unmapped {}\n");
    write(&src, "notes.txt", "a.b.C untouched copy\n");

    let out = root.join("out");
    let report = srcmap_directory(&src, &fixture(), &out, false).expect("srcmap");

    // Files moved: package dir a/b -> x/y, class names mapped.
    assert!(out.join("x/y/Alpha.java").is_file());
    assert!(out.join("x/y/Alpha$Beta.java").is_file());
    assert!(out.join("x/y/Unmapped.java").is_file());
    assert!(out.join("notes.txt").is_file());
    assert!(!out.join("a/b/C.java").exists());
    assert_eq!(report.files_renamed, 3);

    let text = fs::read_to_string(out.join("x/y/Alpha.java")).unwrap();
    // Package and imports follow the class mapping, including the dotted inner alias.
    assert!(text.contains("package x.y;"), "{text}");
    assert!(text.contains("import x.y.Alpha$Beta;"), "{text}");
    assert!(text.contains("import x.y.*;"), "{text}");
    // Type references, simple references and inner classes.
    assert!(text.contains("public class Alpha {"), "{text}");
    assert!(text.contains("x.y.Alpha$Beta inner;"), "{text}");
    assert!(text.contains("x.y.Alpha$Beta dottedInner;"), "{text}");
    assert!(text.contains("void use(Alpha other, Alpha$Beta nested)"), "{text}");
    // Unique members renamed; ambiguous `amb` left alone.
    assert!(text.contains("private int meaning;"), "{text}");
    assert!(text.contains("void run()"), "{text}");
    assert!(text.contains("other.meaning = this.meaning;"), "{text}");
    assert!(text.contains("other.run();"), "{text}");
    assert!(text.contains("other.amb = 1;"), "{text}");
    assert!(text.contains("nested.amb = 2;"), "{text}");
    // Strings, chars and comments keep the old names verbatim.
    assert!(text.contains("\"a.b.C fa ma amb\""), "{text}");
    assert!(text.contains("char ch = 'C';"), "{text}");
    assert!(text.contains("// a.b.C fa ma amb"), "{text}");
    assert!(text.contains("/* a.b.C fa ma amb */"), "{text}");

    let inner = fs::read_to_string(out.join("x/y/Alpha$Beta.java")).unwrap();
    assert!(inner.contains("public class Alpha$Beta {"), "{inner}");
    assert!(inner.contains("x.y.Alpha owner;"), "{inner}");
    assert!(inner.contains("int amb;"), "{inner}");

    // Ambiguous member is reported with candidates and occurrence count.
    let amb = report
        .ambiguous
        .iter()
        .find(|a| a.name == "amb")
        .expect("amb reported");
    assert_eq!(amb.candidates, vec!["one".to_string(), "two".to_string()]);
    assert_eq!(amb.occurrences, 4);
    // Report JSON carries old -> new for every file and identifier counts.
    let json = report_json(&report);
    assert!(json.contains("\"old\": \"a/b/C.java\""), "{json}");
    assert!(json.contains("\"new\": \"x/y/Alpha.java\""), "{json}");
    assert!(json.contains("\"new\": \"x/y/Alpha$Beta.java\""), "{json}");
    assert!(json.contains("\"fa\": {\"new\": \"meaning\", \"count\": 3}"), "{json}");
    assert!(json.contains("\"ma\": {\"new\": \"run\", \"count\": 2}"), "{json}");
    assert!(json.contains("\"name\": \"amb\""), "{json}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dry_run_writes_nothing() {
    let root = scratch_dir("dry");
    let src = root.join("src");
    write(&src, "a/b/C.java", C_SOURCE);
    write(&src, "a/b/C$D.java", INNER_SOURCE);

    let out = root.join("out");
    let report = srcmap_directory(&src, &fixture(), &out, true).expect("dry srcmap");
    assert!(report.dry_run);
    assert_eq!(report.files_written, 0);
    assert!(!out.exists(), "dry run must not create the output directory");
    assert!(report.files_renamed >= 2);
    assert!(report.identifiers.get("fa").is_some());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_srcmap_dry_run_and_report() {
    let root = scratch_dir("cli");
    let src = root.join("src");
    write(&src, "a/b/C.java", C_SOURCE);
    write(&src, "a/b/C$D.java", INNER_SOURCE);
    let map_path = root.join("mappings.tsrg");
    fs::write(
        &map_path,
        "a/b/C x/y/Alpha\n\tfa meaning\n\tma ()V run\n\tamb one\na/b/C$D x/y/Alpha$Beta\n\tamb two\n",
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_ojbs-decomp");
    let out = root.join("out");
    let dry_report = root.join("dry-report.json");
    let dry = Command::new(bin)
        .arg("srcmap")
        .arg(&src)
        .arg(&map_path)
        .arg("--out")
        .arg(&out)
        .arg("--report")
        .arg(&dry_report)
        .arg("--dry-run")
        .output()
        .expect("run srcmap dry");
    assert!(dry.status.success(), "{}", String::from_utf8_lossy(&dry.stderr));
    let stdout = String::from_utf8_lossy(&dry.stdout);
    assert!(stdout.contains("\"dry_run\": true"), "{stdout}");
    assert!(stdout.contains("\"new\": \"x/y/Alpha.java\""), "{stdout}");
    assert!(stdout.contains("\"name\": \"amb\""), "{stdout}");
    assert!(!out.exists(), "dry run wrote the output dir");
    assert!(!dry_report.exists(), "dry run wrote the report file");

    let report_path = root.join("report.json");
    let real = Command::new(bin)
        .arg("srcmap")
        .arg(&src)
        .arg(&map_path)
        .arg("--out")
        .arg(&out)
        .arg("--report")
        .arg(&report_path)
        .output()
        .expect("run srcmap");
    assert!(real.status.success(), "{}", String::from_utf8_lossy(&real.stderr));
    let report_text = fs::read_to_string(&report_path).unwrap();
    assert!(report_text.contains("\"old\": \"a/b/C.java\""), "{report_text}");
    assert!(report_text.contains("\"new\": \"x/y/Alpha.java\""), "{report_text}");
    assert!(report_text.contains("\"amb\""), "{report_text}");
    let rewritten = fs::read_to_string(out.join("x/y/Alpha.java")).unwrap();
    assert!(rewritten.contains("package x.y;"), "{rewritten}");
    assert!(rewritten.contains("other.meaning = this.meaning;"), "{rewritten}");
    assert!(rewritten.contains("\"a.b.C fa ma amb\""), "{rewritten}");

    let _ = fs::remove_dir_all(&root);
}
