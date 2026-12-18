//! Texture pipeline for ojbs: decode WebP (VP8L lossless / VP8 lossy) into
//! RGBA8 and slice Minecraft-style `.mcmeta` animation strips into frames.
//!
//! Lunar cosmetic textures are vertical strips (`width × frames * height`) with a
//! sibling `<file>.webp.mcmeta` carrying `animation.frametime/width/height`.
//! `image-webp` 0.2.5 is vendored under `vendor/` (see `vendor/README.md`).

mod decode;
mod error;
pub mod atlas;
pub mod bobj;
pub mod display_model;
pub mod emote_anim;
pub mod gecko;
mod image;
pub mod molang;
pub mod obj;
mod texture;

pub use decode::{
    decode_webp, decode_webp_bytes, MAX_DECODE_PIXELS, MAX_ENCODED_BYTES,
    METADATA_MEMORY_LIMIT,
};
pub use error::DecodeError;
pub use image::RgbaImage;
pub use texture::{
    load_texture, mcmeta_path_for, parse_mcmeta, slice_frames, AnimationMeta, Texture,
    DEFAULT_FRAMETIME, MAX_FRAMES, MAX_MCMETA_BYTES,
};
