//! Per-module cache of rasterised text and measurements.
//!
//! Every entry is keyed by `(module, slot)` and stamped with a content revision (the
//! text plus pixel size) and the shared [`HudStyle::revision`](crate::hud_style::HudStyle::revision).
//! A change to either revision invalidates the entry and the string is rasterised again.
//! The cache is bounded by both an entry count and a byte budget; least-recently-used
//! entries are evicted first, and an entry larger than the whole budget is used for the
//! frame without being stored.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::canvas::{Canvas, TextBitmap};

/// Default maximum number of cached strings.
pub const DEFAULT_MAX_ENTRIES: usize = 64;
/// Default byte budget for cached coverages.
pub const DEFAULT_MAX_BYTES: usize = 2 * 1024 * 1024;
/// Per-entry bookkeeping overhead counted against the byte budget.
const ENTRY_OVERHEAD_BYTES: usize = 64;

/// Measured metrics of one cached string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CachedMetrics {
    pub width: f32,
    pub line_height: f32,
}

#[derive(Debug)]
struct CacheEntry {
    module: &'static str,
    slot: u32,
    content_rev: u64,
    style_rev: u64,
    width: f32,
    line_height: f32,
    bitmap: TextBitmap,
    bytes: usize,
    last_used: u64,
}

/// Bounded per-module cache for rasterised text and measurements.
#[derive(Debug)]
pub struct HudCache {
    entries: Vec<CacheEntry>,
    max_entries: usize,
    max_bytes: usize,
    bytes: usize,
    clock: u64,
    hits: u64,
    misses: u64,
    invalidations: u64,
}

impl Default for HudCache {
    fn default() -> Self {
        Self::new()
    }
}

impl HudCache {
    pub fn new() -> Self {
        Self::with_limits(DEFAULT_MAX_ENTRIES, DEFAULT_MAX_BYTES)
    }

    /// Cache with explicit bounds. Both limits are clamped to at least 1 so the cache
    /// can never be configured into an infinite loop during eviction.
    pub fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1),
            bytes: 0,
            clock: 0,
            hits: 0,
            misses: 0,
            invalidations: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    /// Number of entries replaced because their content or style revision changed.
    pub fn invalidations(&self) -> u64 {
        self.invalidations
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    fn content_revision(text: &str, px: f32) -> u64 {
        let mut h = DefaultHasher::new();
        text.hash(&mut h);
        px.to_bits().hash(&mut h);
        h.finish()
    }

    fn find(&self, module: &'static str, slot: u32) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.module == module && e.slot == slot)
    }

    /// Ensures a fresh entry for `(module, slot)` and returns its index, or `None` when
    /// the rasterised entry is larger than the whole byte budget.
    fn ensure(
        &mut self,
        canvas: &Canvas,
        module: &'static str,
        slot: u32,
        text: &str,
        px: f32,
        style_rev: u64,
    ) -> Option<usize> {
        let content_rev = Self::content_revision(text, px);
        if let Some(idx) = self.find(module, slot) {
            let entry = &self.entries[idx];
            if entry.content_rev == content_rev && entry.style_rev == style_rev {
                self.clock += 1;
                let tick = self.clock;
                self.entries[idx].last_used = tick;
                self.hits += 1;
                return Some(idx);
            }
            self.invalidations += 1;
            let old = self.entries.remove(idx);
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        self.misses += 1;

        let bitmap = canvas.rasterize_text(text, px);
        let width = bitmap.advance;
        let line_height = canvas.line_height(px);
        let bytes = ENTRY_OVERHEAD_BYTES + text.len() + bitmap.byte_len();
        if bytes > self.max_bytes {
            return None;
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= self.max_entries || self.bytes + bytes > self.max_bytes)
        {
            let lru = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(i, _)| i)?;
            let removed = self.entries.remove(lru);
            self.bytes = self.bytes.saturating_sub(removed.bytes);
        }
        self.clock += 1;
        let tick = self.clock;
        self.entries.push(CacheEntry {
            module,
            slot,
            content_rev,
            style_rev,
            width,
            line_height,
            bitmap,
            bytes,
            last_used: tick,
        });
        self.bytes += bytes;
        Some(self.entries.len() - 1)
    }

    /// Measures `text` at `px`, reusing the cached rasterisation when the content and
    /// style revisions are unchanged.
    pub fn measure(
        &mut self,
        canvas: &Canvas,
        module: &'static str,
        slot: u32,
        text: &str,
        px: f32,
        style_rev: u64,
    ) -> CachedMetrics {
        match self.ensure(canvas, module, slot, text, px, style_rev) {
            Some(idx) => CachedMetrics {
                width: self.entries[idx].width,
                line_height: self.entries[idx].line_height,
            },
            None => CachedMetrics {
                width: canvas.text_width(text, px),
                line_height: canvas.line_height(px),
            },
        }
    }

    /// Draws `text` with its top edge at `top_y`; when `shadow_offset` is set, a dark
    /// offset copy is drawn underneath. Returns the advance width.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        canvas: &mut Canvas,
        module: &'static str,
        slot: u32,
        text: &str,
        x: f32,
        top_y: f32,
        px: f32,
        style_rev: u64,
        color: [u8; 4],
        shadow_offset: Option<f32>,
    ) -> f32 {
        if let Some(idx) = self.ensure(&*canvas, module, slot, text, px, style_rev) {
            let bitmap = &self.entries[idx].bitmap;
            if let Some(s) = shadow_offset {
                canvas.draw_text_bitmap(x + s, top_y + s, bitmap, [0, 0, 0, 160]);
            }
            return canvas.draw_text_bitmap(x, top_y, bitmap, color);
        }
        // Entry bigger than the whole byte budget: rasterise once for this draw.
        let bitmap = canvas.rasterize_text(text, px);
        if let Some(s) = shadow_offset {
            canvas.draw_text_bitmap(x + s, top_y + s, &bitmap, [0, 0, 0, 160]);
        }
        canvas.draw_text_bitmap(x, top_y, &bitmap, color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud_style::HudStyle;

    fn test_canvas() -> Canvas {
        let bytes = std::fs::read(r"C:\Windows\Fonts\consolab.ttf")
            .or_else(|_| std::fs::read(r"C:\Windows\Fonts\segoeui.ttf"))
            .expect("system font");
        Canvas::new(640, 360, &bytes).unwrap()
    }

    #[test]
    fn cache_reuses_until_content_or_style_revision_changes() {
        let canvas = test_canvas();
        let mut cache = HudCache::new();
        let style_rev = HudStyle::default().revision();

        let first = cache.measure(&canvas, "fps", 0, "60 FPS", 13.0, style_rev);
        assert_eq!((cache.hits(), cache.misses(), cache.invalidations()), (0, 1, 0));
        assert_eq!(cache.len(), 1);
        assert!(first.width > 0.0 && first.line_height > 0.0);

        // Same content and style rev: a hit, no new entry.
        let again = cache.measure(&canvas, "fps", 0, "60 FPS", 13.0, style_rev);
        assert_eq!(again, first);
        assert_eq!((cache.hits(), cache.misses(), cache.invalidations()), (1, 1, 0));
        assert_eq!(cache.len(), 1);

        // Content change invalidates the entry.
        let changed = cache.measure(&canvas, "fps", 0, "144 FPS", 13.0, style_rev);
        assert_eq!((cache.hits(), cache.misses(), cache.invalidations()), (1, 2, 1));
        assert!(changed.width > first.width, "144 FPS measures wider than 60 FPS");
        assert_eq!(cache.len(), 1);

        // Style change invalidates the same content.
        let restyled = cache.measure(&canvas, "fps", 0, "144 FPS", 13.0, style_rev ^ 0x55);
        assert_eq!(restyled, changed);
        assert_eq!((cache.hits(), cache.misses(), cache.invalidations()), (1, 3, 2));
        assert_eq!(cache.len(), 1);

        // A different module with the same text keeps its own slot.
        cache.measure(&canvas, "ping", 0, "144 FPS", 13.0, style_rev);
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn cache_is_bounded_by_entries_and_bytes() {
        let canvas = test_canvas();
        let style_rev = HudStyle::default().revision();

        // Entry bound: 20 inserts into a 4-entry cache leaves 4.
        let mut by_entries = HudCache::with_limits(4, DEFAULT_MAX_BYTES);
        for i in 0..20u32 {
            by_entries.measure(&canvas, "fps", i, &format!("{i} FPS"), 13.0, style_rev);
        }
        assert_eq!(by_entries.len(), 4);
        assert_eq!(by_entries.max_entries(), 4);
        assert!(by_entries.bytes() <= by_entries.max_bytes());
        by_entries.clear();
        assert!(by_entries.is_empty());
        assert_eq!(by_entries.bytes(), 0);

        // Byte bound: small budget drops entries and stays within the cap.
        let mut by_bytes = HudCache::with_limits(64, 2048);
        for i in 0..40u32 {
            by_bytes.measure(&canvas, "fps", i, &format!("{i} FPS"), 20.0, style_rev);
        }
        assert!(by_bytes.bytes() <= 2048, "bytes {} exceed budget", by_bytes.bytes());
        assert!(by_bytes.len() <= 64);

        // An entry larger than the whole budget is measured without being stored.
        let mut tiny = HudCache::with_limits(8, 8);
        let m = tiny.measure(&canvas, "fps", 0, "123 FPS", 13.0, style_rev);
        assert!(m.width > 0.0 && m.line_height > 0.0);
        assert_eq!(tiny.len(), 0);
        assert_eq!(tiny.bytes(), 0);
    }

    #[test]
    fn cache_evicts_the_least_recently_used_entry() {
        let canvas = test_canvas();
        let style_rev = HudStyle::default().revision();
        let mut cache = HudCache::with_limits(2, DEFAULT_MAX_BYTES);
        cache.measure(&canvas, "fps", 0, "a", 13.0, style_rev);
        cache.measure(&canvas, "fps", 1, "b", 13.0, style_rev);
        // Touch slot 0 so slot 1 becomes the LRU entry.
        cache.measure(&canvas, "fps", 0, "a", 13.0, style_rev);
        cache.measure(&canvas, "fps", 2, "c", 13.0, style_rev);
        assert_eq!(cache.len(), 2);
        assert!(cache.find("fps", 0).is_some(), "recently used entry stays");
        assert!(cache.find("fps", 1).is_none(), "LRU entry evicted");
        assert!(cache.find("fps", 2).is_some());
    }

    #[test]
    fn draw_text_uses_the_cached_raster_and_matches_measure() {
        let mut canvas = test_canvas();
        let mut cache = HudCache::new();
        let style_rev = HudStyle::default().revision();
        let metrics = cache.measure(&canvas, "fps", 0, "60 FPS", 14.0, style_rev);
        let hits_before = cache.hits();
        let advance = cache.draw_text(
            &mut canvas,
            "fps",
            0,
            "60 FPS",
            10.0,
            10.0,
            14.0,
            style_rev,
            [255, 255, 255, 255],
            Some(1.0),
        );
        assert_eq!(advance, metrics.width);
        assert_eq!(cache.hits(), hits_before + 1, "draw reuses the measured entry");
        assert!(canvas.pixels().iter().any(|&p| p != 0), "text painted pixels");
        assert_eq!(
            canvas.text_width("60 FPS", 14.0),
            metrics.width,
            "cached advance matches canvas measurement"
        );
    }
}
