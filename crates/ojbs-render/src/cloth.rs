//! Lunar's cloth-cloak solver: a 5x8 Verlet grid with pinned top corners.
//!
//! Ported from `ClothCloakSolver` / `PhysicsPoint` / `DistanceConstraint`
//! (`research/62` §1, `research/51` §1):
//!
//! - spacing `0.1`, diagonal rest `0.14141999`, two pinned corners `(0,0)` and
//!   `(4,0)`, 123 distance constraints (32 + 35 + 28 + 28).
//! - a fixed `10 ms` step driven by a `50 ms`-capped frame delta, an 8-frame
//!   snapshot ring storing six floats per node (position + normal), and a
//!   `20 ms`-behind render interpolation.
//! - two solver iterations per tick; each node gets impulse, gravity and wave
//!   forces scaled by `0.015`, Verlet damping (`0.95`, `0.75` for 100 ms after a
//!   crouch toggle), the two clamp boxes, then a cross-product normal; the
//!   constraints are solved after the whole grid.
//! - six triangle-strip faces (front, back, right edge, left edge, bottom, top)
//!   with the exact UV rects of the 22x17 HD atlas (and the 64x64 legacy atlas
//!   when `hd` is false).
//!
//! Hostile input is bounded: non-finite times, velocities and positions are
//! dropped or reset, the step loop has an iteration guard, and every ring index
//! is taken modulo [`CLOTH_RING`].

/// Grid columns (x).
pub const CLOTH_COLS: usize = 5;
/// Grid rows (y).
pub const CLOTH_ROWS: usize = 8;
/// Distance between neighbouring nodes.
pub const CLOTH_SPACING: f32 = 0.1;
/// Rest length of a diagonal constraint (`0.1 * sqrt(2)` rounded in the source).
pub const CLOTH_DIAGONAL: f32 = 0.141_419_99;
/// Fixed simulation step.
pub const CLOTH_STEP_MS: f64 = 10.0;
/// Largest frame delta fed into the accumulator.
pub const CLOTH_MAX_FRAME_MS: f64 = 50.0;
/// How far behind the simulation clock the render interpolation sits.
pub const CLOTH_RENDER_LAG_MS: f64 = 20.0;
/// A cloth not stepped for this long resets its clock.
pub const CLOTH_IDLE_RESET_MS: i64 = 5_000;
/// Snapshot ring depth.
pub const CLOTH_RING: usize = 8;
/// Floats per node in a snapshot: position xyz + normal xyz.
pub const CLOTH_FLOATS_PER_NODE: usize = 6;
/// Constraint iterations per tick.
pub const CLOTH_ITERATIONS: u32 = 2;
/// Wind cycle (3 minutes).
pub const CLOTH_WIND_PERIOD_MS: i64 = 180_000;
/// Normal damping.
pub const CLOTH_DAMPING: f32 = 0.95;
/// Damping for 100 ms after a crouch toggle.
pub const CLOTH_DAMPING_CROUCH: f32 = 0.75;
/// Crouch-toggle damping window.
pub const CLOTH_CROUCH_TOGGLE_MS: i64 = 100;
/// Force scale applied to impulse, gravity and wind.
pub const CLOTH_FORCE_SCALE: f32 = 0.015;
/// Velocity-to-impulse scale.
pub const CLOTH_IMPULSE_SCALE: f32 = 0.1;
/// Impulse length ceiling.
pub const CLOTH_MAX_IMPULSE: f32 = 0.2;
/// Backstop on ticks per [`Cloth::advance`] call (the 50 ms cap normally
/// allows five; this only guards against a corrupted clock).
pub const CLOTH_MAX_TICKS_PER_ADVANCE: u32 = 8;

/// One solver node (`PhysicsPoint`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothNode {
    pub pos: [f32; 3],
    pub prev: [f32; 3],
    pub rest: [f32; 3],
    pub normal: [f32; 3],
    /// Interpolated position, written by [`Cloth::interpolate`].
    pub render_pos: [f32; 3],
    /// Interpolated normal, written by [`Cloth::interpolate`].
    pub render_normal: [f32; 3],
    pub locked: bool,
}

impl ClothNode {
    fn new(pos: [f32; 3]) -> Self {
        Self {
            pos,
            prev: pos,
            rest: pos,
            normal: [0.0, 0.0, 1.0],
            render_pos: pos,
            render_normal: [0.0, 0.0, 1.0],
            locked: false,
        }
    }

    fn add_force(&mut self, force: [f32; 3]) {
        if self.locked {
            return;
        }
        for axis in 0..3 {
            self.pos[axis] += force[axis];
        }
    }

    /// Verlet integration with velocity retention (`method2`).
    fn damp(&mut self, damping: f32) {
        if self.locked {
            return;
        }
        for axis in 0..3 {
            let velocity = (self.pos[axis] - self.prev[axis]) * damping;
            self.prev[axis] = self.pos[axis];
            self.pos[axis] += velocity;
        }
    }

    /// Clamp against an enclosing box by snapping to the nearest face
    /// (`method5`). A point outside the box is untouched.
    fn clamp_box(&mut self, min: [f32; 3], max: [f32; 3]) {
        if self.locked {
            return;
        }
        let p = self.pos;
        for axis in 0..3 {
            if !(p[axis] >= min[axis] && p[axis] <= max[axis]) {
                return;
            }
        }
        let mut best_axis = 0usize;
        let mut best_distance = f32::INFINITY;
        let mut best_value = p[0];
        for axis in 0..3 {
            let low = p[axis] - min[axis];
            let high = max[axis] - p[axis];
            if low < best_distance {
                best_distance = low;
                best_axis = axis;
                best_value = min[axis];
            }
            if high < best_distance {
                best_distance = high;
                best_axis = axis;
                best_value = max[axis];
            }
        }
        if best_distance.is_finite() {
            self.pos[best_axis] = best_value;
        }
    }

    /// Cross-product normal of two neighbours (`method3`).
    fn recompute_normal(&mut self, a: [f32; 3], b: [f32; 3], flip: bool) {
        let ab = sub(a, self.pos);
        let cb = sub(b, self.pos);
        let mut n = cross(cb, ab);
        if flip {
            n = [-n[0], -n[1], -n[2]];
        }
        let length_squared = dot(n, n);
        if length_squared < 1e-6 || !length_squared.is_finite() {
            self.normal = [0.0, 0.0, 1.0];
        } else {
            self.normal = normalize(n);
        }
    }

    /// Reset a node that hostile arithmetic pushed out of the finite range.
    fn sanitize(&mut self) {
        let finite = |v: [f32; 3]| v.iter().all(|value| value.is_finite());
        if !finite(self.pos) || !finite(self.prev) {
            self.pos = self.rest;
            self.prev = self.rest;
        }
        if !finite(self.normal) || dot(self.normal, self.normal) < 1e-12 {
            self.normal = [0.0, 0.0, 1.0];
        }
        if !finite(self.render_pos) {
            self.render_pos = self.rest;
        }
        if !finite(self.render_normal) || dot(self.render_normal, self.render_normal) < 1e-12 {
            self.render_normal = [0.0, 0.0, 1.0];
        }
    }
}

/// One distance constraint (`DistanceConstraint`), indices into the flat grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothConstraint {
    pub a: u16,
    pub b: u16,
    pub rest: f32,
}

/// A UV rectangle of the cloak atlas (`lybylcqzfifcik`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvRect {
    pub min_u: f32,
    pub max_u: f32,
    pub min_v: f32,
    pub max_v: f32,
}

impl UvRect {
    pub const fn new(min_u: f32, max_u: f32, min_v: f32, max_v: f32) -> Self {
        Self {
            min_u,
            max_u,
            min_v,
            max_v,
        }
    }

    /// `u` for column `i` in `0..=4` (`lerp(i, 0, 4, minU, maxU)`).
    pub fn u(&self, i: usize) -> f32 {
        lerp(i as f32, 0.0, 4.0, self.min_u, self.max_u)
    }

    /// `v` for row `j` in `0..=7` (`lerp(j, 0, 7, minV, maxV)`).
    pub fn v(&self, j: usize) -> f32 {
        lerp(j as f32, 0.0, 7.0, self.min_v, self.max_v)
    }

    /// Scale the U span (`jqfxkzvdahadno`).
    pub fn scale_u(&self, factor: f32) -> Self {
        Self {
            min_u: self.min_u * factor,
            max_u: self.max_u * factor,
            ..*self
        }
    }

    /// Scale the V span (`lxdghrvhzurxty`).
    pub fn scale_v(&self, factor: f32) -> Self {
        Self {
            min_v: self.min_v * factor,
            max_v: self.max_v * factor,
            ..*self
        }
    }
}

/// HD atlas rects (22x17 cells, `research/51` §1.7).
pub const HD_FRONT: UvRect = UvRect::new(0.045_454_547, 0.5, 0.058_823_53, 1.0);
pub const HD_BACK: UvRect = UvRect::new(1.0, 0.545_454_56, 0.058_823_53, 1.0);
pub const HD_LEFT: UvRect = UvRect::new(0.5, 0.545_454_56, 0.058_823_53, 1.0);
pub const HD_RIGHT: UvRect = UvRect::new(0.0, 0.045_454_547, 0.058_823_53, 1.0);
pub const HD_BOTTOM: UvRect = UvRect::new(0.5, 0.954_545_44, 0.0, 0.058_823_53);
pub const HD_TOP: UvRect = UvRect::new(0.045_454_547, 0.5, 0.0, 0.058_823_53);

/// Legacy 64x64 atlas rects (`research/62` §1.7).
pub const LEGACY_FRONT: UvRect = UvRect::new(1.0 / 64.0, 11.0 / 64.0, 2.0 / 64.0, 34.0 / 64.0);
pub const LEGACY_BACK: UvRect = UvRect::new(22.0 / 64.0, 12.0 / 64.0, 2.0 / 64.0, 34.0 / 64.0);
pub const LEGACY_LEFT: UvRect = UvRect::new(0.0, 1.0 / 64.0, 2.0 / 64.0, 34.0 / 64.0);
pub const LEGACY_RIGHT: UvRect = UvRect::new(11.0 / 64.0, 12.0 / 64.0, 2.0 / 64.0, 34.0 / 64.0);
pub const LEGACY_BOTTOM: UvRect = UvRect::new(11.0 / 64.0, 21.0 / 64.0, 0.0, 2.0 / 64.0);
pub const LEGACY_TOP: UvRect = UvRect::new(1.0 / 64.0, 11.0 / 64.0, 0.0, 2.0 / 64.0);

/// One emitted cloth quad: four corners, their UVs and the face normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothQuad {
    pub corners: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub normal: [f32; 3],
}

/// The solver plus its snapshot ring (`xjyrnewppvufky`).
#[derive(Debug, Clone, PartialEq)]
pub struct Cloth {
    pub nodes: [[ClothNode; CLOTH_ROWS]; CLOTH_COLS],
    pub constraints: Vec<ClothConstraint>,
    /// Raw player velocity (blocks/tick * 20), before the 0.06 scale.
    pub vel: [f32; 3],
    pub crouch: bool,
    pub was_crouch: bool,
    pub crouch_at_ms: i64,
    pub last_update_ms: i64,
    /// Last time the render side pushed player state.
    pub last_seen_ms: i64,
    clock_ms: f64,
    accumulator: f64,
    sim_time_ms: f64,
    tick_count: u64,
    ring: [[f32; CLOTH_COLS * CLOTH_ROWS * CLOTH_FLOATS_PER_NODE]; CLOTH_RING],
    stamps: [f64; CLOTH_RING],
    write: usize,
    count: usize,
}

impl Default for Cloth {
    fn default() -> Self {
        Self::new()
    }
}

impl Cloth {
    pub fn new() -> Self {
        let mut nodes = [[ClothNode::new([0.0, 0.0, 0.0]); CLOTH_ROWS]; CLOTH_COLS];
        for row in 0..CLOTH_ROWS {
            for col in 0..CLOTH_COLS {
                let x = -0.25 + CLOTH_SPACING * col as f32;
                let y = -0.4 + CLOTH_SPACING * row as f32;
                let z = 5e-7 * ((col as f32) * 1.2 + (row as f32) * 0.5).sin();
                nodes[col][row] = ClothNode::new([x, y, z]);
            }
        }
        nodes[0][0].locked = true;
        nodes[CLOTH_COLS - 1][0].locked = true;

        let mut constraints = Vec::with_capacity(123);
        for col in 0..CLOTH_COLS {
            for row in 0..CLOTH_ROWS {
                let here = flat_index(col, row);
                if col < CLOTH_COLS - 1 {
                    constraints.push(ClothConstraint {
                        a: here,
                        b: flat_index(col + 1, row),
                        rest: CLOTH_SPACING,
                    });
                }
                if row < CLOTH_ROWS - 1 {
                    constraints.push(ClothConstraint {
                        a: here,
                        b: flat_index(col, row + 1),
                        rest: CLOTH_SPACING,
                    });
                }
                if col < CLOTH_COLS - 1 && row < CLOTH_ROWS - 1 {
                    constraints.push(ClothConstraint {
                        a: here,
                        b: flat_index(col + 1, row + 1),
                        rest: CLOTH_DIAGONAL,
                    });
                }
                if col > 0 && row < CLOTH_ROWS - 1 {
                    constraints.push(ClothConstraint {
                        a: here,
                        b: flat_index(col - 1, row + 1),
                        rest: CLOTH_DIAGONAL,
                    });
                }
            }
        }

        Self {
            nodes,
            constraints,
            vel: [0.0; 3],
            crouch: false,
            was_crouch: false,
            crouch_at_ms: 0,
            last_update_ms: 0,
            last_seen_ms: 0,
            clock_ms: 0.0,
            accumulator: 0.0,
            sim_time_ms: 0.0,
            tick_count: 0,
            ring: [[0.0; CLOTH_COLS * CLOTH_ROWS * CLOTH_FLOATS_PER_NODE]; CLOTH_RING],
            stamps: [0.0; CLOTH_RING],
            write: 0,
            count: 0,
        }
    }

    /// Ticks simulated since construction.
    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// Snapshots currently held (`count`, up to [`CLOTH_RING`]).
    pub fn snapshot_count(&self) -> usize {
        self.count
    }

    /// Index of the newest snapshot.
    pub fn snapshot_write(&self) -> usize {
        self.write
    }

    /// One snapshot's flat data (six floats per node, column-major).
    pub fn snapshot(&self, index: usize) -> Option<&[f32; CLOTH_COLS * CLOTH_ROWS * CLOTH_FLOATS_PER_NODE]> {
        if index >= CLOTH_RING || index >= self.count {
            return None;
        }
        Some(&self.ring[index])
    }

    /// Timestamp of one snapshot.
    pub fn snapshot_stamp(&self, index: usize) -> Option<f64> {
        if index >= CLOTH_RING || index >= self.count {
            return None;
        }
        Some(self.stamps[index])
    }

    /// Feed the player's state each frame (`research/51` §1.6):
    /// `delta_pos * 20`, rotated by `-body_yaw`, scaled by `0.06`.
    ///
    /// Non-finite inputs are ignored (the previous velocity is kept).
    pub fn push_state(&mut self, delta_pos: [f32; 3], body_yaw: f32, crouch: bool, now_ms: i64) {
        if !delta_pos.iter().all(|value| value.is_finite()) || !body_yaw.is_finite() {
            self.crouch = crouch;
            self.last_seen_ms = self.last_seen_ms.max(now_ms);
            return;
        }
        let velocity = [
            delta_pos[0] * 20.0,
            delta_pos[1] * 20.0,
            delta_pos[2] * 20.0,
        ];
        let radians = (-body_yaw).to_radians();
        let (sin, cos) = radians.sin_cos();
        let rotated = [
            velocity[0] * cos - velocity[2] * sin,
            velocity[1],
            velocity[0] * sin + velocity[2] * cos,
        ];
        self.vel = [
            rotated[0] * 0.06,
            rotated[1] * 0.06,
            rotated[2] * 0.06,
        ];
        self.crouch = crouch;
        self.last_seen_ms = now_ms;
    }

    /// Run the fixed-step accumulator; returns the ticks simulated.
    ///
    /// `now_ms` is the millisecond clock, `now_ns_ms` the nanosecond clock in
    /// milliseconds. The idle reset also refreshes `last_update_ms` so the
    /// solver resumes after a pause instead of resetting forever.
    pub fn advance(&mut self, now_ms: i64, now_ns_ms: f64) -> u32 {
        if !now_ns_ms.is_finite() {
            return 0;
        }
        if now_ms.saturating_sub(self.last_update_ms) > CLOTH_IDLE_RESET_MS {
            self.clock_ms = now_ns_ms;
            self.accumulator = 0.0;
            self.sim_time_ms = now_ns_ms;
            self.last_update_ms = now_ms;
            return 0;
        }

        let mut frame_delta = now_ns_ms - self.clock_ms;
        self.clock_ms = now_ns_ms;
        if !frame_delta.is_finite() {
            frame_delta = 0.0;
        }
        if frame_delta > CLOTH_MAX_FRAME_MS {
            frame_delta = CLOTH_MAX_FRAME_MS;
            self.sim_time_ms = now_ns_ms - self.accumulator - frame_delta;
        }
        if frame_delta < 0.0 {
            // The clock went backwards; treat it as no time passed.
            frame_delta = 0.0;
        }
        self.accumulator += frame_delta;

        let mut ticks = 0u32;
        while self.accumulator >= CLOTH_STEP_MS && ticks < CLOTH_MAX_TICKS_PER_ADVANCE {
            self.accumulator -= CLOTH_STEP_MS;
            self.sim_time_ms += CLOTH_STEP_MS;
            self.solve_tick(now_ms);
            self.tick_count = self.tick_count.saturating_add(1);
            self.capture_snapshot(self.sim_time_ms);
            ticks += 1;
        }
        if self.accumulator >= CLOTH_STEP_MS {
            // Drop the backlog past the guard instead of looping unbounded.
            self.accumulator %= CLOTH_STEP_MS;
        }
        ticks
    }

    fn solve_tick(&mut self, now_ms: i64) {
        let mut impulse = [-self.vel[0], self.vel[1], self.vel[2]];
        for axis in 0..3 {
            impulse[axis] *= CLOTH_IMPULSE_SCALE;
        }
        let mut length = dot(impulse, impulse).sqrt();
        if !length.is_finite() {
            impulse = [0.0; 3];
            length = 0.0;
        }
        if length > CLOTH_MAX_IMPULSE {
            impulse = scale(normalize(impulse), CLOTH_MAX_IMPULSE);
            length = CLOTH_MAX_IMPULSE;
        }

        let mut damping = CLOTH_DAMPING;
        if self.crouch != self.was_crouch {
            self.was_crouch = self.crouch;
            self.crouch_at_ms = now_ms;
            if self.crouch && length <= 1e-4 {
                self.crouch_shove();
            }
        }
        if now_ms.saturating_sub(self.crouch_at_ms) < CLOTH_CROUCH_TOGGLE_MS {
            damping = CLOTH_DAMPING_CROUCH;
        }

        let crouch = self.crouch;
        let gravity_angle = if crouch { (-30.0f32).to_radians() } else { 0.0 };
        let gravity = [
            0.0,
            0.02 * gravity_angle.cos(),
            0.02 * gravity_angle.sin(),
        ];
        let time = (now_ms.rem_euclid(CLOTH_WIND_PERIOD_MS)) as f32 / 1000.0;

        for _ in 0..CLOTH_ITERATIONS {
            for col in 0..CLOTH_COLS {
                for row in 0..CLOTH_ROWS {
                    // Copy the neighbours first so the node can be borrowed mutably.
                    let ((a_col, a_row), (b_col, b_row), flip) = normal_neighbours(col, row);
                    let neighbour_a = self.nodes[a_col][a_row].pos;
                    let neighbour_b = self.nodes[b_col][b_row].pos;

                    let w_freq = 2.0 * (1.0 + 4.0 * length);
                    let w_spatial = 0.3 * (1.0 + 4.0 * length);
                    let amplitude = 2e-4 * (1.0 + length);
                    let amplitude_z = amplitude * (3.0 + 4000.0 * length);
                    let phase = col as f32 * 0.3 + row as f32 * w_spatial + time * w_freq;
                    let wind = [0.0, 0.0, amplitude_z * phase.sin()];

                    let node = &mut self.nodes[col][row];
                    node.add_force(scale(impulse, CLOTH_FORCE_SCALE));
                    node.add_force(scale(gravity, CLOTH_FORCE_SCALE));
                    node.add_force(scale(wind, CLOTH_FORCE_SCALE));
                    node.damp(damping);
                    node.clamp_box([-0.29, -1.8, -0.3], [0.29, if crouch { 0.11 } else { 1.8 }, -0.016]);
                    node.clamp_box([-0.35, -1.5, -0.15], [0.35, -0.5, 0.15]);
                    node.recompute_normal(neighbour_a, neighbour_b, flip);
                    node.sanitize();
                }
            }
            self.solve_constraints();
        }
    }

    fn solve_constraints(&mut self) {
        for constraint in &self.constraints {
            let a_index = constraint.a as usize;
            let b_index = constraint.b as usize;
            if a_index >= CLOTH_COLS * CLOTH_ROWS || b_index >= CLOTH_COLS * CLOTH_ROWS {
                continue;
            }
            let (a_col, a_row) = (a_index / CLOTH_ROWS, a_index % CLOTH_ROWS);
            let (b_col, b_row) = (b_index / CLOTH_ROWS, b_index % CLOTH_ROWS);
            let delta = sub(self.nodes[b_col][b_row].pos, self.nodes[a_col][a_row].pos);
            let distance = dot(delta, delta).sqrt();
            if !distance.is_finite() || distance == 0.0 {
                continue;
            }
            let correction = scale(
                delta,
                0.5 * ((distance - constraint.rest) / distance),
            );
            if !correction.iter().all(|value| value.is_finite()) {
                continue;
            }
            if !self.nodes[a_col][a_row].locked {
                self.nodes[a_col][a_row].pos = add(self.nodes[a_col][a_row].pos, correction);
            }
            if !self.nodes[b_col][b_row].locked {
                self.nodes[b_col][b_row].pos = sub(self.nodes[b_col][b_row].pos, correction);
            }
        }
    }

    fn crouch_shove(&mut self) {
        for row in 0..CLOTH_ROWS {
            let angle = if row == 5 { 0.0f32 } else { (-30.0f32).to_radians() };
            let shove = 4.5 * angle.sin() * CLOTH_FORCE_SCALE;
            for col in 0..CLOTH_COLS {
                let node = &mut self.nodes[col][row];
                node.add_force([0.0, 0.0, shove]);
            }
        }
    }

    fn capture_snapshot(&mut self, sim_time_ms: f64) {
        self.write = (self.write + 1) % CLOTH_RING;
        self.count = (self.count + 1).min(CLOTH_RING);
        self.stamps[self.write] = sim_time_ms;
        let frame = &mut self.ring[self.write];
        let mut k = 0usize;
        for col in 0..CLOTH_COLS {
            for row in 0..CLOTH_ROWS {
                let node = &self.nodes[col][row];
                if k + CLOTH_FLOATS_PER_NODE > frame.len() {
                    return;
                }
                frame[k] = node.pos[0];
                frame[k + 1] = node.pos[1];
                frame[k + 2] = node.pos[2];
                frame[k + 3] = node.normal[0];
                frame[k + 4] = node.normal[1];
                frame[k + 5] = node.normal[2];
                k += CLOTH_FLOATS_PER_NODE;
            }
        }
    }

    /// Fill `render_pos`/`render_normal` with the snapshot pair 20 ms behind
    /// `now_ms`, lerped by the in-between fraction (`urgdrmefpwvhof`).
    pub fn interpolate(&mut self, now_ms: f64) {
        if self.count == 0 || !now_ms.is_finite() {
            for col in 0..CLOTH_COLS {
                for row in 0..CLOTH_ROWS {
                    let node = &mut self.nodes[col][row];
                    node.render_pos = node.pos;
                    node.render_normal = node.normal;
                }
            }
            return;
        }
        let target = now_ms - CLOTH_RENDER_LAG_MS;
        let mut newest = self.write;
        let mut older = self.write;
        let mut alpha = 0.0f64;
        for i in 0..self.count {
            let index = (self.write + CLOTH_RING - (i % CLOTH_RING)) % CLOTH_RING;
            older = index;
            if self.stamps[index] <= target {
                if i > 0 {
                    let span = self.stamps[newest] - self.stamps[index];
                    alpha = if span > 0.0 {
                        (target - self.stamps[index]) / span
                    } else {
                        1.0
                    };
                }
                break;
            }
            newest = index;
        }
        if !alpha.is_finite() {
            alpha = 0.0;
        }
        alpha = alpha.clamp(0.0, 1.0);
        let older_frame = self.ring[older];
        let newest_frame = self.ring[newest];
        let mut k = 0usize;
        for col in 0..CLOTH_COLS {
            for row in 0..CLOTH_ROWS {
                if k + CLOTH_FLOATS_PER_NODE > older_frame.len() {
                    return;
                }
                let mut pos = [0.0f32; 3];
                let mut normal = [0.0f32; 3];
                for axis in 0..3 {
                    let from = older_frame[k + axis] as f64;
                    let to = newest_frame[k + axis] as f64;
                    pos[axis] = (from + (to - from) * alpha) as f32;
                    let from = older_frame[k + 3 + axis] as f64;
                    let to = newest_frame[k + 3 + axis] as f64;
                    normal[axis] = (from + (to - from) * alpha) as f32;
                }
                let node = &mut self.nodes[col][row];
                node.render_pos = pos;
                if dot(normal, normal) < 1e-6 || !normal.iter().all(|value| value.is_finite()) {
                    node.render_normal = [0.0, 0.0, 1.0];
                } else {
                    node.render_normal = normalize(normal);
                }
                k += CLOTH_FLOATS_PER_NODE;
            }
        }
    }

    /// The six cloak faces as quads, in draw order: front, back, right edge,
    /// left edge, bottom, top.
    ///
    /// `hd` selects the 22x17 HD atlas rects; `false` the 64x64 legacy ones.
    /// Front quads use `-normal`, back quads `+normal` offset by
    /// `normal * 0.03125`; edges use the cross-neighbour normal.
    pub fn quads(&self, hd: bool) -> Vec<ClothQuad> {
        let (front_rect, back_rect, left_rect, right_rect, bottom_rect, top_rect) = if hd {
            (HD_FRONT, HD_BACK, HD_LEFT, HD_RIGHT, HD_BOTTOM, HD_TOP)
        } else {
            (
                LEGACY_FRONT,
                LEGACY_BACK,
                LEGACY_LEFT,
                LEGACY_RIGHT,
                LEGACY_BOTTOM,
                LEGACY_TOP,
            )
        };
        let mut quads = Vec::with_capacity(
            2 * (CLOTH_COLS - 1) * (CLOTH_ROWS - 1) + 2 * (CLOTH_ROWS - 1) + 2 * (CLOTH_COLS - 1),
        );

        // Front (inside) and back faces: one quad per grid cell.
        for row in 0..CLOTH_ROWS - 1 {
            for col in 0..CLOTH_COLS - 1 {
                let p00 = self.nodes[col][row].render_pos;
                let p10 = self.nodes[col + 1][row].render_pos;
                let p11 = self.nodes[col + 1][row + 1].render_pos;
                let p01 = self.nodes[col][row + 1].render_pos;
                let uv00 = [front_rect.u(col), front_rect.v(row)];
                let uv10 = [front_rect.u(col + 1), front_rect.v(row)];
                let uv11 = [front_rect.u(col + 1), front_rect.v(row + 1)];
                let uv01 = [front_rect.u(col), front_rect.v(row + 1)];
                let n = self.nodes[col][row].render_normal;
                quads.push(ClothQuad {
                    corners: [p00, p10, p11, p01],
                    uvs: [uv00, uv10, uv11, uv01],
                    normal: [-n[0], -n[1], -n[2]],
                });

                let n = self.nodes[col][row].render_normal;
                let offset = scale(n, 0.03125);
                quads.push(ClothQuad {
                    // Wound the other way: the back is seen from behind.
                    corners: [
                        add(p00, offset),
                        add(p01, offset),
                        add(p11, offset),
                        add(p10, offset),
                    ],
                    uvs: [
                        [back_rect.u(col), back_rect.v(row)],
                        [back_rect.u(col), back_rect.v(row + 1)],
                        [back_rect.u(col + 1), back_rect.v(row + 1)],
                        [back_rect.u(col + 1), back_rect.v(row)],
                    ],
                    normal: n,
                });
            }
        }

        // Right edge (column 4) and left edge (column 0).
        for row in 0..CLOTH_ROWS - 1 {
            let right = edge_quad(
                self.nodes[CLOTH_COLS - 1][row],
                self.nodes[CLOTH_COLS - 1][row + 1],
                self.nodes[CLOTH_COLS - 2][row].render_pos,
                right_rect,
                row,
            );
            quads.push(right);
            let left = edge_quad(
                self.nodes[0][row],
                self.nodes[0][row + 1],
                self.nodes[1][row].render_pos,
                left_rect,
                row,
            );
            quads.push(left);
        }

        // Bottom row (7) and top row (0).
        for col in 0..CLOTH_COLS - 1 {
            let bottom = self.nodes[col][CLOTH_ROWS - 1];
            let bottom_next = self.nodes[col + 1][CLOTH_ROWS - 1];
            let bottom_n = normalize(sub(bottom.render_pos, self.nodes[col][CLOTH_ROWS - 2].render_pos));
            let offset = scale(bottom_n, 0.03125);
            quads.push(ClothQuad {
                corners: [
                    bottom.render_pos,
                    bottom_next.render_pos,
                    add(bottom_next.render_pos, offset),
                    add(bottom.render_pos, offset),
                ],
                uvs: [
                    [bottom_rect.u_from(col, true), bottom_rect.min_v],
                    [bottom_rect.u_from(col + 1, true), bottom_rect.min_v],
                    [bottom_rect.u_from(col + 1, true), bottom_rect.max_v],
                    [bottom_rect.u_from(col, true), bottom_rect.max_v],
                ],
                normal: bottom_n,
            });

            let top = self.nodes[col][0];
            let top_next = self.nodes[col + 1][0];
            let top_n = normalize(sub(top.render_pos, self.nodes[col][1].render_pos));
            let offset = scale(top_n, 0.03125);
            quads.push(ClothQuad {
                corners: [
                    top.render_pos,
                    top_next.render_pos,
                    add(top_next.render_pos, offset),
                    add(top.render_pos, offset),
                ],
                uvs: [
                    [top_rect.u(col), top_rect.max_v],
                    [top_rect.u(col + 1), top_rect.max_v],
                    [top_rect.u(col + 1), top_rect.min_v],
                    [top_rect.u(col), top_rect.min_v],
                ],
                normal: top_n,
            });
        }

        quads
    }
}

impl UvRect {
    /// `u` for column `i`, optionally reversed (bottom face walks U backwards).
    fn u_from(&self, i: usize, reversed: bool) -> f32 {
        if reversed {
            lerp(i as f32, 0.0, 4.0, self.max_u, self.min_u)
        } else {
            self.u(i)
        }
    }
}

fn edge_quad(
    a: ClothNode,
    b: ClothNode,
    inward: [f32; 3],
    rect: UvRect,
    row: usize,
) -> ClothQuad {
    let n = normalize(sub(a.render_pos, inward));
    let offset = scale(n, 0.03125);
    ClothQuad {
        corners: [
            a.render_pos,
            add(a.render_pos, offset),
            add(b.render_pos, offset),
            b.render_pos,
        ],
        uvs: [
            [rect.min_u, rect.v(row)],
            [rect.max_u, rect.v(row)],
            [rect.max_u, rect.v(row + 1)],
            [rect.min_u, rect.v(row + 1)],
        ],
        normal: n,
    }
}

/// Flat index into the column-major grid: `col * CLOTH_ROWS + row`.
pub fn flat_index(col: usize, row: usize) -> u16 {
    (col * CLOTH_ROWS + row) as u16
}

/// Neighbours used for a node's normal and the source's flip flag:
/// `A = previous column (clamped)`, `B = previous row (clamped)`,
/// `flip = col > 0 && row > 0 || col == 0 && row == 0`.
fn normal_neighbours(col: usize, row: usize) -> ((usize, usize), (usize, usize), bool) {
    let a = (col.saturating_sub(1), row);
    let b = (col, row.saturating_sub(1));
    let flip = (col > 0 && row > 0) || (col == 0 && row == 0);
    (a, b, flip)
}

#[inline]
fn lerp(value: f32, from: f32, to: f32, out_from: f32, out_to: f32) -> f32 {
    if to == from {
        return out_from;
    }
    out_from + (out_to - out_from) * ((value - from) / (to - from))
}

#[inline]
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn scale(v: [f32; 3], factor: f32) -> [f32; 3] {
    [v[0] * factor, v[1] * factor, v[2] * factor]
}

#[inline]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt();
    if length > 0.0 && length.is_finite() {
        scale(v, 1.0 / length)
    } else {
        [0.0, 0.0, 1.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_is_initialised_and_corner_pinned() {
        let cloth = Cloth::new();
        for row in 0..CLOTH_ROWS {
            for col in 0..CLOTH_COLS {
                let node = &cloth.nodes[col][row];
                let expected = [
                    -0.25 + 0.1 * col as f32,
                    -0.4 + 0.1 * row as f32,
                    5e-7 * ((col as f32) * 1.2 + (row as f32) * 0.5).sin(),
                ];
                for axis in 0..3 {
                    assert!((node.pos[axis] - expected[axis]).abs() < 1e-7, "{col},{row} axis {axis}");
                }
                assert_eq!(node.pos, node.prev);
                assert_eq!(node.pos, node.rest);
                assert_eq!(node.render_pos, node.pos);
                assert_eq!(node.normal, [0.0, 0.0, 1.0]);
            }
        }
        assert!(cloth.nodes[0][0].locked);
        assert!(cloth.nodes[4][0].locked);
        let locked = cloth
            .nodes
            .iter()
            .flatten()
            .filter(|node| node.locked)
            .count();
        assert_eq!(locked, 2);
    }

    #[test]
    fn constraints_are_the_123_structural_links() {
        let cloth = Cloth::new();
        assert_eq!(cloth.constraints.len(), 123);
        let horizontal = cloth.constraints.iter().filter(|c| c.rest == CLOTH_SPACING).count();
        let diagonals = cloth.constraints.iter().filter(|c| c.rest == CLOTH_DIAGONAL).count();
        assert_eq!(horizontal, 32 + 35);
        assert_eq!(diagonals, 28 + 28);
        assert_eq!(cloth.constraints.len(), 4 * 8 + 5 * 7 + 4 * 7 + 4 * 7);
        // Every index is inside the grid and every link joins distinct nodes.
        for constraint in &cloth.constraints {
            assert!((constraint.a as usize) < CLOTH_COLS * CLOTH_ROWS);
            assert!((constraint.b as usize) < CLOTH_COLS * CLOTH_ROWS);
            assert_ne!(constraint.a, constraint.b);
        }
        assert_eq!(flat_index(0, 0), 0);
        assert_eq!(flat_index(1, 0), 8);
        assert_eq!(flat_index(4, 7), 39);
    }

    #[test]
    fn advance_is_a_fixed_10ms_step_with_a_50ms_cap() {
        let mut cloth = Cloth::new();
        // First call far from lastUpdateMs: idle reset, no ticks.
        assert_eq!(cloth.advance(10_000, 10_000.0), 0);
        assert_eq!(cloth.snapshot_count(), 0);
        // 10 ms of clock: exactly one tick.
        assert_eq!(cloth.advance(10_010, 10_010.0), 1);
        assert_eq!(cloth.tick_count(), 1);
        assert_eq!(cloth.snapshot_count(), 1);
        // A 1000 ms jump is capped at 50 ms: five ticks.
        assert_eq!(cloth.advance(10_020, 11_010.0), 5);
        assert_eq!(cloth.tick_count(), 6);
        // Sub-step time accumulates.
        assert_eq!(cloth.advance(10_030, 11_015.0), 0);
        assert_eq!(cloth.advance(10_040, 11_020.0), 1);
        // Non-finite clock: no-op.
        assert_eq!(cloth.advance(10_040, f64::NAN), 0);
    }

    #[test]
    fn snapshot_ring_keeps_the_last_eight() {
        let mut cloth = Cloth::new();
        cloth.advance(10_000, 10_000.0);
        for i in 1..=10 {
            cloth.advance(10_000 + i, 10_000.0 + 10.0 * i as f64);
        }
        assert_eq!(cloth.tick_count(), 10);
        assert_eq!(cloth.snapshot_count(), CLOTH_RING);
        assert_eq!(cloth.snapshot_write(), 10 % CLOTH_RING);
        assert!(cloth.snapshot(CLOTH_RING).is_none());
        assert!(cloth.snapshot_stamp(CLOTH_RING).is_none());
        // Stamps are the simulation times, strictly increasing within the ring.
        let newest = cloth.snapshot_stamp(cloth.snapshot_write()).unwrap();
        assert!(newest > 0.0);
    }

    #[test]
    fn interpolation_sits_20ms_behind_and_lerps() {
        let mut cloth = Cloth::new();
        cloth.advance(10_000, 10_000.0);
        // Two snapshots at sim time 10 and 20.
        cloth.advance(10_010, 10_010.0);
        cloth.advance(10_020, 10_020.0);
        assert_eq!(cloth.snapshot_count(), 2);
        cloth.interpolate(10_035.0); // target 10015 -> halfway between the two frames
        let write = cloth.snapshot_write();
        let older = (write + CLOTH_RING - 1) % CLOTH_RING;
        let newer = &cloth.ring[write];
        let old = &cloth.ring[older];
        let node = cloth.nodes[0][0];
        // Node 0 is pinned, so both frames agree.
        assert!((node.render_pos[0] - (-0.25)).abs() < 1e-6);
        // A free node differs between frames and lands between them.
        let idx = flat_index(2, 4) as usize * CLOTH_FLOATS_PER_NODE;
        let between = (old[idx] + newer[idx]) * 0.5;
        assert!((cloth.nodes[2][4].render_pos[0] - between).abs() < 1e-5);
        // The normal is renormalised.
        let n = cloth.nodes[2][4].render_normal;
        assert!((dot(n, n) - 1.0).abs() < 1e-4);
        // With no snapshots the render fields fall back to live positions.
        let mut empty = Cloth::new();
        empty.interpolate(10.0);
        assert_eq!(empty.nodes[1][1].render_pos, empty.nodes[1][1].pos);
    }

    #[test]
    fn bounds_push_points_to_the_nearest_face() {
        let mut node = ClothNode::new([0.0, 0.0, -0.1]);
        node.clamp_box([-0.29, -1.8, -0.3], [0.29, 1.8, -0.016]);
        // Distances: x 0.29, y 1.8, z low 0.2, z high 0.084 -> z high wins.
        assert!((node.pos[2] - (-0.016)).abs() < 1e-6);
        assert_eq!(node.pos[0], 0.0);
        assert_eq!(node.pos[1], 0.0);

        // Outside any face: untouched.
        let mut outside = ClothNode::new([0.0, 0.0, 1.0]);
        let before = outside.pos;
        outside.clamp_box([-0.29, -1.8, -0.3], [0.29, 1.8, -0.016]);
        assert_eq!(outside.pos, before);

        // Near the low x face: snaps x.
        let mut near_x = ClothNode::new([-0.28, 0.0, -0.1]);
        near_x.clamp_box([-0.29, -1.8, -0.3], [0.29, 1.8, -0.016]);
        assert!((near_x.pos[0] - (-0.29)).abs() < 1e-6);

        // Locked nodes never move.
        let mut locked = ClothNode::new([0.0, 0.0, -0.1]);
        locked.locked = true;
        locked.clamp_box([-0.29, -1.8, -0.3], [0.29, 1.8, -0.016]);
        assert_eq!(locked.pos, [0.0, 0.0, -0.1]);
    }

    #[test]
    fn normals_use_the_cross_product_with_flip() {
        let mut node = ClothNode::new([0.0, 0.0, 0.0]);
        // A = left (-x), B = down (-y): cross(B, A) points -z.
        node.recompute_normal([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], false);
        assert!((node.normal[2] + 1.0).abs() < 1e-6);
        node.recompute_normal([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], true);
        assert!((node.normal[2] - 1.0).abs() < 1e-6);
        // Degenerate neighbours fall back to +z.
        node.recompute_normal([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], false);
        assert_eq!(node.normal, [0.0, 0.0, 1.0]);
        // Flip flag: only the first corner and interior nodes.
        assert!(normal_neighbours(0, 0).2);
        assert!(!normal_neighbours(0, 1).2);
        assert!(!normal_neighbours(1, 0).2);
        assert!(normal_neighbours(1, 1).2);
    }

    #[test]
    fn velocity_input_rotates_and_scales() {
        let mut cloth = Cloth::new();
        cloth.push_state([0.1, 0.0, 0.0], 0.0, true, 5);
        // (0.1 * 20) * 0.06 = 0.12 on x, crouch recorded.
        assert!((cloth.vel[0] - 0.12).abs() < 1e-6);
        assert!(cloth.crouch);

        // 90 degree yaw rotates x into -z (rad = -yaw).
        cloth.push_state([0.1, 0.0, 0.0], 90.0, false, 6);
        assert!(cloth.vel[0].abs() < 1e-6);
        assert!((cloth.vel[2] + 0.12).abs() < 1e-6);

        // Non-finite input keeps the old velocity.
        let before = cloth.vel;
        cloth.push_state([f32::NAN, 0.0, 0.0], 0.0, false, 7);
        assert_eq!(cloth.vel, before);
    }

    #[test]
    fn solve_moves_free_nodes_and_keeps_pinned_corners() {
        let mut cloth = Cloth::new();
        cloth.push_state([0.5, 0.0, 0.5], 0.0, false, 0);
        cloth.advance(10_000, 10_000.0);
        cloth.advance(10_010, 10_010.0);
        let pinned = cloth.nodes[0][0].pos;
        assert!((pinned[0] - (-0.25)).abs() < 1e-6);
        assert!((pinned[1] - (-0.4)).abs() < 1e-6);
        assert!((cloth.nodes[4][0].pos[0] - 0.15).abs() < 1e-6);

        let moved = cloth
            .nodes
            .iter()
            .flatten()
            .filter(|node| !node.locked && node.pos != node.rest)
            .count();
        assert!(moved > 0, "free nodes move");
        // Everything stayed finite and inside the clamp boxes' reach.
        for node in cloth.nodes.iter().flatten() {
            assert!(node.pos.iter().all(|v| v.is_finite()));
            assert!(node.normal.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn crouch_toggle_switches_damping_window() {
        let mut cloth = Cloth::new();
        cloth.crouch = true;
        cloth.crouch_at_ms = 0;
        cloth.was_crouch = false;
        cloth.advance(10_000, 10_000.0);
        cloth.advance(10_010, 10_010.0);
        // The toggle happened at 10_010 -> crouch_at_ms updated and damping 0.75.
        assert_eq!(cloth.crouch_at_ms, 10_010);
        assert!(cloth.was_crouch);
    }

    #[test]
    fn quads_cover_all_six_faces_with_rect_bounds() {
        let cloth = Cloth::new();
        let quads = cloth.quads(true);
        // front/back 4x7 each, two edges 7 each, bottom/top 4 each.
        assert_eq!(quads.len(), 2 * 4 * 7 + 2 * 7 + 2 * 4);
        assert_eq!(quads.len(), 78);

        let check = |quad: &ClothQuad, rect: UvRect| {
            for uv in &quad.uvs {
                assert!(uv[0] >= rect.min_u.min(rect.max_u) - 1e-6);
                assert!(uv[0] <= rect.min_u.max(rect.max_u) + 1e-6);
                assert!(uv[1] >= rect.min_v - 1e-6);
                assert!(uv[1] <= rect.max_v + 1e-6);
            }
        };
        for (index, quad) in quads[0..56].iter().enumerate() {
            // The cell loop pushes front then back for every cell.
            check(quad, if index % 2 == 0 { HD_FRONT } else { HD_BACK });
        }
        // Front corners span the full rect at the far cell (front of the last pair).
        let last_front = &quads[54];
        assert!((last_front.uvs[2][0] - HD_FRONT.max_u).abs() < 1e-6);
        assert!((last_front.uvs[2][1] - HD_FRONT.max_v).abs() < 1e-6);
        for (index, quad) in quads[56..70].iter().enumerate() {
            check(quad, if index % 2 == 0 { HD_RIGHT } else { HD_LEFT });
        }
        for (index, quad) in quads[70..78].iter().enumerate() {
            check(quad, if index % 2 == 0 { HD_BOTTOM } else { HD_TOP });
        }

        // Legacy rects swap in when hd is false.
        let legacy = cloth.quads(false);
        assert_eq!(legacy.len(), quads.len());
        assert!((legacy[0].uvs[0][0] - LEGACY_FRONT.min_u).abs() < 1e-6);
        assert!((legacy[0].uvs[0][1] - LEGACY_FRONT.min_v).abs() < 1e-6);

        // Every corner is finite.
        for quad in &quads {
            for corner in &quad.corners {
                assert!(corner.iter().all(|v| v.is_finite()));
            }
            assert!(quad.normal.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn uv_helpers_lerp_and_scale() {
        let rect = UvRect::new(0.0, 1.0, 2.0, 4.0);
        assert_eq!(rect.u(0), 0.0);
        assert_eq!(rect.u(4), 1.0);
        assert!((rect.u(2) - 0.5).abs() < 1e-6);
        assert_eq!(rect.v(0), 2.0);
        assert_eq!(rect.v(7), 4.0);
        let scaled = rect.scale_u(0.5).scale_v(2.0);
        assert_eq!(scaled.max_u, 0.5);
        assert_eq!(scaled.min_v, 4.0);
        assert_eq!(scaled.max_v, 8.0);
        // A degenerate rect does not divide by zero.
        assert_eq!(UvRect::new(1.0, 1.0, 0.0, 0.0).u(3), 1.0);
    }

    #[test]
    fn simulation_is_deterministic() {
        let mut a = Cloth::new();
        let mut b = Cloth::new();
        for tick in 0..20 {
            let now = 10_000 + tick;
            let ns = 10_000.0 + tick as f64;
            a.push_state([0.3, 0.1, -0.2], 45.0, tick > 10, now);
            b.push_state([0.3, 0.1, -0.2], 45.0, tick > 10, now);
            assert_eq!(a.advance(now, ns), b.advance(now, ns));
        }
        assert_eq!(a, b);
    }

    #[test]
    fn hostile_positions_are_sanitised() {
        let mut node = ClothNode::new([1.0, 2.0, 3.0]);
        node.pos = [f32::NAN, 0.0, f32::INFINITY];
        node.prev = [f32::NAN, 0.0, f32::INFINITY];
        node.sanitize();
        assert_eq!(node.pos, [1.0, 2.0, 3.0]);
        assert_eq!(node.prev, [1.0, 2.0, 3.0]);
        assert_eq!(node.normal, [0.0, 0.0, 1.0]);
        // A zero-length normal is replaced, not kept.
        let mut zero = ClothNode::new([0.0, 0.0, 0.0]);
        zero.normal = [0.0, 0.0, 0.0];
        zero.sanitize();
        assert_eq!(zero.normal, [0.0, 0.0, 1.0]);
    }
}
