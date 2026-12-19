//! Integration tests for `ojbs-decomp verify`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "ojbs-verify-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn javac_path() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "javac.exe" } else { "javac" };
    let mut candidates = Vec::new();
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        candidates.push(PathBuf::from(home).join("bin").join(exe));
    }
    candidates.push(PathBuf::from(r"C:\Users\jpzan\tools\jdk-21.0.12.1+1").join("bin").join(exe));
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            candidates.push(dir.join(exe));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

#[test]
fn verify_checks_claims_against_compiled_classes() {
    let Some(javac) = javac_path() else {
        eprintln!("skip: no javac");
        return;
    };
    let root = scratch_dir("main");
    let src_dir = root.join("src");
    let classes_dir = root.join("classes");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&classes_dir).unwrap();
    fs::write(
        src_dir.join("Foo.java"),
        "interface Baz {}\n\
         class Bar {}\n\
         public class Foo extends Bar implements Baz {\n\
           public static final int MAGIC = 42;\n\
           public static final String GREETING = \"hello world\";\n\
           private int value;\n\
           public int add(int a, int b) { return a + b + MAGIC; }\n\
         }\n",
    )
    .unwrap();

    let status = Command::new(&javac)
        .arg("-d")
        .arg(&classes_dir)
        .arg(src_dir.join("Foo.java"))
        .status()
        .expect("run javac");
    assert!(status.success(), "javac failed");

    let claims = r#"{
      "claims": [
        {"id":"c1","kind":"class","owner":"Foo"},
        {"id":"c2","kind":"class","owner":"Missing"},
        {"id":"m1","kind":"method","owner":"Foo","name":"add","desc":"(II)I"},
        {"id":"m2","kind":"method","owner":"Foo","name":"add","desc":"(I)I"},
        {"id":"f1","kind":"field","owner":"Foo","name":"value","desc":"I"},
        {"id":"f2","kind":"field","owner":"Foo","name":"nope","desc":"I"},
        {"id":"e1","kind":"extends","owner":"Foo","name":"Bar"},
        {"id":"i1","kind":"implements","owner":"Foo","name":"Baz"},
        {"id":"s1","kind":"string","owner":"Foo","value":"hello world"},
        {"id":"s2","kind":"string","owner":"Foo","value":"nope"},
        {"id":"s3","kind":"string","value":"hello world"},
        {"id":"k1","kind":"constant","owner":"Foo","name":"add","value":"42"},
        {"id":"k2","kind":"constant","owner":"Foo","name":"add","value":"999"},
        {"id":"bad","kind":"bogus","owner":"Foo"}
      ]
    }"#;
    let claims_path = root.join("claims.json");
    fs::write(&claims_path, claims).unwrap();

    let bin = env!("CARGO_BIN_EXE_ojbs-decomp");
    let out = Command::new(bin)
        .arg("verify")
        .arg(&classes_dir)
        .arg(&claims_path)
        .arg("--json")
        .output()
        .expect("run verify");
    // exit non-zero because of FAILs
    assert!(!out.status.success(), "verify should fail on FAIL claims");
    let stdout = String::from_utf8_lossy(&out.stdout);
    // spot checks
    assert!(stdout.contains("\"id\":\"c1\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"PASS\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"FAIL\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"UNKNOWN\""), "{stdout}");
    // summary on stderr
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("pass"), "{stderr}");
    assert!(stderr.contains("fail"), "{stderr}");
    assert!(stderr.contains("unknown"), "{stderr}");

    // text mode smoke
    let out2 = Command::new(bin)
        .arg("verify")
        .arg(&classes_dir)
        .arg(&claims_path)
        .output()
        .expect("run verify text");
    let t = String::from_utf8_lossy(&out2.stdout);
    assert!(t.contains("PASS c1"), "{t}");
    assert!(t.contains("FAIL c2"), "{t}");
    assert!(t.contains("UNKNOWN bad"), "{t}");
    assert!(t.contains("summary:"), "{t}");

    // limit
    let out3 = Command::new(bin)
        .arg("verify")
        .arg(&classes_dir)
        .arg(&claims_path)
        .arg("--limit")
        .arg("2")
        .output()
        .expect("run verify limit");
    let t3 = String::from_utf8_lossy(&out3.stdout);
    assert!(t3.contains("2 total"), "{t3}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn verify_missing_artifact_is_error() {
    let root = scratch_dir("missing");
    let claims = r#"{"claims":[{"id":"x","kind":"class","owner":"Foo"}]}"#;
    let cp = root.join("claims.json");
    fs::write(&cp, claims).unwrap();
    let bin = env!("CARGO_BIN_EXE_ojbs-decomp");
    let out = Command::new(bin)
        .arg("verify")
        .arg(root.join("nope.jar"))
        .arg(&cp)
        .output()
        .expect("run");
    assert!(!out.status.success());
    let _ = fs::remove_dir_all(&root);
}
