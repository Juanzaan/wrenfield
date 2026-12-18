//! Shared radial-wheel geometry and the 8-slot loadout used by the emote and
//! spray wheels.
//!
//! Geometry from `research/78-lunar-cosmetics-ui-re.md` §5/§6 (`wheel.js`,
//! `emote-wheel-component.js`, `spray-wheel-component.js`): a 480x480 SVG for
//! the large wheel (340 for the small one), centre at half the size, outer
//! radius 240, hole radius 97, 8 segments of 45 degrees starting at -112.5
//! degrees. Angles are SVG-style degrees with `0` pointing right and positive
//! angles turning clockwise on screen (y grows down).
//!
//! The loadout mirrors Lunar's slot semantics: 8 slots, `add(slot, current,
//! id)` moves an item into `slot` and swaps the previous occupant back into the
//! item's old slot; with no current slot the first free one is picked.

/// Slots on each wheel (8 emote keybinds, 8 spray keybinds).
pub const WHEEL_SLOTS: usize = 8;
/// Degrees per segment.
pub const WHEEL_SEGMENT_DEGREES: f32 = 45.0;
/// Leading edge of segment 0.
pub const WHEEL_FIRST_EDGE_DEGREES: f32 = -112.5;
/// Large wheel side length in pixels.
pub const WHEEL_SIZE_LARGE: f32 = 480.0;
/// Small wheel side length in pixels.
pub const WHEEL_SIZE_SMALL: f32 = 340.0;
/// Large wheel outer radius.
pub const WHEEL_OUTER_RADIUS: f32 = 240.0;
/// Large wheel hole radius.
pub const WHEEL_HOLE_RADIUS: f32 = 97.0;
/// Centre art size (width, height) and top-left position on the large wheel.
pub const WHEEL_CENTER_ART: (f32, f32, f32, f32) = (78.0, 73.0, 201.0, 203.5);
/// Radius of the segment number label.
pub const WHEEL_LABEL_RADIUS: f32 = 210.0;
/// Radius of the jam/music-note indicator.
pub const WHEEL_MUSIC_RADIUS: f32 = 125.0;
/// Radius of the emote preview centre.
pub const WHEEL_PREVIEW_RADIUS: f32 = 75.0;
/// Emote preview size in pixels.
pub const WHEEL_PREVIEW_SIZE: f32 = 90.0;

/// Resolved wheel dimensions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WheelGeometry {
    pub size: f32,
    pub center: f32,
    pub outer_radius: f32,
    pub hole_radius: f32,
    pub segment_degrees: f32,
    pub first_edge_degrees: f32,
}

impl WheelGeometry {
    pub const LARGE: Self = Self {
        size: WHEEL_SIZE_LARGE,
        center: WHEEL_SIZE_LARGE / 2.0,
        outer_radius: WHEEL_OUTER_RADIUS,
        hole_radius: WHEEL_HOLE_RADIUS,
        segment_degrees: WHEEL_SEGMENT_DEGREES,
        first_edge_degrees: WHEEL_FIRST_EDGE_DEGREES,
    };

    /// The small wheel keeps the same proportions at 340 px.
    pub const SMALL: Self = Self {
        size: WHEEL_SIZE_SMALL,
        center: WHEEL_SIZE_SMALL / 2.0,
        outer_radius: WHEEL_SIZE_SMALL / 2.0,
        hole_radius: WHEEL_HOLE_RADIUS * (WHEEL_SIZE_SMALL / WHEEL_SIZE_LARGE),
        segment_degrees: WHEEL_SEGMENT_DEGREES,
        first_edge_degrees: WHEEL_FIRST_EDGE_DEGREES,
    };

    /// Angular span of one segment, normalised to `[0, 360)`.
    pub fn segment_span(&self, index: usize) -> Option<(f32, f32)> {
        if index >= WHEEL_SLOTS {
            return None;
        }
        let start = self.first_edge_degrees + index as f32 * self.segment_degrees;
        Some((start.rem_euclid(360.0), (start + self.segment_degrees).rem_euclid(360.0)))
    }

    /// Centre angle of one segment (segment 0 is -90 degrees, i.e. straight up).
    pub fn segment_center(&self, index: usize) -> Option<f32> {
        if index >= WHEEL_SLOTS {
            return None;
        }
        Some(
            (self.first_edge_degrees + (index as f32 + 0.5) * self.segment_degrees)
                .rem_euclid(360.0),
        )
    }

    /// Segment containing `angle` (degrees, any value); always `0..8`.
    pub fn segment_for_angle(&self, angle: f32) -> usize {
        let angle = if angle.is_finite() { angle } else { 0.0 };
        let relative = (angle - self.first_edge_degrees).rem_euclid(360.0);
        ((relative / self.segment_degrees).floor() as usize) % WHEEL_SLOTS
    }

    /// Point at `radius` and `angle` from the centre, in SVG coordinates.
    pub fn polar(&self, radius: f32, angle_degrees: f32) -> (f32, f32) {
        let radians = angle_degrees.to_radians();
        (
            self.center + radius * radians.cos(),
            self.center + radius * radians.sin(),
        )
    }

    /// Distance from the centre to `(x, y)`.
    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let dx = x - self.center;
        let dy = y - self.center;
        (dx * dx + dy * dy).sqrt()
    }

    /// True when `(x, y)` is inside the central hole.
    pub fn in_hole(&self, x: f32, y: f32) -> bool {
        self.distance(x, y) < self.hole_radius
    }

    /// Segment under the cursor, or `None` outside the ring.
    pub fn segment_at(&self, x: f32, y: f32) -> Option<usize> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let distance = self.distance(x, y);
        if distance < self.hole_radius || distance > self.outer_radius {
            return None;
        }
        let angle = (y - self.center).atan2(x - self.center).to_degrees();
        Some(self.segment_for_angle(angle))
    }
}

/// Why a loadout operation was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadoutError {
    /// Slot index is not `0..WHEEL_SLOTS`.
    SlotOutOfRange { slot: usize },
    /// No free slot and no current slot was given.
    NoFreeSlot,
}

impl std::fmt::Display for LoadoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SlotOutOfRange { slot } => {
                write!(f, "slot {slot} is outside 0..{WHEEL_SLOTS}")
            }
            Self::NoFreeSlot => f.write_str("no free wheel slot"),
        }
    }
}

impl std::error::Error for LoadoutError {}

/// What an `add` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadoutOutcome<T> {
    /// Slot the incoming item landed in.
    pub target: usize,
    /// Item that occupied `target` before (returned when there was no old slot
    /// to swap it into, and always reported).
    pub previous: Option<T>,
    /// Item that was swapped back into the incoming item's old slot.
    pub swapped: Option<(usize, T)>,
}

/// Fixed-size wheel loadout (8 slots).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WheelLoadout<T> {
    slots: [Option<T>; WHEEL_SLOTS],
}

impl<T> Default for WheelLoadout<T> {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
        }
    }
}

impl<T: Clone> WheelLoadout<T> {
    pub fn get(&self, slot: usize) -> Option<&T> {
        self.slots.get(slot)?.as_ref()
    }

    /// Occupied slots in order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(index, value)| value.as_ref().map(|value| (index, value)))
    }

    /// Occupied slots in order, mutable.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (usize, &mut T)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(index, value)| value.as_mut().map(|value| (index, value)))
    }

    pub fn used_slots(&self) -> Vec<usize> {
        self.iter().map(|(slot, _)| slot).collect()
    }

    pub fn first_free(&self) -> Option<usize> {
        self.slots.iter().position(Option::is_none)
    }

    pub fn len(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Put `value` in `slot`, returning the previous occupant.
    pub fn assign(&mut self, slot: usize, value: T) -> Result<Option<T>, LoadoutError> {
        let target = self
            .slots
            .get_mut(slot)
            .ok_or(LoadoutError::SlotOutOfRange { slot })?;
        Ok(target.replace(value))
    }

    /// Lunar's `add(slot, newSlot, id)`: place `value` in `slot`. `current` is
    /// the item's existing slot (`None` for a new item -> first free slot). If
    /// `slot` was occupied, the occupant swaps back into `current`.
    pub fn add(
        &mut self,
        slot: usize,
        current: Option<usize>,
        value: T,
    ) -> Result<LoadoutOutcome<T>, LoadoutError> {
        if slot >= WHEEL_SLOTS {
            return Err(LoadoutError::SlotOutOfRange { slot });
        }
        let target = match current {
            Some(target) => {
                if target >= WHEEL_SLOTS {
                    return Err(LoadoutError::SlotOutOfRange { slot: target });
                }
                target
            }
            None => self.first_free().ok_or(LoadoutError::NoFreeSlot)?,
        };
        // Remove the incoming item from its old slot (when it is already equipped).
        let _incoming = self.slots[target].take();
        let occupant = self.slots[slot].take();
        self.slots[slot] = Some(value);
        let (previous, swapped) = match occupant {
            Some(occupant) if target != slot => {
                self.slots[target] = Some(occupant.clone());
                (None, Some((target, occupant)))
            }
            occupant => (occupant, None),
        };
        Ok(LoadoutOutcome {
            target,
            previous,
            swapped,
        })
    }

    /// Clear one slot.
    pub fn remove(&mut self, slot: usize) -> Option<T> {
        self.slots.get_mut(slot)?.take()
    }

    /// Clear every slot.
    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_wheel_geometry_matches_the_source_constants() {
        let wheel = WheelGeometry::LARGE;
        assert_eq!((wheel.size, wheel.center), (480.0, 240.0));
        assert_eq!((wheel.outer_radius, wheel.hole_radius), (240.0, 97.0));
        assert_eq!(wheel.segment_degrees, 45.0);
        assert_eq!(wheel.first_edge_degrees, -112.5);

        // Segment 0 spans -112.5..-67.5; its centre is straight up (-90).
        assert_eq!(wheel.segment_span(0), Some((247.5, 292.5)));
        assert_eq!(wheel.segment_center(0), Some(270.0));
        assert_eq!(wheel.segment_span(7), Some((202.5, 247.5)));
        assert_eq!(wheel.segment_span(8), None);
        assert_eq!(wheel.segment_center(8), None);

        // Angle to segment: -90 (up) is segment 0, 0 (right) is segment 2,
        // every angle maps, including wrapped ones.
        assert_eq!(wheel.segment_for_angle(-90.0), 0);
        assert_eq!(wheel.segment_for_angle(270.0), 0);
        assert_eq!(wheel.segment_for_angle(0.0), 2);
        assert_eq!(wheel.segment_for_angle(360.0), 2);
        assert_eq!(wheel.segment_for_angle(-112.5), 0);
        assert_eq!(wheel.segment_for_angle(-67.49), 1);
        assert_eq!(wheel.segment_for_angle(f32::NAN), 2);
        for segment in 0..WHEEL_SLOTS {
            let center = wheel.segment_center(segment).unwrap();
            assert_eq!(wheel.segment_for_angle(center), segment);
        }

        // Polar helper: 0 degrees is +x, 90 is +y (down in SVG).
        let (x, y) = wheel.polar(240.0, 0.0);
        assert!((x - 480.0).abs() < 1e-4 && (y - 240.0).abs() < 1e-4);
        let (x, y) = wheel.polar(240.0, 90.0);
        assert!((x - 240.0).abs() < 1e-4 && (y - 480.0).abs() < 1e-4);
    }

    #[test]
    fn hit_testing_respects_hole_and_outer_radius() {
        let wheel = WheelGeometry::LARGE;
        // Centre and just inside the hole: no segment.
        assert!(wheel.in_hole(240.0, 240.0));
        assert_eq!(wheel.segment_at(240.0, 240.0), None);
        assert_eq!(wheel.segment_at(240.0, 150.0), None, "90 px from centre is the hole");
        // Ring: straight up at radius 150 is segment 0.
        assert_eq!(wheel.segment_at(240.0, 90.0), Some(0));
        // Right side is segment 2.
        assert_eq!(wheel.segment_at(390.0, 240.0), Some(2));
        // Outside the outer radius.
        assert_eq!(wheel.segment_at(240.0, -10.0), None);
        assert_eq!(wheel.segment_at(f32::NAN, 240.0), None);
        // Boundary: exactly the hole radius is inside the ring; exactly the
        // outer radius is still the wheel.
        assert_eq!(wheel.segment_at(240.0, 240.0 - 97.0), Some(0));
        assert_eq!(wheel.segment_at(240.0, 0.0), Some(0));
    }

    #[test]
    fn small_wheel_scales_and_keeps_angles() {
        let small = WheelGeometry::SMALL;
        assert_eq!((small.size, small.center), (340.0, 170.0));
        assert!((small.outer_radius - 170.0).abs() < 1e-4);
        assert!((small.hole_radius - 97.0 * 340.0 / 480.0).abs() < 1e-4);
        assert_eq!(small.segment_for_angle(-90.0), 0);
        assert_eq!(small.segment_at(170.0, 20.0), Some(0));
    }

    #[test]
    fn loadout_assign_remove_and_bounds() {
        let mut loadout: WheelLoadout<i32> = WheelLoadout::default();
        assert!(loadout.is_empty());
        assert_eq!(loadout.first_free(), Some(0));
        assert_eq!(loadout.assign(0, 10).unwrap(), None);
        assert_eq!(loadout.assign(0, 20).unwrap(), Some(10));
        assert_eq!(loadout.get(0), Some(&20));
        assert_eq!(loadout.iter().collect::<Vec<_>>(), vec![(0, &20)]);
        assert_eq!(loadout.used_slots(), vec![0]);
        assert_eq!(loadout.remove(0), Some(20));
        assert_eq!(loadout.remove(0), None);
        assert_eq!(
            loadout.assign(WHEEL_SLOTS, 1),
            Err(LoadoutError::SlotOutOfRange { slot: WHEEL_SLOTS })
        );
        assert_eq!(
            LoadoutError::SlotOutOfRange { slot: 9 }.to_string(),
            "slot 9 is outside 0..8"
        );
        assert_eq!(LoadoutError::NoFreeSlot.to_string(), "no free wheel slot");
    }

    #[test]
    fn loadout_add_follows_lunar_swap_semantics() {
        let mut loadout: WheelLoadout<&str> = WheelLoadout::default();
        // New items take the first free slot.
        let first = loadout.add(0, None, "wave").unwrap();
        assert_eq!(first.target, 0);
        assert_eq!(first.previous, None);
        assert_eq!(first.swapped, None);
        let second = loadout.add(1, None, "dance").unwrap();
        assert_eq!(second.target, 1);
        // Adding into an occupied slot swaps the occupant into the old slot.
        let third = loadout.add(0, Some(1), "clap").unwrap();
        assert_eq!(third.target, 1);
        assert_eq!(third.swapped, Some((1, "wave")));
        assert_eq!(loadout.get(0), Some(&"clap"));
        assert_eq!(loadout.get(1), Some(&"wave"));
        assert_eq!(loadout.get(2), None);
        // Adding into a free slot leaves the old one empty.
        let fourth = loadout.add(2, Some(1), "bow").unwrap();
        assert_eq!(fourth.target, 1);
        assert_eq!(loadout.get(2), Some(&"bow"));
        assert_eq!(loadout.get(1), None, "the moved item left its old slot");
        // No free slot and no current slot is an error, not a panic.
        let mut full: WheelLoadout<u8> = WheelLoadout::default();
        for slot in 0..WHEEL_SLOTS {
            full.assign(slot, slot as u8).unwrap();
        }
        assert_eq!(full.first_free(), None);
        assert_eq!(full.add(0, None, 99), Err(LoadoutError::NoFreeSlot));
        // Assigning to an occupied slot while moving from another swaps.
        assert_eq!(full.add(0, Some(1), 99).unwrap().target, 1);
        assert_eq!(full.get(0), Some(&99));
        assert_eq!(full.get(1), Some(&0));
        full.clear();
        assert!(full.is_empty());
    }
}
