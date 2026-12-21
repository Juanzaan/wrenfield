use ojbs_proto::play::{
    ChunkColumn, ChunkData, ChunkSection, ClientboundPacket, JoinGame, MapChunkBulk, MetadataEntry,
    MetadataValue, MultiBlockChangeRecord, PlayerListItemEntry, Respawn, SpawnMob, SpawnObject,
    SpawnPainting, SpawnPlayer,
};
use ojbs_proto::varint::BlockPos;
use ojbs_proto::world::{
    EntityClass, EntityKind, MetaValue, WorldConfig, WorldError, WorldState,
};

fn join(entity_id: i32, gamemode: u8, dimension: i8) -> ClientboundPacket {
    ClientboundPacket::JoinGame(JoinGame {
        entity_id,
        gamemode,
        dimension,
        difficulty: 1,
        max_players: 20,
        level_type: "default".into(),
        reduced_debug_info: false,
    })
}

fn spawn_player(id: i32, uuid: [u8; 16], pos: [f64; 3], metadata: Vec<MetadataEntry>) -> ClientboundPacket {
    ClientboundPacket::SpawnPlayer(SpawnPlayer {
        entity_id: id,
        uuid,
        position: pos,
        yaw: 0,
        pitch: 0,
        current_item: 0,
        metadata,
    })
}

fn spawn_mob(id: i32, kind: u8, pos: [f64; 3], metadata: Vec<MetadataEntry>) -> ClientboundPacket {
    ClientboundPacket::SpawnMob(SpawnMob {
        entity_id: id,
        kind,
        position: pos,
        yaw: 0,
        pitch: 0,
        head_pitch: 0,
        velocity: [0; 3],
        metadata,
    })
}

fn make_section(sky_light: bool, blocks_spec: &[(usize, u16, u8)]) -> ChunkSection {
    let mut blocks = vec![0u16; 4096];
    let mut metadata = vec![0u8; 2048];
    for &(index, id, meta) in blocks_spec {
        blocks[index] = id;
        let byte = index >> 1;
        let meta = meta & 0x0F;
        if index & 1 == 0 {
            metadata[byte] = (metadata[byte] & 0xF0) | meta;
        } else {
            metadata[byte] = (metadata[byte] & 0x0F) | (meta << 4);
        }
    }
    ChunkSection {
        blocks,
        metadata,
        block_light: vec![0u8; 2048],
        sky_light: if sky_light { Some(vec![0u8; 2048]) } else { None },
    }
}

fn make_column(
    x: i32,
    z: i32,
    sky_light: bool,
    sections: &[(u8, Vec<(usize, u16, u8)>)],
    biomes: Option<[u8; 256]>,
) -> ChunkColumn {
    let mut mask = 0u16;
    let mut built = Vec::new();
    for (section_y, spec) in sections {
        mask |= 1u16 << *section_y;
        built.push((*section_y, make_section(sky_light, spec)));
    }
    ChunkColumn {
        x,
        z,
        primary_bit_mask: mask,
        ground_up: biomes.is_some(),
        sections: built,
        biomes,
    }
}

fn chunk_packet(column: &ChunkColumn, sky_light: bool) -> ClientboundPacket {
    ClientboundPacket::ChunkData(ChunkData::from_column(column, sky_light).unwrap())
}

fn meta(index: u8, value: MetadataValue) -> MetadataEntry {
    MetadataEntry { index, value }
}

// Local index helpers matching the wire layout x | z<<4 | y<<8.
fn idx(x: usize, y: usize, z: usize) -> usize {
    x | (z << 4) | (y << 8)
}

#[test]
fn tracks_join_player_position_and_keep_alive() {
    let mut world = WorldState::new();
    world.apply(&join(42, 0, 0)).unwrap();
    assert_eq!(world.player.entity_id, Some(42));
    assert_eq!(world.player.gamemode, 0);
    assert_eq!(world.player.dimension, 0);
    assert_eq!(world.player.health, 20.0);
    assert_eq!(world.player.food, 20);

    world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 10.5,
            y: 64.0,
            z: -3.25,
            yaw: 90.0,
            pitch: 10.0,
            flags: 0,
        })
        .unwrap();
    assert_eq!(world.player.position, [10.5, 64.0, -3.25]);
    assert_eq!(world.player.yaw, 90.0);
    assert_eq!(world.player.pitch, 10.0);
    assert_eq!(world.player_chunk(), (0, -1));

    // Relative flag updates add to what is already there.
    world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 1.5,
            y: 0.0,
            z: 0.25,
            yaw: 1.0,
            pitch: -1.0,
            flags: 0x01 | 0x02 | 0x04 | 0x08 | 0x10,
        })
        .unwrap();
    assert_eq!(world.player.position, [12.0, 64.0, -3.0]);
    assert_eq!(world.player.yaw, 91.0);
    assert_eq!(world.player.pitch, 9.0);

    world
        .apply(&ClientboundPacket::UpdateHealth {
            health: 14.5,
            food: 12,
            saturation: 2.25,
        })
        .unwrap();
    assert_eq!(world.player.health, 14.5);
    assert_eq!(world.player.food, 12);
    assert_eq!(world.player.saturation, 2.25);

    world
        .apply(&ClientboundPacket::SetExperience {
            experience_bar: 0.5,
            level: 7,
            total_experience: 150,
        })
        .unwrap();
    assert_eq!(world.player.xp_bar, 0.5);
    assert_eq!(world.player.xp_level, 7);
    assert_eq!(world.player.xp_total, 150);

    world
        .apply(&ClientboundPacket::TimeUpdate {
            total_world_time: 1000,
            world_time: 600,
        })
        .unwrap();
    assert_eq!(world.total_world_time, 1000);
    assert_eq!(world.world_time, 600);

    for id in [1, 2, 3] {
        world.apply(&ClientboundPacket::KeepAlive { id }).unwrap();
    }
    assert_eq!(world.keep_alive_ticks, 3);
    assert_eq!(world.last_keep_alive_id, Some(3));

    // Window items and empty/ignored packets are accepted with no state change.
    world
        .apply(&ClientboundPacket::WindowItems {
            window_id: 0,
            items: vec![],
        })
        .unwrap();
    world.apply(&ClientboundPacket::Unknown { id: 0x77, payload: vec![] }).unwrap();
    assert!(world.summary().contains("dim=0"));
}

#[test]
fn entity_spawn_move_teleport_velocity_metadata_status_and_destroy() {
    let mut world = WorldState::new();
    world.apply(&join(42, 0, 0)).unwrap();
    world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 10.0,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        })
        .unwrap();

    let alice_uuid = [7u8; 16];
    // Round-trip a spawn through the wire to exercise the typed stream path.
    let spawn = spawn_mob(
        8,
        50,
        [20.0, 64.0, 0.0],
        vec![
            meta(0, MetadataValue::Byte(0x40)),
            meta(6, MetadataValue::Float(10.0)),
        ],
    );
    let payload = spawn.encode().unwrap();
    let decoded = ClientboundPacket::decode(spawn.id(), &payload).unwrap();
    world.apply(&decoded).unwrap();
    let mob = world.entity_by_id(8).unwrap();
    assert_eq!(mob.kind, EntityKind::Mob { kind: 50 });
    assert_eq!(mob.position, [20.0, 64.0, 0.0]);
    assert_eq!(mob.flags, 0x40);
    assert_eq!(mob.health, Some(10.0));
    assert!(mob.is_living());

    world
        .apply(&spawn_player(
            7,
            alice_uuid,
            [10.0, 64.0, 0.0],
            vec![
                meta(0, MetadataValue::Byte(0x02)),
                meta(6, MetadataValue::Float(18.5)),
            ],
        ))
        .unwrap();
    let player = world.entity_by_id(7).unwrap();
    assert_eq!(player.flags, 0x02);
    assert_eq!(player.health, Some(18.5));
    assert_eq!(player.uuid(), Some(alice_uuid));
    assert_eq!(player.name(), None);

    // Player list gives the UUID a name; the spawned entity picks it up.
    world
        .apply(&ClientboundPacket::PlayerListItem {
            action: 0,
            entries: vec![PlayerListItemEntry {
                uuid: alice_uuid,
                name: Some("alice".into()),
                properties: vec![],
                gamemode: 0,
                ping: 20,
                display_name: None,
            }],
        })
        .unwrap();
    assert_eq!(world.entity_by_id(7).unwrap().name(), Some("alice"));
    assert_eq!(world.player_name_for_uuid(&alice_uuid), Some("alice"));

    // Relative move (1/32 block units).
    world
        .apply(&ClientboundPacket::EntityRelativeMove {
            entity_id: 7,
            delta: [32, 0, -16],
            on_ground: true,
        })
        .unwrap();
    let player = world.entity_by_id(7).unwrap();
    assert_eq!(player.position, [11.0, 64.0, -0.5]);
    assert!(player.on_ground);

    // Look: byte * 360 / 256.
    world
        .apply(&ClientboundPacket::EntityLook {
            entity_id: 7,
            yaw: 64,
            pitch: -64,
            on_ground: false,
        })
        .unwrap();
    let player = world.entity_by_id(7).unwrap();
    assert_eq!(player.yaw, 90.0);
    assert_eq!(player.pitch, -90.0);

    // Look + relative move.
    world
        .apply(&ClientboundPacket::EntityLookAndRelativeMove {
            entity_id: 8,
            delta: [0, 32, 0],
            yaw: 0,
            pitch: 0,
            on_ground: true,
        })
        .unwrap();
    let mob = world.entity_by_id(8).unwrap();
    assert_eq!(mob.position, [20.0, 65.0, 0.0]);
    assert_eq!(mob.yaw, 0.0);

    // Teleport.
    world
        .apply(&ClientboundPacket::EntityTeleport {
            entity_id: 8,
            position: [30.0, 70.0, 5.0],
            yaw: -128,
            pitch: 0,
            on_ground: false,
        })
        .unwrap();
    let mob = world.entity_by_id(8).unwrap();
    assert_eq!(mob.position, [30.0, 70.0, 5.0]);
    assert_eq!(mob.yaw, -180.0);

    // Velocity.
    world
        .apply(&ClientboundPacket::EntityVelocity {
            entity_id: 8,
            velocity: [8000, -8000, 4000],
        })
        .unwrap();
    let mob = world.entity_by_id(8).unwrap();
    assert_eq!(mob.velocity, [1.0, -1.0, 0.5]);

    // Head look.
    world
        .apply(&ClientboundPacket::EntityHeadLook {
            entity_id: 7,
            head_yaw: 32,
        })
        .unwrap();
    assert_eq!(world.entity_by_id(7).unwrap().head_yaw, 45.0);

    // Merged metadata updates flags and health and keeps other keys.
    world
        .apply(&ClientboundPacket::EntityMetadata {
            entity_id: 7,
            metadata: vec![
                meta(0, MetadataValue::Byte(0x08)),
                meta(6, MetadataValue::Float(12.0)),
                meta(2, MetadataValue::String("tag".into())),
            ],
        })
        .unwrap();
    let player = world.entity_by_id(7).unwrap();
    assert_eq!(player.flags, 0x08);
    assert_eq!(player.health, Some(12.0));
    assert_eq!(player.metadata.get(&2), Some(&MetaValue::String("tag".into())));

    // Effects.
    world
        .apply(&ClientboundPacket::EntityEffect {
            entity_id: 7,
            effect_id: 1,
            amplifier: 2,
            duration: 100,
            hide_particles: false,
        })
        .unwrap();
    assert_eq!(world.entity_by_id(7).unwrap().effects.get(&1).unwrap().duration, 100);
    world
        .apply(&ClientboundPacket::RemoveEntityEffect {
            entity_id: 7,
            effect_id: 1,
        })
        .unwrap();
    assert!(world.entity_by_id(7).unwrap().effects.is_empty());

    // Status 3 is death: health drops to zero.
    world
        .apply(&ClientboundPacket::EntityStatus {
            entity_id: 8,
            status: 3,
        })
        .unwrap();
    let mob = world.entity_by_id(8).unwrap();
    assert_eq!(mob.health, Some(0.0));
    assert_eq!(mob.last_status, Some(3));

    // Extra spawn kinds.
    world
        .apply(&ClientboundPacket::SpawnObject(SpawnObject {
            entity_id: 9,
            kind: 2,
            position: [50.0, 64.0, 50.0],
            pitch: 0,
            yaw: 0,
            object_data: 0,
            velocity: [0; 3],
        }))
        .unwrap();
    world
        .apply(&ClientboundPacket::SpawnExperienceOrb {
            entity_id: 10,
            position: [10.5, 64.0, 0.5],
            count: 3,
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::SpawnPainting(SpawnPainting {
            entity_id: 11,
            title: "Kebab".into(),
            position: BlockPos::new(3, 64, 3),
            direction: 1,
        }))
        .unwrap();
    assert_eq!(
        world.entity_by_id(9).unwrap().kind,
        EntityKind::Object {
            kind: 2,
            object_data: 0
        }
    );
    assert_eq!(
        world.entity_by_id(10).unwrap().kind,
        EntityKind::ExperienceOrb { count: 3 }
    );
    assert_eq!(world.entity_by_id(11).unwrap().yaw, 90.0);

    // Range query around the moved player entity.
    let nearby = world.entities_in_range([11.0, 64.0, -0.5], 1.5);
    let ids: Vec<i32> = nearby.iter().map(|e| e.id).collect();
    assert_eq!(ids, vec![7, 10]);
    assert!(world
        .entities_in_range([11.0, 64.0, -0.5], f64::NAN)
        .is_empty());
    assert!(world.entities_in_range([0.0; 3], -1.0).is_empty());

    // Nearest entity by class from the local player (at 10,64,0).
    assert_eq!(world.nearest_entity(EntityClass::Player).unwrap().id, 7);
    assert_eq!(world.nearest_entity(EntityClass::Mob).unwrap().id, 8);
    assert_eq!(world.nearest_entity(EntityClass::Object).unwrap().id, 9);
    assert_eq!(
        world.nearest_entity(EntityClass::ExperienceOrb).unwrap().id,
        10
    );
    assert_eq!(world.nearest_entity(EntityClass::Painting).unwrap().id, 11);
    assert_eq!(
        world.nearest_entity_from(EntityClass::Any, [50.0, 64.0, 50.0])
            .unwrap()
            .id,
        9
    );

    // Destroy and collect remove entities.
    world
        .apply(&ClientboundPacket::DestroyEntities {
            entity_ids: vec![7, 8],
        })
        .unwrap();
    assert!(world.entity_by_id(7).is_none());
    assert!(world.entity_by_id(8).is_none());
    world
        .apply(&ClientboundPacket::CollectItem {
            collected_entity_id: 10,
            collector_entity_id: 42,
        })
        .unwrap();
    assert!(world.entity_by_id(10).is_none());
    assert_eq!(world.nearest_entity(EntityClass::Player), None);
}

#[test]
fn chunk_load_sparse_storage_block_changes_and_bulk() {
    let mut world = WorldState::new();
    world.apply(&join(42, 0, 0)).unwrap();
    world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 2.0,
            y: 64.0,
            z: 3.0,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        })
        .unwrap();
    assert_eq!(world.player_chunk(), (0, 0));

    // Section 0: three non-air blocks including metadata nibbles; section 4: one block at y=64.
    let mut biomes = [1u8; 256];
    for biome in biomes.iter_mut().take(10) {
        *biome = 4;
    }
    let column = make_column(
        0,
        0,
        true,
        &[
            (
                0,
                vec![
                    (idx(0, 0, 0), 1, 0),
                    (idx(1, 0, 0), 2, 3),
                    (idx(3, 2, 1), 1, 5),
                ],
            ),
            (4, vec![(idx(0, 0, 0), 1, 0)]),
        ],
        Some(biomes),
    );
    world.apply(&chunk_packet(&column, true)).unwrap();

    assert_eq!(world.loaded_chunks(), 1);
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.non_air_in_section(0), 3);
    assert_eq!(chunk.non_air_in_section(4), 1);
    assert_eq!(chunk.non_air_in_section(1), 0);
    assert_eq!(chunk.total_non_air(), 4);
    assert_eq!(chunk.dominant_biome, Some(1));
    assert_eq!(chunk.biome_at(0, 0), Some(4));
    assert_eq!(chunk.biome_at(9, 0), Some(4));
    assert_eq!(chunk.biome_at(10, 0), Some(1));
    assert_eq!(chunk.biome_at(16, 0), None);
    assert!(chunk.sparse_complete);
    assert_eq!(chunk.non_air_blocks.len(), 4);

    // block_at resolves via the sparse map; state is (id << 4) | meta.
    assert_eq!(world.block_at(0, 0, 0), Some(1 << 4));
    assert_eq!(world.block_at(1, 0, 0), Some((2 << 4) | 3));
    assert_eq!(world.block_at(3, 2, 1), Some((1 << 4) | 5));
    assert_eq!(world.block_at(0, 64, 0), Some(1 << 4));
    assert_eq!(world.block_at(5, 0, 0), Some(0));
    assert_eq!(world.block_at(0, 200, 0), Some(0));
    assert_eq!(world.block_at(16, 0, 0), None);
    assert_eq!(world.block_at(0, 256, 0), None);
    assert_eq!(world.block_at(-1, 0, 0), None);

    // Block change to air removes the entry and decrements the section count.
    world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(0, 0, 0),
            block_state: 0,
        })
        .unwrap();
    assert_eq!(world.block_at(0, 0, 0), Some(0));
    assert_eq!(world.chunks.get(&(0, 0)).unwrap().non_air_in_section(0), 2);

    // Block change into an air slot adds it.
    world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(5, 0, 0),
            block_state: (1 << 4) | 2,
        })
        .unwrap();
    assert_eq!(world.block_at(5, 0, 0), Some(18));
    assert_eq!(world.chunks.get(&(0, 0)).unwrap().non_air_in_section(0), 3);

    // Block change into a section that was not in the mask creates its summary.
    world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(0, 100, 0),
            block_state: 1 << 4,
        })
        .unwrap();
    assert_eq!(world.block_at(0, 100, 0), Some(16));
    assert_eq!(world.chunks.get(&(0, 0)).unwrap().non_air_in_section(6), 1);

    // Multi block change: crammed short carries y | z<<8 | x<<12.
    let hpos = |x: u8, z: u8| (x << 4) | z;
    world
        .apply(&ClientboundPacket::MultiBlockChange {
            chunk_x: 0,
            chunk_z: 0,
            records: vec![
                MultiBlockChangeRecord {
                    horizontal_pos: hpos(2, 0),
                    y: 3,
                    block_state: 1 << 4,
                },
                MultiBlockChangeRecord {
                    horizontal_pos: hpos(4, 5),
                    y: 2,
                    block_state: 2 << 4,
                },
            ],
        })
        .unwrap();
    assert_eq!(world.block_at(2, 3, 0), Some(16));
    assert_eq!(world.block_at(4, 2, 5), Some(32));
    assert_eq!(world.chunks.get(&(0, 0)).unwrap().non_air_in_section(0), 5);

    // Block change for an unloaded chunk is ignored.
    world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(100, 5, 100),
            block_state: 1 << 4,
        })
        .unwrap();
    assert_eq!(world.loaded_chunks(), 1);

    // Map chunk bulk: two ground-up columns.
    let c1 = make_column(1, 0, true, &[(0, vec![(idx(0, 0, 0), 3, 0)])], Some([2u8; 256]));
    let c2 = make_column(1, 1, true, &[(0, vec![(idx(0, 0, 0), 4, 0)])], Some([2u8; 256]));
    world
        .apply(&ClientboundPacket::MapChunkBulk(MapChunkBulk {
            sky_light_sent: true,
            columns: vec![c1, c2],
        }))
        .unwrap();
    assert_eq!(world.loaded_chunks(), 3);
    assert_eq!(world.block_at(16, 0, 0), Some(3 << 4));
    assert_eq!(world.block_at(16, 0, 16), Some(4 << 4));

    // Non-ground-up ChunkData replaces only the sections in its mask and keeps biomes.
    let partial = ChunkColumn {
        x: 0,
        z: 0,
        primary_bit_mask: 1,
        ground_up: false,
        sections: vec![(0, make_section(true, &[(idx(0, 0, 0), 5, 1)]))],
        biomes: None,
    };
    world.apply(&chunk_packet(&partial, true)).unwrap();
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.non_air_in_section(0), 1);
    assert_eq!(chunk.non_air_in_section(4), 1);
    assert_eq!(chunk.non_air_in_section(6), 1);
    assert_eq!(chunk.biomes, Some(biomes));
    assert_eq!(chunk.dominant_biome, Some(1));
    assert_eq!(world.block_at(0, 0, 0), Some((5 << 4) | 1));
    assert_eq!(world.block_at(0, 64, 0), Some(1 << 4));

    // Negative coordinates use Euclidean chunk math.
    let negative = make_column(
        -1,
        -1,
        true,
        &[(0, vec![(idx(15, 0, 15), 1, 0)])],
        Some([1u8; 256]),
    );
    world.apply(&chunk_packet(&negative, true)).unwrap();
    assert_eq!(world.block_at(-1, 0, -1), Some(1 << 4));
    assert_eq!(world.block_at(-16, 0, -16), Some(0));
}

#[test]
fn nether_chunk_has_no_sky_light_and_tracks_dimension() {
    let mut world = WorldState::new();
    world.apply(&join(1, 0, -1)).unwrap();
    assert_eq!(world.player.dimension, -1);
    world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 20.0,
            y: 64.0,
            z: 40.0,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        })
        .unwrap();
    assert_eq!(world.player_chunk(), (1, 2));
    let column = make_column(
        1,
        2,
        false,
        &[(0, vec![(idx(1, 0, 2), 2, 0)])],
        Some([8u8; 256]),
    );
    world.apply(&chunk_packet(&column, false)).unwrap();
    assert_eq!(world.block_at(17, 0, 34), Some(2 << 4));
    // Overworld sky-light packet for the same column fails closed.
    let bad = ChunkData {
        x: 3,
        z: 3,
        ground_up: true,
        primary_bit_mask: 1,
        data: vec![0u8; 32],
    };
    assert!(matches!(
        world.apply(&ClientboundPacket::ChunkData(bad)),
        Err(WorldError::Chunk(_))
    ));
    assert_eq!(world.loaded_chunks(), 1);
}

#[test]
fn respawn_resets_player_entities_chunks_and_keeps_scoreboard() {
    let mut world = WorldState::new();
    world.apply(&join(42, 0, 0)).unwrap();
    world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 5.0,
            y: 70.0,
            z: 5.0,
            yaw: 10.0,
            pitch: 5.0,
            flags: 0,
        })
        .unwrap();
    world
        .apply(&spawn_mob(8, 50, [5.0, 70.0, 5.0], vec![]))
        .unwrap();
    let column = make_column(0, 0, true, &[(0, vec![(0, 1, 0)])], Some([1u8; 256]));
    world.apply(&chunk_packet(&column, true)).unwrap();
    world
        .apply(&spawn_player(7, [7u8; 16], [1.0, 2.0, 3.0], vec![]))
        .unwrap();
    world
        .apply(&ClientboundPacket::PlayerListItem {
            action: 0,
            entries: vec![PlayerListItemEntry {
                uuid: [7u8; 16],
                name: Some("alice".into()),
                properties: vec![],
                gamemode: 0,
                ping: 0,
                display_name: None,
            }],
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "obj".into(),
            display_name: "Sidebar".into(),
            action: 0,
            render_type: "integer".into(),
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::UpdateScore {
            player_name: "alice".into(),
            action: 0,
            objective_name: "obj".into(),
            value: 9,
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::Teams {
            name: "red".into(),
            mode: 0,
            display_name: "Red".into(),
            prefix: "[R]".into(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: "always".into(),
            color: 12,
            players: vec!["alice".into()],
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::UpdateHealth {
            health: 3.0,
            food: 4,
            saturation: 0.5,
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::SetExperience {
            experience_bar: 0.75,
            level: 9,
            total_experience: 300,
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::TimeUpdate {
            total_world_time: 500,
            world_time: 200,
        })
        .unwrap();
    world.apply(&ClientboundPacket::KeepAlive { id: 5 }).unwrap();
    world
        .apply(&ClientboundPacket::EntityEffect {
            entity_id: 42,
            effect_id: 1,
            amplifier: 0,
            duration: 50,
            hide_particles: true,
        })
        .unwrap();
    assert_eq!(world.player.effects.len(), 1);
    assert_eq!(world.team_of(&[7u8; 16]).unwrap().name, "red");
    assert_eq!(world.score_of("obj", "alice"), Some(9));

    world
        .apply(&ClientboundPacket::Respawn(Respawn {
            dimension: -1,
            difficulty: 2,
            gamemode: 1,
            level_type: "flat".into(),
        }))
        .unwrap();

    assert!(world.entities.is_empty());
    assert_eq!(world.loaded_chunks(), 0);
    assert_eq!(world.player.dimension, -1);
    assert_eq!(world.player.gamemode, 1);
    assert_eq!(world.player.difficulty, 2);
    assert_eq!(world.player.level_type, "flat");
    assert_eq!(world.player.position, [0.0, 0.0, 0.0]);
    assert_eq!(world.player.health, 20.0);
    assert_eq!(world.player.food, 20);
    assert_eq!(world.player.xp_level, 0);
    assert_eq!(world.player.xp_total, 0);
    assert!(world.player.effects.is_empty());
    assert_eq!(world.world_time, 0);
    assert_eq!(world.total_world_time, 0);
    assert_eq!(world.keep_alive_ticks, 1);
    // Scoreboard, teams and player names survive a dimension change.
    assert_eq!(world.score_of("obj", "alice"), Some(9));
    assert_eq!(world.team_of(&[7u8; 16]).unwrap().name, "red");
    assert_eq!(world.player_name_for_uuid(&[7u8; 16]), Some("alice"));

    // Join Game starts a clean session.
    world.apply(&join(1, 0, 0)).unwrap();
    assert!(world.scoreboard.objectives.is_empty());
    assert!(world.scoreboard.teams.is_empty());
    assert!(world.player_names.is_empty());
    assert_eq!(world.player.dimension, 0);
}

#[test]
fn scoreboard_and_teams_apply_update_and_remove() {
    let mut world = WorldState::new();
    world.apply(&join(42, 0, 0)).unwrap();
    let alice = [7u8; 16];
    world
        .apply(&ClientboundPacket::PlayerListItem {
            action: 0,
            entries: vec![PlayerListItemEntry {
                uuid: alice,
                name: Some("alice".into()),
                properties: vec![],
                gamemode: 0,
                ping: 0,
                display_name: None,
            }],
        })
        .unwrap();
    world
        .apply(&spawn_player(7, alice, [1.0, 2.0, 3.0], vec![]))
        .unwrap();

    // Objective create, then create again refreshes display without dropping scores.
    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "obj".into(),
            display_name: "First".into(),
            action: 0,
            render_type: "integer".into(),
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::UpdateScore {
            player_name: "alice".into(),
            action: 0,
            objective_name: "obj".into(),
            value: 42,
        })
        .unwrap();
    assert_eq!(world.score_of("obj", "alice"), Some(42));
    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "obj".into(),
            display_name: "Renamed".into(),
            action: 0,
            render_type: "hearts".into(),
        })
        .unwrap();
    assert_eq!(world.scoreboard.objectives.get("obj").unwrap().display_name, "Renamed");
    assert_eq!(world.scoreboard.objectives.get("obj").unwrap().render_type, "hearts");
    assert_eq!(world.score_of("obj", "alice"), Some(42));

    // Action 2 updates display fields directly.
    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "obj".into(),
            display_name: "Updated".into(),
            action: 2,
            render_type: "integer".into(),
        })
        .unwrap();
    assert_eq!(world.scoreboard.objectives.get("obj").unwrap().display_name, "Updated");

    // Score value updates and removal.
    world
        .apply(&ClientboundPacket::UpdateScore {
            player_name: "alice".into(),
            action: 0,
            objective_name: "obj".into(),
            value: -3,
        })
        .unwrap();
    assert_eq!(world.score_of("obj", "alice"), Some(-3));
    world
        .apply(&ClientboundPacket::UpdateScore {
            player_name: "alice".into(),
            action: 1,
            objective_name: "obj".into(),
            value: 0,
        })
        .unwrap();
    assert_eq!(world.score_of("obj", "alice"), None);
    // Unknown objective is ignored, not an error.
    world
        .apply(&ClientboundPacket::UpdateScore {
            player_name: "alice".into(),
            action: 0,
            objective_name: "ghost".into(),
            value: 1,
        })
        .unwrap();
    assert_eq!(world.score_of("ghost", "alice"), None);

    // Display slots.
    world
        .apply(&ClientboundPacket::DisplayScoreboard {
            position: 1,
            objective_name: "obj".into(),
        })
        .unwrap();
    assert_eq!(world.scoreboard.display_slots.get(&1).map(String::as_str), Some("obj"));
    assert_eq!(world.display_objective(1).unwrap().name, "obj");
    world
        .apply(&ClientboundPacket::DisplayScoreboard {
            position: 1,
            objective_name: String::new(),
        })
        .unwrap();
    assert_eq!(world.display_objective(1), None);

    // Team create with alice attached.
    world
        .apply(&ClientboundPacket::Teams {
            name: "red".into(),
            mode: 0,
            display_name: "Red Team".into(),
            prefix: "[R]".into(),
            suffix: "[R]".into(),
            friendly_fire: 1,
            name_tag_visibility: "always".into(),
            color: 12,
            players: vec!["alice".into()],
        })
        .unwrap();
    let team = world.team_of(&alice).unwrap();
    assert_eq!(team.name, "red");
    assert!(team.members.contains("alice"));
    assert_eq!(team.prefix, "[R]");
    assert_eq!(team.color, 12);
    assert_eq!(world.team_of_player("nobody"), None);

    // Mode 3 adds players; mode 2 updates fields and keeps members.
    world
        .apply(&ClientboundPacket::Teams {
            name: "red".into(),
            mode: 3,
            display_name: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: String::new(),
            color: 0,
            players: vec!["bob".into(), "alice".into()],
        })
        .unwrap();
    assert_eq!(world.team_of_player("bob").unwrap().name, "red");
    assert_eq!(world.scoreboard.teams.get("red").unwrap().members.len(), 2);
    world
        .apply(&ClientboundPacket::Teams {
            name: "red".into(),
            mode: 2,
            display_name: "Crimson".into(),
            prefix: "<".into(),
            suffix: ">".into(),
            friendly_fire: 0,
            name_tag_visibility: "hideForOtherTeams".into(),
            color: 4,
            players: vec![],
        })
        .unwrap();
    let team = world.team_of_player("alice").unwrap();
    assert_eq!(team.display_name, "Crimson");
    assert_eq!(team.color, 4);
    assert_eq!(team.members.len(), 2);

    // Joining a second team moves the player out of the first.
    world
        .apply(&ClientboundPacket::Teams {
            name: "blue".into(),
            mode: 0,
            display_name: "Blue".into(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: "always".into(),
            color: 11,
            players: vec!["bob".into()],
        })
        .unwrap();
    assert_eq!(world.team_of_player("bob").unwrap().name, "blue");
    assert!(!world.scoreboard.teams.get("red").unwrap().members.contains("bob"));
    assert_eq!(world.team_of_player("alice").unwrap().name, "red");

    // Mode 4 removes listed players; mode 1 removes the whole team.
    world
        .apply(&ClientboundPacket::Teams {
            name: "blue".into(),
            mode: 4,
            display_name: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: String::new(),
            color: 0,
            players: vec!["bob".into()],
        })
        .unwrap();
    assert!(world.team_of_player("bob").is_none());
    assert!(world.scoreboard.teams.get("blue").unwrap().members.is_empty());
    world
        .apply(&ClientboundPacket::Teams {
            name: "blue".into(),
            mode: 1,
            display_name: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: String::new(),
            color: 0,
            players: vec![],
        })
        .unwrap();
    assert!(world.scoreboard.teams.get("blue").is_none());

    // Removing the objective clears its display slot and scores.
    world
        .apply(&ClientboundPacket::DisplayScoreboard {
            position: 1,
            objective_name: "obj".into(),
        })
        .unwrap();
    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "obj".into(),
            display_name: String::new(),
            action: 1,
            render_type: String::new(),
        })
        .unwrap();
    assert!(world.scoreboard.objectives.get("obj").is_none());
    assert_eq!(world.display_objective(1), None);

    // Player list removal drops the UUID -> name mapping, so team_of is None.
    world
        .apply(&ClientboundPacket::PlayerListItem {
            action: 4,
            entries: vec![PlayerListItemEntry {
                uuid: alice,
                name: None,
                properties: vec![],
                gamemode: 0,
                ping: 0,
                display_name: None,
            }],
        })
        .unwrap();
    assert!(!world.player_names.contains_key(&alice));
    // The player entity still carries the name it was spawned with, so the
    // fallback resolves it.
    assert_eq!(world.player_name_for_uuid(&alice), Some("alice"));
    assert_eq!(world.team_of(&alice).unwrap().name, "red");
}

#[test]
fn caps_are_enforced_and_refusals_leave_state_unchanged() {
    let config = WorldConfig {
        max_entities: 2,
        max_chunks: 2,
        max_scoreboard_entries: 2,
        max_objectives: 2,
        max_teams: 1,
        max_team_members: 2,
        max_blocks_per_chunk: 5,
        max_metadata_string_chars: 8,
        max_effects: 2,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config.clone());
    world.apply(&join(42, 0, 0)).unwrap();

    // Entity cap: third distinct id refused; replacing an existing id allowed.
    world
        .apply(&spawn_mob(1, 50, [0.0; 3], vec![]))
        .unwrap();
    world
        .apply(&spawn_mob(2, 50, [0.0; 3], vec![]))
        .unwrap();
    let err = world
        .apply(&spawn_mob(3, 50, [0.0; 3], vec![]))
        .unwrap_err();
    assert_eq!(err, WorldError::EntityCap { max: 2 });
    assert_eq!(world.entities.len(), 2);
    world
        .apply(&spawn_mob(2, 51, [9.0, 9.0, 9.0], vec![]))
        .unwrap();
    assert_eq!(
        world.entity_by_id(2).unwrap().kind,
        EntityKind::Mob { kind: 51 }
    );

    // Effect cap on one entity.
    for effect in [1i8, 2] {
        world
            .apply(&ClientboundPacket::EntityEffect {
                entity_id: 1,
                effect_id: effect,
                amplifier: 0,
                duration: 10,
                hide_particles: false,
            })
            .unwrap();
    }
    let err = world
        .apply(&ClientboundPacket::EntityEffect {
            entity_id: 1,
            effect_id: 3,
            amplifier: 0,
            duration: 10,
            hide_particles: false,
        })
        .unwrap_err();
    assert_eq!(err, WorldError::EffectCap { max: 2 });
    assert_eq!(world.entity_by_id(1).unwrap().effects.len(), 2);
    // Updating an existing effect at the cap is fine.
    world
        .apply(&ClientboundPacket::EntityEffect {
            entity_id: 1,
            effect_id: 2,
            amplifier: 4,
            duration: 20,
            hide_particles: true,
        })
        .unwrap();
    assert_eq!(world.entity_by_id(1).unwrap().effects.get(&2).unwrap().amplifier, 4);

    // Metadata string cap: entity is not inserted when the metadata is refused.
    let err = world
        .apply(&spawn_mob(
            3,
            50,
            [0.0; 3],
            vec![meta(2, MetadataValue::String("too-long-string".into()))],
        ))
        .unwrap_err();
    assert_eq!(
        err,
        WorldError::StringTooLong {
            field: "metadata string",
            len: 15,
            max: 8
        }
    );
    assert_eq!(world.entities.len(), 2);

    // Chunk cap: third distinct column refused, state untouched; overwrite ok.
    let col = |x: i32| make_column(x, 0, true, &[(0, vec![(0, 1, 0)])], Some([1u8; 256]));
    world.apply(&chunk_packet(&col(0), true)).unwrap();
    world.apply(&chunk_packet(&col(1), true)).unwrap();
    let err = world.apply(&chunk_packet(&col(2), true)).unwrap_err();
    assert_eq!(err, WorldError::ChunkCap { max: 2 });
    assert_eq!(world.loaded_chunks(), 2);
    assert!(world.chunks.get(&(2, 0)).is_none());
    let replacement = make_column(0, 0, true, &[(0, vec![(0, 5, 0)])], Some([1u8; 256]));
    world.apply(&chunk_packet(&replacement, true)).unwrap();
    assert_eq!(world.block_at(0, 0, 0), Some(5 << 4));

    // Bulk columns that exceed the cap are refused atomically (no partial load).
    let bulk = MapChunkBulk {
        sky_light_sent: true,
        columns: vec![col(10), col(11), col(12)],
    };
    let err = world
        .apply(&ClientboundPacket::MapChunkBulk(bulk))
        .unwrap_err();
    assert_eq!(err, WorldError::ChunkCap { max: 2 });
    assert_eq!(world.loaded_chunks(), 2);
    assert!(world.chunks.get(&(10, 0)).is_none());

    // Sparse block cap: counts stay accurate, incomplete storage is flagged.
    let dense_spec: Vec<(usize, u16, u8)> = (0..8).map(|i| (idx(i, 0, 0), 1, 0)).collect();
    let dense = make_column(5, 5, true, &[(0, dense_spec)], Some([1u8; 256]));
    // Drop one loaded chunk first so the cap has room.
    world.chunks.remove(&(1, 0));
    world.apply(&chunk_packet(&dense, true)).unwrap();
    let chunk = world.chunks.get(&(5, 5)).unwrap();
    assert!(!chunk.sparse_complete);
    assert_eq!(chunk.non_air_in_section(0), 8);
    assert_eq!(chunk.total_non_air(), 8);
    assert_eq!(chunk.non_air_blocks.len(), 5);
    assert_eq!(world.block_at(80, 0, 80), Some(1 << 4));
    assert_eq!(world.block_at(87, 0, 80), None);
    assert_eq!(world.block_at(80, 32, 80), Some(0));

    // Scoreboard caps.
    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "o1".into(),
            display_name: "One".into(),
            action: 0,
            render_type: "integer".into(),
        })
        .unwrap();
    for (entry, value) in [("a", 1), ("b", 2)] {
        world
            .apply(&ClientboundPacket::UpdateScore {
                player_name: entry.into(),
                action: 0,
                objective_name: "o1".into(),
                value,
            })
            .unwrap();
    }
    let err = world
        .apply(&ClientboundPacket::UpdateScore {
            player_name: "c".into(),
            action: 0,
            objective_name: "o1".into(),
            value: 3,
        })
        .unwrap_err();
    assert_eq!(err, WorldError::ScoreCap { max: 2 });
    assert_eq!(world.score_of("o1", "c"), None);
    // Updating an existing entry at the cap is allowed.
    world
        .apply(&ClientboundPacket::UpdateScore {
            player_name: "a".into(),
            action: 0,
            objective_name: "o1".into(),
            value: 9,
        })
        .unwrap();
    assert_eq!(world.score_of("o1", "a"), Some(9));

    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "o2".into(),
            display_name: "Two".into(),
            action: 0,
            render_type: "integer".into(),
        })
        .unwrap();
    let err = world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "o3".into(),
            display_name: "Three".into(),
            action: 0,
            render_type: "integer".into(),
        })
        .unwrap_err();
    assert_eq!(err, WorldError::ObjectiveCap { max: 2 });
    assert_eq!(world.scoreboard.objectives.len(), 2);

    // Team caps: a team with too many members rolls back completely.
    let err = world
        .apply(&ClientboundPacket::Teams {
            name: "t".into(),
            mode: 0,
            display_name: "T".into(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: "always".into(),
            color: 0,
            players: vec!["a".into(), "b".into(), "c".into()],
        })
        .unwrap_err();
    assert_eq!(err, WorldError::TeamMemberCap { max: 2 });
    assert!(world.scoreboard.teams.is_empty());
    assert!(world.scoreboard.player_team.is_empty());

    world
        .apply(&ClientboundPacket::Teams {
            name: "t1".into(),
            mode: 0,
            display_name: "T1".into(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: "always".into(),
            color: 0,
            players: vec!["a".into()],
        })
        .unwrap();
    let err = world
        .apply(&ClientboundPacket::Teams {
            name: "t2".into(),
            mode: 0,
            display_name: "T2".into(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: "always".into(),
            color: 0,
            players: vec![],
        })
        .unwrap_err();
    assert_eq!(err, WorldError::TeamCap { max: 1 });
    assert_eq!(world.scoreboard.teams.len(), 1);
    assert_eq!(world.team_of_player("a").unwrap().name, "t1");
}

#[test]
fn hostile_input_fails_closed() {
    let mut world = WorldState::new();
    world.apply(&join(42, 0, 0)).unwrap();
    world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            yaw: 4.0,
            pitch: 5.0,
            flags: 0,
        })
        .unwrap();
    let baseline = world.player.clone();

    // Non-finite local player coordinates.
    let err = world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: f64::NAN,
            y: 2.0,
            z: 3.0,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        })
        .unwrap_err();
    assert_eq!(err, WorldError::NonFinite { field: "position" });
    assert_eq!(world.player, baseline);
    let err = world
        .apply(&ClientboundPacket::PlayerPositionLook {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            yaw: f32::INFINITY,
            pitch: 0.0,
            flags: 0,
        })
        .unwrap_err();
    assert_eq!(err, WorldError::NonFinite { field: "yaw" });
    assert_eq!(world.player, baseline);

    // Hostile spawn metadata float.
    let err = world
        .apply(&spawn_mob(
            1,
            50,
            [0.0; 3],
            vec![meta(6, MetadataValue::Float(f32::NAN))],
        ))
        .unwrap_err();
    assert_eq!(err, WorldError::NonFinite { field: "metadata float" });
    assert!(world.entities.is_empty());

    // Health/experience range checks.
    assert!(world
        .apply(&ClientboundPacket::UpdateHealth {
            health: f32::NAN,
            food: 20,
            saturation: 5.0,
        })
        .is_err());
    assert!(world
        .apply(&ClientboundPacket::UpdateHealth {
            health: -1.0,
            food: 20,
            saturation: 5.0,
        })
        .is_err());
    assert!(world
        .apply(&ClientboundPacket::UpdateHealth {
            health: 20.0,
            food: 21,
            saturation: 5.0,
        })
        .is_err());
    assert!(world
        .apply(&ClientboundPacket::UpdateHealth {
            health: 20.0,
            food: 20,
            saturation: f32::NAN,
        })
        .is_err());
    assert_eq!(world.player.health, 20.0);
    assert!(world
        .apply(&ClientboundPacket::SetExperience {
            experience_bar: 0.5,
            level: -1,
            total_experience: 0,
        })
        .is_err());
    assert!(world
        .apply(&ClientboundPacket::SetExperience {
            experience_bar: f32::INFINITY,
            level: 0,
            total_experience: 0,
        })
        .is_err());
    assert_eq!(world.player.xp_level, 0);

    // Malformed chunk data: truncated payload for the declared mask.
    let err = world
        .apply(&ClientboundPacket::ChunkData(ChunkData {
            x: 0,
            z: 0,
            ground_up: true,
            primary_bit_mask: 0xFFFF,
            data: vec![0u8; 16],
        }))
        .unwrap_err();
    assert!(matches!(err, WorldError::Chunk(_)));
    assert_eq!(world.loaded_chunks(), 0);
    // Declared mask with no section bytes.
    let err = world
        .apply(&ClientboundPacket::ChunkData(ChunkData {
            x: 0,
            z: 0,
            ground_up: false,
            primary_bit_mask: 1,
            data: vec![],
        }))
        .unwrap_err();
    assert!(matches!(err, WorldError::Chunk(_)));
    assert_eq!(world.loaded_chunks(), 0);

    // Load a real chunk for block-change tests.
    let column = make_column(0, 0, true, &[(0, vec![(idx(0, 0, 0), 1, 0)])], Some([1u8; 256]));
    world.apply(&chunk_packet(&column, true)).unwrap();
    let chunk_before = world.chunks.get(&(0, 0)).unwrap().clone();

    // Negative block state.
    let err = world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(0, 0, 0),
            block_state: -1,
        })
        .unwrap_err();
    assert_eq!(err, WorldError::InvalidBlockState(-1));
    let err = world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(0, 0, 0),
            block_state: 0x1_0000,
        })
        .unwrap_err();
    assert_eq!(err, WorldError::InvalidBlockState(0x1_0000));
    assert_eq!(world.chunks.get(&(0, 0)).unwrap(), &chunk_before);

    // One bad record in MultiBlockChange rejects the whole packet.
    let err = world
        .apply(&ClientboundPacket::MultiBlockChange {
            chunk_x: 0,
            chunk_z: 0,
            records: vec![
                MultiBlockChangeRecord {
                    horizontal_pos: 0,
                    y: 0,
                    block_state: 1 << 4,
                },
                MultiBlockChangeRecord {
                    horizontal_pos: 1,
                    y: 0,
                    block_state: -5,
                },
            ],
        })
        .unwrap_err();
    assert_eq!(err, WorldError::InvalidBlockState(-5));
    assert_eq!(world.chunks.get(&(0, 0)).unwrap(), &chunk_before);
    // Chunk coordinate overflow.
    let err = world
        .apply(&ClientboundPacket::MultiBlockChange {
            chunk_x: i32::MAX,
            chunk_z: 0,
            records: vec![MultiBlockChangeRecord {
                horizontal_pos: 0,
                y: 0,
                block_state: 1 << 4,
            }],
        })
        .unwrap_err();
    assert_eq!(err, WorldError::CoordinateOutOfRange { field: "block x" });
    assert_eq!(world.chunks.get(&(0, 0)).unwrap(), &chunk_before);

    // Scoreboard/team enum bytes out of range.
    assert!(matches!(
        world.apply(&ClientboundPacket::ScoreboardObjective {
            name: "o".into(),
            display_name: String::new(),
            action: 9,
            render_type: String::new(),
        }),
        Err(WorldError::InvalidValue {
            field: "objective action",
            ..
        })
    ));
    assert!(world.scoreboard.objectives.is_empty());
    assert!(matches!(
        world.apply(&ClientboundPacket::DisplayScoreboard {
            position: 3,
            objective_name: "o".into(),
        }),
        Err(WorldError::InvalidValue {
            field: "display slot",
            ..
        })
    ));
    assert!(world.scoreboard.display_slots.is_empty());
    world
        .apply(&ClientboundPacket::ScoreboardObjective {
            name: "o".into(),
            display_name: "O".into(),
            action: 0,
            render_type: "integer".into(),
        })
        .unwrap();
    assert!(matches!(
        world.apply(&ClientboundPacket::UpdateScore {
            player_name: "a".into(),
            action: 2,
            objective_name: "o".into(),
            value: 1,
        }),
        Err(WorldError::InvalidValue {
            field: "score action",
            ..
        })
    ));
    assert_eq!(world.score_of("o", "a"), None);
    assert!(matches!(
        world.apply(&ClientboundPacket::Teams {
            name: "t".into(),
            mode: 9,
            display_name: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: String::new(),
            color: 0,
            players: vec![],
        }),
        Err(WorldError::InvalidValue {
            field: "team mode",
            ..
        })
    ));
    assert!(world.scoreboard.teams.is_empty());

    // Raw decode of a malformed Destroy Entities payload already fails in play.rs;
    // the tracker never sees a partial packet.
    assert!(ClientboundPacket::decode(0x13, &[0x7F, 0xFF]).is_err());
}
