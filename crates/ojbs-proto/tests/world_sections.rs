//! Paletted chunk-section decoder coverage for the world tracker.

use ojbs_proto::play::{
    ChunkColumn, ChunkData, ChunkSection, ClientboundPacket, MapChunkBulk,
};
use ojbs_proto::varint::BlockPos;
use ojbs_proto::world::{
    decode_paletted_section, SectionFormat, WorldConfig, WorldError, WorldState,
};

fn write_varint(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

/// Local block index used by the wire: x | z << 4 | y << 8.
fn idx(x: usize, y: usize, z: usize) -> usize {
    x | (z << 4) | (y << 8)
}

fn nibble_array(value_at: impl Fn(usize) -> u8) -> Vec<u8> {
    let mut out = vec![0u8; 2048];
    for index in 0..4096 {
        let value = value_at(index) & 0x0F;
        let byte = index >> 1;
        if index & 1 == 0 {
            out[byte] = (out[byte] & 0xF0) | value;
        } else {
            out[byte] = (out[byte] & 0x0F) | (value << 4);
        }
    }
    out
}

/// Build one paletted section payload. `entries.len()` must be 4096; for a
/// local palette entries are palette indices, for `bits == 13` they are direct
/// block-state values.
#[allow(clippy::too_many_arguments)]
fn palette_section(
    bits: u8,
    palette: &[u16],
    entries: &[u16],
    block_light: Option<&[u8]>,
    sky_light: Option<&[u8]>,
) -> Vec<u8> {
    assert_eq!(entries.len(), 4096);
    let mut out = Vec::new();
    out.push(bits);
    if bits <= 8 {
        write_varint(&mut out, palette.len() as u32);
        for &state in palette {
            write_varint(&mut out, u32::from(state));
        }
    }
    let bits_usize = usize::from(bits);
    let per_long = 64 / bits_usize;
    let words = (4096 + per_long - 1) / per_long;
    let mask = (1u64 << bits) - 1;
    for word_index in 0..words {
        let mut word = 0u64;
        for slot in 0..per_long {
            let entry_index = word_index * per_long + slot;
            if entry_index >= 4096 {
                break;
            }
            let value = u64::from(entries[entry_index]) & mask;
            word |= value << (slot * bits_usize);
        }
        out.extend_from_slice(&word.to_le_bytes());
    }
    let mut flags = 0u8;
    if block_light.is_some() {
        flags |= 0x01;
    }
    if sky_light.is_some() {
        flags |= 0x02;
    }
    out.push(flags);
    if let Some(light) = block_light {
        assert_eq!(light.len(), 2048);
        out.extend_from_slice(light);
    }
    if let Some(light) = sky_light {
        assert_eq!(light.len(), 2048);
        out.extend_from_slice(light);
    }
    out
}

fn chunk_packet(
    x: i32,
    z: i32,
    mask: u16,
    ground_up: bool,
    sections: &[Vec<u8>],
    biomes: Option<[u8; 256]>,
) -> ClientboundPacket {
    let mut data = Vec::new();
    for section in sections {
        data.extend_from_slice(section);
    }
    if let Some(biomes) = biomes {
        data.extend_from_slice(&biomes);
    }
    ClientboundPacket::ChunkData(ChunkData {
        x,
        z,
        ground_up,
        primary_bit_mask: mask,
        data,
    })
}

fn palette4_section(state_at: impl Fn(usize) -> u16) -> Vec<u8> {
    // Palette: 0 air, state 1 (id 1 meta 0), state 51 = (3 << 4) | 3.
    let palette = [0u16, 1 << 4, (3 << 4) | 3];
    let lookup = |entry: u16| match entry {
        0 => 0u16,
        16 => 1u16,
        51 => 2u16,
        _ => 0u16,
    };
    let entries: Vec<u16> = (0..4096).map(|i| lookup(state_at(i))).collect();
    palette_section(4, &palette, &entries, Some(&nibble_array(|i| ((i % 15) + 1) as u8)), Some(&nibble_array(|i| ((i / 7) % 15) as u8)))
}

#[test]
fn paletted_chunk_decodes_states_light_and_biomes_in_sparse_mode() {
    let mut world = WorldState::new();
    let mut biomes = [5u8; 256];
    biomes[0] = 9;
    biomes[1] = 9;
    let section = palette4_section(|index| match index {
        _ if index == idx(0, 0, 0) => (3 << 4) | 3,
        _ if index == idx(1, 0, 0) => 1 << 4,
        _ if index == idx(4, 2, 7) => (3 << 4) | 3,
        _ => 0,
    });
    world
        .apply(&chunk_packet(0, 0, 1, true, &[section], Some(biomes)))
        .unwrap();

    assert_eq!(world.loaded_chunks(), 1);
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.non_air_in_section(0), 3);
    assert_eq!(chunk.total_non_air(), 3);
    assert!(chunk.sparse_complete);
    // Default config keeps sparse storage only.
    assert!(chunk.full_sections.is_empty());
    assert_eq!(chunk.stored_blocks(), 0);
    assert_eq!(chunk.dominant_biome, Some(5));
    assert_eq!(chunk.biome_at(0, 0), Some(9));
    assert_eq!(chunk.biome_at(1, 0), Some(9));
    assert_eq!(chunk.biome_at(2, 0), Some(5));
    assert_eq!(chunk.biome_at(16, 0), None);

    // block_at resolves the 1.8.9 block state layout (id << 4) | meta.
    assert_eq!(world.block_at(0, 0, 0), Some((3 << 4) | 3));
    assert_eq!(world.block_at(1, 0, 0), Some(1 << 4));
    assert_eq!(world.block_at(4, 2, 7), Some((3 << 4) | 3));
    assert_eq!(world.block_at(2, 0, 0), Some(0));
    assert_eq!(world.block_at(0, 200, 0), Some(0));
    assert_eq!(world.block_at(0, 256, 0), None);
    assert_eq!(world.block_at(16, 0, 0), None);

    // Light nibbles: block light at index i is (i % 15) + 1, sky is ((i / 7) % 15).
    let target = idx(4, 2, 7);
    assert_eq!(
        world.block_light_at(4, 2, 7),
        Some(((target % 15) + 1) as u8)
    );
    assert_eq!(
        world.sky_light_at(4, 2, 7),
        Some(((target / 7) % 15) as u8)
    );
    assert_eq!(world.block_light_at(4, 20, 7), None); // section 1 is absent
}

#[test]
fn full_section_storage_tracks_arrays_and_block_changes() {
    let config = WorldConfig {
        store_full_sections: true,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config);
    let section = palette4_section(|index| {
        if index == idx(2, 1, 3) {
            (3 << 4) | 3
        } else if index == idx(1, 0, 0) {
            1 << 4
        } else {
            0
        }
    });
    world
        .apply(&chunk_packet(0, 0, 1, true, &[section], Some([4u8; 256])))
        .unwrap();
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.stored_blocks(), 4096);
    let data = chunk.section_data(0).unwrap();
    assert_eq!(data.bits_per_block, 4);
    assert_eq!(data.palette, vec![0, 1 << 4, (3 << 4) | 3]);
    assert_eq!(data.blocks.len(), 4096);
    assert_eq!(data.blocks[idx(2, 1, 3)], (3 << 4) | 3);
    assert_eq!(data.blocks[idx(5, 5, 5)], 0);
    assert_eq!(chunk.block_state_at_local(2, 1, 3), Some((3 << 4) | 3));
    assert_eq!(world.block_at(2, 1, 3), Some((3 << 4) | 3));
    assert_eq!(world.block_at(5, 5, 5), Some(0));

    // BlockChange patches both the full array and the sparse map/count.
    world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(2, 1, 3),
            block_state: (7 << 4) | 2,
        })
        .unwrap();
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.section_data(0).unwrap().blocks[idx(2, 1, 3)], (7 << 4) | 2);
    assert_eq!(world.block_at(2, 1, 3), Some((7 << 4) | 2));
    assert_eq!(chunk.non_air_in_section(0), 2);

    // Clearing to air updates the full array too.
    world
        .apply(&ClientboundPacket::BlockChange {
            position: BlockPos::new(2, 1, 3),
            block_state: 0,
        })
        .unwrap();
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.section_data(0).unwrap().blocks[idx(2, 1, 3)], 0);
    assert_eq!(world.block_at(2, 1, 3), Some(0));
    assert_eq!(chunk.non_air_in_section(0), 1);
}

#[test]
fn global_palette_section_reads_direct_thirteen_bit_values() {
    let mut entries = vec![0u16; 4096];
    entries[idx(0, 0, 0)] = 0x123;
    entries[idx(15, 15, 15)] = 0x7FF;
    entries[idx(3, 4, 5)] = 0x021;
    let section = palette_section(13, &[], &entries, None, None);
    let mut world = WorldState::new();
    world
        .apply(&chunk_packet(0, 0, 1, true, &[section], Some([1u8; 256])))
        .unwrap();
    assert_eq!(world.block_at(0, 0, 0), Some(0x123));
    assert_eq!(world.block_at(15, 15, 15), Some(0x7FF));
    assert_eq!(world.block_at(3, 4, 5), Some(0x021));
    assert_eq!(world.block_at(1, 1, 1), Some(0));
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.non_air_in_section(0), 3);
    assert_eq!(world.block_light_at(0, 0, 0), None);
    assert_eq!(world.sky_light_at(0, 0, 0), None);

    // The single-section decoder exposes the same global result.
    let rebuilt = palette_section(
        13,
        &[],
        &entries,
        None,
        None,
    );
    let (data, light) = decode_paletted_section(&rebuilt, true, &WorldConfig::default()).unwrap();
    assert_eq!(data.bits_per_block, 13);
    assert!(data.palette.is_empty());
    assert_eq!(data.blocks[idx(15, 15, 15)], 0x7FF);
    assert!(light.block_light.is_none());
    assert!(light.sky_light.is_none());
}

#[test]
fn multi_section_column_decodes_each_section_and_biomes() {
    let config = WorldConfig {
        store_full_sections: true,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config);
    let low = palette4_section(|index| if index == idx(0, 0, 0) { 1 << 4 } else { 0 });
    let mut high_entries = vec![0u16; 4096];
    high_entries[idx(8, 3, 9)] = 0x456;
    let high = palette_section(13, &[], &high_entries, Some(&nibble_array(|_| 7)), None);
    let mut biomes = [3u8; 256];
    for biome in biomes.iter_mut().take(64) {
        *biome = 12;
    }
    world
        .apply(&chunk_packet(
            2,
            -3,
            (1 << 0) | (1 << 4),
            true,
            &[low, high],
            Some(biomes),
        ))
        .unwrap();
    assert_eq!(world.loaded_chunks(), 1);
    let chunk = world.chunks.get(&(2, -3)).unwrap();
    assert_eq!(chunk.non_air_in_section(0), 1);
    assert_eq!(chunk.non_air_in_section(4), 1);
    assert_eq!(chunk.non_air_in_section(5), 0);
    assert_eq!(chunk.total_non_air(), 2);
    assert_eq!(chunk.stored_blocks(), 8192);
    assert_eq!(chunk.dominant_biome, Some(3));
    // World coordinates for chunk (2, -3), section 4: y = 64 + 3, local x 8, z 9.
    let wx = 2 * 16 + 8;
    let wz = -3 * 16 + 9;
    assert_eq!(world.block_at(wx, 64 + 3, wz), Some(0x456));
    assert_eq!(world.block_at(2 * 16, 0, -3 * 16), Some(1 << 4));
    assert_eq!(world.block_at(wx, 64 + 3 + 16, wz), Some(0));
    assert_eq!(world.block_light_at(wx, 64 + 3, wz), Some(7));
    assert_eq!(chunk.biome_at(8, 9), Some(3));
    assert_eq!(chunk.biome_at(0, 0), Some(12));
    assert_eq!(chunk.biome_at(15, 3), Some(12));

    // Partial (non-ground-up) update replaces section 0 and retains section 4.
    let replacement = palette4_section(|index| if index == idx(1, 1, 1) { 1 << 4 } else { 0 });
    world
        .apply(&chunk_packet(
            2,
            -3,
            1,
            false,
            &[replacement],
            None,
        ))
        .unwrap();
    let chunk = world.chunks.get(&(2, -3)).unwrap();
    assert_eq!(chunk.non_air_in_section(0), 1);
    assert_eq!(chunk.non_air_in_section(4), 1);
    assert_eq!(chunk.section_data(4).unwrap().blocks[idx(8, 3, 9)], 0x456);
    assert_eq!(chunk.section_data(0).unwrap().blocks[idx(1, 1, 1)], 1 << 4);
    assert_eq!(world.block_at(wx, 64 + 3, wz), Some(0x456));
    assert_eq!(world.block_at(2 * 16 + 1, 1, -3 * 16 + 1), Some(1 << 4));
    assert_eq!(chunk.biomes.unwrap()[0], 12);
}

#[test]
fn hostile_truncated_and_out_of_range_data_fails_closed() {
    let mut world = WorldState::new();
    world
        .apply(&chunk_packet(
            0,
            0,
            1,
            true,
            &[palette4_section(|index| if index == idx(0, 0, 0) { 1 << 4 } else { 0 })],
            Some([1u8; 256]),
        ))
        .unwrap();
    assert_eq!(world.loaded_chunks(), 1);

    let valid = palette4_section(|index| if index == idx(0, 0, 0) { 1 << 4 } else { 0 });
    // Truncate progressively: every short payload must fail without touching state.
    for cut in [1usize, 2, 5, 16, valid.len() - 1] {
        let truncated = valid[..cut].to_vec();
        let err = world
            .apply(&chunk_packet(1, 0, 1, true, &[truncated], Some([1u8; 256])))
            .unwrap_err();
        assert!(matches!(err, WorldError::Chunk(_)), "cut {cut}: {err:?}");
        assert_eq!(world.loaded_chunks(), 1);
    }

    // Palette index past the palette length is refused.
    let bad_entries: Vec<u16> = (0..4096).map(|_| 2u16).collect();
    let bad = palette_section(4, &[0u16, 1 << 4], &bad_entries, None, None);
    let err = world
        .apply(&chunk_packet(1, 0, 1, true, &[bad], Some([1u8; 256])))
        .unwrap_err();
    assert_eq!(
        err,
        WorldError::PaletteIndexOutOfRange { index: 2, len: 2 }
    );
    assert_eq!(world.loaded_chunks(), 1);

    // Unsupported bits-per-block and truncated sections are refused.
    let err = decode_paletted_section(&[9u8; 4160], true, &WorldConfig::default()).unwrap_err();
    assert!(matches!(err, WorldError::InvalidValue { field: "bits per block", .. }));
    let err = decode_paletted_section(&[13u8, 0x04], true, &WorldConfig::default()).unwrap_err();
    assert!(matches!(err, WorldError::Chunk(_)));

    // The original column is still intact.
    assert_eq!(world.block_at(0, 0, 0), Some(1 << 4));
}

#[test]
fn palette_light_and_stored_block_caps_are_enforced() {
    let mut entries = vec![0u16; 4096];
    entries[idx(0, 0, 0)] = 1 << 4;
    let palette = [0u16, 1 << 4];

    // Oversize palette: three entries with a two-entry cap.
    let oversize = palette_section(
        4,
        &[0u16, 1 << 4, (2 << 4) | 1],
        &entries,
        None,
        None,
    );
    let config = WorldConfig {
        max_palette_entries: 2,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config);
    let err = world
        .apply(&chunk_packet(0, 0, 1, true, &[oversize], Some([1u8; 256])))
        .unwrap_err();
    assert_eq!(err, WorldError::PaletteCap { len: 3, max: 2 });
    assert_eq!(world.loaded_chunks(), 0);

    // Light array byte cap: block + sky = 4096 bytes against a 2048 cap.
    let lit = palette_section(
        4,
        &palette,
        &entries,
        Some(&nibble_array(|_| 3)),
        Some(&nibble_array(|_| 9)),
    );
    let config = WorldConfig {
        max_light_bytes_per_chunk: 2048,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config);
    let err = world
        .apply(&chunk_packet(0, 0, 1, true, &[lit], Some([1u8; 256])))
        .unwrap_err();
    assert_eq!(err, WorldError::LightCap { bytes: 4096, max: 2048 });
    assert_eq!(world.loaded_chunks(), 0);

    // Stored block cap: one full section fits, a second column does not.
    let section = palette_section(4, &palette, &entries, None, None);
    let config = WorldConfig {
        store_full_sections: true,
        max_stored_blocks: 4096,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config);
    world
        .apply(&chunk_packet(0, 0, 1, true, &[section.clone()], Some([1u8; 256])))
        .unwrap();
    assert_eq!(world.chunks.get(&(0, 0)).unwrap().stored_blocks(), 4096);
    let err = world
        .apply(&chunk_packet(1, 0, 1, true, &[section], Some([1u8; 256])))
        .unwrap_err();
    assert_eq!(err, WorldError::StoredBlockCap { max: 4096 });
    assert_eq!(world.loaded_chunks(), 1);
    assert!(world.chunks.get(&(1, 0)).is_none());
}

#[test]
fn explicit_palette_format_rejects_legacy_payload_and_legacy_bulk_stays_full() {
    // An explicit Palette format does not fall back to legacy fixed arrays.
    let config = WorldConfig {
        section_format: SectionFormat::Palette,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config);
    let legacy = legacy_column(0, 0, 1, true);
    let packet = ClientboundPacket::ChunkData(ChunkData::from_column(&legacy, true).unwrap());
    assert!(world.apply(&packet).is_err());
    assert_eq!(world.loaded_chunks(), 0);

    // Map Chunk Bulk columns are parsed legacy 1.8.9 and still fill full storage.
    let config = WorldConfig {
        store_full_sections: true,
        ..WorldConfig::default()
    };
    let mut world = WorldState::with_config(config);
    world
        .apply(&ClientboundPacket::MapChunkBulk(MapChunkBulk {
            sky_light_sent: false,
            columns: vec![
                legacy_column(0, 0, 1, true),
                legacy_column(1, 0, 2, true),
            ],
        }))
        .unwrap();
    assert_eq!(world.loaded_chunks(), 2);
    // Section 0: block id 3, meta 5 at local (2, 1, 4) -> (3 << 4) | 5.
    let state = (3 << 4) | 5;
    assert_eq!(world.block_at(2, 1, 4), Some(state));
    assert_eq!(world.block_at(16 + 2, 1, 4), Some((4 << 4) | 1));
    assert_eq!(world.block_at(0, 0, 0), Some(0));
    let chunk = world.chunks.get(&(0, 0)).unwrap();
    assert_eq!(chunk.section_data(0).unwrap().blocks[idx(2, 1, 4)], state);
    assert_eq!(chunk.stored_blocks(), 4096);
    assert_eq!(chunk.block_light_at(2, 1, 4), Some(3));
}

fn legacy_column(x: i32, z: i32, variant: u16, sky_light: bool) -> ChunkColumn {
    let mut blocks = vec![0u16; 4096];
    let mut metadata = vec![0u8; 2048];
    let (id, meta) = if variant == 1 { (3u16, 5u8) } else { (4u16, 1u8) };
    let index = idx(2, 1, 4);
    blocks[index] = id;
    // idx(2, 1, 4) = 322 is even, so its metadata nibble is the low nibble.
    metadata[index >> 1] = meta;
    let section = ChunkSection {
        blocks,
        metadata,
        block_light: vec![0x33u8; 2048],
        sky_light: if sky_light { Some(vec![0u8; 2048]) } else { None },
    };
    ChunkColumn {
        x,
        z,
        primary_bit_mask: 1,
        ground_up: true,
        sections: vec![(0, section)],
        biomes: Some([6u8; 256]),
    }
}
