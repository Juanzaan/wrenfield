//! Pure formatting for Route A appearance data surfaced in the in-game helper.
//!
//! The background appearance worker derives an [`AppearanceDisplay`] from the resolved
//! [`AppearanceSnapshot`] after every refresh and on flush/stop; the render thread reads it
//! and pushes `hud_line` / `panel_text` to `OjbsHelper` through `Boot.setHudCosmetics` /
//! `Boot.setCosmeticsPanel`. Everything here is pure (no JNI, no I/O) and unit-tested.
//!
//! Display strings use ASCII separators (` - `, ` +N`) because Minecraft 1.8.9's default
//! font renderer has no em dash glyph (it would draw as a missing-glyph box in-game).

use ojbs_core::cosmetics::{normalize_uuid, AppearanceSnapshot, ResolvedCosmetic, ResolvedUser};

/// Maximum cosmetic names listed on the HUD line before collapsing into `+N`.
pub const MAX_HUD_NAMES: usize = 3;
/// Soft cap on the HUD line length in Unicode scalar values.
pub const MAX_HUD_CHARS: usize = 48;
/// Maximum lines in the Cosmetics panel text, including a trailing `... (+N more)` line.
pub const MAX_PANEL_LINES: usize = 14;
/// Maximum characters per panel line (the Java screen additionally clips by pixel width).
pub const MAX_PANEL_LINE_CHARS: usize = 96;

const HUD_PREFIX: &str = "Cosmetics: ";
const NO_PROFILE: &str = "no Lunar profile";

/// Display strings derived from the latest appearance snapshot plus the revision counter the
/// render thread uses to notice a change. Default is "nothing to show yet" (revision 0).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppearanceDisplay {
    pub revision: u64,
    pub hud_line: String,
    pub panel_text: String,
}

/// Shared between the tick hook (writes `self_uuid`), the appearance worker (writes `display`
/// after each refresh/stop) and the render thread (reads `display`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppearanceDisplayState {
    pub self_uuid: Option<String>,
    pub display: AppearanceDisplay,
}

/// Replace control characters with spaces and trim; `max_chars` bounds the result.
fn clean_field(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    for ch in raw.chars() {
        if count >= max_chars {
            break;
        }
        out.push(if ch.is_control() { ' ' } else { ch });
        count += 1;
    }
    out.trim().to_string()
}

/// Shorten `s` to at most `max_chars` scalar values, appending `...` when truncated.
fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 3 {
        return ".".repeat(max_chars);
    }
    let mut out: String = s.chars().take(max_chars - 3).collect();
    out.push_str("...");
    out
}

fn cosmetic_name(c: &ResolvedCosmetic) -> String {
    for candidate in [
        c.name.trim(),
        c.catalog.as_ref().map(|e| e.name.trim()).unwrap_or(""),
    ] {
        let cleaned = clean_field(candidate, 48);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    format!("#{}", c.id)
}

fn cosmetic_category(c: &ResolvedCosmetic) -> String {
    for candidate in [
        c.category.trim(),
        c.catalog.as_ref().map(|e| e.category.trim()).unwrap_or(""),
    ] {
        let cleaned = clean_field(candidate, 24);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    "unknown".to_string()
}

fn cosmetic_kind(c: &ResolvedCosmetic) -> &'static str {
    c.catalog
        .as_ref()
        .map(|e| e.resource_kind())
        .unwrap_or("unknown")
}

fn user_label(user: &ResolvedUser) -> String {
    let name = clean_field(&user.username, 32);
    if !name.is_empty() {
        return name;
    }
    let short: String = user.uuid.trim().chars().take(8).collect();
    if short.is_empty() {
        "?".to_string()
    } else {
        short
    }
}

/// `Cosmetics: Name1, Name2, Name3 +N` from a name list; empty when there are no names.
/// Names are sanitised (control characters to spaces, trimmed) before joining.
pub fn format_hud_names(names: &[String]) -> String {
    let cleaned: Vec<String> = names
        .iter()
        .map(|n| clean_field(n, 48))
        .filter(|n| !n.is_empty())
        .collect();
    let names = &cleaned;
    let total = names.len();
    if total == 0 {
        return String::new();
    }
    let max_names = total.min(MAX_HUD_NAMES);
    // Prefer fewer names over truncating one mid-word: drop from the end into `+N` until the
    // candidate fits the soft cap.
    for k in (1..=max_names).rev() {
        let more = total - k;
        let suffix = if more > 0 {
            format!(" +{more}")
        } else {
            String::new()
        };
        let candidate = format!("{HUD_PREFIX}{}{suffix}", names[..k].join(", "));
        if candidate.chars().count() <= MAX_HUD_CHARS {
            return candidate;
        }
    }
    // Even one name overflows: truncate the first name and keep the `+N` suffix.
    let more = total - 1;
    let suffix = if more > 0 {
        format!(" +{more}")
    } else {
        String::new()
    };
    let suffix_len = suffix.chars().count();
    let budget = MAX_HUD_CHARS.saturating_sub(HUD_PREFIX.chars().count() + suffix_len);
    let first = truncate_chars(&names[0], budget);
    format!("{HUD_PREFIX}{first}{suffix}")
}

/// HUD line for the local player's resolved equipped cosmetics. Empty when there is no
/// snapshot, the local player is unknown/negative-cached, or they have 0 equipped cosmetics.
pub fn format_hud_line(snapshot: Option<&AppearanceSnapshot>, self_uuid: Option<&str>) -> String {
    let (Some(snapshot), Some(uuid)) = (snapshot, self_uuid) else {
        return String::new();
    };
    let Some(key) = normalize_uuid(uuid) else {
        return String::new();
    };
    let Some(user) = snapshot.users.get(&key) else {
        return String::new();
    };
    if !user.has_profile || user.cosmetics.is_empty() {
        return String::new();
    }
    let names: Vec<String> = user.cosmetics.iter().map(cosmetic_name).collect();
    format_hud_names(&names)
}

fn cosmetic_panel_line(c: &ResolvedCosmetic) -> String {
    let asset = if c.local_asset.is_some() {
        "ok"
    } else {
        "missing"
    };
    format!(
        "  #{} {} [{}] {} asset={}",
        c.id,
        cosmetic_name(c),
        cosmetic_category(c),
        cosmetic_kind(c),
        asset
    )
}

/// Keep at most `max_lines` lines, replacing the tail with `... (+N more)` where `N` is the
/// number of dropped lines (the marker itself occupies one of the `max_lines` slots).
fn cap_panel_lines(lines: &[String], max_lines: usize) -> String {
    if max_lines == 0 {
        return String::new();
    }
    if lines.len() <= max_lines {
        return lines.join("\n");
    }
    let keep = max_lines - 1;
    let hidden = lines.len() - keep;
    let mut out: Vec<String> = lines[..keep].to_vec();
    out.push(format!("... (+{hidden} more)"));
    out.join("\n")
}

/// Multi-line panel text for the Cosmetics mod-menu tab:
///
/// ```text
/// SelfPlayer (you) - 2 equipped
///   #10022 Viper Timberline [cloak] image asset=ok
///   #10021 Judelow Ears [hat] geckolib asset=missing
/// NearbyOne - 3 equipped
/// 00000000 - no Lunar profile
/// ```
///
/// Profile users come first (sorted case-insensitively by display name), then negative-cache
/// users (sorted by short UUID; the snapshot carries no username for them). Capped at
/// [`MAX_PANEL_LINES`] lines with a trailing `... (+N more)`. Empty when there is no snapshot
/// or the snapshot has no users.
pub fn format_panel_text(snapshot: Option<&AppearanceSnapshot>, self_uuid: Option<&str>) -> String {
    let Some(snapshot) = snapshot else {
        return String::new();
    };
    if snapshot.users.is_empty() {
        return String::new();
    }
    let self_key = self_uuid.and_then(normalize_uuid);
    let mut lines: Vec<String> = Vec::new();
    if let Some(key) = self_key.as_deref() {
        if let Some(user) = snapshot.users.get(key) {
            let label = user_label(user);
            if user.has_profile {
                lines.push(format!("{label} (you) - {} equipped", user.cosmetics.len()));
                for c in &user.cosmetics {
                    lines.push(cosmetic_panel_line(c));
                }
            } else {
                lines.push(format!("{label} (you) - {NO_PROFILE}"));
            }
        }
    }

    let mut with_profile: Vec<&ResolvedUser> = Vec::new();
    let mut without_profile: Vec<&ResolvedUser> = Vec::new();
    for (key, user) in snapshot.users.iter() {
        if Some(key.as_str()) == self_key.as_deref() {
            continue;
        }
        if user.has_profile {
            with_profile.push(user);
        } else {
            without_profile.push(user);
        }
    }
    with_profile.sort_by(|a, b| {
        let (la, lb) = (user_label(a), user_label(b));
        la.to_lowercase()
            .cmp(&lb.to_lowercase())
            .then_with(|| la.cmp(&lb))
            .then_with(|| a.uuid.cmp(&b.uuid))
    });
    without_profile.sort_by(|a, b| {
        let (la, lb) = (user_label(a), user_label(b));
        la.cmp(&lb).then_with(|| a.uuid.cmp(&b.uuid))
    });

    for user in with_profile {
        lines.push(format!("{} - {} equipped", user_label(user), user.cosmetics.len()));
    }
    for user in without_profile {
        lines.push(format!("{} - {NO_PROFILE}", user_label(user)));
    }
    if lines.is_empty() {
        return String::new();
    }
    let clipped: Vec<String> = lines
        .iter()
        .map(|l| truncate_chars(l, MAX_PANEL_LINE_CHARS))
        .collect();
    cap_panel_lines(&clipped, MAX_PANEL_LINES)
}

/// Derive the next display from `snapshot` + `self_uuid`. The revision advances only when the
/// strings change (or on the first publish from revision 0), so the render thread can compare
/// revisions cheaply and push only actual updates.
pub fn derive_display(
    previous: &AppearanceDisplay,
    snapshot: Option<&AppearanceSnapshot>,
    self_uuid: Option<&str>,
) -> AppearanceDisplay {
    let hud_line = format_hud_line(snapshot, self_uuid);
    let panel_text = format_panel_text(snapshot, self_uuid);
    let changed = hud_line != previous.hud_line || panel_text != previous.panel_text;
    let revision = if changed || previous.revision == 0 {
        previous.revision.wrapping_add(1)
    } else {
        previous.revision
    };
    AppearanceDisplay {
        revision,
        hud_line,
        panel_text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::cosmetics::{CosmeticCatalog, CosmeticCatalogEntry, RankInfo};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    const SELF: &str = "11111111-1111-1111-1111-111111111111";
    const NEAR_A: &str = "22222222-2222-2222-2222-222222222222";
    const NEAR_B: &str = "33333333-3333-3333-3333-333333333333";
    const NEG: &str = "00000000-0000-0000-0000-000000000000";

    fn cosmetic(id: i64, name: &str, category: &str) -> ResolvedCosmetic {
        ResolvedCosmetic {
            id,
            name: name.into(),
            category: category.into(),
            image_url: String::new(),
            catalog: None,
            local_asset: None,
        }
    }

    fn profile(uuid: &str, username: &str, cosmetics: Vec<ResolvedCosmetic>) -> ResolvedUser {
        ResolvedUser {
            uuid: uuid.into(),
            username: username.into(),
            rank: RankInfo::default(),
            equipped_badge: None,
            logo_color_hex: String::new(),
            lunar_plus_color_hex: None,
            has_profile: true,
            cosmetics,
            fetched_ms: 1,
            stale: false,
        }
    }

    fn negative(uuid: &str) -> ResolvedUser {
        ResolvedUser {
            uuid: uuid.into(),
            has_profile: false,
            fetched_ms: 1,
            ..Default::default()
        }
    }

    fn snapshot(users: Vec<ResolvedUser>) -> AppearanceSnapshot {
        let mut map = BTreeMap::new();
        for u in users {
            map.insert(u.uuid.clone(), u);
        }
        AppearanceSnapshot {
            version: 1,
            updated_ms: 1,
            lunar_root: None,
            users: map,
        }
    }

    #[test]
    fn hud_line_empty_without_snapshot_profile_or_cosmetics() {
        assert_eq!(format_hud_line(None, Some(SELF)), "");
        let snap = snapshot(vec![profile(SELF, "SelfPlayer", vec![])]);
        assert_eq!(format_hud_line(Some(&snap), Some(SELF)), "", "0 equipped -> empty");
        assert_eq!(format_hud_line(Some(&snap), None), "", "no self uuid -> empty");
        let neg = snapshot(vec![negative(SELF)]);
        assert_eq!(format_hud_line(Some(&neg), Some(SELF)), "", "negative cache -> empty");
        assert_eq!(
            format_hud_line(Some(&snap), Some("99999999-9999-9999-9999-999999999999")),
            "",
            "self UUID absent from snapshot -> empty"
        );
        assert_eq!(format_hud_line(Some(&snap), Some("not-a-uuid")), "");
    }

    #[test]
    fn hud_line_lists_names_and_collapses_overflow() {
        let two = snapshot(vec![profile(
            SELF,
            "SelfPlayer",
            vec![cosmetic(1, "Hiro", "hat"), cosmetic(2, "Barn Owl", "pet")],
        )]);
        assert_eq!(format_hud_line(Some(&two), Some(SELF)), "Cosmetics: Hiro, Barn Owl");

        let four = snapshot(vec![profile(
            SELF,
            "SelfPlayer",
            vec![
                cosmetic(1, "Hiro", "hat"),
                cosmetic(2, "Barn Owl", "pet"),
                cosmetic(3, "Viper Timberline", "cloak"),
                cosmetic(4, "Judelow Ears", "hat"),
            ],
        )]);
        assert_eq!(
            format_hud_line(Some(&four), Some(SELF)),
            "Cosmetics: Hiro, Barn Owl, Viper Timberline +1"
        );

        // Uppercase UUID form still matches (normalize_uuid).
        let upper = SELF.to_ascii_uppercase();
        assert_eq!(
            format_hud_line(Some(&two), Some(&upper)),
            "Cosmetics: Hiro, Barn Owl"
        );
    }

    #[test]
    fn hud_line_caps_length_and_keeps_plus_suffix() {
        let long = snapshot(vec![profile(
            SELF,
            "SelfPlayer",
            vec![
                cosmetic(1, "Supercalifragilistic Cloak Extravaganza", "cloak"),
                cosmetic(2, "Judelow Ears", "hat"),
                cosmetic(3, "Barn Owl", "pet"),
                cosmetic(4, "Hiro", "hat"),
            ],
        )]);
        let line = format_hud_line(Some(&long), Some(SELF));
        assert!(line.chars().count() <= MAX_HUD_CHARS, "line too long: {line:?}");
        assert!(line.starts_with("Cosmetics: "));
        assert!(line.ends_with(" +3") || line.contains("+"), "overflow count kept: {line:?}");

        let huge = vec!["A".repeat(80)];
        let line = format_hud_names(&huge);
        assert_eq!(line.chars().count(), MAX_HUD_CHARS);
        assert!(line.ends_with("..."));

        let huge_many = vec!["B".repeat(80), "C".into()];
        let line = format_hud_names(&huge_many);
        assert_eq!(line.chars().count(), MAX_HUD_CHARS);
        assert!(line.ends_with(" +1"), "suffix survives truncation: {line:?}");
        assert!(line.contains("..."));
    }

    #[test]
    fn hud_name_fallbacks_and_sanitising() {
        assert_eq!(
            format_hud_names(&[
                "#7".to_string(),
                "Barn\nOwl".to_string(),
                "  Hiro  ".to_string(),
                "Fourth".to_string(),
            ]),
            "Cosmetics: #7, Barn Owl, Hiro +1"
        );
        // Empty name falls back to catalog name, then to #id.
        let mut c = cosmetic(42, "", "hat");
        assert_eq!(cosmetic_name(&c), "#42");
        c.catalog = Some(CosmeticCatalogEntry {
            id: 42,
            name: "Catalog Hat".into(),
            ..Default::default()
        });
        assert_eq!(cosmetic_name(&c), "Catalog Hat");
    }

    #[test]
    fn panel_empty_until_snapshot_has_users() {
        assert_eq!(format_panel_text(None, Some(SELF)), "");
        let empty = AppearanceSnapshot::default();
        assert_eq!(format_panel_text(Some(&empty), Some(SELF)), "");
    }

    #[test]
    fn panel_self_first_then_sorted_nearby_then_negative() {
        let mut hat = cosmetic(10021, "Judelow Ears", "hat");
        hat.catalog = Some(CosmeticCatalogEntry {
            id: 10021,
            name: "Judelow Ears".into(),
            resource: "lunar:cosmetics/models/gek/hats/j/j.gek.json".into(),
            category: "hat".into(),
            geckolib_cosmetic: true,
            ..Default::default()
        });
        hat.local_asset = None;
        let mut cloak = cosmetic(10022, "Viper Timberline", "cloak");
        cloak.catalog = Some(CosmeticCatalogEntry {
            id: 10022,
            name: "Viper Timberline".into(),
            resource: "lunar:cosmetics/cloaks/viper_timberline.webp".into(),
            category: "cloak".into(),
            geckolib_cosmetic: false,
            ..Default::default()
        });
        cloak.local_asset = Some(PathBuf::from("C:/lunar/jit/viper.webp"));
        let mut bare = cosmetic(55, "Mystery", "mask");
        bare.catalog = None;

        let snap = snapshot(vec![
            profile(SELF, "SelfPlayer", vec![cloak, hat, bare]),
            profile(NEAR_B, "zoe", vec![cosmetic(1, "Hiro", "hat")]),
            profile(NEAR_A, "Alice", vec![cosmetic(2, "A", "hat"), cosmetic(3, "B", "hat")]),
            negative(NEG),
        ]);
        let text = format_panel_text(Some(&snap), Some(SELF));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines,
            vec![
                "SelfPlayer (you) - 3 equipped",
                "  #10022 Viper Timberline [cloak] image asset=ok",
                "  #10021 Judelow Ears [hat] geckolib asset=missing",
                "  #55 Mystery [mask] unknown asset=missing",
                "Alice - 2 equipped",
                "zoe - 1 equipped",
                "00000000 - no Lunar profile",
            ]
        );
        // Self stays first even without a self_uuid entry match.
        let no_self = format_panel_text(Some(&snap), None);
        assert!(!no_self.contains("(you)"));
        assert!(no_self.starts_with("Alice - 2 equipped"));
    }

    #[test]
    fn panel_negative_self_and_missing_category_fallbacks() {
        let neg = snapshot(vec![negative(SELF)]);
        assert_eq!(
            format_panel_text(Some(&neg), Some(SELF)),
            "11111111 (you) - no Lunar profile"
        );
        let mut c = cosmetic(9, "Thing", "");
        c.catalog = Some(CosmeticCatalogEntry {
            id: 9,
            name: "Thing".into(),
            category: "backpack".into(),
            ..Default::default()
        });
        assert_eq!(cosmetic_category(&c), "backpack");
        c.category = "custom".into();
        assert_eq!(cosmetic_category(&c), "custom");
        c.category = "".into();
        c.catalog = None;
        assert_eq!(cosmetic_category(&c), "unknown");
    }

    #[test]
    fn panel_caps_at_fourteen_lines_with_more_marker() {
        let mut users = vec![profile(SELF, "Self", (0..3).map(|i| cosmetic(i + 1, &format!("C{i}"), "hat")).collect())];
        for i in 0..20 {
            users.push(profile(
                &format!("{:08x}-0000-0000-0000-000000000000", i + 1),
                &format!("Player{i:02}"),
                vec![cosmetic(1, "Hat", "hat")],
            ));
        }
        let snap = snapshot(users);
        let text = format_panel_text(Some(&snap), Some(SELF));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), MAX_PANEL_LINES);
        // 1 self header + 3 self cosmetics + 20 nearby = 24 lines; keep 13, drop 11.
        assert_eq!(lines.last().copied(), Some("... (+11 more)"));
        assert_eq!(lines[0], "Self (you) - 3 equipped");
    }

    #[test]
    fn derive_display_bumps_revision_only_on_change() {
        let none = AppearanceDisplay::default();
        let first = derive_display(&none, None, None);
        assert_eq!(first.hud_line, "");
        assert_eq!(first.panel_text, "");
        assert_eq!(first.revision, 1, "first publish always bumps");

        let snap = snapshot(vec![profile(SELF, "SelfPlayer", vec![cosmetic(1, "Hiro", "hat")])]);
        let with_data = derive_display(&first, Some(&snap), Some(SELF));
        assert_eq!(with_data.revision, 2);
        assert_eq!(with_data.hud_line, "Cosmetics: Hiro");
        assert!(with_data.panel_text.contains("SelfPlayer (you) - 1 equipped"));

        let same = derive_display(&with_data, Some(&snap), Some(SELF));
        assert_eq!(same.revision, 2, "unchanged strings keep the revision");
        assert_eq!(same, with_data);

        let changed_snap = snapshot(vec![profile(SELF, "SelfPlayer", vec![cosmetic(1, "Hiro", "hat"), cosmetic(2, "Barn Owl", "pet")])]);
        let changed = derive_display(&same, Some(&changed_snap), Some(SELF));
        assert_eq!(changed.revision, 3);
        assert_eq!(changed.hud_line, "Cosmetics: Hiro, Barn Owl");
    }

    #[test]
    fn catalog_lookup_paths_compile_against_core_types() {
        // Guard that the catalog type used by formatting still matches ojbs-core's shape.
        let catalog = CosmeticCatalog::from_entries(vec![CosmeticCatalogEntry {
            id: 1,
            name: "One".into(),
            resource: "lunar:cosmetics/cloaks/one.webp".into(),
            category: "cloak".into(),
            ..Default::default()
        }]);
        assert_eq!(catalog.get(1).map(|e| e.resource_kind()), Some("image"));
    }
}
