//! Smoke-scan local Lunar WebP textures through `ojbs_render::load_texture`:
//! decode every `.webp`, slice mcmeta strips, report counts, frames, dimensions
//! and failures. One texture is held at a time, so peak memory is bounded by
//! the largest single decoded strip (704x8704 RGBA = 24.5 MB observed).
//!
//! Usage:
//!   cargo run --release -p ojbs-render --example scan_lunar --offline [dir ...]
//! With no arguments, scans the two default Lunar asset directories if present.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ojbs_render::{load_texture, mcmeta_path_for};

fn walk_webp(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_webp(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("webp"))
        {
            out.push(path);
        }
    }
}

struct Stats {
    files: usize,
    ok: usize,
    failed: usize,
    with_mcmeta: usize,
    static_ok: usize,
    animated_ok: usize,
    total_frames: usize,
    total_pixels: u64,
    peak_texture_bytes: u64,
    peak_texture: String,
    biggest_frame: (u32, u32, String),
    decode_ms: f64,
}

impl Stats {
    fn new() -> Self {
        Stats {
            files: 0,
            ok: 0,
            failed: 0,
            with_mcmeta: 0,
            static_ok: 0,
            animated_ok: 0,
            total_frames: 0,
            total_pixels: 0,
            peak_texture_bytes: 0,
            peak_texture: String::new(),
            biggest_frame: (0, 0, String::new()),
            decode_ms: 0.0,
        }
    }
}

fn scan_dir(label: &str, root: &Path) -> Option<Stats> {
    if !root.is_dir() {
        println!("[{label}] SKIP (missing) {}", root.display());
        return None;
    }
    let mut files = Vec::new();
    walk_webp(root, &mut files);
    files.sort();
    println!("[{label}] root={} files={}", root.display(), files.len());

    let mut stats = Stats::new();
    stats.files = files.len();
    let start = Instant::now();
    let mut failures = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let has_meta = mcmeta_path_for(path).is_some();
        if has_meta {
            stats.with_mcmeta += 1;
        }
        let t0 = Instant::now();
        match load_texture(path) {
            Ok(texture) => {
                let dt = t0.elapsed().as_secs_f64() * 1000.0;
                stats.decode_ms += dt;
                let Some((fw, fh)) = texture.frame_dimensions() else {
                    stats.failed += 1;
                    failures.push((rel, "texture has zero frames".to_owned()));
                    continue;
                };
                if texture.frames.iter().any(|f| f.dimensions() != (fw, fh)) {
                    stats.failed += 1;
                    failures.push((rel, "frames have mismatched dimensions".to_owned()));
                    continue;
                }
                let frame_bytes = u64::from(fw) * u64::from(fh) * 4;
                let texture_bytes = frame_bytes * texture.frames.len() as u64;
                stats.ok += 1;
                stats.total_frames += texture.frames.len();
                stats.total_pixels += u64::from(fw) * u64::from(fh) * texture.frames.len() as u64;
                if texture.is_animated() {
                    stats.animated_ok += 1;
                } else {
                    stats.static_ok += 1;
                }
                if u64::from(fw) * u64::from(fh) > u64::from(stats.biggest_frame.0) * u64::from(stats.biggest_frame.1) {
                    stats.biggest_frame = (fw, fh, rel.clone());
                }
                if texture_bytes > stats.peak_texture_bytes {
                    stats.peak_texture_bytes = texture_bytes;
                    stats.peak_texture = format!(
                        "{rel} ({fw}x{fh} x{} frames, frametime={})",
                        texture.frames.len(),
                        texture.frametime
                    );
                }
                // Sample lines: the biggest textures and the first animated one.
                if texture.frames.len() >= 16 || stats.ok <= 2 {
                    println!(
                        "  OK {rel} {fw}x{fh} frames={} frametime={} bytes={} {dt:.2}ms",
                        texture.frames.len(),
                        texture.frametime,
                        texture_bytes
                    );
                }
                // texture drops here: never hold more than one decoded strip.
            }
            Err(err) => {
                stats.failed += 1;
                failures.push((rel, err.to_string()));
            }
        }
    }
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[{label}] decoded ok={} fail={} mcmeta={} static={} animated={} total_frames={} total_pixels={} wall={elapsed:.1}ms in_load={:.1}ms",
        stats.ok,
        stats.failed,
        stats.with_mcmeta,
        stats.static_ok,
        stats.animated_ok,
        stats.total_frames,
        stats.total_pixels,
        stats.decode_ms
    );
    println!(
        "[{label}] biggest_frame={}x{} ({}) peak_texture_bytes={} ({})",
        stats.biggest_frame.0,
        stats.biggest_frame.1,
        stats.biggest_frame.2,
        stats.peak_texture_bytes,
        stats.peak_texture
    );
    for (rel, err) in &failures {
        println!("  FAIL {rel}: {err}");
    }
    Some(stats)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut targets: Vec<(String, PathBuf)> = Vec::new();
    if args.is_empty() {
        let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else {
            println!("SKIP: USERPROFILE/HOME not set; pass directories explicitly");
            return;
        };
        let home = PathBuf::from(home);
        targets.push((
            "cosmetics".to_owned(),
            home.join(".lunarclient/jit/assets/lunar-jit/cosmetics"),
        ));
        targets.push((
            "textures".to_owned(),
            home.join(".lunarclient/textures/assets/lunar"),
        ));
    } else {
        for arg in args {
            let path = PathBuf::from(&arg);
            let label = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("dir")
                .to_owned();
            targets.push((label, path));
        }
    }

    let mut any = false;
    let mut totals = Stats::new();
    let overall = Instant::now();
    for (label, root) in &targets {
        if let Some(s) = scan_dir(label, root) {
            any = true;
            totals.files += s.files;
            totals.ok += s.ok;
            totals.failed += s.failed;
            totals.with_mcmeta += s.with_mcmeta;
            totals.static_ok += s.static_ok;
            totals.animated_ok += s.animated_ok;
            totals.total_frames += s.total_frames;
            totals.total_pixels += s.total_pixels;
            totals.decode_ms += s.decode_ms;
            if s.peak_texture_bytes > totals.peak_texture_bytes {
                totals.peak_texture_bytes = s.peak_texture_bytes;
                totals.peak_texture = s.peak_texture.clone();
            }
            if u64::from(s.biggest_frame.0) * u64::from(s.biggest_frame.1)
                > u64::from(totals.biggest_frame.0) * u64::from(totals.biggest_frame.1)
            {
                totals.biggest_frame = s.biggest_frame.clone();
            }
        }
    }
    if !any {
        println!("SKIP: no target directories present; nothing scanned");
        return;
    }
    println!(
        "TOTAL files={} decoded={} failed={} mcmeta={} static={} animated={} frames={} pixels={} wall={:.1}ms peak_texture_bytes={} ({})",
        totals.files,
        totals.ok,
        totals.failed,
        totals.with_mcmeta,
        totals.static_ok,
        totals.animated_ok,
        totals.total_frames,
        totals.total_pixels,
        overall.elapsed().as_secs_f64() * 1000.0,
        totals.peak_texture_bytes,
        totals.peak_texture
    );
    if totals.failed > 0 {
        std::process::exit(1);
    }
}
