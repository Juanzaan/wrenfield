//! Integration tests for `ojbs-decomp roles` and the Lunar class-table merge.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use ojbs_decomp::json::{parse_json, Json};
use ojbs_decomp::roles::{build_roles, Confidence, RolesOptions};

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "ojbs-roles-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

const HUD_MAP: &str = r#"# fixture hud map

```json
[
  {"obf":"alpha.Beta","role":"hud base","evidence":"hud evidence","reversal":"HudBase","confidence":"LOCAL"},
  {"obf":"shared.Class","role":"hud role","evidence":"hud shared","reversal":"HudShared","confidence":"INFERRED"}
]
```
"#;

const MODULES_MAP: &str = r#"# fixture modules map

```json
[
  {"obf":"shared.Class","role":"module role","evidence":"module shared","reversal":"ModShared","confidence":"high [LOCAL]"},
  {"obf":"gamma.Delta","role":"module base","evidence":"module evidence","reversal":"AbstractFeature","confidence":"medium"}
]
```
"#;

const EXTRA_MAP: &str = r#"[
  {"obf":"extra.Epsilon","area":"custom-area","role":"extra role","evidence":"extra evidence","reversal":"-","confidence":"low"}
]
"#;

const ASAR_MAP: &str = r#"[
  {"obf":"launcher.Window","role":"window","evidence":"asar evidence","reversal":"none","confidence":"medium"}
]
"#;

fn fixture(tag: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let root = scratch_dir(tag);
    let maps = root.join("maps");
    write(&maps, "hud.md", HUD_MAP);
    write(&maps, "modules.md", MODULES_MAP);
    write(&maps, "extra.json", EXTRA_MAP);
    let asar = root.join("asar");
    write(&asar, "launcher/class-map.json", ASAR_MAP);
    let corpus = root.join("corpus");
    write(
        &corpus,
        "com/example/alpha/Beta.java",
        "package com.example.alpha;\n\npublic class Beta {}\n",
    );
    write(
        &corpus,
        "com/example/unmapped/Zeta.java",
        "package com.example.unmapped;\n\nclass Zeta {}\n",
    );
    (root, maps, corpus, asar)
}

fn options(maps: &Path, corpus: &Path, asar: &Path) -> RolesOptions {
    RolesOptions {
        maps: vec![maps.to_path_buf()],
        corpus: Some(corpus.to_path_buf()),
        asar: vec![asar.to_path_buf()],
        min_confidence: None,
        out: None,
    }
}

fn object_entry<'a>(value: &'a Json, key: &str) -> &'a Json {
    match value {
        Json::Obj(entries) => entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or_else(|| panic!("missing {key}")),
        _ => panic!("not an object"),
    }
}

fn number(value: &Json) -> &str {
    match value {
        Json::Number(text) => text,
        other => panic!("expected a number, got {other:?}"),
    }
}

#[test]
fn roles_merges_maps_and_notes_unmapped_classes() {
    let (root, maps, corpus, asar) = fixture("merge");
    let report = build_roles(&options(&maps, &corpus, &asar)).expect("roles");

    assert_eq!(report.classes.len(), 5);
    assert_eq!(report.area_counts.get("hud"), Some(&1));
    assert_eq!(report.area_counts.get("modules"), Some(&2));
    assert_eq!(report.area_counts.get("custom-area"), Some(&1));
    assert_eq!(report.area_counts.get("app-asar"), Some(&1));

    // Merge precedence: the high-confidence modules record wins over hud's INFERRED one.
    let shared = report
        .classes
        .iter()
        .find(|r| r.obf_or_named == "shared.Class")
        .expect("shared.Class");
    assert_eq!(shared.role, "module role");
    assert_eq!(shared.reversal_match, "ModShared");
    assert_eq!(shared.area, "modules");
    assert_eq!(shared.confidence, Confidence::High);
    let merged = report
        .merged
        .iter()
        .find(|m| m.obf_or_named == "shared.Class")
        .expect("merged note");
    assert_eq!(merged.records, 2);
    assert_eq!(merged.areas, vec!["hud".to_string(), "modules".to_string()]);

    // Spot checks on untouched records.
    let beta = report
        .classes
        .iter()
        .find(|r| r.obf_or_named == "alpha.Beta")
        .expect("alpha.Beta");
    assert_eq!(beta.area, "hud");
    assert_eq!(beta.role, "hud base");
    assert_eq!(beta.evidence, "hud evidence");
    assert_eq!(beta.reversal_match, "HudBase");
    assert_eq!(beta.confidence, Confidence::High);
    let window = report
        .classes
        .iter()
        .find(|r| r.obf_or_named == "launcher.Window")
        .expect("launcher.Window");
    assert_eq!(window.area, "app-asar");
    assert_eq!(window.confidence, Confidence::Medium);

    // Unmapped: only the corpus class no map key covers.
    let unmapped: Vec<&str> = report.unmapped.iter().map(|u| u.class.as_str()).collect();
    assert_eq!(unmapped, vec!["com.example.unmapped.Zeta"]);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn roles_min_confidence_filters_the_table_but_not_the_merge_notes() {
    let (root, maps, corpus, asar) = fixture("filter");
    let mut opts = options(&maps, &corpus, &asar);
    opts.min_confidence = Some(Confidence::High);
    let report = build_roles(&opts).expect("roles");
    assert_eq!(report.classes.len(), 2);
    assert!(report.classes.iter().all(|r| r.confidence == Confidence::High));
    assert_eq!(report.merged.len(), 1);
    assert_eq!(report.area_counts.get("hud"), Some(&1));
    assert_eq!(report.area_counts.get("modules"), Some(&1));
    assert!(report.area_counts.get("app-asar").is_none());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn roles_fails_closed_on_a_broken_map() {
    let root = scratch_dir("broken");
    let maps = root.join("maps");
    write(&maps, "good.md", HUD_MAP);
    write(&maps, "bad.md", "```json\n[{\"obf\":\"a.B\",}]\n```\n");
    let error = build_roles(&RolesOptions {
        maps: vec![maps.clone()],
        corpus: None,
        asar: Vec::new(),
        min_confidence: None,
        out: None,
    })
    .expect_err("broken JSON must fail");
    assert!(error.contains("bad.md"), "{error}");

    write(&maps, "bad.md", "```json\n[{\"obf\":\"a.B\"}]\n");
    let error = build_roles(&RolesOptions {
        maps: vec![maps],
        corpus: None,
        asar: Vec::new(),
        min_confidence: None,
        out: None,
    })
    .expect_err("unterminated fence must fail");
    assert!(error.contains("unterminated"), "{error}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_roles_writes_one_machine_readable_json_document() {
    let (root, maps, corpus, asar) = fixture("cli");
    let out = root.join("roles.json");
    let run = Command::new(env!("CARGO_BIN_EXE_ojbs-decomp"))
        .arg("roles")
        .arg("--maps")
        .arg(&maps)
        .arg("--corpus")
        .arg(&corpus)
        .arg("--asar")
        .arg(&asar)
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run roles");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.stdout.is_empty(), "stdout must stay empty with -o");

    let text = fs::read_to_string(&out).unwrap();
    let parsed = parse_json(&text).expect("roles output parses");
    assert_eq!(
        object_entry(&parsed, "schema").as_str(),
        Some("lunar-roles/1")
    );
    assert_eq!(number(object_entry(&parsed, "class_count")), "5");
    let classes = object_entry(&parsed, "classes");
    let Json::Array(classes) = classes else {
        panic!("classes is an array")
    };
    assert_eq!(classes.len(), 5);
    let areas = object_entry(&parsed, "area_counts");
    assert_eq!(areas.get_str("modules").as_deref(), Some("2"));
    assert_eq!(areas.get_str("app-asar").as_deref(), Some("1"));
    let unmapped = object_entry(&parsed, "unmapped");
    let Json::Array(unmapped) = unmapped else {
        panic!("unmapped is an array")
    };
    assert_eq!(unmapped.len(), 1);
    assert_eq!(unmapped[0].get_str("class").as_deref(), Some("com.example.unmapped.Zeta"));
    assert_eq!(unmapped[0].get_str("source").as_deref(), Some("corpus"));

    // The same table comes back on stdout without -o.
    let direct = Command::new(env!("CARGO_BIN_EXE_ojbs-decomp"))
        .arg("roles")
        .arg("--maps")
        .arg(&maps)
        .output()
        .expect("run roles to stdout");
    assert!(direct.status.success());
    let stdout = String::from_utf8_lossy(&direct.stdout);
    let parsed = parse_json(&stdout).expect("stdout parses");
    assert_eq!(number(object_entry(&parsed, "merged_count")), "1");
    let merged = object_entry(&parsed, "merged");
    let Json::Array(merged) = merged else {
        panic!("merged is an array")
    };
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].get_str("records").as_deref(), Some("2"));

    let _ = fs::remove_dir_all(&root);
}
