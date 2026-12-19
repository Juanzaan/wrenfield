//! One real Vineflower run against a class compiled in the test.
//!
//! Ignored by default: it needs `%TEMP%\lunar-tools\vineflower.jar` and a JDK
//! with `javac`. Run with `cargo test -p ojbs-decomp --offline -- --ignored`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use ojbs_decomp::vineflower::{
    default_vineflower_jar, find_java, DecompileOptions, DecompilePlan,
};

fn scratch_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "ojbs-vineflower-it-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
#[ignore = "needs vineflower.jar and a JDK; run with --ignored"]
fn decompiles_a_compiled_class_when_the_tools_exist() {
    let jar = default_vineflower_jar();
    if !jar.is_file() {
        eprintln!("skip: no Vineflower jar at {}", jar.display());
        return;
    }
    let Ok(java) = find_java() else {
        eprintln!("skip: no java on this machine");
        return;
    };
    let javac = java.with_file_name(if cfg!(windows) { "javac.exe" } else { "javac" });
    if !javac.is_file() {
        eprintln!("skip: no javac next to {}", java.display());
        return;
    }

    let root = scratch_dir();
    let source_dir = root.join("src");
    let classes_dir = root.join("classes");
    let out_dir = root.join("out");
    fs::create_dir_all(&source_dir).expect("src");
    fs::create_dir_all(&classes_dir).expect("classes");
    fs::write(
        source_dir.join("Hello.java"),
        "public class Hello {\n    public static void main(String[] args) {\n        System.out.println(\"hi\");\n    }\n}\n",
    )
    .expect("Hello.java");

    let compiled = Command::new(&javac)
        .arg("-d")
        .arg(&classes_dir)
        .arg(source_dir.join("Hello.java"))
        .status()
        .expect("run javac");
    assert!(compiled.success(), "javac failed");

    let options = DecompileOptions {
        max_classes: 100,
        ..Default::default()
    };
    let plan = DecompilePlan::build(&classes_dir, &out_dir, &options).expect("plan");
    let report = plan.run().expect("vineflower run");
    assert_eq!(report.class_files, 1);

    let decompiled = fs::read_to_string(out_dir.join("Hello.java"))
        .expect("Vineflower should write Hello.java");
    assert!(decompiled.contains("class Hello"), "{decompiled}");
    assert!(decompiled.contains("println"), "{decompiled}");

    let _ = fs::remove_dir_all(&root);
}
