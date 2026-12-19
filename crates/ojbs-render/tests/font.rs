//! TTF-backed atlas and draw tests for the 1.8.9 font renderer.
//!
//! The fixture is Lunar's `MinecraftRegular.ttf` from the launcher UI bundle;
//! layout-only behaviour is covered by unit tests inside `src/font.rs`.

use ojbs_render::font::{
    FontAtlas, FontError, FontRenderer, QuadKind, TextStyle, UNICODE_WIDTH,
};

const TTF: &[u8] = include_bytes!("data/MinecraftRegular.ttf");

fn renderer() -> FontRenderer {
    FontRenderer::from_ttf(TTF).expect("rasterise fixture font")
}

#[test]
fn atlas_packs_ascii_in_bounds() {
    let atlas = FontAtlas::from_ttf(TTF, 8.0, (32u8..=126).map(char::from)).expect("rasterise");
    assert!(atlas.width() > 0 && atlas.height() > 0);
    assert_eq!(atlas.alpha().len(), (atlas.width() * atlas.height()) as usize);
    assert!(atlas.alpha().iter().any(|&a| a != 0), "atlas is blank");
    assert!(atlas.glyph_count() >= 60, "only {} glyphs", atlas.glyph_count());
    assert!(atlas.glyph('A').is_some());

    let mut covered = 0u64;
    for glyph in atlas.glyphs() {
        assert!(glyph.width > 0 && glyph.height > 0, "{glyph:?}");
        assert!(glyph.atlas_x as u32 + glyph.width as u32 <= atlas.width(), "{glyph:?}");
        assert!(glyph.atlas_y as u32 + glyph.height as u32 <= atlas.height(), "{glyph:?}");
        covered += glyph.width as u64 * glyph.height as u64;
        assert!(atlas.pixel(glyph.atlas_x as u32, glyph.atlas_y as u32).is_some());
    }
    assert!(covered <= atlas.width() as u64 * atlas.height() as u64);
    assert!(atlas.pixel(atlas.width(), 0).is_none());
    assert!(atlas.pixel(0, atlas.height()).is_none());
}

#[test]
fn invalid_ttf_is_an_error() {
    match FontAtlas::from_ttf(b"not a font", 8.0, ['A']) {
        Err(FontError::InvalidFont(_)) => {}
        other => panic!("expected InvalidFont, got {other:?}"),
    }
    assert!(matches!(FontAtlas::from_ttf(TTF, 0.0, ['A']), Err(FontError::InvalidFont(_))));
    assert!(matches!(
        FontAtlas::from_ttf(TTF, f32::NAN, ['A']),
        Err(FontError::InvalidFont(_))
    ));
}

#[test]
fn shadow_is_a_darkened_copy_at_plus_one() {
    let mut r = renderer();
    let draw = r.draw_string("A", 10, 20, 0xFFFF_FFFF, true);
    assert_eq!(draw.width, 6);
    assert_eq!(draw.quads.len(), 2);
    let shadow = &draw.quads[0];
    let main = &draw.quads[1];
    assert!(shadow.shadow && !main.shadow);
    assert_eq!((shadow.x, shadow.y), (11, 21));
    assert_eq!((main.x, main.y), (10, 20));
    assert_eq!(shadow.colour, 0xFF3F_3F3F);
    assert_eq!(main.colour, 0xFFFF_FFFF);
    assert_eq!(shadow.glyph, main.glyph);
}

#[test]
fn bold_underline_and_alpha_quads() {
    let mut r = renderer();

    let bold = r.draw_string("§lA", 0, 0, 0xFFFF_FFFF, false);
    assert_eq!(bold.width, 7);
    assert!(bold.quads.iter().all(|q| q.bold));

    let underlined = r.draw_string("§nA", 0, 0, 0xFFFF_FFFF, false);
    let line = underlined
        .quads
        .iter()
        .find(|q| q.kind == QuadKind::Underline)
        .expect("underline quad");
    assert_eq!((line.x, line.y, line.width, line.height), (0, 8, 6, 1));

    let struck = r.draw_string("§mA", 0, 0, 0xFFFF_FFFF, false);
    assert!(struck.quads.iter().any(|q| q.kind == QuadKind::Strike && q.y == 4));

    let half = r.draw_string_with_alpha("A", 0, 0, 0xFFFF_FFFF, false, 128);
    assert_eq!(half.quads[0].colour, 0x80FF_FFFF);

    // Colour codes tint the quad and keep the base alpha.
    let red = r.draw_string("§cA", 0, 0, 0x80FF_FFFF, false);
    assert_eq!(red.quads[0].colour, 0x80FF_5555);
}

#[test]
fn obfuscated_draws_are_seeded() {
    let mut a = renderer();
    let mut b = renderer();
    a.set_seed(1234);
    b.set_seed(1234);
    let da = a.draw_string("§kHello", 0, 0, 0xFFFF_FFFF, false);
    let db = b.draw_string("§kHello", 0, 0, 0xFFFF_FFFF, false);
    assert_eq!(da, db, "same seed, same draw");
    assert_eq!(da.width, 24, "obfuscation keeps the original advance");

    let glyphs: Vec<char> = da
        .quads
        .iter()
        .filter(|q| q.kind == QuadKind::Glyph)
        .map(|q| q.ch)
        .collect();
    assert_eq!(glyphs.len(), 5);
    assert!(glyphs.iter().any(|&c| c != 'H'), "{glyphs:?}");

    let mut c = renderer();
    c.set_seed(99);
    let dc = c.draw_string("§kHello", 0, 0, 0xFFFF_FFFF, false);
    assert_ne!(da, dc, "a different seed picks different glyphs");
}

#[test]
fn chroma_changes_colours_per_character() {
    let mut r = renderer();
    let wave = ojbs_render::font::ChromaStyle::wave(40, 854, 480);
    r.set_time(0.0);
    let plain = r.draw_string("AB", 0, 0, 0xFFFF_0000, false);
    let chroma = r.draw_string_styled("AB", 0, 0, TextStyle::new(0xFFFF_0000).chroma(wave));
    assert_eq!(plain.width, chroma.width, "chroma never changes layout");
    let ca = chroma.quads[0].colour;
    let cb = chroma.quads[1].colour;
    assert_ne!(ca, cb, "hue follows position");
    assert_eq!(ca >> 24, 0xFF, "alpha preserved");

    r.set_time(1.0);
    let later = r.draw_string_styled("AB", 0, 0, TextStyle::new(0xFFFF_0000).chroma(wave));
    assert_ne!(later.quads[0].colour, ca, "hue follows time");
}

#[test]
fn unicode_fallback_advances_nine() {
    let r = renderer();
    assert_eq!(r.string_width("é"), UNICODE_WIDTH);
    assert_eq!(r.string_width("Aé"), 6 + UNICODE_WIDTH);
    let mut r = r;
    let draw = r.draw_string("é", 0, 0, 0xFFFF_FFFF, false);
    assert_eq!(draw.width, UNICODE_WIDTH);
}
