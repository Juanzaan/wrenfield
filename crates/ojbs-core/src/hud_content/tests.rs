use std::collections::HashSet;

use super::*;

fn render(element: ElementId, data: &HudData) -> Vec<String> {
    format(element, data)
        .unwrap_or_else(|| panic!("{element} should have content"))
        .plain_lines()
}

fn assert_none(element: ElementId, data: &HudData) {
    assert!(format(element, data).is_none(), "{element} should be empty");
}

fn rows_of(content: HudContent) -> Rows {
    match content {
        HudContent::Rows(rows) => rows,
        other => panic!("expected rows, got {other:?}"),
    }
}

#[test]
fn fps_formats_match_lunar() {
    let normal = HudData {
        fps: Some(FpsData {
            fps: 60,
            show_text: true,
            reverse_order: false,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Fps, &normal), ["60 FPS"]);

    let reverse = HudData {
        fps: Some(FpsData {
            fps: 60,
            show_text: true,
            reverse_order: true,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Fps, &reverse), ["FPS: 60"]);

    let plain = HudData {
        fps: Some(FpsData {
            fps: 60,
            show_text: false,
            reverse_order: false,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Fps, &plain), ["60"]);
    assert_none(ElementId::Fps, &HudData::default());
}

#[test]
fn cps_formats_match_lunar() {
    let left_only = HudData {
        cps: Some(CpsData::new(3, 5)),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Cps, &left_only), ["3 CPS"]);

    let both = HudData {
        cps: Some(CpsData {
            right_click: true,
            ..CpsData::new(3, 5)
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Cps, &both), ["3  5 CPS"]);

    let reversed = HudData {
        cps: Some(CpsData {
            right_click: true,
            reverse_text: true,
            ..CpsData::new(3, 5)
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Cps, &reversed), ["CPS 3  5"]);

    let bare = HudData {
        cps: Some(CpsData {
            right_click: true,
            show_text: false,
            ..CpsData::new(3, 5)
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Cps, &bare), ["3  5"]);
}

#[test]
fn coordinates_vertical_and_horizontal() {
    let coords = CoordsData {
        x: 500.25,
        y: 62.0,
        z: 250.9,
        chunks: Some((92, 4269)),
        biome: Some("Plains".into()),
        yaw: Some(180.0),
        decimal_places: 2,
        show_decimals: true,
        show_chunks: true,
        show_biome: true,
        ..CoordsData::default()
    };
    let data = HudData {
        coords: Some(coords.clone()),
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::Coordinates, &data),
        [
            "X: 500.25",
            "Y: 62.00",
            "Z: 250.90 -",
            "C: 92/4269",
            "Biome: Plains",
            "N"
        ]
    );

    let horizontal = HudData {
        coords: Some(CoordsData {
            horizontal: true,
            ..coords.clone()
        }),
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::Coordinates, &horizontal),
        ["X: 500.25, Y: 62.00, Z: 250.90 (-), C: 92/4269 N"]
    );

    let unbacked = HudData {
        coords: Some(CoordsData {
            horizontal: true,
            background: false,
            ..coords
        }),
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::Coordinates, &unbacked),
        ["(X: 500.25, Y: 62.00, Z: 250.90 (-), C: 92/4269) N"]
    );
}

#[test]
fn coordinates_truncate_without_decimals() {
    let data = HudData {
        coords: Some(CoordsData {
            x: -1.9,
            y: 62.9,
            z: 0.5,
            yaw: Some(0.0),
            ..CoordsData::default()
        }),
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::Coordinates, &data),
        ["X: -1", "Y: 62", "Z: 0 +", "S"]
    );
}

#[test]
fn coordinates_direction_affects_x_and_z() {
    let data = HudData {
        coords: Some(CoordsData {
            x: 10.0,
            y: 64.0,
            z: 10.0,
            yaw: Some(-90.0), // east
            horizontal: true,
            ..CoordsData::default()
        }),
        ..HudData::default()
    };
    let text = render(ElementId::Coordinates, &data).remove(0);
    assert_eq!(text, "X: 10 (+), Y: 64, Z: 10 E");
}

#[test]
fn cardinal_direction_matches_lunar_sectors() {
    assert_eq!(cardinal_direction(180.0), "N");
    assert_eq!(cardinal_direction(0.0), "S");
    assert_eq!(cardinal_direction(-90.0), "E");
    assert_eq!(cardinal_direction(90.0), "W");
    assert_eq!(cardinal_direction(45.0), "SW");
    assert_eq!(cardinal_direction(-135.0), "NE");
    assert_eq!(cardinal_direction(540.0), "N"); // wrapped
}

#[test]
fn ping_text_and_bars() {
    let plain = PingData {
        ping: 123,
        brackets: true,
        background: false,
        ..PingData::default()
    };
    let data = HudData {
        ping: Some(plain),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Ping, &data), ["[123 ms]"]);

    let prefixed = HudData {
        ping: Some(PingData {
            prefix: Some(PING_PREFIX.into()),
            ..data.ping.clone().unwrap()
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Ping, &prefixed), ["[Ping: 123 ms]"]);

    let backed = HudData {
        ping: Some(PingData {
            background: true,
            ..data.ping.clone().unwrap()
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Ping, &backed), ["123 ms"]);

    let unknown = HudData {
        ping: Some(PingData {
            ping: -1,
            ..data.ping.clone().unwrap()
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Ping, &unknown), ["[... ms]"]);

    assert_eq!(ping_bars(-1), 0);
    assert_eq!(ping_bars(149), 5);
    assert_eq!(ping_bars(150), 4);
    assert_eq!(ping_bars(299), 4);
    assert_eq!(ping_bars(300), 3);
    assert_eq!(ping_bars(599), 3);
    assert_eq!(ping_bars(600), 2);
    assert_eq!(ping_bars(999), 2);
    assert_eq!(ping_bars(1000), 1);

    assert_eq!(ping_tier(-1), 0);
    assert_eq!(ping_tier(64), 1);
    assert_eq!(ping_tier(65), 2);
    assert_eq!(ping_tier(120), 3);
    assert_eq!(ping_tier(250), 4);
}

#[test]
fn potion_effects_format_name_level_and_duration() {
    let mut effect = PotionEffect::new("Speed", 1, 3000.0);
    effect.max_duration_ticks = 4000.0;
    effect.show_exact_duration = true;
    let data = HudData {
        potions: vec![effect],
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::PotionEffects, &data),
        ["Speed II", "2m 30s"]
    );

    let content = format(ElementId::PotionEffects, &data).unwrap();
    let bars: Vec<f32> = match content {
        HudContent::Composite(blocks) => blocks
            .into_iter()
            .filter_map(|block| match block {
                HudContent::Bar(bar) => Some(bar.fraction),
                _ => None,
            })
            .collect(),
        other => panic!("expected composite, got {other:?}"),
    };
    assert_eq!(bars, [0.75]);
}

#[test]
fn potion_duration_styles() {
    let vanilla = PotionEffect::new("Speed", 0, 1300.0); // 65 s
    let data = HudData {
        potions: vec![vanilla],
        ..HudData::default()
    };
    assert_eq!(render(ElementId::PotionEffects, &data), ["Speed ", "1:05"]);

    let long = PotionEffect::new("Speed", 0, 144_001.0);
    let data = HudData {
        potions: vec![long],
        ..HudData::default()
    };
    assert_eq!(render(ElementId::PotionEffects, &data).last().unwrap(), "**:**");

    let mut infinite = PotionEffect::new("Speed", 0, 100.0);
    infinite.infinite = true;
    infinite.show_exact_duration = true;
    let data = HudData {
        potions: vec![infinite],
        ..HudData::default()
    };
    assert_eq!(render(ElementId::PotionEffects, &data).last().unwrap(), "**:**");

    assert_none(ElementId::PotionEffects, &HudData::default());
}

#[test]
fn roman_levels_match_lunar() {
    let levels = [
        (0, ""),
        (1, "II"),
        (2, "III"),
        (3, "IV"),
        (4, "V"),
        (5, "VI"),
        (6, "VII"),
        (7, "VIII"),
        (8, "IX"),
        (9, "X"),
        (10, "11"),
        (20, "21"),
    ];
    for (amplifier, want) in levels {
        assert_eq!(roman_level(amplifier), want, "amplifier {amplifier}");
    }
}

#[test]
fn armour_durability_modes() {
    let full = ArmourItem {
        slot: ArmourSlot::Helmet,
        name: "Diamond Helmet".into(),
        remaining: 364,
        max: 364,
        text_mode: ArmourTextMode::Value,
        show_max: true,
        show_name_text: true,
    };
    let data = HudData {
        armour: vec![full],
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::ArmourStatus, &data),
        ["Diamond Helmet", "364/364"]
    );

    let half = ArmourItem {
        remaining: 50,
        max: 100,
        text_mode: ArmourTextMode::Percent,
        show_name_text: false,
        ..ArmourItem::default()
    };
    let data = HudData {
        armour: vec![half],
        ..HudData::default()
    };
    assert_eq!(render(ElementId::ArmourStatus, &data), ["50%"]);

    let undamageable = ArmourItem {
        max: 0,
        show_name_text: true,
        name: "Stick".into(),
        ..ArmourItem::default()
    };
    let data = HudData {
        armour: vec![undamageable],
        ..HudData::default()
    };
    assert_eq!(render(ElementId::ArmourStatus, &data), ["Stick"]);

    assert_none(ElementId::ArmourStatus, &HudData::default());
}

#[test]
fn scoreboard_caps_rows_and_keeps_pieces_separate() {
    let rows: Vec<ScoreRow> = (0..20)
        .map(|i| ScoreRow {
            name: format!("r{i}"),
            score: i,
        })
        .collect();
    let data = HudData {
        scoreboard: Some(ScoreboardData {
            title: "Test".into(),
            rows,
            show_numbers: true,
        }),
        ..HudData::default()
    };
    let rows = rows_of(format(ElementId::Scoreboard, &data).unwrap());
    assert_eq!(rows.title.as_ref().unwrap().text(), "Test");
    assert_eq!(rows.rows.len(), MAX_SCOREBOARD_ROWS);
    assert_eq!(rows.rows[0][0].label, "r5");
    assert_eq!(rows.rows[0][1].value, "5");
    assert_eq!(rows.rows[14][0].label, "r19");

    let hidden = HudData {
        scoreboard: Some(ScoreboardData {
            title: String::new(),
            rows: vec![
                ScoreRow {
                    name: "#hidden".into(),
                    score: 1,
                },
                ScoreRow {
                    name: "shown".into(),
                    score: 2,
                },
            ],
            show_numbers: false,
        }),
        ..HudData::default()
    };
    let rows = rows_of(format(ElementId::Scoreboard, &hidden).unwrap());
    assert_eq!(rows.rows.len(), 1);
    assert_eq!(rows.rows[0][0].label, "shown");

    assert_none(ElementId::Scoreboard, &HudData::default());
}

#[test]
fn clock_formats_match_lunar() {
    let twelve = HudData {
        clock: Some(ClockData {
            hour: 9,
            minute: 45,
            military_time: false,
            show_am_pm: true,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Clock, &twelve), ["9:45 AM"]);

    let military = HudData {
        clock: Some(ClockData {
            military_time: true,
            ..twelve.clock.unwrap()
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Clock, &military), ["09:45"]);

    let no_ampm = HudData {
        clock: Some(ClockData {
            hour: 21,
            minute: 5,
            military_time: false,
            show_am_pm: false,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Clock, &no_ampm), ["9:05"]);

    let midnight = HudData {
        clock: Some(ClockData {
            hour: 0,
            minute: 0,
            military_time: false,
            show_am_pm: true,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Clock, &midnight), ["12:00 AM"]);
}

#[test]
fn memory_modes() {
    let base = MemoryData {
        used_bytes: 512 * 1_048_576,
        max_bytes: 1024 * 1_048_576,
        mode: MemoryMode::Percentage,
    };
    let data = HudData {
        memory: Some(base),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Memory, &data), ["Mem: 50%"]);

    let megabytes = HudData {
        memory: Some(MemoryData {
            mode: MemoryMode::Megabytes,
            ..base
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Memory, &megabytes), ["Mem: 512/1024 MB"]);

    let gigabytes = HudData {
        memory: Some(MemoryData {
            mode: MemoryMode::Gigabytes,
            ..base
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Memory, &gigabytes), ["Mem: 0.50/1.00 GB"]);
}

#[test]
fn day_counter_pluralises() {
    let one = HudData {
        day: Some(DayData { day: 1 }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::DayCounter, &one), ["1 Day"]);

    let many = HudData {
        day: Some(DayData { day: 21 }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::DayCounter, &many), ["21 Days"]);

    let zero = HudData {
        day: Some(DayData { day: 0 }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::DayCounter, &zero), ["0 Days"]);
}

#[test]
fn potion_counter_pluralises() {
    let soups = HudData {
        potion_count: Some(PotionCountData {
            count: 1,
            soup: true,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::PotionCounter, &soups), ["1 soup"]);

    let pots = HudData {
        potion_count: Some(PotionCountData {
            count: 2,
            soup: false,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::PotionCounter, &pots), ["2 pots"]);
}

#[test]
fn playtime_formats_match_lunar() {
    let ms = 3_723_456; // 1h 2m 3s 456ms
    let expected = [
        (PlaytimeFormat::Default, "1:02:03"),
        (PlaytimeFormat::Compact1, "1:02"),
        (PlaytimeFormat::Compact2, "1:02:03.456"),
        (PlaytimeFormat::Compact3, "1:02:03:456"),
        (PlaytimeFormat::Spread1, "1 : 02 : 03"),
        (PlaytimeFormat::Spread2, "1 : 02"),
        (PlaytimeFormat::Spread3, "1 : 02 : 03 . 456"),
        (PlaytimeFormat::Spread4, "1 : 02 : 03 : 456"),
        (PlaytimeFormat::Easy1, "1h 02m"),
        (PlaytimeFormat::Easy2, "1h 02m 03s"),
        (PlaytimeFormat::Easy3, "1h 02m 03s 456ms"),
        (PlaytimeFormat::Stopwatch, "3723.456s"),
        (PlaytimeFormat::Milliseconds, "3723456ms"),
    ];
    for (format, want) in expected {
        assert_eq!(format.format(ms), want, "{format:?}");
    }
    // Lunar's hour field is `% 24`.
    assert_eq!(
        PlaytimeFormat::Default.format(25 * 3_600_000),
        "1:00:00"
    );
}

#[test]
fn momentum_rounds_like_lunar() {
    let data = HudData {
        velocity: Some(VelocityData {
            speed: 12.345,
            rounding: VelocityRounding::Decimal1,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Momentum, &data), ["12.3 m/s"]);

    let nearest = HudData {
        velocity: Some(VelocityData {
            speed: 12.6,
            rounding: VelocityRounding::Nearest,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Momentum, &nearest), ["13 m/s"]);

    assert_eq!(decimal_format(1.0, 1), "1");
    assert_eq!(decimal_format(12.0, 2), "12");
    assert_eq!(decimal_format(0.5, 2), "0.5");
    assert_eq!(decimal_format(1.2344, 3), "1.234");
}

#[test]
fn reach_formats_both_orders() {
    let normal = HudData {
        reach: Some(ReachData {
            distance: 3.5,
            reverse_order: false,
            hide_zero: false,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::ReachDisplay, &normal), ["3.5 blocks"]);

    let reverse = HudData {
        reach: Some(ReachData {
            distance: 3.5,
            reverse_order: true,
            hide_zero: false,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::ReachDisplay, &reverse), ["Blocks: 3.5"]);

    let hidden = HudData {
        reach: Some(ReachData {
            distance: 0.0,
            reverse_order: false,
            hide_zero: true,
        }),
        ..HudData::default()
    };
    assert_none(ElementId::ReachDisplay, &hidden);
}

#[test]
fn combo_formats_zero_and_count() {
    let hit = HudData {
        combo: Some(ComboData { combo: 3 }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Combo, &hit), ["3 Combo"]);

    let none = HudData {
        combo: Some(ComboData { combo: 0 }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::Combo, &none), ["No Combo"]);
}

#[test]
fn server_address_brackets_and_empty() {
    let plain = HudData {
        server_address: Some(ServerAddressData {
            address: "play.example.com".into(),
            brackets: false,
            show_icon: false,
        }),
        ..HudData::default()
    };
    assert_eq!(render(ElementId::ServerAddress, &plain), ["play.example.com"]);

    let bracketed = HudData {
        server_address: Some(ServerAddressData {
            brackets: true,
            ..plain.server_address.clone().unwrap()
        }),
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::ServerAddress, &bracketed),
        ["[play.example.com]"]
    );

    let empty = HudData {
        server_address: Some(ServerAddressData::default()),
        ..HudData::default()
    };
    assert_none(ElementId::ServerAddress, &empty);
}

#[test]
fn keystrokes_emit_key_icons() {
    let data = HudData {
        keystrokes: Some(KeystrokesData {
            keys: vec![
                KeyState {
                    key: KeyLabel::W,
                    pressed: true,
                },
                KeyState {
                    key: KeyLabel::A,
                    pressed: false,
                },
            ],
        }),
        ..HudData::default()
    };
    match format(ElementId::Keystrokes, &data).unwrap() {
        HudContent::Composite(blocks) => {
            assert_eq!(blocks.len(), 2);
            assert_eq!(
                blocks[0],
                HudContent::Icon(Icon::new(IconKind::Key {
                    key: KeyLabel::W,
                    pressed: true
                }))
            );
            assert_eq!(
                blocks[1],
                HudContent::Icon(Icon::new(IconKind::Key {
                    key: KeyLabel::A,
                    pressed: false
                }))
            );
        }
        other => panic!("expected composite, got {other:?}"),
    }

    let many = HudData {
        keystrokes: Some(KeystrokesData {
            keys: (0..20)
                .map(|_| KeyState {
                    key: KeyLabel::Space,
                    pressed: false,
                })
                .collect(),
        }),
        ..HudData::default()
    };
    match format(ElementId::Keystrokes, &many).unwrap() {
        HudContent::Composite(blocks) => assert_eq!(blocks.len(), MAX_KEYSTROKES),
        other => panic!("expected composite, got {other:?}"),
    }
}

#[test]
fn team_view_names_and_distances() {
    let data = HudData {
        team: vec![
            TeamMember {
                name: "Alex".into(),
                distance_m: None,
            },
            TeamMember {
                name: String::new(),
                distance_m: Some(42.9),
            },
        ],
        ..HudData::default()
    };
    assert_eq!(render(ElementId::TeamView, &data), ["Alex", "(42m)"]);

    let many = HudData {
        team: (0..200)
            .map(|_| TeamMember {
                name: "Alex".into(),
                distance_m: None,
            })
            .collect(),
        ..HudData::default()
    };
    assert_eq!(
        render(ElementId::TeamView, &many).len(),
        MAX_TEAM_MARKERS
    );

    assert_none(ElementId::TeamView, &HudData::default());
}

#[test]
fn unreachable_elements_stay_none() {
    let data = HudData {
        chat: vec![ChatMessage {
            text: "hello".into(),
            timestamp: Some("9:45 AM".into()),
        }],
        fov: Some(70.0),
        ..HudData::default()
    };
    assert_none(ElementId::Chat, &data);
    assert_none(ElementId::Fov, &data);
}

#[test]
fn every_element_without_data_is_none() {
    let data = HudData::default();
    for element in ElementId::ALL {
        assert_none(element, &data);
    }
}

#[test]
fn spec_table_covers_every_element_once() {
    let mut ids = HashSet::new();
    let mut lunar_ids = HashSet::new();
    for element in ElementId::ALL {
        let spec = spec(element);
        assert_eq!(spec.id, element);
        assert_eq!(spec, element.spec());
        assert!(!spec.source.is_empty(), "{element}");
        assert!(ids.insert(element.as_str()), "duplicate {element}");
        assert!(lunar_ids.insert(element.lunar_id()), "duplicate {element}");
        assert_eq!(element.to_string(), element.as_str());
    }
    assert_eq!(ids.len(), ElementId::ALL.len());
    assert_eq!(SPECS.len(), ElementId::ALL.len());
    for (spec, element) in SPECS.iter().zip(ElementId::ALL) {
        assert_eq!(spec.id, element);
    }
    assert_eq!(ContentStatus::Recovered.as_str(), "recovered");
    assert_eq!(ContentStatus::Partial.as_str(), "partial");
    assert_eq!(ContentStatus::Unreachable.as_str(), "unreachable");
}

#[test]
fn text_line_concatenates_in_order() {
    let line = TextLine::labelled("X: ", "500")
        .with_suffix(", ")
        .with_colour(ColourRole::Value);
    assert_eq!(line.text(), "X: 500, ");
    assert_eq!(line.colour, ColourRole::Value);
    assert_eq!(TextLine::new("plain").text(), "plain");
}

#[test]
fn bar_clamps_fraction() {
    assert_eq!(Bar::new(2.0, ColourRole::Potion).fraction, 1.0);
    assert_eq!(Bar::new(-1.0, ColourRole::Potion).fraction, 0.0);
    assert_eq!(Bar::new(f32::NAN, ColourRole::Potion).fraction, 0.0);
    assert_eq!(Bar::new(0.25, ColourRole::Potion).fraction, 0.25);
}
