//! Public-API tests for ojbs-render. WebP fixtures are generated in-memory with
//! the vendored `image-webp` lossless encoder; nothing depends on Lunar files
//! on disk and no binary fixtures are checked in.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use image_webp::{ColorType, WebPEncoder};
use ojbs_render::{
    decode_webp, decode_webp_bytes, load_texture, mcmeta_path_for, parse_mcmeta, slice_frames,
    DecodeError, RgbaImage, DEFAULT_FRAMETIME, MAX_DECODE_PIXELS, MAX_ENCODED_BYTES, MAX_FRAMES,
};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ojbs-render-test-{}-{}-{}",
            std::process::id(),
            tag,
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir { path }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn encode_webp(pixels: &[u8], width: u32, height: u32, color: ColorType) -> Vec<u8> {
    let mut out = Vec::new();
    WebPEncoder::new(&mut out)
        .encode(pixels, width, height, color)
        .expect("lossless encode fixture");
    out
}

fn solid_rgba(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    rgba.iter()
        .copied()
        .cycle()
        .take((width * height * 4) as usize)
        .collect()
}

/// Build a valid tiny WebP whose VP8L header declares `width × height` with an
/// empty bitstream payload. Enough for `decode_webp` to read dimensions and hit
/// the pixel cap before any pixel decode happens.
fn vp8l_header_only(width: u32, height: u32) -> Vec<u8> {
    assert!((1..=16384).contains(&width) && (1..=16384).contains(&height));
    let header: u32 = (width - 1) | ((height - 1) << 14) | (1 << 28);
    let mut payload = Vec::with_capacity(6);
    payload.push(0x2f);
    payload.extend_from_slice(&header.to_le_bytes());
    payload.push(0); // pad to even chunk length

    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((4 + 8 + payload.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(b"VP8L");
    out.extend_from_slice(&((payload.len() - 1) as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    out
}

/// Minimal 1x1 animated WebP (VP8X animation flag + ANIM + one ANMF).
fn tiny_animated_webp() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"WEBP");

    // VP8X: flags = animation (0x02), 3 reserved bytes, canvas 1x1.
    body.extend_from_slice(b"VP8X");
    body.extend_from_slice(&10u32.to_le_bytes());
    body.push(0x02);
    body.extend_from_slice(&[0, 0, 0]);
    body.extend_from_slice(&[0, 0, 0]); // width - 1
    body.extend_from_slice(&[0, 0, 0]); // height - 1

    // ANIM: background [4], loop count u16.
    body.extend_from_slice(b"ANIM");
    body.extend_from_slice(&6u32.to_le_bytes());
    body.extend_from_slice(&[0, 0, 0, 0, 0, 0]);

    // ANMF: 16-byte frame header + 8-byte subchunk header = 24 bytes.
    body.extend_from_slice(b"ANMF");
    body.extend_from_slice(&24u32.to_le_bytes());
    body.extend_from_slice(&[0, 0, 0]); // frame x
    body.extend_from_slice(&[0, 0, 0]); // frame y
    body.extend_from_slice(&[0, 0, 0]); // frame width - 1
    body.extend_from_slice(&[0, 0, 0]); // frame height - 1
    body.extend_from_slice(&1u32.to_le_bytes()); // duration
    body.extend_from_slice(b"VP8L");
    body.extend_from_slice(&0u32.to_le_bytes());

    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

#[test]
fn decode_rgba_roundtrip_and_helpers() {
    let dir = TempDir::new("rgba");
    let width = 4u32;
    let height = 3u32;
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&[
                (x * 50 + 10) as u8,
                (y * 70 + 20) as u8,
                ((x + y) * 30) as u8,
                128 + (x * 20 + y) as u8,
            ]);
        }
    }
    let webp = encode_webp(&pixels, width, height, ColorType::Rgba8);
    assert!(webp.starts_with(b"RIFF"));
    let path = dir.file("rgba.webp");
    fs::write(&path, &webp).unwrap();

    let img = decode_webp(&path).expect("decode rgba fixture");
    assert_eq!(img.dimensions(), (width, height));
    assert_eq!(img.pixels, pixels);
    assert_eq!(img.pixels.len(), (width * height * 4) as usize);

    assert_eq!(img.pixel(2, 1), Some([110, 90, 90, 169]));
    assert_eq!(img.pixel(4, 0), None);
    assert_eq!(img.pixel(0, 3), None);
    assert_eq!(img.row(0).unwrap().len(), 16);
    assert_eq!(img.row(0).unwrap(), &pixels[..16]);
    assert_eq!(img.row(3), None);
    assert_eq!(img.frame_rows(1, 2).unwrap(), &pixels[16..48]);
    assert_eq!(img.frame_rows(2, 2), None);
    assert_eq!(img.frame_rows(0, 0), None);

    // Same bytes through the byte-level entry point.
    let via_bytes = decode_webp_bytes(&webp).unwrap();
    assert_eq!(via_bytes, img);
}

#[test]
fn decode_opaque_rgb_expands_to_rgba() {
    let rgb = vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 10, 20, 30];
    let webp = encode_webp(&rgb, 2, 2, ColorType::Rgb8);
    let img = decode_webp_bytes(&webp).expect("decode rgb fixture");
    assert_eq!(img.dimensions(), (2, 2));
    assert_eq!(
        img.pixels,
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 10, 20, 30, 255
        ]
    );
    assert_eq!(img.pixel(0, 0), Some([255, 0, 0, 255]));
}

#[test]
fn parse_mcmeta_matches_real_lunar_shapes() {
    // Exact shapes observed on disk (single-line and pretty-printed variants).
    let a = parse_mcmeta(r#"{ "animation": {"frametime": 3, "width": 176, "height": 136 } }"#)
        .unwrap();
    assert_eq!(a.frametime, 3);
    assert_eq!(a.width, Some(176));
    assert_eq!(a.height, Some(136));

    let multiline = "{\n  \"animation\": {\"frametime\": 2, \"width\": 51, \"height\": 127}\n}\n";
    let b = parse_mcmeta(multiline).unwrap();
    assert_eq!(
        b,
        ojbs_render::AnimationMeta {
            frametime: 2,
            width: Some(51),
            height: Some(127)
        }
    );

    // Tolerant: BOM, unknown keys, missing/zero frametime, omitted size fields.
    let c = parse_mcmeta("\u{feff} {\"animation\":{\"width\":16,\"interpolate\":true}}").unwrap();
    assert_eq!(c.frametime, DEFAULT_FRAMETIME);
    assert_eq!(c.width, Some(16));
    assert_eq!(c.height, None);

    let d = parse_mcmeta(r#"{"animation":{"frametime":0,"frames":[0,1,2,1]}}"#).unwrap();
    assert_eq!(d.frametime, DEFAULT_FRAMETIME);
    assert_eq!((d.width, d.height), (None, None));

    let e = parse_mcmeta(r#"{"animation":{}}"#).unwrap();
    assert_eq!(e.frametime, DEFAULT_FRAMETIME);
}

#[test]
fn parse_mcmeta_rejects_bad_input() {
    let cases = [
        "",
        "not json",
        "[]",
        "{}",
        r#"{"animation": null}"#,
        r#"{"animation": []}"#,
        r#"{"animation": {"frametime": -1}}"#,
        r#"{"animation": {"frametime": "2"}}"#,
        r#"{"animation": {"width": 0}}"#,
        r#"{"animation": {"height": 0, "width": 16}}"#,
        r#"{"animation": {"width": 1.5}}"#,
    ];
    for case in cases {
        match parse_mcmeta(case) {
            Err(DecodeError::InvalidMeta { .. }) => {}
            other => panic!("expected InvalidMeta for {case:?}, got {other:?}"),
        }
    }
}

#[test]
fn slice_frames_grid_and_vertical_strip() {
    // 4x4 image as a 2x2 grid of 2x2 frames; each pixel encodes (x, y).
    let mut pixels = Vec::new();
    for y in 0..4u8 {
        for x in 0..4u8 {
            pixels.extend_from_slice(&[x, y, 0, 255]);
        }
    }
    let img = RgbaImage {
        width: 4,
        height: 4,
        pixels: pixels.clone(),
    };
    let frames = slice_frames(&img, 2, 2).unwrap();
    assert_eq!(frames.len(), 4);
    // Row-major order: top-left, top-right, bottom-left, bottom-right.
    assert_eq!(frames[0].dimensions(), (2, 2));
    assert_eq!(frames[0].pixel(0, 0), Some([0, 0, 0, 255]));
    assert_eq!(frames[0].pixel(1, 1), Some([1, 1, 0, 255]));
    assert_eq!(frames[1].pixel(0, 0), Some([2, 0, 0, 255]));
    assert_eq!(frames[1].pixel(1, 1), Some([3, 1, 0, 255]));
    assert_eq!(frames[2].pixel(0, 0), Some([0, 2, 0, 255]));
    assert_eq!(frames[3].pixel(1, 1), Some([3, 3, 0, 255]));

    // 2x6 vertical strip of three 2x2 frames.
    let mut strip_pixels = Vec::new();
    for frame in 0..3u8 {
        for y in 0..2u8 {
            for x in 0..2u8 {
                strip_pixels.extend_from_slice(&[frame, x, y, 255]);
            }
        }
    }
    let strip = RgbaImage {
        width: 2,
        height: 6,
        pixels: strip_pixels,
    };
    let strip_frames = slice_frames(&strip, 2, 2).unwrap();
    assert_eq!(strip_frames.len(), 3);
    for (i, frame) in strip_frames.iter().enumerate() {
        assert_eq!(frame.dimensions(), (2, 2));
        assert_eq!(frame.pixel(0, 0), Some([i as u8, 0, 0, 255]));
        assert_eq!(frame.pixel(1, 1), Some([i as u8, 1, 1, 255]));
    }

    // Full-size frame returns the image as a single frame.
    let whole = slice_frames(&img, 4, 4).unwrap();
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0], img);
}

#[test]
fn slice_frames_rejects_invalid_geometry() {
    let img = RgbaImage {
        width: 5,
        height: 4,
        pixels: vec![0u8; 5 * 4 * 4],
    };
    let cases = [
        (0, 2),
        (2, 0),
        (6, 2), // wider than image
        (2, 5), // taller than image
        (2, 2), // width 5 not divisible by 2
    ];
    for (fw, fh) in cases {
        match slice_frames(&img, fw, fh) {
            Err(DecodeError::InvalidStrip { width, height, .. }) => {
                assert_eq!((width, height), (5, 4));
            }
            other => panic!("expected InvalidStrip for {fw}x{fh}, got {other:?}"),
        }
    }
    let div = RgbaImage {
        width: 4,
        height: 5,
        pixels: vec![0u8; 4 * 5 * 4],
    };
    assert!(matches!(
        slice_frames(&div, 2, 2),
        Err(DecodeError::InvalidStrip { .. })
    ));
    // Corrupt buffer length is rejected, never indexed into.
    let short = RgbaImage {
        width: 4,
        height: 4,
        pixels: vec![0u8; 10],
    };
    assert!(matches!(
        slice_frames(&short, 4, 2),
        Err(DecodeError::InvalidStrip { .. })
    ));
}

#[test]
fn slice_frames_caps_frame_count() {
    // 1x1 frames from a 64x32 sheet = 2048 frames > MAX_FRAMES (1024).
    let img = RgbaImage {
        width: 64,
        height: 32,
        pixels: vec![0u8; 64 * 32 * 4],
    };
    assert_eq!(MAX_FRAMES, 1024);
    match slice_frames(&img, 1, 1) {
        Err(DecodeError::TooManyFrames { frames, limit }) => {
            assert_eq!(frames, 2048);
            assert_eq!(limit, MAX_FRAMES);
        }
        other => panic!("expected TooManyFrames, got {other:?}"),
    }
    // Exactly MAX_FRAMES is allowed.
    let at_cap = RgbaImage {
        width: 32,
        height: 32,
        pixels: vec![0u8; 32 * 32 * 4],
    };
    assert_eq!(slice_frames(&at_cap, 1, 1).unwrap().len(), 1024);
}

#[test]
fn load_texture_strip_with_mcmeta_appended_and_fallback_names() {
    let dir = TempDir::new("strip");

    // 2x6 strip: 3 frames of 2x2, each frame a distinct solid color.
    let colors: [[u8; 4]; 3] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 128]];
    let mut strip_pixels = Vec::new();
    for c in colors {
        for _ in 0..4 {
            strip_pixels.extend_from_slice(&c);
        }
    }
    let webp = encode_webp(&strip_pixels, 2, 6, ColorType::Rgba8);

    // Primary naming: foo.webp + foo.webp.mcmeta
    let primary = dir.file("foo.webp");
    fs::write(&primary, &webp).unwrap();
    fs::write(
        dir.file("foo.webp.mcmeta"),
        r#"{ "animation": {"frametime": 3, "width": 2, "height": 2 } }"#,
    )
    .unwrap();
    assert_eq!(mcmeta_path_for(&primary), Some(dir.file("foo.webp.mcmeta")));
    let tex = load_texture(&primary).unwrap();
    assert_eq!(tex.frametime, 3);
    assert_eq!(tex.frames.len(), 3);
    assert!(tex.is_animated());
    assert_eq!(tex.frame_dimensions(), Some((2, 2)));
    for (i, c) in colors.iter().enumerate() {
        assert_eq!(tex.frame(i).unwrap().pixel(1, 1), Some(*c));
        assert_eq!(tex.frames[i].pixels, solid_rgba(2, 2, *c));
    }
    assert!(tex.frame(3).is_none());

    // Fallback naming: bar.webp + bar.mcmeta
    let fallback = dir.file("bar.webp");
    fs::write(&fallback, &webp).unwrap();
    fs::write(
        dir.file("bar.mcmeta"),
        "{\n  \"animation\": {\"frametime\": 2, \"width\": 2, \"height\": 2}\n}",
    )
    .unwrap();
    assert_eq!(mcmeta_path_for(&fallback), Some(dir.file("bar.mcmeta")));
    let fb_tex = load_texture(&fallback).unwrap();
    assert_eq!(fb_tex.frametime, 2);
    assert_eq!(fb_tex.frames.len(), 3);

    // Static image, no mcmeta → one frame, default frametime.
    let still = dir.file("still.webp");
    let still_webp = encode_webp(&solid_rgba(3, 2, [9, 8, 7, 255]), 3, 2, ColorType::Rgba8);
    fs::write(&still, &still_webp).unwrap();
    assert_eq!(mcmeta_path_for(&still), None);
    let still_tex = load_texture(&still).unwrap();
    assert_eq!(still_tex.frametime, DEFAULT_FRAMETIME);
    assert!(!still_tex.is_animated());
    assert_eq!(still_tex.frames.len(), 1);
    assert_eq!(still_tex.frame_dimensions(), Some((3, 2)));
    assert_eq!(still_tex.frame(0).unwrap().pixel(2, 1), Some([9, 8, 7, 255]));
}

#[test]
fn load_texture_defaults_frame_height_to_width_and_validates() {
    let dir = TempDir::new("defaults");
    // 4x8 strip, mcmeta omits height → frame is 4x4 → 2 frames.
    let webp = encode_webp(&solid_rgba(4, 8, [1, 2, 3, 255]), 4, 8, ColorType::Rgba8);
    let p = dir.file("sq.webp");
    fs::write(&p, &webp).unwrap();
    fs::write(dir.file("sq.webp.mcmeta"), r#"{"animation":{"frametime":5,"width":4}}"#).unwrap();
    let tex = load_texture(&p).unwrap();
    assert_eq!(tex.frames.len(), 2);
    assert_eq!(tex.frame_dimensions(), Some((4, 4)));
    assert_eq!(tex.frametime, 5);

    // 6x8 image, frame 4x4 does not divide width → InvalidStrip.
    let bad_webp = encode_webp(&solid_rgba(6, 8, [1, 2, 3, 255]), 6, 8, ColorType::Rgba8);
    let bad = dir.file("bad.webp");
    fs::write(&bad, &bad_webp).unwrap();
    fs::write(dir.file("bad.webp.mcmeta"), r#"{"animation":{"frametime":2,"width":4,"height":4}}"#)
        .unwrap();
    match load_texture(&bad) {
        Err(DecodeError::InvalidStrip { width, height, frame_width, frame_height, .. }) => {
            assert_eq!((width, height, frame_width, frame_height), (6, 8, 4, 4));
        }
        other => panic!("expected InvalidStrip, got {other:?}"),
    }

    // Malformed mcmeta → InvalidMeta naming the mcmeta path.
    let bad_meta = dir.file("badmeta.webp");
    fs::write(&bad_meta, &webp).unwrap();
    let meta_path = dir.file("badmeta.webp.mcmeta");
    fs::write(&meta_path, "{ not json").unwrap();
    match load_texture(&bad_meta) {
        Err(DecodeError::InvalidMeta { path, .. }) => assert_eq!(path, meta_path),
        other => panic!("expected InvalidMeta, got {other:?}"),
    }

    // Oversized mcmeta → InvalidMeta without parsing.
    let big_meta = dir.file("bigmeta.webp");
    fs::write(&big_meta, &webp).unwrap();
    let big_meta_path = dir.file("bigmeta.webp.mcmeta");
    let big = vec![b' '; (ojbs_render::MAX_MCMETA_BYTES + 1) as usize];
    fs::write(&big_meta_path, &big).unwrap();
    assert!(matches!(
        load_texture(&big_meta),
        Err(DecodeError::InvalidMeta { .. })
    ));
}

#[test]
fn decode_rejects_garbage_and_missing_files() {
    let dir = TempDir::new("errors");
    let missing = dir.file("nope.webp");
    match decode_webp(&missing) {
        Err(DecodeError::Io { path, .. }) => assert_eq!(path, missing),
        other => panic!("expected Io, got {other:?}"),
    }
    let garbage = dir.file("garbage.webp");
    fs::write(&garbage, b"this is not a webp file at all, just some bytes").unwrap();
    assert!(matches!(decode_webp(&garbage), Err(DecodeError::Decode(_))));
    // RIFF magic but truncated payload.
    let truncated = dir.file("truncated.webp");
    fs::write(&truncated, b"RIFF\x10\x00\x00\x00WEBPVP8L\x05\x00\x00\x00\x2f").unwrap();
    assert!(matches!(
        decode_webp(&truncated),
        Err(DecodeError::Decode(_))
    ));
}

#[test]
fn decode_rejects_oversize_dimensions_before_allocating() {
    assert_eq!(MAX_DECODE_PIXELS, 32_000_000);
    let header = vp8l_header_only(16384, 16384);
    match decode_webp_bytes(&header) {
        Err(DecodeError::TooLarge { width, height, pixels, limit }) => {
            assert_eq!((width, height), (16384, 16384));
            assert_eq!(pixels, 16384u64 * 16384);
            assert!(pixels > limit);
            assert_eq!(limit, MAX_DECODE_PIXELS);
        }
        other => panic!("expected TooLarge, got {other:?}"),
    }

    // Just under the cap by dimensions is not rejected by the dimension gate
    // (it proceeds to decode and fails on the empty bitstream instead).
    let small_header = vp8l_header_only(4000, 4000); // 16M pixels < 32M
    match decode_webp_bytes(&small_header) {
        Err(DecodeError::Decode(_)) => {}
        other => panic!("expected Decode error past the gate, got {other:?}"),
    }
    // Largest Lunar texture dimensions (704x8704) pass the gate.
    let lunar_header = vp8l_header_only(704, 8704);
    assert!(matches!(
        decode_webp_bytes(&lunar_header),
        Err(DecodeError::Decode(_))
    ));
}

#[test]
fn decode_rejects_oversize_file_before_reading() {
    let dir = TempDir::new("filecap");
    let huge = dir.file("huge.webp");
    let file = fs::File::create(&huge).unwrap();
    file.set_len(MAX_ENCODED_BYTES + 1).unwrap();
    drop(file);
    match decode_webp(&huge) {
        Err(DecodeError::FileTooLarge { path, bytes, limit }) => {
            assert_eq!(path, huge);
            assert_eq!(bytes, MAX_ENCODED_BYTES + 1);
            assert_eq!(limit, MAX_ENCODED_BYTES);
        }
        other => panic!("expected FileTooLarge, got {other:?}"),
    }
}

#[test]
fn decode_rejects_animated_webp_container() {
    let animated = tiny_animated_webp();
    match decode_webp_bytes(&animated) {
        Err(DecodeError::AnimatedUnsupported) => {}
        other => panic!("expected AnimatedUnsupported, got {other:?}"),
    }
}

#[test]
fn error_display_is_informative() {
    let e = DecodeError::TooLarge {
        width: 16384,
        height: 16384,
        pixels: 16384u64 * 16384,
        limit: MAX_DECODE_PIXELS,
    };
    let msg = e.to_string();
    assert!(msg.contains("16384x16384") && msg.contains("32000000"), "{msg}");
    let io = decode_webp(Path::new("definitely-missing-ojbs-render.webp")).unwrap_err();
    assert!(io.to_string().contains("io error"), "{io}");
    assert!(std::error::Error::source(&io).is_some());
}
