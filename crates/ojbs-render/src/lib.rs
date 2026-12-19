//! Texture pipeline for ojbs: decode WebP (VP8L lossless / VP8 lossy) into
//! RGBA8 and slice Minecraft-style `.mcmeta` animation strips into frames.
//!
//! Lunar cosmetic textures are vertical strips (`width × frames * height`) with a
//! sibling `<file>.webp.mcmeta` carrying `animation.frametime/width/height`.
//! `image-webp` 0.2.5 is vendored under `vendor/` (see `vendor/README.md`).

mod decode;
mod error;
pub mod anim_state;
pub mod atlas;
pub mod bobj;
pub mod cloth;
pub mod display_model;
pub mod easing;
pub mod emote_anim;
pub mod font;
pub mod gecko;
pub mod hud_raster;
mod image;
pub mod model_parts;
pub mod molang;
pub mod obj;
pub mod preview;
pub mod skin;
mod texture;

pub use decode::{decode_webp, decode_webp_bytes, METADATA_MEMORY_LIMIT};
pub use error::DecodeError;
pub use image::RgbaImage;
pub use texture::{
    load_texture, mcmeta_path_for, parse_mcmeta, slice_frames, AnimationMeta, Texture,
    DEFAULT_FRAMETIME,
};
