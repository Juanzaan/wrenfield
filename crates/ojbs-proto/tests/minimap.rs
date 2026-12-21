//! Minimap raster, rotation, bounds and waypoint projection coverage.

use std::collections::BTreeMap;

use ojbs_proto::minimap::{
    sorted_waypoints, BlockColorTable, MinimapConfig, MinimapData, MinimapDotKind, Waypoint,
    GRASS_COLOR, MAX_RASTER_DIM, MAX_RADIUS_CHUNKS, MAX_WAYPOINTS, PLAYER_DOT_COLOR, STONE_COLOR,
};
use ojbs_proto::world::{ChunkState, Entity, EntityKind, SectionSummary, WorldState};

fn world_at(position: [f64; 3]) -> WorldState {
    let mut world = WorldState::new();
    world.player.position = position;
    world
}

/// Chunk column with `blocks` as `(local_x, y, local_z, block_state)`.
fn chunk(x: i32, z: i32, blocks: &[(u8, u8, u8, u16)]) -> ChunkState {
    let mut sections: BTreeMap<u8, SectionSummary> = BTreeMap::new();
    let mut non_air = Vec::new();
    for &(local_x, y, local_z, state) in blocks {
        let index = u16::from(local_x) | (u16::from(local_z) << 4) | (u16::from(y) << 8);
        non_air.push((index, state));
        sections
            .entry(y >> 4)
            .or_insert(SectionSummary { non_air: 0 })
            .non_air += 1;
    }
    non_air.sort_unstable_by_key(|entry| entry.0);
    ChunkState {
        x,
        z,
        ground_up: true,
        primary_bit_mask: 0xFFFF,
        biomes: None,
        dominant_biome: None,
        sections,
        non_air_blocks: non_air,
        sparse_complete: true,
        full_sections: BTreeMap::new(),
        lights: BTreeMap::new(),
    }
}

fn entity(id: i32, kind: EntityKind, position: [f64; 3]) -> Entity {
    Entity {
        id,
        kind,
        position,
        velocity: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
        head_yaw: 0.0,
        on_ground: false,
        flags: 0,
        metadata: BTreeMap::new(),
        health: None,
        effects: BTreeMap::new(),
        last_status: None,
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn close32(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn brightness(data: &MinimapData, x: u32, y: u32) -> u32 {
    let colour = data.pixel_at(x, y).unwrap().color;
    u32::from(colour.r) + u32::from(colour.g) + u32::from(colour.b)
}

#[test]
fn raster_dimensions_and_surface_colours() {
    let mut world = world_at([0.0, 64.0, 0.0]);
    world.chunks.insert(
        (0, 0),
        chunk(
            0,
            0,
            &[
                (0, 64, 0, 2 << 4), // grass
                (1, 64, 0, 1 << 4), // stone
                (2, 64, 0, 9 << 4), // water
                (3, 32, 0, 2 << 4), // lower grass
            ],
        ),
    );

    let data = MinimapData::from_world(&world, 1, 1);
    assert_eq!((data.width, data.height), (32, 32));
    assert_eq!(data.pixels.len(), 32 * 32);
    assert_eq!(data.scale, 1);
    assert_eq!(data.radius_chunks, 1);
    assert_eq!(data.dimension, 0);
    assert!(!data.rotated);

    // Pixel centre (16, 16) samples block (0, 0).
    let grass = *data.pixel_at(16, 16).unwrap();
    assert_eq!(grass.block_state, Some(2 << 4));
    assert_eq!(grass.height, Some(64));
    assert!(grass.color.g > grass.color.r && grass.color.g > grass.color.b);

    let stone = *data.pixel_at(17, 16).unwrap();
    assert_eq!(stone.block_state, Some(1 << 4));
    assert_eq!(stone.color.r, stone.color.g);
    assert_eq!(stone.color.g, stone.color.b);

    let water = *data.pixel_at(18, 16).unwrap();
    assert_eq!(water.block_state, Some(9 << 4));
    assert!(water.color.b > water.color.r && water.color.b > water.color.g);

    // Same block lower down is darker.
    assert!(brightness(&data, 16, 16) > brightness(&data, 19, 16));

    // Unloaded chunk: transparent, no state, no height.
    let unknown = *data.pixel_at(0, 0).unwrap();
    assert!(unknown.is_unknown());
    assert_eq!(unknown.color.a, 0);
    assert_eq!(unknown.height, None);

    // Loaded but fully air column: known air, nothing drawn.
    let air = *data.pixel_at(21, 16).unwrap();
    assert_eq!(air.block_state, Some(0));
    assert_eq!(air.height, None);
    assert_eq!(air.color.a, 0);

    assert!(data.pixel_at(32, 0).is_none());
    assert_eq!(data.known_pixels(), data.pixels.len() - count_missing(&data));
}

fn count_missing(data: &MinimapData) -> usize {
    data.pixels.iter().filter(|pixel| pixel.is_unknown()).count()
}

#[test]
fn entity_dots_use_class_colours_and_bounds() {
    let mut world = world_at([0.0, 64.0, 0.0]);
    world.entities.insert(
        1,
        entity(
            1,
            EntityKind::Player {
                uuid: [7; 16],
                name: Some("killywilly".into()),
                current_item: 0,
            },
            [2.0, 64.0, 0.0],
        ),
    );
    world
        .entities
        .insert(2, entity(2, EntityKind::Mob { kind: 50 }, [0.0, 64.0, 2.0]));
    world.entities.insert(
        3,
        entity(
            3,
            EntityKind::Object {
                kind: 2,
                object_data: 1,
            },
            [-2.0, 64.0, 0.0],
        ),
    );
    // Outside the 32x32 raster (16 blocks each way).
    world
        .entities
        .insert(4, entity(4, EntityKind::Mob { kind: 50 }, [500.0, 64.0, 0.0]));

    let data = MinimapData::from_world(&world, 1, 1);
    assert_eq!(data.dots.len(), 3);

    let player = data.dot_for(1).unwrap();
    assert_eq!((player.x, player.y), (18, 16));
    assert_eq!(player.kind, MinimapDotKind::Player);
    assert_eq!(player.color, PLAYER_DOT_COLOR);

    let mob = data.dot_for(2).unwrap();
    assert_eq!((mob.x, mob.y), (16, 18));
    assert_eq!(mob.kind, MinimapDotKind::Mob);

    let item = data.dot_for(3).unwrap();
    assert_eq!((item.x, item.y), (14, 16));
    assert_eq!(item.kind, MinimapDotKind::Item);

    assert!(data.dot_for(4).is_none());
}

#[test]
fn rotation_by_yaw_puts_facing_up() {
    let mut world = world_at([0.0, 64.0, 0.0]);
    // Stone strip south of the player (z 8..=15).
    let mut blocks = Vec::new();
    for z in 8..16u8 {
        blocks.push((0, 64, z, 1 << 4));
    }
    world.chunks.insert((0, 0), chunk(0, 0, &blocks));
    world
        .entities
        .insert(7, entity(7, EntityKind::Mob { kind: 50 }, [0.0, 64.0, 4.0]));

    let north_up = MinimapData::from_world(&world, 1, 1);
    let rotated = MinimapData::from_world_rotated(&world, 1, 1);
    assert!(rotated.rotated);
    assert_eq!(rotated.yaw, 0.0);

    // Yaw 0 faces south: unrotated the strip is below the centre, rotated it
    // is above.
    assert_eq!(north_up.pixel_at(16, 24).unwrap().block_state, Some(1 << 4));
    assert!(north_up.pixel_at(16, 4).unwrap().is_unknown());
    // A 180-degree view flip lands the pixel grid half a cell over, so the
    // mirrored sample is column 15.
    assert_eq!(rotated.pixel_at(15, 4).unwrap().block_state, Some(1 << 4));
    assert!(rotated.pixel_at(16, 24).unwrap().is_unknown());

    // The mob ahead of the player moves from below to above the centre.
    assert!(north_up.dot_for(7).unwrap().y > 16);
    assert!(rotated.dot_for(7).unwrap().y < 16);

    // Yaw 90 faces west: a mob to the west is ahead (up).
    world.player.yaw = 90.0;
    world
        .entities
        .insert(8, entity(8, EntityKind::Mob { kind: 50 }, [-4.0, 64.0, 0.0]));
    let west_up = MinimapData::from_world_with(&world, MinimapConfig::new(1, 1).rotated());
    assert!(west_up.dot_for(8).unwrap().y < 16);
    assert_eq!(west_up.dot_for(8).unwrap().x, 16);
}

#[test]
fn waypoint_distance_and_bearings() {
    let origin = [0.0, 64.0, 0.0];
    let east = Waypoint::new("east", 3.0, 68.0, 0.0, GRASS_COLOR, 0);
    assert!(close(east.distance_from(origin), 5.0));
    assert!(close(east.horizontal_distance_from(origin), 3.0));
    assert!(close32(east.bearing_from(origin), 90.0));

    let north = Waypoint::new("north", 0.0, 64.0, -5.0, GRASS_COLOR, 0);
    assert!(close32(north.bearing_from(origin), 0.0));
    let south = Waypoint::new("south", 0.0, 64.0, 5.0, GRASS_COLOR, 0);
    assert!(close32(south.bearing_from(origin), 180.0));
    let west = Waypoint::new("west", -5.0, 64.0, 0.0, GRASS_COLOR, 0);
    assert!(close32(west.bearing_from(origin), 270.0));

    // Yaw 0 faces south (heading 180).
    assert!(close32(south.relative_bearing_from(origin, 0.0), 0.0));
    assert!(close32(north.relative_bearing_from(origin, 0.0), 180.0));
    assert!(close32(east.relative_bearing_from(origin, 0.0), 270.0));
    assert!(close32(west.relative_bearing_from(origin, 0.0), 90.0));

    // Non-finite input never produces a number.
    let bad = Waypoint::new("bad", f64::NAN, 0.0, 0.0, GRASS_COLOR, 0);
    assert!(!bad.distance_from(origin).is_finite());
    assert_eq!(bad.bearing_from(origin), 0.0);
}

#[test]
fn waypoint_visibility_and_edge_direction() {
    let origin = [0.0, 64.0, 0.0];
    let east = Waypoint::new("east", 10.0, 64.0, 0.0, STONE_COLOR, 0);
    assert!(east.is_visible(origin, 0, 16.0));
    assert!(!east.is_visible(origin, 0, 8.0));
    assert!(!east.is_visible(origin, -1, 16.0));
    assert!(!east.is_visible(origin, 0, f64::NAN));

    // Facing south, east is to the left.
    let direction = east.screen_direction_from(origin, 0.0).unwrap();
    assert!(direction[0] < -0.9);
    assert!(direction[1].abs() < 0.1);

    let (x, y) = east.edge_position_from(origin, 0.0, 32, 32).unwrap();
    assert!(x < 16);
    assert_eq!(y, 16);
    assert!((0..32).contains(&x));

    // Dead ahead points up the screen.
    let south = Waypoint::new("south", 0.0, 64.0, 10.0, STONE_COLOR, 0);
    assert!(south.screen_direction_from(origin, 0.0).unwrap()[1] < -0.9);

    // Exactly on the origin has no direction.
    let here = Waypoint::new("here", 0.0, 64.0, 0.0, STONE_COLOR, 0);
    assert!(here.screen_direction_from(origin, 0.0).is_none());
    assert!(here.edge_position_from(origin, 0.0, 32, 32).is_none());
}

#[test]
fn sorted_waypoints_orders_visible_then_distance_and_caps() {
    let mut list = vec![
        Waypoint::new("far", 40.0, 0.0, 0.0, GRASS_COLOR, 0),
        Waypoint::new("near", 4.0, 0.0, 0.0, GRASS_COLOR, 0),
        Waypoint::new("other-dim", 1.0, 0.0, 0.0, GRASS_COLOR, 1),
    ];
    let sorted = sorted_waypoints(&list, [0.0; 3], 0.0, 0, 64.0);
    assert_eq!(sorted.len(), 3);
    assert_eq!(sorted[0].waypoint.name, "near");
    assert_eq!(sorted[1].waypoint.name, "far");
    assert_eq!(sorted[2].waypoint.name, "other-dim");
    assert!(sorted[0].visible && sorted[1].visible);
    assert!(!sorted[2].visible);

    for i in 0..(MAX_WAYPOINTS + 10) {
        list.push(Waypoint::new(
            format!("w{i}"),
            i as f64,
            0.0,
            0.0,
            GRASS_COLOR,
            0,
        ));
    }
    assert_eq!(sorted_waypoints(&list, [0.0; 3], 0.0, 0, 64.0).len(), MAX_WAYPOINTS);
}

#[test]
fn bounds_clamp_radius_scale_dots_and_colour_table() {
    let mut world = world_at([0.0, 64.0, 0.0]);
    for id in 0..3 {
        world.entities.insert(
            id,
            entity(id, EntityKind::Mob { kind: 1 }, [f64::from(id), 64.0, 0.0]),
        );
    }

    // Absurd radius/scale clamp to the documented ceilings.
    let data = MinimapData::from_world(&world, usize::MAX, usize::MAX);
    assert_eq!(data.radius_chunks as usize, MAX_RADIUS_CHUNKS);
    assert_eq!(data.width as usize, MAX_RASTER_DIM);
    assert_eq!(data.height as usize, MAX_RASTER_DIM);
    assert_eq!(data.scale, 1);

    // Entity ceiling.
    let capped = MinimapData::from_world_with(
        &world,
        MinimapConfig {
            radius_chunks: 1,
            scale: 1,
            rotate: false,
            max_entities: 1,
        },
    );
    assert_eq!(capped.dots.len(), 1);

    // Colour table cap: replacing an existing id works, a new one fails.
    let mut table = BlockColorTable::with_capacity(2);
    assert_eq!(table.len(), 2);
    assert!(!table.set(999, STONE_COLOR));
    assert_eq!(table.len(), 2);
    assert!(table.set(0, GRASS_COLOR));
    assert_eq!(table.color_of(0), GRASS_COLOR);
    // Unknown ids fall back instead of panicking.
    assert_eq!(table.color_of(999), ojbs_proto::minimap::UNKNOWN_BLOCK_COLOR);
}
