//! Per-route provider requirements for the WebOSR app.
//!
//! The table is research/134 section 3 as data: every route renders inside the shell that
//! already requests the 15 baseline payloads, and each [`RouteSpec`] lists only the
//! route-specific extras on top of that baseline. Provider names are the bridge wire
//! names (first argument of `lunarInternalInvoke`, `data:` suffix on pushes).
//!
//! `[LOCAL]` for the lists (134 section 3); `[INFERRED]` for the "route bundle"
//! attribution, which 134 derived through `__vite__mapDeps` rather than a runtime render.
//! Extra payloads whose nested schema is not one of the 15 baseline models are
//! [`PayloadType::Opaque`] - 134 describes most of them as "opaque (pushed at runtime)".

/// The payload model a provider answers with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PayloadType {
    Metadata,
    Language,
    Accounts,
    Mods,
    Settings,
    Skyblock,
    Waypoints,
    AssetsClient,
    Friends,
    Conversations,
    HostedWorlds,
    Colors,
    CosmeticPreview,
    UiState,
    Notification,
    /// A provider outside the 15 baseline models; its JSON schema is not flattened in
    /// research/134 (runtime-pushed data or a route-only provider).
    Opaque,
}

impl PayloadType {
    /// The 15 baseline payload types in mount order (134 section 0).
    pub const ALL: [PayloadType; 15] = [
        PayloadType::Metadata,
        PayloadType::Language,
        PayloadType::Accounts,
        PayloadType::Mods,
        PayloadType::Settings,
        PayloadType::Skyblock,
        PayloadType::Waypoints,
        PayloadType::AssetsClient,
        PayloadType::Friends,
        PayloadType::Conversations,
        PayloadType::HostedWorlds,
        PayloadType::Colors,
        PayloadType::CosmeticPreview,
        PayloadType::UiState,
        PayloadType::Notification,
    ];

    /// Provider wire name for a baseline type; `None` for [`PayloadType::Opaque`].
    pub fn provider_name(self) -> Option<&'static str> {
        Some(match self {
            PayloadType::Metadata => "metadata",
            PayloadType::Language => "language",
            PayloadType::Accounts => "accounts",
            PayloadType::Mods => "mods",
            PayloadType::Settings => "settings",
            PayloadType::Skyblock => "skyblock",
            PayloadType::Waypoints => "waypoints",
            PayloadType::AssetsClient => "assetsClient",
            PayloadType::Friends => "friends",
            PayloadType::Conversations => "conversations",
            PayloadType::HostedWorlds => "hostedWorlds",
            PayloadType::Colors => "colors",
            PayloadType::CosmeticPreview => "cosmeticPreview",
            PayloadType::UiState => "uiState",
            PayloadType::Notification => "notification",
            PayloadType::Opaque => return None,
        })
    }

    /// Inverse of [`PayloadType::provider_name`].
    pub fn from_provider_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|payload| payload.provider_name() == Some(name))
    }
}

/// One provider a route needs, and the payload model it answers with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderRequirement {
    pub provider: &'static str,
    pub payload: PayloadType,
}

const fn req(provider: &'static str, payload: PayloadType) -> ProviderRequirement {
    ProviderRequirement { provider, payload }
}

/// One route's requirements beyond the baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteSpec {
    pub route: &'static str,
    /// Lazy chunk that renders the route, as named in research/134 section 3.
    pub chunk: &'static str,
    /// Route-specific providers on top of [`BASELINE`].
    pub extras: &'static [ProviderRequirement],
}

/// The 15 payloads requested at mount; they apply to every route (134 section 3).
pub const BASELINE: &[ProviderRequirement] = &[
    req("metadata", PayloadType::Metadata),
    req("language", PayloadType::Language),
    req("accounts", PayloadType::Accounts),
    req("mods", PayloadType::Mods),
    req("settings", PayloadType::Settings),
    req("skyblock", PayloadType::Skyblock),
    req("waypoints", PayloadType::Waypoints),
    req("assetsClient", PayloadType::AssetsClient),
    req("friends", PayloadType::Friends),
    req("conversations", PayloadType::Conversations),
    req("hostedWorlds", PayloadType::HostedWorlds),
    req("colors", PayloadType::Colors),
    req("cosmeticPreview", PayloadType::CosmeticPreview),
    req("uiState", PayloadType::UiState),
    req("notification", PayloadType::Notification),
];

/// Every route in the current UI bundle, easiest first as in 134 section 3/4.
pub const ROUTES: &[RouteSpec] = &[
    RouteSpec { route: "/profile_viewer", chunk: "index11.js", extras: &[] },
    RouteSpec { route: "/hud", chunk: "index3.js", extras: &[] },
    RouteSpec {
        route: "/store_preview_escape_menu",
        chunk: "cosmetic-preview-escape-menu.js",
        extras: &[],
    },
    RouteSpec { route: "/language", chunk: "index4.js", extras: &[] },
    RouteSpec {
        route: "/marker_wheel",
        chunk: "marker-wheel-view.js",
        extras: &[req("markers", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/multiplayer_wrapped",
        chunk: "index6.js",
        extras: &[req("serverDiscovery", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/screenshot_upload",
        chunk: "screenshot-upload-view.js",
        extras: &[req("screenshotUpload", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/profile_import",
        chunk: "profile-import-view.js",
        extras: &[req("profileImport", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/spray_wheel",
        chunk: "index14.js",
        extras: &[req("sprays", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/configure_waypoint",
        chunk: "add-waypoint-view.js",
        extras: &[req("player", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/spirit_leap",
        chunk: "index13.js",
        extras: &[req("spiritLeap", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/profile_share",
        chunk: "profile-share-view.js",
        extras: &[req("profileShare", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/profit_tracker",
        chunk: "index12.js",
        extras: &[req("profitTracker", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/shader_cloak_editor",
        chunk: "shader-cloak-editor-view.js",
        extras: &[req("shaderEditor", PayloadType::Opaque)],
    },
    RouteSpec {
        route: "/home",
        chunk: "index.js",
        extras: &[
            req("homeButtons", PayloadType::Opaque),
            req("homeRadio", PayloadType::Opaque),
            req("homeTheme", PayloadType::Opaque),
            req("promotion", PayloadType::Opaque),
            req("socialMedia", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/home_wrapped",
        chunk: "index.js",
        extras: &[
            req("homeButtons", PayloadType::Opaque),
            req("homeRadio", PayloadType::Opaque),
            req("homeTheme", PayloadType::Opaque),
            req("promotion", PayloadType::Opaque),
            req("socialMedia", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/emote_wheel",
        chunk: "index2.js",
        extras: &[
            req("emotes", PayloadType::Opaque),
            req("styngr", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/rewind_effects",
        chunk: "index8.js",
        extras: &[
            req("rewind", PayloadType::Opaque),
            req("rewindEffects", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/server_discovery",
        chunk: "index10.js",
        extras: &[
            req("serverDiscovery", PayloadType::Opaque),
            req("serverPing", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/rewinds_list",
        chunk: "index9.js",
        extras: &[
            req("rewind", PayloadType::Opaque),
            req("rewindCreateProject", PayloadType::Opaque),
            req("rewindsList", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/navigator",
        chunk: "navigator-view.js",
        extras: &[
            req("player", PayloadType::Opaque),
            req("waypointGroupImportExport", PayloadType::Opaque),
            req("waypointImportExport", PayloadType::Opaque),
            req("waypointModImport", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/locker",
        chunk: "index5.js",
        extras: &[
            req("badges", PayloadType::Opaque),
            req("cosmetics", PayloadType::Opaque),
            req("emotes", PayloadType::Opaque),
            req("homeButtons", PayloadType::Opaque),
            req("lunarPlus", PayloadType::Opaque),
            req("outfits", PayloadType::Opaque),
            req("savedSkins", PayloadType::Opaque),
            req("socialMedia", PayloadType::Opaque),
            req("sprays", PayloadType::Opaque),
            req("styngr", PayloadType::Opaque),
        ],
    },
    RouteSpec {
        route: "/rewind",
        chunk: "index7.js",
        extras: &[
            req("rewind", PayloadType::Opaque),
            req("rewindCreateProject", PayloadType::Opaque),
            req("rewindDev", PayloadType::Opaque),
            req("rewindExport", PayloadType::Opaque),
            req("rewindInteraction", PayloadType::Opaque),
            req("rewindMedia", PayloadType::Opaque),
            req("rewindPacks", PayloadType::Opaque),
            req("rewindProperties", PayloadType::Opaque),
            req("rewindTimeline", PayloadType::Opaque),
            req("rewindTimelinesList", PayloadType::Opaque),
        ],
    },
];

/// Look up one route's spec.
pub fn route_spec(route: &str) -> Option<&'static RouteSpec> {
    ROUTES.iter().find(|spec| spec.route == route)
}

/// Baseline plus route extras, deduplicated by provider name, in request order.
///
/// An unknown route yields the baseline only: the shell requests the baseline on every
/// page, and no extra is invented for a route the table does not know.
pub fn route_requirements(route: &str) -> Vec<ProviderRequirement> {
    let mut out: Vec<ProviderRequirement> = BASELINE.to_vec();
    if let Some(spec) = route_spec(route) {
        for extra in spec.extras {
            if !out.iter().any(|existing| existing.provider == extra.provider) {
                out.push(*extra);
            }
        }
    }
    out
}

/// The baseline requirement slice (a named accessor for callers that do not import the
/// constant directly).
pub fn baseline_requirements() -> &'static [ProviderRequirement] {
    BASELINE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_is_the_fifteen_mount_payloads() {
        assert_eq!(BASELINE.len(), 15);
        assert_eq!(PayloadType::ALL.len(), 15);
        for (requirement, payload) in BASELINE.iter().zip(PayloadType::ALL) {
            assert_eq!(requirement.payload, payload);
            assert_eq!(payload.provider_name(), Some(requirement.provider));
            assert_eq!(PayloadType::from_provider_name(requirement.provider), Some(payload));
        }
        assert_eq!(PayloadType::Opaque.provider_name(), None);
        assert_eq!(PayloadType::from_provider_name("markers"), None);
    }

    #[test]
    fn route_table_matches_research_134_section_3() {
        assert_eq!(ROUTES.len(), 23);
        let counts: Vec<(&str, usize)> =
            ROUTES.iter().map(|spec| (spec.route, spec.extras.len())).collect();
        assert_eq!(
            counts,
            vec![
                ("/profile_viewer", 0),
                ("/hud", 0),
                ("/store_preview_escape_menu", 0),
                ("/language", 0),
                ("/marker_wheel", 1),
                ("/multiplayer_wrapped", 1),
                ("/screenshot_upload", 1),
                ("/profile_import", 1),
                ("/spray_wheel", 1),
                ("/configure_waypoint", 1),
                ("/spirit_leap", 1),
                ("/profile_share", 1),
                ("/profit_tracker", 1),
                ("/shader_cloak_editor", 1),
                ("/home", 5),
                ("/home_wrapped", 5),
                ("/emote_wheel", 2),
                ("/rewind_effects", 2),
                ("/server_discovery", 2),
                ("/rewinds_list", 3),
                ("/navigator", 4),
                ("/locker", 10),
                ("/rewind", 10),
            ]
        );
    }

    #[test]
    fn route_requirements_are_baseline_plus_extras() {
        let viewer = route_requirements("/profile_viewer");
        assert_eq!(viewer.len(), 15);

        let rewind = route_requirements("/rewind");
        assert_eq!(rewind.len(), 15 + 10);
        assert_eq!(rewind[0].provider, "metadata");
        assert!(rewind.iter().any(|r| r.provider == "rewindExport"));

        let locker = route_requirements("/locker");
        assert_eq!(locker.len(), 15 + 10);

        // No duplicate providers even if a route repeated one.
        let mut names: Vec<_> = locker.iter().map(|r| r.provider).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), locker.len());

        // Unknown route: baseline only, nothing invented.
        assert_eq!(route_requirements("/does_not_exist").len(), 15);
        assert!(route_spec("/does_not_exist").is_none());
        assert_eq!(baseline_requirements().len(), 15);
    }
}
