//! Rust-vs-Java HUD parity harness.
//!
//! The Java headless harness (`java/ojbs-helper/harness`) records the exact draw
//! ops the real 1.8.9 helper emits for a fixed empty-world scenario and dumps
//! them as JSON (`tests/data/hud_parity/<scenario>.json`). This test replays the
//! same scenario through `hud_raster` + `hud_layout` and compares, per element:
//!
//! - the resolved rect (positions rounded to 0.5 px);
//! - the text ops (position rounded to 0.5 px, colour exact, string exact);
//! - the final frame at the pixel level (FNV-1a over the replayed frame).
//!
//! Every remaining mismatch is reported with the exact Java op and a cause. The
//! test only fails when the number of *matched* text ops drops below the
//! committed floor - i.e. a regression in a painter that used to match - and
//! skips with a clear message when the fixtures have not been generated.
//!
//! Regenerate the fixtures with:
//!   powershell -ExecutionPolicy Bypass -File harness/run-harness.ps1 \
//!       --dump crates/ojbs-render/tests/data/hud_parity

use std::path::{Path, PathBuf};

use ojbs_core::hud_layout::{HudLayoutConfig, Rect};
use ojbs_render::font::{FontRenderer, TextStyle};
use ojbs_render::hud_raster::{
    render_element, BossBar, HudConfig, HudElementKind, HudFrameState, HudOp, HudRaster,
};
use serde_json::Value;

const TTF: &[u8] = include_bytes!("data/MinecraftRegular.ttf");

/// The 1.8.9 display size the Java harness renders at.
const SCREEN_W: u32 = 854;
const SCREEN_H: u32 = 480;

/// Committed floor: the total number of text ops that match Java across every
/// scenario. Raise it (never lower it) when a parity fix lands.
const EXPECTED_MATCHED_OPS: usize = 3;
/// Committed floor: the total number of element rects that match Java across
/// every scenario (one per compared element per scenario).
const EXPECTED_MATCHED_RECTS: usize = 3;

// ---- Java fixture model ----------------------------------------------------------------

#[derive(Debug, Clone)]
struct JavaOp {
    kind: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    x2: f32,
    y2: f32,
    x3: f32,
    y3: f32,
    argb: u32,
    text: String,
    shadow: bool,
}

#[derive(Debug, Clone)]
struct JavaElement {
    id: String,
    rect: Rect,
    scale: f32,
    ops: Vec<JavaOp>,
}

#[derive(Debug, Clone)]
struct JavaScenario {
    name: String,
    width: u32,
    height: u32,
    elements: Vec<JavaElement>,
}

fn parse_op(value: &Value) -> JavaOp {
    let f = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    JavaOp {
        kind: value.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
        x: f("x"),
        y: f("y"),
        w: f("w"),
        h: f("h"),
        x2: f("x2"),
        y2: f("y2"),
        x3: f("x3"),
        y3: f("y3"),
        argb: value.get("argb").and_then(Value::as_i64).map(|v| v as u32).unwrap_or(0),
        text: value.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
        shadow: value.get("shadow").and_then(Value::as_bool).unwrap_or(false),
    }
}

fn parse_scenario(path: &Path) -> JavaScenario {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let root: Value = serde_json::from_str(&text).expect("fixture is valid JSON");
    let screen = root.get("screen").expect("screen object");
    let elements = root
        .get("elements")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    let rect = row.get("rect").expect("element rect");
                    let f = |key: &str| {
                        rect.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32
                    };
                    JavaElement {
                        id: row.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                        rect: Rect::new(f("x"), f("y"), f("w"), f("h")),
                        scale: row
                            .get("scale")
                            .and_then(Value::as_f64)
                            .map(|v| v as f32)
                            .unwrap_or(1.0),
                        ops: row
                            .get("ops")
                            .and_then(Value::as_array)
                            .map(|ops| ops.iter().map(parse_op).collect())
                            .unwrap_or_default(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    JavaScenario {
        name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        width: screen.get("width").and_then(Value::as_u64).unwrap_or(SCREEN_W as u64) as u32,
        height: screen.get("height").and_then(Value::as_u64).unwrap_or(SCREEN_H as u64) as u32,
        elements,
    }
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/hud_parity")
}

fn discover_fixtures() -> Vec<PathBuf> {
    let dir = fixtures_dir();
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect(),
        Err(_) => Vec::new(),
    };
    paths.sort();
    paths
}

// ---- mapping ---------------------------------------------------------------------------

/// The Java element ids this harness can compare: the ones both sides render with
/// deterministic content in the empty-world scenario.
fn map_kind(id: &str) -> Option<HudElementKind> {
    match id {
        "coordinates" => Some(HudElementKind::Coordinates),
        "direction" => Some(HudElementKind::Direction),
        "saturation" => Some(HudElementKind::Saturation),
        "scoreboard" => Some(HudElementKind::Scoreboard),
        "bossbar" => Some(HudElementKind::BossBar),
        _ => None,
    }
}

/// The game state the Java fake player produces (coords, yaw, food 20, the synthetic
/// scoreboard and boss bar the helper draws in an empty world).
fn java_scenario_state() -> HudFrameState {
    HudFrameState {
        coords: (0.5, 100.0, 0.5),
        yaw: 117.5,
        saturation: 20.0,
        scoreboard_title: "Lunar Client".to_string(),
        boss_bar: Some(BossBar::new("Boss", 1.0, 0xFFFF_FFFF)),
        ..HudFrameState::default()
    }
}

fn lunar_config() -> HudConfig {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/data/lunar-hud-defaults.json");
    let json = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    HudConfig::from_lunar_defaults_json(&json).expect("Lunar defaults parse")
}

fn raster() -> HudRaster {
    HudRaster::new(SCREEN_W, SCREEN_H, FontRenderer::from_ttf(TTF).expect("fixture font"))
}

// ---- comparison ------------------------------------------------------------------------

fn round_half(v: f32) -> f32 {
    (v * 2.0).round() / 2.0
}

fn rect_close(a: Rect, b: Rect) -> bool {
    round_half(a.x) == round_half(b.x)
        && round_half(a.y) == round_half(b.y)
        && round_half(a.w) == round_half(b.w)
        && round_half(a.h) == round_half(b.h)
}

/// Text ops from a recorded Rust raster, in display pixels.
fn rust_text_ops(raster: &HudRaster) -> Vec<HudOp> {
    raster
        .ops()
        .iter()
        .filter(|op| matches!(op, HudOp::Text { .. }))
        .cloned()
        .collect()
}

/// Java text ops scaled into display pixels.
fn java_text_ops(element: &JavaElement) -> Vec<(f32, f32, u32, String, bool)> {
    element
        .ops
        .iter()
        .filter(|op| op.kind == "text")
        .map(|op| (op.x * element.scale, op.y * element.scale, op.argb, op.text.clone(), op.shadow))
        .collect()
}

#[derive(Debug, Default)]
struct ElementReport {
    id: String,
    rect_rust: Option<Rect>,
    rect_match: bool,
    pixels_match: bool,
    text_matched: usize,
    text_total: usize,
    causes: Vec<String>,
}

/// Replay Java's recorded ops through a fresh raster at the element scale and return
/// the FNV-1a hash of the frame. Rects and triangles reproduce the panel/disc stream;
/// text is drawn with the Rust font so glyph differences are held constant and only
/// layout/painter geometry is compared.
fn replay_java_frame(element: &JavaElement, width: u32, height: u32) -> u64 {
    let mut r = HudRaster::new(width, height, FontRenderer::from_ttf(TTF).expect("fixture font"));
    for op in &element.ops {
        let s = element.scale;
        match op.kind.as_str() {
            "rect" => {
                r.fill_rect(Rect::new(op.x * s, op.y * s, op.w * s, op.h * s), op.argb);
            }
            "tri" => {
                r.fill_triangle(
                    (op.x * s, op.y * s),
                    (op.x2 * s, op.y2 * s),
                    (op.x3 * s, op.y3 * s),
                    op.argb,
                );
            }
            "text" => {
                r.draw_text(
                    op.x * s,
                    op.y * s,
                    &op.text,
                    TextStyle::new(op.argb).shadow(op.shadow),
                    s,
                );
            }
            _ => {}
        }
    }
    r.pixel_hash()
}

/// One element comparison: rect, text ops, pixel frame.
fn compare_element(
    scenario: &JavaScenario,
    element: &JavaElement,
    state: &HudFrameState,
    config: &mut HudConfig,
) -> ElementReport {
    let Some(kind) = map_kind(&element.id) else {
        return ElementReport::default();
    };
    let Some(conf) = config.element_mut(kind) else {
        return ElementReport::default();
    };
    conf.enabled = true;
    // The Java element's effective scale is option/guiScale; with gui_scale = 1 the
    // element option carries it so the resolved rect lands in the same 854x480 space.
    conf.scale = element.scale;

    let mut r = raster();
    let layout = HudLayoutConfig::new(1.0, 1.0, scenario.width as f32, scenario.height as f32);
    let resolved = render_element(&mut r, kind, state, conf, &layout);

    let mut report = ElementReport {
        id: element.id.clone(),
        rect_rust: resolved.map(|l| l.rect),
        ..ElementReport::default()
    };
    report.rect_match = matches!(resolved, Some(l) if rect_close(l.rect, element.rect));

    let java_text = java_text_ops(element);
    let rust_text = rust_text_ops(&r);
    report.text_total = java_text.len().max(rust_text.len());

    // Position + colour + string, at 0.5 px position tolerance.
    let mut matched = 0;
    for (i, (jx, jy, jargb, jtext, jshadow)) in java_text.iter().enumerate() {
        if let Some(HudOp::Text { x, y, argb, text, shadow, .. }) = rust_text.get(i) {
            let text_ok = text == jtext;
            let pos_ok = round_half(*x) == round_half(*jx) && round_half(*y) == round_half(*jy);
            let col_ok = argb == jargb;
            let shadow_ok = *shadow == *jshadow;
            if text_ok && pos_ok && col_ok && shadow_ok {
                matched += 1;
            } else if report.causes.is_empty() {
                let mut deltas = Vec::new();
                if !text_ok {
                    deltas.push(format!("text Java={jtext:?} Rust={text:?}"));
                }
                if !pos_ok {
                    let (rjx, rjy) = (round_half(*jx), round_half(*jy));
                    let (rx, ry) = (round_half(*x), round_half(*y));
                    deltas.push(format!("pos Java=({rjx},{rjy}) Rust=({rx},{ry})"));
                }
                if !col_ok {
                    deltas.push(format!("argb Java={jargb:#010X} Rust={argb:#010X}"));
                }
                if !shadow_ok {
                    deltas.push(format!("shadow Java={jshadow} Rust={shadow}"));
                }
                report.causes.push(format!("text op {i}: {}", deltas.join("; ")));
            }
        } else if report.causes.is_empty() {
            let (rjx, rjy) = (round_half(*jx), round_half(*jy));
            report
                .causes
                .push(format!("text op {i}: Java={jtext:?} at ({rjx},{rjy}), Rust: none"));
        }
    }
    if rust_text.len() != java_text.len() && !report.causes.iter().any(|c| c.starts_with("count")) {
        report.causes.push(format!(
            "count Java={} Rust={}",
            java_text.len(),
            rust_text.len()
        ));
    }
    if report.causes.is_empty() && !report.rect_match {
        report.causes.push(format!(
            "rect Java={:?} Rust={:?}",
            element.rect,
            report.rect_rust
        ));
    }
    if report.causes.is_empty() && resolved.is_none() {
        report.causes.push("element hidden in Rust, draws in Java".to_string());
    }

    let java_hash = replay_java_frame(element, scenario.width, scenario.height);
    report.pixels_match = java_hash == r.pixel_hash();
    if !report.pixels_match && report.causes.is_empty() {
        // Op level (text + rect) matches but the frame still differs: the shape/fill
        // painter diverges (e.g. the boss bar track/fill vs Java's textured bar).
        report
            .causes
            .push("pixel frame differs from the replayed Java op stream (geometry/fill)".to_string());
    }

    report.text_matched = matched;
    report
}

// ---- tests -----------------------------------------------------------------------------

#[test]
fn hud_parity_matches_java() {
    let fixtures = discover_fixtures();
    if fixtures.is_empty() {
        eprintln!(
            "SKIP hud_parity: no fixtures under {} (run the Java harness with --dump to generate them)",
            fixtures_dir().display()
        );
        return;
    }

    let state = java_scenario_state();
    let mut config = lunar_config();
    let mut total_matched = 0usize;
    let mut total_rects = 0usize;
    let mut total_pixels = 0usize;
    let mut total_ops = 0usize;
    let mut failures = String::new();

    for path in &fixtures {
        let scenario = parse_scenario(path);
        let mut scenario_matched = 0usize;
        let mut scenario_rects = 0usize;
        let mut scenario_pixels = 0usize;
        let mut scenario_ops = 0usize;
        for element in &scenario.elements {
            if map_kind(&element.id).is_none() {
                continue;
            }
            let report = compare_element(&scenario, element, &state, &mut config);
            scenario_matched += report.text_matched;
            scenario_ops += report.text_total;
            if report.rect_match {
                scenario_rects += 1;
            }
            if report.pixels_match {
                scenario_pixels += 1;
            }
            if !report.causes.is_empty() {
                failures.push_str(&format!(
                    "  {}[{}]: rect={} pixels={} matched={}/{} — {}\n",
                    scenario.name,
                    report.id,
                    report.rect_match,
                    report.pixels_match,
                    report.text_matched,
                    report.text_total,
                    report.causes.join(" | "),
                ));
            }
        }
        total_matched += scenario_matched;
        total_rects += scenario_rects;
        total_pixels += scenario_pixels;
        total_ops += scenario_ops;
        println!(
            "parity {}: {}/{} text ops, {} rect(s), {} pixel-frame(s) matched",
            scenario.name, scenario_matched, scenario_ops, scenario_rects, scenario_pixels
        );
    }

    if !failures.is_empty() {
        eprintln!("parity mismatches:\n{failures}");
    }
    eprintln!(
        "parity summary: {total_matched}/{total_ops} text ops, {total_rects} rect(s), {total_pixels} pixel-frame(s) matched; {} scenario(s)",
        fixtures.len()
    );

    assert!(
        total_matched >= EXPECTED_MATCHED_OPS,
        "hud parity regressed: {total_matched}/{total_ops} matched (was >= {EXPECTED_MATCHED_OPS})"
    );
    assert!(
        total_rects >= EXPECTED_MATCHED_RECTS,
        "hud parity regressed: {total_rects} rects matched (was >= {EXPECTED_MATCHED_RECTS})"
    );
}
