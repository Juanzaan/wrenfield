//! Deterministic shelf-packed RGBA atlas for batching cosmetic texture uploads.
//!
//! The in-world renderer uploads one GL texture per cosmetic; batching wants one
//! atlas instead. [`AtlasBuilder`] takes decoded [`RgbaImage`]s, packs them into
//! shelves (rows) tallest-first, grows the atlas in powers of two up to
//! `max_size`, and [`finish`](AtlasBuilder::finish)es into an [`Atlas`] whose
//! [`AtlasSlot`]s carry normalized UVs with a half-texel inset so bilinear
//! sampling never reaches a neighbour.
//!
//! Layout is deterministic: the same images inserted in the same order produce
//! the same shelves and the same pixel buffer on every run and platform.
//!
//! `padding` is a gutter *between* neighbours and between shelves, not a border
//! around the atlas: the outer edge is the texture edge (sample with
//! `CLAMP_TO_EDGE`), and a `MAX_IMAGE`-sized image still fits a `max_size` atlas.

use std::fmt;

use crate::image::RgbaImage;

/// Maximum number of images one atlas can hold.
pub const MAX_IMAGES: usize = 256;

/// Maximum total pixels in a finished atlas (`4096 * 4096` = 16M pixels, 64 MiB
/// RGBA8), independent of the per-axis `max_size` cap.
pub const MAX_PIXELS: u64 = 4096 * 4096;

/// Maximum width or height of one inserted image.
pub const MAX_IMAGE: u32 = 2048;

/// Largest atlas edge a builder can be configured with.
pub const MAX_ATLAS_SIZE: u32 = 8192;

/// Default atlas edge limit.
pub const DEFAULT_MAX_SIZE: u32 = 2048;

/// Default gutter between packed images.
pub const DEFAULT_PADDING: u32 = 2;

/// Why an image could not be inserted or an atlas could not be finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasError {
    /// The image exceeds [`MAX_IMAGE`], or the packed atlas would exceed the
    /// builder's `max_size` or [`MAX_PIXELS`].
    TooLarge,
    /// The atlas already holds [`MAX_IMAGES`] images.
    TooManyImages,
    /// The image has a zero width or height.
    EmptyImage,
    /// Dimension arithmetic overflowed, or the pixel buffer does not match the
    /// header dimensions (`width * height * 4`).
    Overflow,
}

impl fmt::Display for AtlasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            AtlasError::TooLarge => "image or atlas exceeds its size cap",
            AtlasError::TooManyImages => "atlas holds too many images",
            AtlasError::EmptyImage => "image has a zero dimension",
            AtlasError::Overflow => {
                "dimension arithmetic overflowed or the pixel buffer is inconsistent"
            }
        })
    }
}

impl std::error::Error for AtlasError {}

/// Placement of one image in an atlas plus its normalized UV rectangle.
///
/// `u0`/`v0` is the top-left texel center, `u1`/`v1` the bottom-right texel
/// center (half-texel inset on all sides). `v` grows downward, matching
/// top-down RGBA rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasSlot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

/// Packed RGBA8 atlas: one image plus the slots placed in it, in insertion order.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub pixels: RgbaImage,
    /// One entry per inserted image, in insertion order (not packing order).
    pub slots: Vec<AtlasSlot>,
}

impl Atlas {
    /// `[x, y, width, height]` of `slot`.
    pub fn slot_rect(&self, slot: &AtlasSlot) -> [u32; 4] {
        [slot.x, slot.y, slot.width, slot.height]
    }

    /// Sample `slot` at local normalized coordinates `(u, v)` in `0..=1`,
    /// clamped to the slot. Useful for tests and for checking packed content;
    /// `u`/`v` outside the range (or NaN) clamp to the nearest texel.
    pub fn sample(&self, slot: &AtlasSlot, u: f32, v: f32) -> [u8; 4] {
        if slot.width == 0 || slot.height == 0 {
            return [0, 0, 0, 0];
        }
        let clamp01 = |t: f32| if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        let u = clamp01(u);
        let v = clamp01(v);
        let local_x = ((u * slot.width as f32) as u32).min(slot.width - 1);
        let local_y = ((v * slot.height as f32) as u32).min(slot.height - 1);
        self.pixels
            .pixel(slot.x + local_x, slot.y + local_y)
            .unwrap_or([0, 0, 0, 0])
    }

    /// Fraction of atlas pixels covered by slots (`0.0` for an empty atlas).
    pub fn utilization(&self) -> f32 {
        let area = u64::from(self.width) * u64::from(self.height);
        if area == 0 {
            return 0.0;
        }
        let used: u64 = self
            .slots
            .iter()
            .map(|s| u64::from(s.width) * u64::from(s.height))
            .sum();
        used as f32 / area as f32
    }
}

/// Layout of all pending images: atlas dimensions plus one slot per image.
struct AtlasLayout {
    width: u32,
    height: u32,
    slots: Vec<AtlasSlot>,
}

/// Incremental shelf packer for RGBA images.
///
/// Every [`insert`](AtlasBuilder::insert) re-packs the pending set (at most
/// [`MAX_IMAGES`] images) and returns the slot of the image just added. Because
/// packing sorts by height, a later insert can move an earlier slot; the
/// authoritative layout is the `slots` field of the [`Atlas`] returned by
/// [`finish`](AtlasBuilder::finish), which is in insertion order.
#[derive(Debug, Clone)]
pub struct AtlasBuilder {
    max_size: u32,
    padding: u32,
    pending: Vec<RgbaImage>,
    total_pixels: u64,
}

impl Default for AtlasBuilder {
    fn default() -> Self {
        Self {
            max_size: DEFAULT_MAX_SIZE,
            padding: DEFAULT_PADDING,
            pending: Vec::new(),
            total_pixels: 0,
        }
    }
}

impl AtlasBuilder {
    /// New builder with the default 2048 edge limit and 2-texel padding.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the largest atlas edge. The value is capped at [`MAX_ATLAS_SIZE`]
    /// and rounded down to a power of two (growth is power-of-two), so
    /// `with_max_size(100)` becomes 64.
    pub fn with_max_size(mut self, max_size: u32) -> Self {
        self.max_size = normalize_max_size(max_size);
        self
    }

    /// Set the gutter between packed images (default 2).
    pub fn with_padding(mut self, padding: u32) -> Self {
        self.padding = padding;
        self
    }

    /// Effective edge limit after capping and power-of-two normalization.
    pub fn max_size(&self) -> u32 {
        self.max_size
    }

    /// Gutter between packed images.
    pub fn padding(&self) -> u32 {
        self.padding
    }

    /// Number of images inserted so far.
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// True when nothing has been inserted.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Insert one image and return its slot in the current packing.
    ///
    /// Rejects zero-sized images ([`AtlasError::EmptyImage`]), images larger
    /// than [`MAX_IMAGE`] or that cannot fit the configured atlas, more than
    /// [`MAX_IMAGES`] images, and a cumulative image area over [`MAX_PIXELS`].
    /// On error the builder is unchanged.
    pub fn insert(&mut self, image: &RgbaImage) -> Result<AtlasSlot, AtlasError> {
        if image.width == 0 || image.height == 0 {
            return Err(AtlasError::EmptyImage);
        }
        if image.width > MAX_IMAGE || image.height > MAX_IMAGE {
            return Err(AtlasError::TooLarge);
        }
        let pixels = u64::from(image.width) * u64::from(image.height);
        let expected = pixels.checked_mul(4).ok_or(AtlasError::Overflow)?;
        if image.pixels.len() as u64 != expected {
            return Err(AtlasError::Overflow);
        }
        if self.pending.len() >= MAX_IMAGES {
            return Err(AtlasError::TooManyImages);
        }
        let total = self
            .total_pixels
            .checked_add(pixels)
            .ok_or(AtlasError::Overflow)?;
        if total > MAX_PIXELS {
            return Err(AtlasError::TooLarge);
        }

        self.pending.push(image.clone());
        match self.pack() {
            Ok(layout) => {
                self.total_pixels = total;
                let slot = layout.slots[self.pending.len() - 1];
                Ok(slot)
            }
            Err(err) => {
                self.pending.pop();
                Err(err)
            }
        }
    }

    /// Pack everything inserted so far into one atlas.
    ///
    /// An empty builder finishes as a 1×1 transparent atlas with no slots.
    pub fn finish(&self) -> Result<Atlas, AtlasError> {
        let layout = self.pack()?;
        let width = layout.width;
        let height = layout.height;
        let byte_len = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|p| p.checked_mul(4))
            .ok_or(AtlasError::Overflow)?;
        let byte_len = usize::try_from(byte_len).map_err(|_| AtlasError::Overflow)?;
        let stride = width as usize * 4;
        let mut pixels = vec![0u8; byte_len];

        for (image, slot) in self.pending.iter().zip(&layout.slots) {
            let row_bytes = slot.width as usize * 4;
            for row in 0..slot.height {
                let src = image.row(row).ok_or(AtlasError::Overflow)?;
                debug_assert_eq!(src.len(), row_bytes);
                let dst = (slot.y + row) as usize * stride + slot.x as usize * 4;
                pixels[dst..dst + row_bytes].copy_from_slice(src);
            }
        }

        Ok(Atlas {
            width,
            height,
            pixels: RgbaImage {
                width,
                height,
                pixels,
            },
            slots: layout.slots,
        })
    }

    /// Shelf-pack the pending images: tallest first, rows left to right, a new
    /// shelf when the next image does not fit, power-of-two growth per axis.
    fn pack(&self) -> Result<AtlasLayout, AtlasError> {
        let max = u64::from(self.max_size);
        let padding = u64::from(self.padding);
        let count = self.pending.len();

        let mut order: Vec<usize> = (0..count).collect();
        // Tallest first; equal heights keep insertion order for determinism.
        order.sort_by(|&a, &b| {
            self.pending[b]
                .height
                .cmp(&self.pending[a].height)
                .then(a.cmp(&b))
        });

        let mut placed: Vec<Option<(u32, u32)>> = vec![None; count];
        let mut x: u64 = 0;
        let mut y: u64 = 0;
        let mut shelf_height: u64 = 0;
        let mut used_w: u64 = 0;
        let mut used_h: u64 = 0;

        for index in order {
            let image = &self.pending[index];
            let w = u64::from(image.width);
            let h = u64::from(image.height);
            if w > max || h > max {
                return Err(AtlasError::TooLarge);
            }
            // A shelf with content wraps when the next image (plus its gutter)
            // would cross the edge. `x > 0` means the shelf is non-empty.
            if x > 0 && x + w > max {
                y += shelf_height + padding;
                x = 0;
                shelf_height = 0;
            }
            if x + w > max || y + h > max {
                return Err(AtlasError::TooLarge);
            }
            let px = x as u32;
            let py = y as u32;
            placed[index] = Some((px, py));
            x += w + padding;
            shelf_height = shelf_height.max(h);
            used_w = used_w.max(u64::from(px) + w);
            used_h = used_h.max(y + shelf_height);
        }

        let width = next_pow2(used_w)?;
        let height = next_pow2(used_h)?;
        if u64::from(width) * u64::from(height) > MAX_PIXELS {
            return Err(AtlasError::TooLarge);
        }

        let mut slots = Vec::with_capacity(count);
        let atlas_w = width as f32;
        let atlas_h = height as f32;
        for (index, image) in self.pending.iter().enumerate() {
            let (px, py) = placed[index].ok_or(AtlasError::Overflow)?;
            let w = image.width as f32;
            let h = image.height as f32;
            slots.push(AtlasSlot {
                x: px,
                y: py,
                width: image.width,
                height: image.height,
                // Half-texel inset: centers of the corner texels.
                u0: (px as f32 + 0.5) / atlas_w,
                v0: (py as f32 + 0.5) / atlas_h,
                u1: (px as f32 + w - 0.5) / atlas_w,
                v1: (py as f32 + h - 0.5) / atlas_h,
            });
        }

        Ok(AtlasLayout {
            width,
            height,
            slots,
        })
    }
}

/// Cap to [`MAX_ATLAS_SIZE`] and round down to a power of two, at least 1.
fn normalize_max_size(max_size: u32) -> u32 {
    let capped = max_size.min(MAX_ATLAS_SIZE).max(1);
    1 << (31 - capped.leading_zeros())
}

/// Smallest power of two `>= value` (at least 1), or [`AtlasError::Overflow`]
/// if it does not fit a `u32`.
fn next_pow2(value: u64) -> Result<u32, AtlasError> {
    let value = u32::try_from(value).map_err(|_| AtlasError::Overflow)?;
    Ok(value.max(1).next_power_of_two())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
        RgbaImage {
            width,
            height,
            pixels: rgba
                .iter()
                .copied()
                .cycle()
                .take((width * height * 4) as usize)
                .collect(),
        }
    }

    /// Every pixel unique: `[x, y, x + y, 255]`.
    fn gradient(width: u32, height: u32) -> RgbaImage {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.extend_from_slice(&[x as u8, y as u8, (x + y) as u8, 255]);
            }
        }
        RgbaImage {
            width,
            height,
            pixels,
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-6
    }

    fn assert_uv(slot: &AtlasSlot, expected: [f32; 4]) {
        let actual = [slot.u0, slot.v0, slot.u1, slot.v1];
        for (a, e) in actual.iter().zip(expected.iter()) {
            assert!(close(*a, *e), "uv {actual:?} != {expected:?}");
        }
    }

    #[test]
    fn single_image_atlas() {
        let image = gradient(2, 2);
        let mut builder = AtlasBuilder::new().with_padding(0);
        let slot = builder.insert(&image).unwrap();
        assert_eq!((slot.x, slot.y, slot.width, slot.height), (0, 0, 2, 2));
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.width, atlas.height), (2, 2));
        assert_eq!(atlas.slots, vec![slot]);
        assert_eq!(atlas.pixels, image);
        assert_eq!(atlas.slot_rect(&slot), [0, 0, 2, 2]);
    }

    #[test]
    fn two_images_stack_in_shelves() {
        // Full-width images force one shelf each.
        let a = solid(8, 2, [255, 0, 0, 255]);
        let b = solid(8, 3, [0, 255, 0, 255]);
        let mut builder = AtlasBuilder::new()
            .with_padding(0)
            .with_max_size(8);
        builder.insert(&a).unwrap();
        builder.insert(&b).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.width, atlas.height), (8, 8));
        // Slots are in insertion order: the 8x2 (a) wraps under the 8x3 (b).
        assert_eq!((atlas.slots[0].width, atlas.slots[0].height), (8, 2));
        assert_eq!((atlas.slots[0].x, atlas.slots[0].y), (0, 3));
        assert_eq!((atlas.slots[1].width, atlas.slots[1].height), (8, 3));
        assert_eq!((atlas.slots[1].x, atlas.slots[1].y), (0, 0), "taller image first");
        assert_eq!(atlas.pixels.pixel(0, 0), Some([0, 255, 0, 255]));
        assert_eq!(atlas.pixels.pixel(0, 3), Some([255, 0, 0, 255]));
        assert_eq!(atlas.pixels.pixel(7, 4), Some([255, 0, 0, 255]));
    }

    #[test]
    fn shelf_wrap_places_next_image_on_new_row() {
        let image = solid(3, 2, [1, 2, 3, 255]);
        let mut builder = AtlasBuilder::new()
            .with_padding(1)
            .with_max_size(8);
        for _ in 0..3 {
            builder.insert(&image).unwrap();
        }
        let atlas = builder.finish().unwrap();
        // Shelf 0: x = 0, 4; third wraps to y = 2 + 1 = 3.
        assert_eq!((atlas.slots[0].x, atlas.slots[0].y), (0, 0));
        assert_eq!((atlas.slots[1].x, atlas.slots[1].y), (4, 0));
        assert_eq!((atlas.slots[2].x, atlas.slots[2].y), (0, 3));
        assert_eq!((atlas.width, atlas.height), (8, 8));
    }

    #[test]
    fn power_of_two_growth() {
        let mut builder = AtlasBuilder::new().with_padding(0).with_max_size(16);
        builder.insert(&solid(5, 3, [9, 9, 9, 255])).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.width, atlas.height), (8, 4));

        builder.insert(&solid(5, 3, [9, 9, 9, 255])).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.width, atlas.height), (16, 4));

        // Growth is capped by max_size.
        assert_eq!(
            builder.insert(&solid(17, 1, [0; 4])),
            Err(AtlasError::TooLarge)
        );

        // max_size is capped and rounded down to a power of two.
        assert_eq!(AtlasBuilder::new().with_max_size(100_000).max_size(), MAX_ATLAS_SIZE);
        assert_eq!(AtlasBuilder::new().with_max_size(100).max_size(), 64);
        assert_eq!(AtlasBuilder::new().max_size(), DEFAULT_MAX_SIZE);
        assert_eq!(AtlasBuilder::new().padding(), DEFAULT_PADDING);
    }

    #[test]
    fn oversize_images_rejected() {
        let mut builder = AtlasBuilder::new();
        assert_eq!(
            builder.insert(&solid(MAX_IMAGE + 1, 1, [0; 4])),
            Err(AtlasError::TooLarge)
        );
        assert_eq!(
            builder.insert(&solid(1, MAX_IMAGE + 1, [0; 4])),
            Err(AtlasError::TooLarge)
        );
        // Fits MAX_IMAGE but not a small configured atlas.
        let mut small = AtlasBuilder::new().with_max_size(4).with_padding(0);
        assert_eq!(small.insert(&solid(5, 1, [0; 4])), Err(AtlasError::TooLarge));
        assert!(builder.is_empty(), "failed inserts leave the builder unchanged");
    }

    #[test]
    fn too_many_images_rejected() {
        assert_eq!(MAX_IMAGES, 256);
        let mut builder = AtlasBuilder::new().with_padding(0);
        for _ in 0..MAX_IMAGES {
            builder.insert(&solid(1, 1, [1, 2, 3, 255])).unwrap();
        }
        assert_eq!(builder.len(), MAX_IMAGES);
        assert_eq!(
            builder.insert(&solid(1, 1, [1, 2, 3, 255])),
            Err(AtlasError::TooManyImages)
        );
        assert_eq!(builder.finish().unwrap().slots.len(), MAX_IMAGES);
    }

    #[test]
    fn empty_and_inconsistent_images_rejected() {
        let mut builder = AtlasBuilder::new();
        assert_eq!(builder.insert(&solid(0, 0, [0; 4])), Err(AtlasError::EmptyImage));
        assert_eq!(builder.insert(&solid(0, 4, [0; 4])), Err(AtlasError::EmptyImage));
        assert_eq!(builder.insert(&solid(4, 0, [0; 4])), Err(AtlasError::EmptyImage));
        let short = RgbaImage {
            width: 2,
            height: 2,
            pixels: vec![0; 8],
        };
        assert_eq!(builder.insert(&short), Err(AtlasError::Overflow));
    }

    #[test]
    fn exact_pixel_content_after_packing() {
        let red = solid(2, 2, [255, 0, 0, 255]);
        let green = solid(1, 1, [0, 255, 0, 255]);
        let mut builder = AtlasBuilder::new()
            .with_padding(1)
            .with_max_size(8);
        builder.insert(&red).unwrap();
        builder.insert(&green).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.slots[0].x, atlas.slots[0].y), (0, 0));
        assert_eq!((atlas.slots[1].x, atlas.slots[1].y), (3, 0));
        assert_eq!((atlas.width, atlas.height), (4, 2));

        assert_eq!(atlas.pixels.pixel(0, 0), Some([255, 0, 0, 255]));
        assert_eq!(atlas.pixels.pixel(1, 1), Some([255, 0, 0, 255]));
        assert_eq!(atlas.pixels.pixel(3, 0), Some([0, 255, 0, 255]));
        assert_eq!(atlas.pixels.pixel(2, 0), Some([0, 0, 0, 0]), "gutter");
        assert_eq!(atlas.pixels.pixel(2, 1), Some([0, 0, 0, 0]), "gutter");
        assert_eq!(atlas.pixels.pixel(0, 2), None);

        assert_eq!(atlas.sample(&atlas.slots[0], 0.0, 0.0), [255, 0, 0, 255]);
        assert_eq!(atlas.sample(&atlas.slots[1], 0.5, 0.5), [0, 255, 0, 255]);
    }

    #[test]
    fn uv_math_has_half_texel_inset() {
        // 2x2 image in a 2x2 atlas: corners at quarter/half offsets.
        let mut builder = AtlasBuilder::new().with_padding(0);
        builder.insert(&gradient(2, 2)).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.width, atlas.height), (2, 2));
        assert_uv(&atlas.slots[0], [0.25, 0.25, 0.75, 0.75]);

        // 1x1 image: the single texel center is 0.5 on both axes.
        let mut builder = AtlasBuilder::new().with_padding(0);
        builder.insert(&solid(1, 1, [7, 7, 7, 255])).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.width, atlas.height), (1, 1));
        assert_uv(&atlas.slots[0], [0.5, 0.5, 0.5, 0.5]);
        assert_eq!(atlas.sample(&atlas.slots[0], 0.0, 1.0), [7, 7, 7, 255]);

        // Offset slot in a 4x4 atlas: x=1, y=1, 2x2.
        let a = solid(2, 2, [10, 20, 30, 255]);
        let b = solid(1, 1, [40, 50, 60, 255]);
        let mut builder = AtlasBuilder::new().with_padding(1);
        builder.insert(&a).unwrap();
        builder.insert(&b).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.width, atlas.height), (4, 2));
        assert_uv(&atlas.slots[1], [0.875, 0.25, 0.875, 0.25]);

        // Edges clamp inside the slot and hit the corner texels.
        let image = gradient(2, 3);
        let mut builder = AtlasBuilder::new().with_padding(0);
        builder.insert(&image).unwrap();
        let atlas = builder.finish().unwrap();
        let slot = atlas.slots[0];
        assert_eq!(atlas.sample(&slot, 0.0, 0.0), image.pixel(0, 0).unwrap());
        assert_eq!(atlas.sample(&slot, 1.0, 1.0), image.pixel(1, 2).unwrap());
        assert_eq!(atlas.sample(&slot, 0.0, 1.0), image.pixel(0, 2).unwrap());
        assert_eq!(atlas.sample(&slot, f32::NAN, 0.0), image.pixel(0, 0).unwrap());
    }

    #[test]
    fn deterministic_layout_for_same_input() {
        let images = [
            solid(4, 2, [1, 0, 0, 255]),
            solid(1, 5, [0, 1, 0, 255]),
            gradient(3, 3),
            solid(2, 1, [0, 0, 1, 255]),
        ];
        let build = || {
            let mut builder = AtlasBuilder::new()
                .with_padding(1)
                .with_max_size(16);
            for image in &images {
                builder.insert(image).unwrap();
            }
            builder.finish().unwrap()
        };
        let first = build();
        let second = build();
        assert_eq!(first.slots, second.slots);
        assert_eq!(first.pixels, second.pixels);
        assert_eq!((first.width, first.height), (second.width, second.height));

        // Packing is tallest-first regardless of insertion order: the wide 4x1
        // inserted first still yields the first shelf to the 3x3.
        let mut reordered = AtlasBuilder::new().with_padding(0).with_max_size(4);
        reordered.insert(&solid(4, 1, [0, 0, 1, 255])).unwrap();
        reordered.insert(&solid(3, 3, [0, 1, 0, 255])).unwrap();
        let reordered = reordered.finish().unwrap();
        assert_eq!((reordered.slots[1].x, reordered.slots[1].y), (0, 0));
        assert_eq!((reordered.slots[0].x, reordered.slots[0].y), (0, 3));
        assert_eq!((reordered.width, reordered.height), (4, 4));
    }

    #[test]
    fn padding_isolates_neighbours() {
        let a = solid(2, 2, [200, 10, 10, 255]);
        let b = solid(2, 2, [10, 200, 10, 255]);
        let mut builder = AtlasBuilder::new()
            .with_padding(2)
            .with_max_size(16);
        builder.insert(&a).unwrap();
        builder.insert(&b).unwrap();
        let atlas = builder.finish().unwrap();
        assert_eq!((atlas.slots[0].x, atlas.slots[0].y), (0, 0));
        assert_eq!((atlas.slots[1].x, atlas.slots[1].y), (4, 0));
        assert_eq!((atlas.width, atlas.height), (8, 2));

        for y in 0..2 {
            for x in 2..4 {
                assert_eq!(
                    atlas.pixels.pixel(x, y),
                    Some([0, 0, 0, 0]),
                    "gutter pixel ({x}, {y}) must stay transparent"
                );
            }
        }
        for y in 0..2 {
            assert_eq!(atlas.pixels.pixel(0, y), Some([200, 10, 10, 255]));
            assert_eq!(atlas.pixels.pixel(4, y), Some([10, 200, 10, 255]));
        }
        assert_eq!(atlas.utilization(), 8.0 / 16.0);
    }

    #[test]
    fn pixel_cap_rejects_runaway_atlas() {
        // Five 2048x2048 images = 20M pixels > MAX_PIXELS (16M).
        let image = solid(2048, 2048, [5, 5, 5, 255]);
        let mut builder = AtlasBuilder::new()
            .with_padding(0)
            .with_max_size(MAX_ATLAS_SIZE);
        for _ in 0..4 {
            builder.insert(&image).unwrap();
        }
        assert_eq!(builder.insert(&image), Err(AtlasError::TooLarge));
    }

    /// Lunar install root: `OJBS_LUNAR_DIR`, else `%USERPROFILE%/.lunarclient`
    /// (`$HOME` off Windows). Mirrors `ojbs_core::cosmetics::default_lunar_root`
    /// without adding a dependency.
    fn lunar_root() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("OJBS_LUNAR_DIR") {
            if !dir.is_empty() {
                return Some(PathBuf::from(dir));
            }
        }
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
        if home.is_empty() {
            return None;
        }
        Some(PathBuf::from(home).join(".lunarclient"))
    }

    #[test]
    fn real_lunar_cloaks_pack() {
        let Some(root) = lunar_root() else {
            eprintln!("skip real_lunar_cloaks_pack: no Lunar install root");
            return;
        };
        let dir = root
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("cosmetics")
            .join("cloaks");
        let mut files: Vec<PathBuf> = match fs::read_dir(&dir) {
            Ok(entries) => entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("webp"))
                })
                .collect(),
            Err(_) => Vec::new(),
        };
        files.sort();
        if files.len() < 32 {
            eprintln!(
                "skip real_lunar_cloaks_pack: {} cloak webps under {}",
                files.len(),
                dir.display()
            );
            return;
        }

        let mut builder = AtlasBuilder::new().with_max_size(4096);
        let mut sources = Vec::with_capacity(32);
        for path in files.iter().take(32) {
            let texture = crate::load_texture(path)
                .unwrap_or_else(|err| panic!("decode {}: {err}", path.display()));
            let frame = texture
                .frames
                .first()
                .unwrap_or_else(|| panic!("{} has no frames", path.display()));
            builder
                .insert(frame)
                .unwrap_or_else(|err| panic!("pack {}: {err}", path.display()));
            sources.push((path.clone(), frame.clone()));
        }

        let atlas = builder.finish().expect("finish 32-cloak atlas");
        assert_eq!(atlas.slots.len(), 32);
        for (slot, (path, frame)) in atlas.slots.iter().zip(&sources) {
            assert!(slot.x + slot.width <= atlas.width, "{} x", path.display());
            assert!(slot.y + slot.height <= atlas.height, "{} y", path.display());
            // Center sample round-trips through the packed buffer.
            let center = frame
                .pixel(frame.width / 2, frame.height / 2)
                .expect("center pixel");
            assert_eq!(atlas.sample(slot, 0.5, 0.5), center, "{}", path.display());
        }
        eprintln!(
            "real_lunar_cloaks_pack: {} cloaks -> {}x{} atlas, {:.1}% utilization",
            atlas.slots.len(),
            atlas.width,
            atlas.height,
            atlas.utilization() * 100.0
        );
    }
}
