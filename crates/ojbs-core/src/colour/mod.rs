//! Lunar's colour system.
//!
//! - [`argb`] - ARGB integer helpers, including the JDK's `brighter`/`darker`.
//! - [`hsb`] - HSB conversion that matches `java.awt.Color` bit for bit.
//! - [`chroma`] - WAVE/SHIFT animated hue (`Gui2Extension`).
//! - [`atlas`] - the 256x256 hue x brightness chroma texture.
//! - [`value`] - [`ColourValue`], the colour-option value with serde.
//! - [`palette`] - the tokens documented in the design language.
//!
//! Arithmetic is `f32`/`f64` and integers only, so results are identical on
//! every host.

pub mod argb;
pub mod atlas;
pub mod chroma;
pub mod hsb;
pub mod palette;
pub mod value;

pub use argb::{
    alpha, blue, brighter, darker, format_argb, format_rgb, green, is_opaque, is_transparent, lerp,
    min_alpha, opaque, pack_argb, parse_argb, red, rgb, scale_alpha, with_alpha,
};
pub use atlas::{
    chroma_atlas_pixel, chroma_atlas_rgba, CHROMA_ATLAS_PIXELS, CHROMA_ATLAS_RGBA_LEN,
    CHROMA_ATLAS_SIZE,
};
pub use chroma::{
    phase_position, Chroma, ChromaType, CHROMA_SPEED_DEFAULT, CHROMA_SPEED_MAX, CHROMA_SPEED_MIN,
};
pub use hsb::{
    argb_to_hsb, hsb_to_argb, hsb_to_rgb, lunar_brightness, lunar_saturation, rgb_to_hsb,
};
pub use value::ColourValue;
