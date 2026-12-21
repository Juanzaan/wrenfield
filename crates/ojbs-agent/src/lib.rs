//! Native agent loaded into the Minecraft 1.8.9 JVM via `-agentpath:ojbs_agent.dll`.
//!
//! Pipeline:
//! - `Agent_OnLoad` wires JVMTI class-file-load hooks, class-prepare detection, breakpoint
//!   events and VM lifecycle events.
//! - `ClassFileLoadHook` filters loaded classes by prefix, optionally dumps raw bytes, and
//!   parses them with `ojbs-decomp`'s class parser (the patch point for future transforms).
//! - `ClassPrepare` arms JVMTI breakpoints on the 1.8.9 gameplay hooks (see `hooks.rs`).
//! - `Breakpoint` intercepts chat (`bcy.a(fy)`), inbound custom payloads (`bcy.a(gg)`) and
//!   outbound custom payloads (`bcy.a(ff)` when the packet is `im`), reading fields through
//!   JNI without transforming bytecode. Chat lines are scanned for coordinates with the same
//!   patterns Lunar ships in `waypoint-patterns.json` (the `/f rally` waypoint path).
//!   With `replay=<file>` the same breakpoints feed the replay recorder: every intercepted
//!   plugin message is enqueued into a bounded ring (the game thread never does the IO) and a
//!   writer thread produces the `.mcpr` / `.rewind` file.
//! - On outbound `MC|Brand` (once per join) the agent injects `REGISTER` with the NUL-separated
//!   channel list `lunar:apollo\0apollo:json\0lunarclient:pm` and then sends the Apollo
//!   `PlayerHandshakeMessage` (`google.protobuf.Any`) on `lunar:apollo`. A server `REGISTER`
//!   naming any Apollo/Lunar channel also triggers the handshake once per join.
//! - Inbound `lunar:apollo` payloads decode/apply Apollo messages; `apollo:json` payloads are
//!   logged with their `@type`; inbound server `REGISTER` channel lists are parsed.
//! - `VMInit` / `VMDeath` / unload log lifecycle and counters to stderr.
//!
//! Agent options follow `-agentpath:<dll>=key=value,key=value`:
//!   inspect=<prefix>|<prefix>   internal-name prefixes to inspect (default net/minecraft/|com/moonsworth/)
//!   show=<prefix>|<prefix>      inspect matches to log individually (default: none; use log=classes for all)
//!   log=classes|all|off         classes: log each inspected class; all: also list methods; off: silent
//!   methods                     include method names/descriptors for shown classes
//!   dump=<dir>                  write raw class bytes of inspected classes under <dir>/<internal/name>.class
//!   hooks=chat|payload|send|tick|frame|entity  runtime hooks to arm (default
//!                               chat|payload|send; `all` adds tick + frame + entity; `none`
//!                               disables). `frame` (aliases `render`/`hud`) arms `ave.h()V`
//!                               and loads the in-game Java 8 helper (HUD paint + RSHIFT
//!                               mod-menu shell POC). `entity` (aliases `entities`/`model`/
//!                               `entity-render`) arms `biu.a(Lpk;DDDFFZ)Z` (the RenderManager
//!                               per-entity dispatcher) and forwards every rendered entity's
//!                               camera-relative interpolated position to
//!                               `OjbsWorld.onEntityRender`; `-Dojbs.entityDebug=true` makes
//!                               the helper draw a wireframe box around each hooked player.
//!   waypoints=<file>            persist chat-derived waypoints to a Lunar-format waypoints.json
//!   server=<key>                store server key (default `mp:unknown`; e.g. `mp:astralmc.cc`)
//!   world=<name>                store world folder (default `world`)
//!   dimension=<i32>             store dimension for chat waypoints (default 0; nether -1, end 1)
//!   state=<file>                write a live GameState snapshot (JSON, atomic) from the tick
//!                               hook every ~100 ms; enables the tick hook automatically and
//!                               arms the inbound play-packet hook. The snapshot also carries
//!                               the world tracker summary (chunks_loaded, entities with the
//!                               nearest rows, the tracked player position/dimension
//!                               cross-checked against the direct reads, the sidebar
//!                               objective + top rows, OjbsWorld.setTeamMarkers team rows,
//!                               packet and tick counters) fed by the typed decoder off the
//!                               Netty thread (see `state_writer`)
//!   apollo=<file>               write the live Apollo server-waypoint snapshot (JSON, atomic)
//!                               whenever a `lunar:apollo` message changes it
//!   apollo-state=<file>         write the bounded Apollo module state (beams, borders,
//!                               cooldowns, notifications, titles, team members, staff mods,
//!                               configurable settings) as a JSON snapshot whenever it changes
//!                               (atomic, background writer, flushed on unload); default off
//!   register=off                disable the Apollo `REGISTER` + `PlayerHandshakeMessage` sent on
//!                               join (outbound `MC|Brand` / server `REGISTER`) (default on)
//!   transform=<list>            class-file transform rules applied in order, `|` separated
//!                               (default none): `noop`, `string:<from>=><to>` (exact String
//!                               constant replacement), `redirect=<class>#<method><desc>=
//!                               <class>#<method><desc>` (retarget invokes inside one class,
//!                               same descriptor). Capped at 64 rules, 64 MiB in/out and
//!                               16 transforms per class; a failing rule leaves the class
//!                               unchanged (see `transformer`).
//!                               The callback host `ojbs/Hooks` is defined in the loader that
//!                               loads the patched class (system loader at VMInit, then each
//!                               class's own loader at ClassPrepare), never in the helper's
//!                               child loader, which vanilla classes cannot see.
//!   rules=<file>                rule file armed at load, one rule per line (`patches=` is an
//!                               alias). Default: the embedded `patches/lunar-v1_8.rules`.
//!                               `rules=off` disables it (explicit `transform=` entries still
//!                               apply). A rule that cannot bind - malformed, callback not
//!                               declared in the helper's Hooks.java, helper interface not
//!                               defined, duplicate, or past the registry cap - is skipped
//!                               with one log line and never aborts the VM. A rule that fails
//!                               while patching leaves that class's original bytes in place.
//!   replay=<file.mcpr|file.rewind>[,limit=<records>][,snapshot=<seconds>]
//!                               record intercepted packets (both directions) plus
//!                               tick markers into a ReplayMod `.mcpr` or Lunar Rewind
//!                               `.rewind` file (see `replay_recording`). `replay=` arms the
//!                               tick hook; the session starts on world join, stops on world
//!                               leave and is flushed on VM death / unload. The inbound
//!                               whole-packet breakpoint (`ek.a(ChannelHandlerContext, ff)`,
//!                               armed by `replay=` or `state=`) records every S2C packet
//!                               with its id
//!                               (`el.a(fg, ff)`), connection state (`el.a(ff).a()`) and body
//!                               re-serialized by `ff.b(em)`; the outbound breakpoint
//!                               (`bcy.a(ff)`) records every C2S packet the same way. Plugin
//!                               messages fall back to the channel hook only while the
//!                               whole-packet path is not armed (`limit=` caps records,
//!                               `snapshot=` sets the keyframe cadence). Outbound capture
//!                               rides the send breakpoint, so a `hooks=` list without
//!                               `send`/`payload-out` records inbound packets only.
//!
//! Route A appearance metadata (`cosmetics=on`; default off — no network, no files):
//!   cosmetics=on|off            enable periodic Route A appearance refresh (default off). Every
//!                               20 ticks (1 s) the tick hook collects the local player UUID
//!                               (`bew` inherited `pk.aq` `Ljava/util/UUID;`, fallback `pk.aK()`)
//!                               and nearby player UUIDs (`bdb` inherited `adm.f`
//!                               `Ljava/util/List;`, player entries verified via `wn.bH` /
//!                               `wn.cd()`, cap 32 + self, deduped) and hands them to a
//!                               background worker over `sync_channel(1)` (drop when busy).
//!                               `cosmetics=on` arms the tick hook automatically.
//!   appearance=<file>           resolved snapshot output path (default when on:
//!                               `%APPDATA%\ojbs\appearance-resolved.json`)
//!   appearance-cache=<file>     persistent cache path (default when on:
//!                               `%APPDATA%\ojbs\appearance-cache.json`)
//!   If `APPDATA` is unset and an explicit path was not given, cosmetics stay disabled with
//!   one log line. The worker loads the cache (`load_or_default`; corrupt → empty + one log)
//!   and Lunar's local `cosmetics.json` once (`OJBS_LUNAR_DIR` or `%USERPROFILE%\.lunarclient`;
//!   missing catalogue still refreshes metadata, resolved entries lack catalogue/assets),
//!   calls `refresh_many` (max 4 requests), saves cache/snapshot atomically, logs only on the
//!   first run, on change, or on errors/backoff start, and flushes via `CosmeticJob::Stop` on
//!   unload. After every refresh (and on stop) the worker derives `AppearanceDisplay` strings
//!   (HUD line + Cosmetics panel text) from the same cache/catalog and stores them in the
//!   agent's shared `AppearanceDisplayState`; the frame hook pushes them to the Java helper via
//!   `Boot.setHudCosmetics(String)` / `Boot.setCosmeticsPanel(String)` when the revision moves
//!   (render thread only; the worker never calls JNI). The same worker cycle also builds a
//!   [`render_scene::RenderScene`] from the snapshot (decoded `cloak` / `dragon_wings` WebP
//!   textures plus posed GeckoLib models, cached and bounded), stored in `RenderSceneState`;
//!   the render thread pushes a changed scene into `OjbsWorld` via
//!   `Boot.clearWorldAttachments / setWorldTexture / setWorldModel / addWorldAttachment`
//!   before drawing the frame, and forwards the Apollo beams / borders / waypoints through
//!   `Boot.clearWaypoints / setBeam / setBorder / setHighlight / setLabel` when that set
//!   changes. The remaining Apollo module families (holograms, markers, nametags, glow,
//!   limb masks, entity overrides, height limit, TNT countdown, vignette, cooldowns,
//!   notifications, titles, team roster) go through their own optional `Boot` wrappers,
//!   one family per changed signature. The Apollo team snapshot also feeds the in-world team
//!   marker pass (`Boot.setTeamMarkers` -> `OjbsWorld.setTeamMarkers`) on revision change,
//!   gated by the row signature.

mod apollo_client;
mod apollo_modules;
mod appearance_display;
pub mod dryrun;
mod hooks;
mod native;
mod render;
mod render_scene;
mod replay_recording;
mod state_writer;
mod transformer;

use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use apollo_modules::{ApolloModuleSnapshot, ApolloModuleState};
use appearance_display::{derive_display, AppearanceDisplayState};
use hooks::{HookFlags, HookKind, HookState};
use render_scene::{ModelCache, RenderSceneState, TextureCache};
use replay_recording::{
    Direction, JoinInfo, PacketState, RecorderState, ReplayRecorder, ReplaySink, ReplaySpec,
    StopReason, SystemClock,
};
use state_writer::{TrackerJob, TrackerSnapshot};
use jvmti_bindings::prelude::*;
use ojbs_core::apollo::{
    self, ApolloWaypointSnapshot, ApolloWaypoints, DisplayBeaconBeam, DisplayBorder,
    DisplayWaypoint,
};
use ojbs_core::cosmetics::normalize_uuid;
use ojbs_core::game_state::GameState;
use ojbs_core::waypoints::{Location, WaypointStore};

/// Tick interval between appearance UUID collections (20 TPS → 1 s).
const APPEARANCE_TICK_INTERVAL: u64 = 20;
/// Cap on nearby player UUIDs collected per refresh (plus the local player).
const MAX_APPEARANCE_NEARBY_PLAYERS: usize = 32;
/// Cap on distinct unsupported Apollo type names remembered for once-per-type logging.
const MAX_LOGGED_UNSUPPORTED_TYPES: usize = 64;
/// Longest unsupported type name kept (and logged); the wire field is server-controlled.
const MAX_UNSUPPORTED_TYPE_NAME: usize = 256;
/// Consecutive failures after which a render callback disables itself (matches the helper's
/// `OjbsWorld.MAX_ERRORS`).
const MAX_CONSECUTIVE_ERRORS: u32 = 5;
/// Local-reference slots ensured for one breakpoint callback body. Every local the
/// callback creates is freed when the frame pops, so a forgotten `delete_local_ref` on an
/// early-return path cannot accumulate; the frame grows beyond this if the VM allows.
const HOOK_LOCAL_FRAME_CAPACITY: jni::jint = 64;

const DEFAULT_INSPECT: &[&str] = &["net/minecraft/", "com/moonsworth/"];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Config {
    inspect: Vec<String>,
    show: Vec<String>,
    log_classes: bool,
    log_methods: bool,
    quiet: bool,
    dump: Option<PathBuf>,
    hooks: HookFlags,
    waypoints: Option<PathBuf>,
    server: String,
    world: String,
    dimension: i32,
    state: Option<PathBuf>,
    apollo: Option<PathBuf>,
    apollo_state: Option<PathBuf>,
    apollo_register: bool,
    cosmetics: bool,
    appearance: Option<PathBuf>,
    appearance_cache: Option<PathBuf>,
    /// Rule file armed at load (`rules=` / `patches=`); `None` uses the embedded Lunar set.
    rules: Option<PathBuf>,
    /// False when `rules=off`: only explicit `transform=` specs are armed.
    rules_enabled: bool,
    transform: Vec<String>,
    /// Replay capture (`replay=<file.mcpr|file.rewind>[,limit=<records>][,snapshot=<seconds>]`).
    replay: Option<ReplaySpec>,
    /// Why `replay=` was rejected; logged once at load.
    replay_error: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            inspect: DEFAULT_INSPECT.iter().map(|s| s.to_string()).collect(),
            show: Vec::new(),
            log_classes: false,
            log_methods: false,
            quiet: false,
            dump: None,
            hooks: HookFlags::default(),
            waypoints: None,
            server: "mp:unknown".to_string(),
            world: "world".to_string(),
            dimension: 0,
            state: None,
            apollo: None,
            apollo_state: None,
            apollo_register: true,
            cosmetics: false,
            appearance: None,
            appearance_cache: None,
            rules: None,
            rules_enabled: true,
            transform: Vec::new(),
            replay: None,
            replay_error: None,
        }
    }
}

fn normalize_prefixes(value: &str) -> Vec<String> {
    value
        .split('|')
        .map(|part| part.trim().replace('.', "/"))
        .filter(|part| !part.is_empty())
        .collect()
}

fn parse_config(options: &str) -> Config {
    let mut config = Config::default();
    // `replay=` is the only option with comma-separated sub-fields. The JVM splits
    // `-agentpath:...=a,b` on every comma, so `limit=` / `snapshot=` arrive as separate
    // options: collect them here and re-join them with the path before parsing.
    let mut replay_text: Option<String> = None;
    let mut replay_limit: Option<String> = None;
    let mut replay_snapshot: Option<String> = None;
    for part in options.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((key, value)) = part.split_once('=') else {
            match part.to_ascii_lowercase().as_str() {
                "methods" => config.log_methods = true,
                "off" | "quiet" => config.quiet = true,
                _ => {}
            }
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "inspect" => config.inspect = normalize_prefixes(value),
            "show" => config.show = normalize_prefixes(value),
            "dump" => {
                if !value.is_empty() {
                    config.dump = Some(PathBuf::from(value));
                }
            }
            "hooks" => config.hooks = HookFlags::parse(value),
            "waypoints" => {
                if !value.is_empty() {
                    config.waypoints = Some(PathBuf::from(value));
                }
            }
            "server" => {
                if !value.is_empty() {
                    config.server = value.to_string();
                }
            }
            "world" => {
                if !value.is_empty() {
                    config.world = value.to_string();
                }
            }
            "dimension" => {
                if let Ok(dim) = value.parse::<i32>() {
                    config.dimension = dim;
                }
            }
            "state" => {
                if !value.is_empty() {
                    config.state = Some(PathBuf::from(value));
                }
            }
            "apollo" => {
                if !value.is_empty() {
                    config.apollo = Some(PathBuf::from(value));
                }
            }
            "apollo-state" => {
                if !value.is_empty() {
                    config.apollo_state = Some(PathBuf::from(value));
                }
            }
            "register" => {
                config.apollo_register = !matches!(
                    value.to_ascii_lowercase().as_str(),
                    "off" | "false" | "0" | "no" | "none"
                );
            }
            "cosmetics" => {
                config.cosmetics = matches!(
                    value.to_ascii_lowercase().as_str(),
                    "on" | "true" | "1" | "yes" | "enable" | "enabled"
                );
            }
            "appearance" => {
                if !value.is_empty() {
                    config.appearance = Some(PathBuf::from(value));
                }
            }
            "appearance-cache" => {
                if !value.is_empty() {
                    config.appearance_cache = Some(PathBuf::from(value));
                }
            }
            "transform" => {
                config.transform = value
                    .split('|')
                    .map(str::trim)
                    .filter(|rule| !rule.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "rules" | "patches" => match value.to_ascii_lowercase().as_str() {
                "off" | "none" | "false" | "0" => config.rules_enabled = false,
                _ if value.is_empty() => {}
                _ => {
                    config.rules = Some(PathBuf::from(value));
                    config.rules_enabled = true;
                }
            },
            "replay" => {
                if !value.is_empty() {
                    replay_text = Some(value.to_string());
                }
            }
            // Continuation fields of `replay=` (see the split note above).
            "limit" => replay_limit = Some(value.to_string()),
            "snapshot" | "snapshot-interval" => replay_snapshot = Some(value.to_string()),
            "log" => match value.to_ascii_lowercase().as_str() {
                "classes" => config.log_classes = true,
                "all" => {
                    config.log_classes = true;
                    config.log_methods = true;
                }
                "off" | "none" | "quiet" => config.quiet = true,
                _ => {}
            },
            _ => {}
        }
    }
    // A path with its continuation fields re-joined parses like the documented
    // `replay=<path>[,limit=..][,snapshot=..]`; a bad value is logged at load, never guessed.
    if let Some(path) = replay_text {
        let mut text = path;
        if let Some(limit) = replay_limit {
            text.push_str(",limit=");
            text.push_str(&limit);
        }
        if let Some(snapshot) = replay_snapshot {
            text.push_str(",snapshot=");
            text.push_str(&snapshot);
        }
        match ReplaySpec::parse(&text) {
            Ok(spec) => config.replay = Some(spec),
            Err(error) => config.replay_error = Some(error.to_string()),
        }
    }
    // The state snapshot, the appearance collector and the replay recorder are fed from the
    // tick hook; requesting any arms tick.
    if config.state.is_some() || config.cosmetics || config.replay.is_some() {
        config.hooks.tick = true;
    }
    config
}

impl Config {
    /// Fill default appearance paths when `cosmetics=on`: cache `%APPDATA%\ojbs\appearance-cache.json`,
    /// snapshot `%APPDATA%\ojbs\appearance-resolved.json`. When a needed path cannot be
    /// resolved, cosmetics are turned off and the returned line is logged once.
    fn resolve_cosmetics(
        &mut self,
        default_cache: Option<PathBuf>,
        default_snapshot: Option<PathBuf>,
    ) -> Option<&'static str> {
        if !self.cosmetics {
            return None;
        }
        if self.appearance_cache.is_none() {
            self.appearance_cache = default_cache;
        }
        if self.appearance.is_none() {
            self.appearance = default_snapshot;
        }
        if self.appearance_cache.is_none() || self.appearance.is_none() {
            self.cosmetics = false;
            return Some(
                "cosmetics=on ignored: APPDATA is unset and appearance/appearance-cache path missing",
            );
        }
        None
    }

    fn inspect_match(&self, internal_name: &str) -> bool {
        self.inspect
            .iter()
            .any(|prefix| internal_name.starts_with(prefix.as_str()))
    }

    fn show_match(&self, internal_name: &str) -> bool {
        self.log_classes
            || self
                .show
                .iter()
                .any(|prefix| internal_name.starts_with(prefix.as_str()))
    }
}

/// Whether the inbound whole-packet breakpoint is needed: replay records every packet, and
/// the state tracker decodes the play ones.
fn wants_packet_in(config: &Config) -> bool {
    config.replay.is_some() || config.state.is_some()
}

#[derive(Default)]
struct Counters {
    seen: AtomicU64,
    inspected: AtomicU64,
    parsed: AtomicU64,
    parse_failed: AtomicU64,
    bytes: AtomicU64,
    dumped: AtomicU64,
    transformed: AtomicU64,
    frame_exceptions: AtomicU64,
}

/// A persistence job for the waypoint writer thread.
enum WaypointJob {
    Add {
        text: String,
        coords: Vec<hooks::Coords>,
    },
    /// Save pending state, acknowledge, and stop the worker.
    Flush(mpsc::Sender<()>),
}

struct WaypointSink {
    tx: SyncSender<WaypointJob>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Spawn the background writer. Chat breakpoints only enqueue; all store loads, saves and
/// de-duplication happen here so the game thread never waits on the disk.
fn spawn_waypoint_worker(
    path: PathBuf,
    server: String,
    world: String,
    dimension: i32,
) -> WaypointSink {
    let (tx, rx) = mpsc::sync_channel::<WaypointJob>(256);
    let spawned = std::thread::Builder::new()
        .name("ojbs-waypoints".to_string())
        .spawn(move || {
            let mut store = match WaypointStore::load_or_default(&path) {
                Ok(store) => Some(store),
                Err(e) => {
                    eprintln!(
                        "[ojbs-agent] waypoint store {} not loaded: {e}",
                        path.display()
                    );
                    None
                }
            };
            while let Ok(job) = rx.recv() {
                match job {
                    WaypointJob::Add { text, coords } => {
                        let Some(store) = store.as_mut() else {
                            continue;
                        };
                        let mut dirty = false;
                        for c in coords {
                            let location = Location::new(c.x, c.y, c.z);
                            match store.add_from_chat(
                                &server,
                                &world,
                                dimension,
                                location,
                                short_name(&text),
                            ) {
                                Some(wp) => {
                                    dirty = true;
                                    eprintln!(
                                        "[ojbs-agent] waypoint stored id={} name=\"{}\" {} (server={server} world={world} dim={dimension})",
                                        wp.id,
                                        wp.name,
                                        coords_label(c)
                                    );
                                }
                                None => {
                                    eprintln!(
                                        "[ojbs-agent] waypoint duplicate {} in {server}/{world} dim={dimension}",
                                        coords_label(c)
                                    );
                                }
                            }
                        }
                        if dirty {
                            if let Err(e) = store.save(&path) {
                                eprintln!(
                                    "[ojbs-agent] waypoint store save failed ({}): {e}",
                                    path.display()
                                );
                            }
                        }
                    }
                    WaypointJob::Flush(ack) => {
                        let _ = ack.send(());
                        break;
                    }
                }
            }
        });
    match spawned {
        Ok(worker) => WaypointSink {
            tx,
            worker: Some(worker),
        },
        Err(e) => {
            eprintln!("[ojbs-agent] waypoint worker failed to start: {e}");
            WaypointSink { tx, worker: None }
        }
    }
}

/// A state snapshot for the writer thread.
enum StateJob {
    Snapshot {
        state: GameState,
        tracker: TrackerSnapshot,
    },
    Stop(mpsc::Sender<()>),
}

struct StateSink {
    tx: SyncSender<StateJob>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Spawn the background state writer. The tick callback builds a snapshot with JNI field reads
/// and hands it over; all disk I/O (serialize + atomic rename) happens on this thread so the
/// game thread never blocks on the filesystem.
fn spawn_state_worker(path: PathBuf) -> StateSink {
    let (tx, rx) = mpsc::sync_channel::<StateJob>(1);
    let spawned = std::thread::Builder::new()
        .name("ojbs-state".to_string())
        .spawn(move || {
            let mut last_error_logged = 0u32;
            while let Ok(job) = rx.recv() {
                match job {
                    StateJob::Snapshot { state, tracker } => {
                        if let Err(e) = state_writer::save(&path, &state, &tracker) {
                            // Throttle: at 10 Hz a persistent failure would flood stderr.
                            last_error_logged += 1;
                            if last_error_logged == 1 || last_error_logged % 100 == 0 {
                                eprintln!(
                                    "[ojbs-agent] state write failed ({}): {e}",
                                    path.display()
                                );
                            }
                        } else {
                            last_error_logged = 0;
                        }
                    }
                    StateJob::Stop(ack) => {
                        let _ = ack.send(());
                        break;
                    }
                }
            }
        });
    match spawned {
        Ok(worker) => StateSink {
            tx,
            worker: Some(worker),
        },
        Err(e) => {
            eprintln!("[ojbs-agent] state worker failed to start: {e}");
            StateSink { tx, worker: None }
        }
    }
}

/// A snapshot job for the Apollo waypoint writer thread.
enum ApolloJob {
    Snapshot(ApolloWaypointSnapshot),
    Stop(mpsc::Sender<()>),
}

struct ApolloSink {
    tx: SyncSender<ApolloJob>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Spawn the background Apollo snapshot writer. Plugin breakpoints only enqueue; the JSON
/// serialization and atomic rename happen here so the game thread never blocks on disk.
fn spawn_apollo_worker(path: PathBuf) -> ApolloSink {
    let (tx, rx) = mpsc::sync_channel::<ApolloJob>(32);
    let spawned = std::thread::Builder::new()
        .name("ojbs-apollo".to_string())
        .spawn(move || {
            let mut last_error_logged = 0u32;
            while let Ok(job) = rx.recv() {
                match job {
                    ApolloJob::Snapshot(snapshot) => {
                        if let Err(e) = snapshot.save(&path) {
                            last_error_logged += 1;
                            if last_error_logged == 1 || last_error_logged % 100 == 0 {
                                eprintln!(
                                    "[ojbs-agent] apollo snapshot write failed ({}): {e}",
                                    path.display()
                                );
                            }
                        } else {
                            last_error_logged = 0;
                        }
                    }
                    ApolloJob::Stop(ack) => {
                        let _ = ack.send(());
                        break;
                    }
                }
            }
        });
    match spawned {
        Ok(worker) => ApolloSink {
            tx,
            worker: Some(worker),
        },
        Err(e) => {
            eprintln!("[ojbs-agent] apollo worker failed to start: {e}");
            ApolloSink { tx, worker: None }
        }
    }
}

/// A snapshot job for the Apollo module-state writer thread.
enum ApolloStateJob {
    Snapshot(ApolloModuleSnapshot),
    Stop(mpsc::Sender<()>),
}

struct ApolloStateSink {
    tx: SyncSender<ApolloStateJob>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Spawn the background Apollo module-state writer. Plugin breakpoints only enqueue; the JSON
/// serialization and atomic rename happen here so the game thread never blocks on disk.
fn spawn_apollo_state_worker(path: PathBuf) -> ApolloStateSink {
    let (tx, rx) = mpsc::sync_channel::<ApolloStateJob>(1);
    let spawned = std::thread::Builder::new()
        .name("ojbs-apollo-state".to_string())
        .spawn(move || {
            let mut last_error_logged = 0u32;
            while let Ok(job) = rx.recv() {
                match job {
                    ApolloStateJob::Snapshot(snapshot) => {
                        if let Err(e) = snapshot.save(&path) {
                            // A queued snapshot is superseded by the next one; throttle logs.
                            last_error_logged += 1;
                            if last_error_logged == 1 || last_error_logged % 100 == 0 {
                                eprintln!(
                                    "[ojbs-agent] apollo-state write failed ({}): {e}",
                                    path.display()
                                );
                            }
                        } else {
                            last_error_logged = 0;
                        }
                    }
                    ApolloStateJob::Stop(ack) => {
                        let _ = ack.send(());
                        break;
                    }
                }
            }
        });
    match spawned {
        Ok(worker) => ApolloStateSink {
            tx,
            worker: Some(worker),
        },
        Err(e) => {
            eprintln!("[ojbs-agent] apollo-state worker failed to start: {e}");
            ApolloStateSink { tx, worker: None }
        }
    }
}

/// A cosmetics refresh job for the background appearance worker.
enum CosmeticJob {
    /// Refresh the appearance cache/snapshot for these UUIDs (local player first).
    Refresh(Vec<String>),
    /// Acknowledge and stop the worker.
    Stop(mpsc::Sender<()>),
}

struct CosmeticSink {
    tx: SyncSender<CosmeticJob>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Lunar install root for the worker: `OJBS_LUNAR_DIR` when set, else `%USERPROFILE%\.lunarclient`.
fn cosmetic_lunar_root() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("OJBS_LUNAR_DIR") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    ojbs_core::cosmetics::default_lunar_root()
}

// ---- Locker 3D preview bridge ----------------------------------------------------------
// Contract with the Java helper (all optional: an older Boot leaves the wrapper IDs at 0):
//   helper -> agent  "preview|request|<id>;<preset>;<yaw>;<pitch>;<zoom>" via the edit ring
//                    (the ring folds '|' inside values; the pipe form is accepted too),
//                    drained by Boot.drainPreviewEdits() (OjbsWorld moves preview entries out
//                    and puts every other pending edit back);
//   agent -> helper  Boot.setPreviewQuads(String[]) with one row per quad,
//                    "p|order|part|kind|depth|x1|y1|z1|...|x4|y4|z4|u1|v1|...|u4|v4".
// The rows are camera space (camera at the origin, -Z forward) in painter order; the Java
// Locker projects them. The asset table below is the only thing shared with the worker.

/// Catalogue entries mirrored into the preview table (a hostile catalogue stays bounded).
const MAX_PREVIEW_ASSETS: usize = 8192;
/// Parsed preview assets kept across Locker selections.
const MAX_CACHED_PREVIEW_ASSETS: usize = 16;
/// Ring entries read per frame (the ring itself caps at 64).
const MAX_PREVIEW_EDITS: usize = 64;

/// One catalogue entry the Locker preview can resolve. The local path is resolved lazily
/// on request, so filling the table does no filesystem work.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PreviewAssetRef {
    resource: String,
    category: String,
    geckolib: bool,
}

/// Cosmetic id -> catalogue resource, filled once by the cosmetics worker from its loaded
/// catalogue (the render thread never parses cosmetics.json).
#[derive(Debug, Default)]
struct PreviewAssetTable {
    entries: std::collections::BTreeMap<i64, PreviewAssetRef>,
}

impl PreviewAssetTable {
    fn fill_from_catalog(&mut self, catalog: &ojbs_core::cosmetics::CosmeticCatalog) {
        if !self.entries.is_empty() {
            return;
        }
        for entry in catalog.entries().take(MAX_PREVIEW_ASSETS) {
            self.entries.insert(
                entry.id,
                PreviewAssetRef {
                    resource: entry.resource.clone(),
                    category: entry.category.clone(),
                    geckolib: entry.geckolib_cosmetic || entry.resource_kind() == "geckolib",
                },
            );
        }
    }

    fn get(&self, id: i64) -> Option<&PreviewAssetRef> {
        self.entries.get(&id)
    }

    fn len(&self) -> usize {
        self.entries.len()
    }
}

/// Render-thread state of the preview bridge (one request in flight at a time).
#[derive(Default)]
struct PreviewState {
    /// Newest ring request already handled. The ring keeps one entry per id+key, so the
    /// entry content is the request identity.
    last_request: Option<String>,
    /// Formatted rows waiting for a successful `Boot.setPreviewQuads` push.
    pending_rows: Option<Vec<String>>,
    /// Parsed assets by cosmetic id (bounded; dropped wholesale when full).
    assets: HashMap<i64, Option<ojbs_render::preview::PreviewAsset>>,
    /// Gecko parse cache across selections (failures are cached too).
    models: ModelCache,
}

impl PreviewState {
    /// One asset by id, parsed once. `None` results are cached so a broken cosmetic is not
    /// re-read every drag event.
    fn asset_for(
        &mut self,
        id: i64,
        table: &PreviewAssetTable,
        lunar_root: Option<&std::path::Path>,
    ) -> Option<ojbs_render::preview::PreviewAsset> {
        if let Some(cached) = self.assets.get(&id) {
            return cached.clone();
        }
        let built = load_preview_asset(&mut self.models, id, table, lunar_root);
        if self.assets.len() >= MAX_CACHED_PREVIEW_ASSETS {
            self.assets.clear();
        }
        self.assets.insert(id, built.clone());
        built
    }
}

/// Resolve one cosmetic to a [`PreviewAsset`]: a GeckoLib descriptor through the shared
/// model cache, or a flat cloak/wings/head quad for an image resource. Unknown ids and
/// unreadable assets answer `None` (the Java pane keeps its 2D fallback).
fn load_preview_asset(
    models: &mut ModelCache,
    id: i64,
    table: &PreviewAssetTable,
    lunar_root: Option<&std::path::Path>,
) -> Option<ojbs_render::preview::PreviewAsset> {
    use ojbs_render::model_parts::{BodyPart, PartRig};
    use ojbs_render::preview::{
        flat_preview, FlatAsset, GeckolibAsset, PreviewAsset, PreviewSource,
    };

    let entry = table.get(id)?;
    let root = lunar_root?;
    let local = ojbs_core::cosmetics::resolve_local_asset(root, &entry.resource)?;
    let name = local.file_name()?.to_str()?.to_ascii_lowercase();
    let is_image = name.ends_with(".webp") || name.ends_with(".png");
    if name.ends_with(".gek.json") || (entry.geckolib && !is_image) {
        let loaded = models.load(&local, Some(root))?;
        let animation = [loaded.descriptor.default_anim.as_str(), loaded.descriptor.animation.as_str()]
            .iter()
            .find(|anim| !anim.is_empty() && loaded.anims.animations.contains_key(**anim))
            .map(|anim| (*anim).to_string());
        Some(PreviewAsset {
            texture: loaded.texture_path.to_string_lossy().into_owned(),
            texture_size: [loaded.model.texture_width, loaded.model.texture_height],
            rig: PartRig::new(),
            source: PreviewSource::Geckolib(Box::new(GeckolibAsset {
                model: loaded.model.clone(),
                animations: loaded.anims.clone(),
                animation,
                attached_part: BodyPart::from_attached_bone(&loaded.descriptor.attached_bone),
            })),
        })
    } else if is_image {
        let category = entry.category.to_ascii_lowercase();
        let mut flat = if category.contains("wing") {
            FlatAsset::wings()
        } else {
            FlatAsset::cloak()
        };
        flat.part = if ["hat", "bandana", "glasses", "mask", "headwear"]
            .iter()
            .any(|head| category.contains(head))
        {
            BodyPart::Headwear
        } else {
            BodyPart::from_name(&category).unwrap_or(BodyPart::Body)
        };
        Some(flat_preview(
            local.to_string_lossy().into_owned(),
            [1.0, 1.0],
            flat,
        ))
    } else {
        None
    }
}

/// Build the wire rows for one preview request. The camera starts from the Lunar preset
/// and applies the Locker's drag/zoom; an unbuildable asset answers an empty row set so the
/// Java pane falls back instead of showing the previous item.
fn build_preview_rows(
    state: &mut PreviewState,
    table: &PreviewAssetTable,
    lunar_root: Option<&std::path::Path>,
    request: &render::PreviewRequest,
) -> Vec<String> {
    use ojbs_render::preview::{build_preview, PreviewCamera, LOCKER_PREVIEW_ZOOM, ZOOM_MAX, ZOOM_MIN};

    let Some(asset) = state.asset_for(request.cosmetic_id, table, lunar_root) else {
        return Vec::new();
    };
    let mut camera = PreviewCamera::new(request.preset);
    camera.yaw = request.yaw;
    camera.pitch = request.pitch;
    // The request's zoom is the Locker widget multiplier; the base zoom is Lunar's 0.65.
    camera.zoom = (LOCKER_PREVIEW_ZOOM * request.zoom).clamp(ZOOM_MIN, ZOOM_MAX);
    match build_preview(&asset, 0.0, &camera) {
        Ok(scene) => render::preview_rows(&scene.quads),
        Err(_) => Vec::new(),
    }
}

/// Frames between forced re-reads of the Apollo waypoint set (expiring beams/borders).
const WAYPOINT_RECHECK_FRAMES: u32 = 40;
/// Bounded 3D waypoint push caps (mirror `OjbsWorld`'s static array sizes).
const MAX_PUSH_BEAMS: usize = 64;
const MAX_PUSH_BORDERS: usize = 8;
const MAX_PUSH_HIGHLIGHTS: usize = 64;
const MAX_PUSH_LABELS: usize = 64;
const MAX_PUSH_LABEL_CHARS: usize = 32;

/// One bounded waypoint batch ready for [`render::push_waypoints`].
#[derive(Default)]
struct WaypointPush {
    beams: Vec<render::BeamPush>,
    borders: Vec<render::BorderPush>,
    highlights: Vec<render::HighlightPush>,
    labels: Vec<render::LabelPush>,
}

fn waypoint_signature(
    beams: &[render::BeamPush],
    borders: &[render::BorderPush],
    highlights: &[render::HighlightPush],
    labels: &[render::LabelPush],
) -> u64 {
    if beams.is_empty() && borders.is_empty() && highlights.is_empty() && labels.is_empty() {
        return 0;
    }
    let mut sig = render::Sig::new();
    for beam in beams {
        sig.int(beam.x as i64);
        sig.int(beam.y as i64);
        sig.int(beam.z as i64);
        sig.int(beam.color as i64);
        sig.int(beam.through_blocks as i64);
    }
    for border in borders {
        for value in [
            border.min_x,
            border.min_z,
            border.max_x,
            border.max_z,
        ] {
            sig.int(value as i64);
        }
        sig.int(border.color as i64);
    }
    for highlight in highlights {
        sig.int(highlight.x as i64);
        sig.int(highlight.y as i64);
        sig.int(highlight.z as i64);
        sig.int(highlight.color as i64);
        sig.float(highlight.line_width);
    }
    for label in labels {
        sig.text(&label.text);
        sig.double(label.x);
        sig.double(label.y);
        sig.double(label.z);
        sig.int(label.color as i64);
    }
    sig.0
}

fn clamp_coord(value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value.clamp(-30_000_000.0, 30_000_000.0) as i32
}

fn truncate_label(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars().take(MAX_PUSH_LABEL_CHARS) {
        out.push(ch);
    }
    out
}

/// Fan the bounded Apollo state into the flat push structs `OjbsWorld` consumes. No JNI here.
fn build_waypoint_push(
    waypoints: &[DisplayWaypoint],
    beams: &[DisplayBeaconBeam],
    borders: &[DisplayBorder],
) -> WaypointPush {
    let mut push = WaypointPush::default();
    for beam in beams {
        if push.beams.len() >= MAX_PUSH_BEAMS {
            break;
        }
        let Some(location) = &beam.location else {
            continue;
        };
        push.beams.push(render::BeamPush {
            x: location.x,
            y: location.y,
            z: location.z,
            color: beam.color.unwrap_or(0xFFFF_FFFF),
            through_blocks: true,
        });
    }
    for waypoint in waypoints {
        if !waypoint.show_beam {
            continue;
        }
        if push.beams.len() >= MAX_PUSH_BEAMS {
            break;
        }
        push.beams.push(render::BeamPush {
            x: waypoint.location.x,
            y: waypoint.location.y,
            z: waypoint.location.z,
            color: waypoint.color.unwrap_or(0xFFFF_FFFF),
            through_blocks: true,
        });
    }
    for border in borders {
        if push.borders.len() >= MAX_PUSH_BORDERS {
            break;
        }
        let Some(bounds) = &border.bounds else {
            continue;
        };
        let (ax, bx) = (clamp_coord(bounds.min_x), clamp_coord(bounds.max_x));
        let (az, bz) = (clamp_coord(bounds.min_z), clamp_coord(bounds.max_z));
        push.borders.push(render::BorderPush {
            min_x: ax.min(bx),
            min_z: az.min(bz),
            max_x: ax.max(bx),
            max_z: az.max(bz),
            color: border.color.unwrap_or(0xFFFF_FFFF),
        });
    }
    for waypoint in waypoints {
        if !waypoint.highlight_block {
            continue;
        }
        if push.highlights.len() >= MAX_PUSH_HIGHLIGHTS {
            break;
        }
        push.highlights.push(render::HighlightPush {
            x: waypoint.location.x,
            y: waypoint.location.y,
            z: waypoint.location.z,
            color: waypoint.color.unwrap_or(0xFFFF_FFFF),
            line_width: waypoint.highlight_block_line_width.clamp(1.0, 4.0),
        });
    }
    for waypoint in waypoints {
        if push.labels.len() >= MAX_PUSH_LABELS {
            break;
        }
        if waypoint
            .style
            .as_ref()
            .is_some_and(|style| !style.show_text)
        {
            continue;
        }
        let text = truncate_label(&waypoint.name);
        if text.is_empty() {
            continue;
        }
        push.labels.push(render::LabelPush::new(
            text,
            waypoint.location.x as f64 + 0.5,
            waypoint.location.y as f64 + 1.0,
            waypoint.location.z as f64 + 0.5,
            waypoint.color.unwrap_or(0xFFFF_FFFF),
        ));
    }
    push
}

/// Rebuild the shared display strings from the worker's current cache/catalogue state. Called
/// on the worker thread only (never touches JNI); the render thread picks the result up by
/// comparing `AppearanceDisplay::revision`.
fn publish_display(
    shared: &Mutex<AppearanceDisplayState>,
    scenes: &Mutex<RenderSceneState>,
    cache: &mut TextureCache,
    models: &mut ModelCache,
    refresher: &ojbs_cosmetics::AppearanceRefresher,
    lunar_root: Option<&std::path::Path>,
    now_ms: u64,
    time_seconds: f32,
) {
    let snapshot = ojbs_core::cosmetics::build_appearance_snapshot(
        refresher.cache(),
        refresher.catalog(),
        lunar_root,
        now_ms,
    );
    render_scene::update_render_scene(scenes, Some(&snapshot), cache, models, time_seconds);
    let Ok(mut state) = shared.lock() else {
        return;
    };
    let next = derive_display(&state.display, Some(&snapshot), state.self_uuid.as_deref());
    state.display = next;
}

/// Spawn the background appearance worker. The tick hook only collects UUIDs and `try_send`s
/// them; cache/catalogue loading, network refresh (`max 4` requests per tick), atomic cache
/// and snapshot writes, and display-string derivation all happen here so the game thread never
/// blocks.
fn spawn_cosmetic_worker(
    cache_path: PathBuf,
    snapshot_path: PathBuf,
    display: Arc<Mutex<AppearanceDisplayState>>,
    scenes: Arc<Mutex<RenderSceneState>>,
    preview_assets: Arc<Mutex<PreviewAssetTable>>,
) -> CosmeticSink {
    let (tx, rx) = mpsc::sync_channel::<CosmeticJob>(1);
    let spawned = std::thread::Builder::new()
        .name("ojbs-cosmetics".to_string())
        .spawn(move || {
            let lunar_root = cosmetic_lunar_root();
            let publish_root = lunar_root.clone();
            let mut texture_cache = TextureCache::default();
            let mut model_cache = ModelCache::default();
            let started = std::time::Instant::now();
            let mut refresher = ojbs_cosmetics::AppearanceRefresher::load(
                cache_path.clone(),
                snapshot_path,
                lunar_root,
            );
            // Mirror the catalogue once for the Locker preview: ids only, no filesystem work
            // here (the render thread resolves a path when an item is actually previewed).
            if let Ok(mut table) = preview_assets.lock() {
                table.fill_from_catalog(refresher.catalog());
            }
            if let Some(err) = refresher.cache_corrupt_error() {
                eprintln!(
                    "[ojbs-agent] cosmetics: cache {} not loaded ({err}); starting empty",
                    cache_path.display()
                );
            }
            if !refresher.catalog_present() {
                if let Some(err) = refresher.catalog_error() {
                    eprintln!(
                        "[ojbs-agent] cosmetics: {err}; refreshing metadata only (no catalogue/assets)"
                    );
                }
            }
            while let Ok(job) = rx.recv() {
                match job {
                    CosmeticJob::Refresh(uuids) => {
                        let mut fetch = ojbs_cosmetics::fetch_outcome;
                        let now = ojbs_core::cosmetics::now_ms();
                        let report = refresher.process(
                            &uuids,
                            now,
                            ojbs_cosmetics::MAX_REFRESH_REQUESTS,
                            &mut fetch,
                        );
                        if report.should_log() {
                            eprintln!("[ojbs-agent] cosmetics: {}", report.log_line());
                        }
                        publish_display(
                            &display,
                            &scenes,
                            &mut texture_cache,
                            &mut model_cache,
                            &refresher,
                            publish_root.as_deref(),
                            now,
                            started.elapsed().as_secs_f32(),
                        );
                    }
                    CosmeticJob::Stop(ack) => {
                        publish_display(
                            &display,
                            &scenes,
                            &mut texture_cache,
                            &mut model_cache,
                            &refresher,
                            publish_root.as_deref(),
                            ojbs_core::cosmetics::now_ms(),
                            started.elapsed().as_secs_f32(),
                        );
                        let _ = ack.send(());
                        break;
                    }
                }
            }
        });
    match spawned {
        Ok(worker) => CosmeticSink {
            tx,
            worker: Some(worker),
        },
        Err(e) => {
            eprintln!("[ojbs-agent] cosmetics worker failed to start: {e}");
            CosmeticSink { tx, worker: None }
        }
    }
}

/// Replay capture state: the recorder is created lazily on the first hook that
/// feeds it and dropped when its writer can no longer take a session.
struct ReplayState {
    recorder: Option<ReplayRecorder<SystemClock, ReplaySink>>,
    /// Set after a recorder panic or the final VM-death/unload stop: the
    /// recorder is never called again (a failed recorder must not break a hook).
    closed: bool,
}

impl ReplayState {
    fn new() -> Self {
        Self {
            recorder: None,
            closed: false,
        }
    }

    /// Disable replay for the rest of the session, with one log line.
    fn fail(&mut self) {
        if !self.closed {
            eprintln!("[ojbs-agent] replay recorder failed; disabled for this session");
        }
        self.closed = true;
        self.recorder = None;
    }
}

/// One tick's view of the world, for the replay join/leave trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorldPresence {
    /// World and local player are both set: a session can record.
    Loaded,
    /// World set, player not yet: a transition (respawn/dimension), not a leave.
    Loading,
    /// No world: disconnected or not joined yet.
    Gone,
}

/// Fold `ave.f` (world) / `ave.h` (player) presence into [`WorldPresence`].
fn world_presence(world: bool, player: bool) -> WorldPresence {
    match (world, player) {
        (true, true) => WorldPresence::Loaded,
        (true, false) => WorldPresence::Loading,
        (false, _) => WorldPresence::Gone,
    }
}

/// What the replay wiring does for one world observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReplayAction {
    Start,
    Stop,
    None,
}

/// Pure join/leave decision: one recording per continuous world presence.
fn replay_action(recording: bool, presence: WorldPresence) -> ReplayAction {
    match (recording, presence) {
        (false, WorldPresence::Loaded) => ReplayAction::Start,
        (true, WorldPresence::Gone) => ReplayAction::Stop,
        _ => ReplayAction::None,
    }
}

pub struct OjbsAgent {
    config: OnceLock<Config>,
    counters: Counters,
    hooks: Mutex<HookState>,
    waypoint_sink: Mutex<Option<WaypointSink>>,
    state_sink: Mutex<Option<StateSink>>,
    cosmetic_sink: Mutex<Option<CosmeticSink>>,
    /// Live server-provided waypoints decoded from the `lunar:apollo` plugin channel.
    apollo_waypoints: Mutex<ApolloWaypoints>,
    apollo_sink: Mutex<Option<ApolloSink>>,
    /// Bounded module state (beams, borders, cooldowns, notifications, titles, team, staff
    /// mods, configurable settings) decoded from the Apollo channels.
    apollo_modules: ApolloModuleState,
    apollo_state_sink: Mutex<Option<ApolloStateSink>>,
    /// Bumped whenever the Apollo waypoint/beam/border state changes, so the render thread
    /// only re-reads and re-pushes the 3D waypoint set when it actually moved.
    apollo_render_revision: AtomicU64,
    /// Unsupported Apollo message types already logged, bounded so a hostile server cannot
    /// grow it (see `MAX_LOGGED_UNSUPPORTED_TYPES`).
    apollo_unsupported: Mutex<HashSet<String>>,
    /// Packet class -> is `im` (C17PacketCustomPayload), so the generic outbound breakpoint
    /// does not pay a `GetClassSignature` JVMTI call for every packet.
    payload_out_classes: Mutex<HashMap<usize, bool>>,
    /// True once the Apollo `PlayerHandshakeMessage` was sent for the current join. Reset when
    /// an outbound `MC|Brand` is processed (sent once per join). Atomic so no lock is held
    /// across the JNI send call.
    apollo_handshake_sent: AtomicBool,
    /// Set after the first failed injected-payload send so a missing class/method logs once.
    apollo_send_failure_logged: AtomicBool,
    /// Class-byte transform pipeline; armed from `transform=` at load time.
    transformer: OnceLock<transformer::Transformer>,
    /// Classes actually transformed by the pipeline. `ClassPrepare` for one of these defines
    /// the callback host (`ojbs/Hooks`) in that class's own loader before it can run.
    transformed_names: Mutex<HashSet<String>>,
    /// Set after the first `Allocate` failure so a broken allocation logs once.
    transform_set_failed: AtomicBool,
    /// Lazy in-game Java helper state (`ave.h()V` frame hook).
    render: Mutex<render::RenderState>,
    /// Route A appearance display strings: tick hook records `self_uuid`, the background
    /// cosmetics worker writes `display`, the render thread reads `display` and pushes it into
    /// the Java helper when `revision` changes.
    appearance_display: Arc<Mutex<AppearanceDisplayState>>,
    /// In-world cosmetics scene (decoded cloak/wings textures + attachments) built by the same
    /// worker; the render thread pushes `scene` into `OjbsWorld` when `revision` changes.
    render_scene: Arc<Mutex<RenderSceneState>>,
    /// Locker preview bridge: catalogue id -> resource (filled by the worker) and the
    /// render-thread request/asset cache.
    preview_assets: Arc<Mutex<PreviewAssetTable>>,
    preview: Mutex<PreviewState>,
    /// Replay capture (`replay=`): hooks only enqueue; the writer thread owns the file.
    replay: Mutex<ReplayState>,
    /// Method ids armed only for replay's inbound packet capture
    /// (`ek.a(ChannelHandlerContext, ff)`); not part of `HookKind`.
    replay_in_methods: Mutex<HashSet<usize>>,
    /// Latest world-tracker summary: published by the tracker thread, read by the tick
    /// snapshot. Bounded (8 nearest entities, 15 score rows, 64 team rows).
    tracker_summary: Arc<Mutex<TrackerSnapshot>>,
    /// Background tracker worker; the inbound packet hook only enqueues into it.
    tracker_sink: Mutex<Option<state_writer::TrackerSink>>,
    /// Packets dropped because the tracker queue was full (logged throttled).
    tracker_drops: AtomicU64,
}

impl Default for OjbsAgent {
    fn default() -> Self {
        Self {
            config: OnceLock::new(),
            counters: Counters::default(),
            hooks: Mutex::new(HookState::default()),
            waypoint_sink: Mutex::new(None),
            state_sink: Mutex::new(None),
            cosmetic_sink: Mutex::new(None),
            apollo_waypoints: Mutex::new(ApolloWaypoints::new()),
            apollo_sink: Mutex::new(None),
            apollo_modules: ApolloModuleState::new(),
            apollo_state_sink: Mutex::new(None),
            apollo_render_revision: AtomicU64::new(0),
            apollo_unsupported: Mutex::new(HashSet::new()),
            payload_out_classes: Mutex::new(HashMap::new()),
            apollo_handshake_sent: AtomicBool::new(false),
            apollo_send_failure_logged: AtomicBool::new(false),
            transformer: OnceLock::new(),
            transformed_names: Mutex::new(HashSet::new()),
            transform_set_failed: AtomicBool::new(false),
            render: Mutex::new(render::RenderState::default()),
            appearance_display: Arc::new(Mutex::new(AppearanceDisplayState::default())),
            render_scene: Arc::new(Mutex::new(RenderSceneState::default())),
            preview_assets: Arc::new(Mutex::new(PreviewAssetTable::default())),
            preview: Mutex::new(PreviewState::default()),
            replay: Mutex::new(ReplayState::new()),
            replay_in_methods: Mutex::new(HashSet::new()),
            tracker_summary: Arc::new(Mutex::new(TrackerSnapshot::default())),
            tracker_sink: Mutex::new(None),
            tracker_drops: AtomicU64::new(0),
        }
    }
}

impl OjbsAgent {
    fn config(&self) -> &Config {
        static FALLBACK: OnceLock<Config> = OnceLock::new();
        self.config
            .get()
            .unwrap_or_else(|| FALLBACK.get_or_init(Config::default))
    }

    fn arm(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, class: jni::jclass, name: &CStr, sig: &CStr, kind: HookKind) {
        let display_name = name.to_string_lossy();
        let display_sig = sig.to_string_lossy();
        let mid = unsafe { jni.get_method_id_cstr(class, name, sig) };
        let Some(mid) = mid else {
            if jni.exception_check() {
                jni.exception_clear();
            }
            eprintln!("[ojbs-agent] hook {} not armed: method {display_name}{display_sig} not found", kind.label());
            return;
        };
        let start = match unsafe { jvmti.get_method_location(mid) } {
            Ok((start, _end)) => start,
            Err(e) => {
                eprintln!("[ojbs-agent] hook {} location failed: {e:?}", kind.label());
                return;
            }
        };
        if let Err(e) = unsafe { jvmti.set_breakpoint(mid, start) } {
            eprintln!("[ojbs-agent] hook {} set_breakpoint failed: {e:?}", kind.label());
            return;
        }
        // RE-ARM NOTE: the VM clears breakpoints on any RedefineClasses and the
        // stored jmethodIDs may then name the obsolete method version. If a
        // retransform= / redefine path is ever added, it must, in the same change:
        // clear `HookState.breakpoints` (and every cached jmethodID in render.rs),
        // re-run this arming pass after the redefinition, and re-resolve IDs
        // instead of reusing them (IsMethodObsolete tells the two apart).
        let armed = self.hooks.lock().map(|mut state| {
            state.breakpoints.insert(mid as usize, kind);
            state.armed += 1;
        });
        if armed.is_ok() {
            eprintln!(
                "[ojbs-agent] hook {} armed at {display_name}{display_sig}#{start}",
                kind.label()
            );
        }
    }

    /// Handle an inbound chat packet (`fy`) at breakpoint on `bcy.a(Lfy;)V`.
    fn on_chat(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, thread: jni::jthread) {
        unsafe {
            let Ok(packet) = jvmti.get_local_object(thread, 0, 1) else {
                return;
            };
            if packet.is_null() {
                return;
            }
            let packet_cls = jni.get_object_class(packet);
            let mut component = std::ptr::null_mut();
            let mut chat_type = None;
            let mut text = String::new();
            if let Some(comp_fid) = jni.get_field_id_cstr(packet_cls, c"a", c"Leu;") {
                component = jni.get_object_field(packet, comp_fid);
                chat_type = jni
                    .get_field_id_cstr(packet_cls, c"b", c"B")
                    .map(|fid| jni.get_byte_field(packet, fid));
                if jni.exception_check() {
                    jni.exception_clear();
                } else if !component.is_null() {
                    text = component_text(jni, component, c"c")
                        .or_else(|| component_text(jni, component, c"e"))
                        .unwrap_or_default();
                }
            } else {
                clear_exc(jni);
            }
            if !component.is_null() {
                jni.delete_local_ref(component);
            }
            jni.delete_local_ref(packet_cls);
            jni.delete_local_ref(packet);

            let count = self
                .hooks
                .lock()
                .map(|mut state| {
                    state.chat_messages += 1;
                    state.chat_messages
                })
                .unwrap_or(0);
            let kind = chat_type.map(|t| t.to_string()).unwrap_or_else(|| "?".into());
            eprintln!("[ojbs-agent] chat #{count} type={kind}: {text}");
            let coords = hooks::extract_coords(&text);
            for c in &coords {
                eprintln!("[ojbs-agent] waypoint: {} (from chat)", coords_label(*c));
            }
            if !coords.is_empty() {
                self.queue_chat_waypoints(&text, &coords);
            }
        }
    }

    /// Hand chat-derived coordinates to the background writer. The breakpoint callback only
    /// enqueues; store loading, de-duplication and saving happen off the game thread.
    fn queue_chat_waypoints(&self, text: &str, coords: &[hooks::Coords]) {
        let config = self.config();
        let Some(path) = config.waypoints.clone() else {
            return;
        };
        let Ok(mut guard) = self.waypoint_sink.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(spawn_waypoint_worker(
                path,
                config.server.clone(),
                config.world.clone(),
                config.dimension,
            ));
        }
        let Some(sink) = guard.as_ref() else {
            return;
        };
        let job = WaypointJob::Add {
            text: text.to_string(),
            coords: coords.to_vec(),
        };
        match sink.tx.try_send(job) {
            Ok(()) => {}
            Err(mpsc::TrySendError::Full(_)) => {
                eprintln!("[ojbs-agent] waypoint queue full; dropping chat waypoint");
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                eprintln!("[ojbs-agent] waypoint worker stopped; dropping chat waypoint");
            }
        }
    }

    /// Drain queued waypoint writes at shutdown and stop the worker.
    fn flush_waypoints(&self) {
        let sink = self
            .waypoint_sink
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        let Some(sink) = sink else {
            return;
        };
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = sink.tx.send(WaypointJob::Flush(ack_tx)).is_ok();
        let flushed = sent && ack_rx.recv_timeout(Duration::from_secs(2)).is_ok();
        if flushed {
            if let Some(worker) = sink.worker {
                let _ = worker.join();
            }
        } else {
            eprintln!("[ojbs-agent] waypoint flush timed out; leaving the worker to finish");
        }
    }

    /// Handle an inbound custom payload packet (`gg`) at breakpoint on `bcy.a(Lgg;)V`.
    ///
    /// Payload sizes are bounded before any allocation: `lunar:apollo` by
    /// `apollo::MAX_MESSAGE_BYTES`, `apollo:json` by `apollo_client::MAX_JSON_BYTES`, and a
    /// server `REGISTER` list by `apollo_client::MAX_REGISTER_BYTES`. Unreadable payloads log
    /// gracefully and never propagate an exception into the game.
    fn on_payload_in(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, thread: jni::jthread) {
        unsafe {
            let Ok(packet) = jvmti.get_local_object(thread, 0, 1) else {
                return;
            };
            if packet.is_null() {
                return;
            }
            let cls = jni.get_object_class(packet);
            let channel =
                read_string_field(jni, cls, packet, c"a").unwrap_or_else(|| "<null>".into());
            let is_apollo = channel == apollo::CHANNEL;
            let is_apollo_json = channel == apollo_client::JSON_CHANNEL;
            let is_register = channel == apollo_client::REGISTER_CHANNEL;
            let bytes = if is_apollo {
                read_buffer_bytes(
                    jni,
                    cls,
                    packet,
                    c"b",
                    c"Lem;",
                    apollo::MAX_MESSAGE_BYTES,
                )
            } else if is_apollo_json {
                read_buffer_bytes(
                    jni,
                    cls,
                    packet,
                    c"b",
                    c"Lem;",
                    apollo_client::MAX_JSON_BYTES,
                )
            } else if is_register {
                read_buffer_bytes(
                    jni,
                    cls,
                    packet,
                    c"b",
                    c"Lem;",
                    apollo_client::MAX_REGISTER_BYTES,
                )
            } else {
                None
            };
            let len = match &bytes {
                Some(b) => Some(b.len()),
                None => read_buffer_len(jni, cls, packet, c"b", c"Lem;")
                    .filter(|n| *n >= 0)
                    .map(|n| n as usize),
            };
            // Replay capture: the Apollo paths above already hold the bytes; every other
            // channel is read here, bounded by the record cap. Non-consuming getBytes.
            let replay_bytes = if self.config().replay.is_some() && bytes.is_none() {
                read_buffer_bytes(
                    jni,
                    cls,
                    packet,
                    c"b",
                    c"Lem;",
                    replay_recording::MAX_RECORD_BYTES,
                )
            } else {
                None
            };
            let net_handler = jvmti
                .get_local_object(thread, 0, 0)
                .ok()
                .filter(|h| !h.is_null());
            // Replay: the whole-packet hook records this packet when it is armed; the
            // channel fallback below only runs when it did not.
            let recorded =
                self.replay_in_armed() && self.replay_packet(jni, Direction::Inbound, packet);
            jni.delete_local_ref(cls);
            jni.delete_local_ref(packet);
            let count = self
                .hooks
                .lock()
                .map(|mut state| {
                    state.payloads_in += 1;
                    state.payloads_in
                })
                .unwrap_or(0);
            let len_text = len
                .map(|b| b.to_string())
                .unwrap_or_else(|| "?".into());
            eprintln!("[ojbs-agent] payload-in #{count} channel={channel} bytes={len_text}");
            // Replay: every inbound plugin message, with the bytes already read above,
            // unless the whole-packet hook already recorded it.
            if !recorded {
                self.replay_payload(
                    Direction::Inbound,
                    &channel,
                    bytes.as_deref().or(replay_bytes.as_deref()),
                );
            }
            if is_apollo {
                match bytes {
                    Some(bytes) => match apollo::decode_any_ext(&bytes) {
                        Ok(message) => {
                            // Unsupported types log once each; handled messages log every
                            // time (waypoints keep their old per-message behavior).
                            if message.is_unsupported() {
                                let name = bounded_type_name(message.type_name());
                                if self.should_log_unsupported(name) {
                                    eprintln!("[ojbs-agent] apollo-in unsupported type={name}");
                                }
                            } else {
                                eprintln!(
                                    "[ojbs-agent] apollo-in {} ({})",
                                    message.summary(),
                                    message.type_name()
                                );
                            }
                            self.apply_apollo_ext(&message);
                        }
                        Err(e) => eprintln!(
                            "[ojbs-agent] apollo decode failed ({} bytes): {e}",
                            bytes.len()
                        ),
                    },
                    None => eprintln!("[ojbs-agent] apollo payload unreadable"),
                }
            } else if is_apollo_json {
                match &bytes {
                    Some(raw) => match apollo_client::json_message(raw) {
                        Ok(message) => {
                            if message.is_unsupported() {
                                let name = bounded_type_name(message.type_name());
                                if self.should_log_unsupported(name) {
                                    eprintln!(
                                        "[ojbs-agent] payload-in #{count} apollo-json unsupported type={name}"
                                    );
                                }
                            } else {
                                eprintln!(
                                    "[ojbs-agent] payload-in #{count} apollo-json type={}",
                                    message.type_name()
                                );
                            }
                            self.apply_apollo_ext(&message.message);
                        }
                        Err(e) => eprintln!(
                            "[ojbs-agent] payload-in #{count} apollo-json decode failed ({} bytes, type={}): {e}",
                            raw.len(),
                            apollo_client::json_type(raw).as_deref().unwrap_or("<missing>")
                        ),
                    },
                    None => eprintln!(
                        "[ojbs-agent] payload-in #{count} apollo-json unreadable (bytes={len_text})"
                    ),
                }
            } else if is_register {
                // A server REGISTER arrives on join; it opens the replay even when the
                // outbound MC|Brand hook is off.
                if self.config().replay.is_some() {
                    let join = read_join_info(jni, net_handler.unwrap_or(std::ptr::null_mut()));
                    self.replay_join(join);
                }
                match &bytes {
                    Some(raw) => {
                        let channels = apollo_client::parse_register_channels(raw);
                        let wants_apollo = apollo_client::register_mentions_apollo(raw);
                        eprintln!(
                            "[ojbs-agent] payload-in #{count} register channels=\"{}\" apollo={wants_apollo}",
                            channels.join(",")
                        );
                        if wants_apollo && self.config().apollo_register {
                            if let Some(handler) = net_handler {
                                // Lunar replies with the intersection of its known channel set and
                                // the server's REGISTER list (NUL-joined, only if non-empty).
                                if let Some(reply) =
                                    apollo_client::register_intersection_reply_bytes(raw)
                                {
                                    let _ = self.send_custom_payload(
                                        jni,
                                        handler,
                                        apollo_client::REGISTER_CHANNEL,
                                        &reply,
                                    );
                                }
                                self.send_apollo_handshake(jni, handler);
                            } else {
                                eprintln!(
                                    "[ojbs-agent] apollo: handshake skipped (no NetHandlerPlayClient)"
                                );
                            }
                        }
                    }
                    None => eprintln!(
                        "[ojbs-agent] payload-in #{count} register payload unreadable (bytes={len_text})"
                    ),
                }
            }
            if let Some(handler) = net_handler {
                jni.delete_local_ref(handler);
            }
        }
    }

    /// Apply a decoded Apollo message to the live server-waypoint state and persist the
    /// snapshot when `apollo=<file>` is configured.
    fn apply_apollo(&self, message: &apollo::ApolloMessage) {
        let snapshot = match self.apollo_waypoints.lock() {
            Ok(mut state) => {
                if !state.apply(message) {
                    return;
                }
                self.apollo_render_revision.fetch_add(1, Ordering::Relaxed);
                state.snapshot()
            }
            Err(_) => return,
        };
        let Some(path) = self.config().apollo.clone() else {
            return;
        };
        let Ok(mut guard) = self.apollo_sink.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(spawn_apollo_worker(path));
        }
        let Some(sink) = guard.as_ref() else {
            return;
        };
        match sink.tx.try_send(ApolloJob::Snapshot(snapshot)) {
            Ok(()) => {}
            Err(mpsc::TrySendError::Full(_)) => {
                eprintln!("[ojbs-agent] apollo snapshot queue full; dropping update");
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                eprintln!("[ojbs-agent] apollo writer stopped; snapshot not written");
            }
        }
    }

    /// Apply a decoded extended Apollo message: waypoint variants keep feeding the existing
    /// waypoint state machine, every module message updates [`ApolloModuleState`]. The module
    /// snapshot is queued for the background writer when `apollo-state=<file>` is configured.
    fn apply_apollo_ext(&self, message: &apollo::ApolloAnyMessage) {
        if let Some(waypoint) = message.as_waypoint() {
            self.apply_apollo(waypoint);
        }
        if self.apollo_modules.apply(message) {
            self.apollo_render_revision.fetch_add(1, Ordering::Relaxed);
            self.queue_apollo_state();
        }
    }

    /// True exactly once per unsupported type name (bounded set, no log spam).
    fn should_log_unsupported(&self, type_name: &str) -> bool {
        let type_name = bounded_type_name(type_name);
        let Ok(mut seen) = self.apollo_unsupported.lock() else {
            return false;
        };
        if seen.contains(type_name) {
            return false;
        }
        if seen.len() >= MAX_LOGGED_UNSUPPORTED_TYPES {
            return false;
        }
        seen.insert(type_name.to_string());
        true
    }

    /// Hand the current module-state snapshot to the background writer, spawning it on first
    /// use. The state lock is released before the sink is touched.
    fn queue_apollo_state(&self) {
        let Some(path) = self.config().apollo_state.clone() else {
            return;
        };
        let snapshot = self.apollo_modules.snapshot();
        let Ok(mut guard) = self.apollo_state_sink.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(spawn_apollo_state_worker(path));
        }
        let Some(sink) = guard.as_ref() else {
            return;
        };
        match sink.tx.try_send(ApolloStateJob::Snapshot(snapshot)) {
            Ok(()) => {}
            // The queued snapshot is superseded by the next change; the final state is
            // flushed on unload.
            Err(mpsc::TrySendError::Full(_)) => {}
            Err(mpsc::TrySendError::Disconnected(_)) => {
                eprintln!("[ojbs-agent] apollo-state writer stopped; snapshot not written");
            }
        }
    }

    /// Persist the final module state, then stop and join the writer.
    fn flush_apollo_state(&self) {
        let sink = self
            .apollo_state_sink
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        let Some(sink) = sink else {
            return;
        };
        // Ensure the latest state is the last snapshot the worker sees.
        if self.config().apollo_state.is_some() {
            let _ = sink
                .tx
                .send(ApolloStateJob::Snapshot(self.apollo_modules.snapshot()));
        }
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = sink.tx.send(ApolloStateJob::Stop(ack_tx)).is_ok();
        let stopped = sent && ack_rx.recv_timeout(Duration::from_secs(2)).is_ok();
        if stopped {
            if let Some(worker) = sink.worker {
                let _ = worker.join();
            }
        } else {
            eprintln!("[ojbs-agent] apollo-state flush timed out; leaving the writer to finish");
        }
    }

    /// Drain queued Apollo snapshot writes at shutdown and stop the writer.
    fn flush_apollo(&self) {
        let sink = self
            .apollo_sink
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        let Some(sink) = sink else {
            return;
        };
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = sink.tx.send(ApolloJob::Stop(ack_tx)).is_ok();
        let stopped = sent && ack_rx.recv_timeout(Duration::from_secs(2)).is_ok();
        if stopped {
            if let Some(worker) = sink.worker {
                let _ = worker.join();
            }
        } else {
            eprintln!("[ojbs-agent] apollo snapshot flush timed out; leaving the writer to finish");
        }
    }

    /// True when `cls` is `im` (C17PacketCustomPayload), cached per packet class so the
    /// generic outbound breakpoint does not call `GetClassSignature` for every packet.
    fn payload_out_class(&self, jvmti: &JvmtiRef<'_>, cls: jni::jclass) -> bool {
        let key = cls as usize;
        if let Ok(map) = self.payload_out_classes.lock() {
            if let Some(is_im) = map.get(&key) {
                return *is_im;
            }
        }
        let is_im = match unsafe { jvmti.get_class_signature(cls) } {
            Ok((sig, _)) => sig == "Lim;",
            Err(_) => false,
        };
        if let Ok(mut map) = self.payload_out_classes.lock() {
            if map.len() < 512 {
                map.insert(key, is_im);
            }
        }
        is_im
    }

    /// Handle an outbound packet at breakpoint on `bcy.a(Lff;)V` when the runtime class is `im`
    /// (C17PacketCustomPayload).
    fn on_payload_out(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, thread: jni::jthread) {
        unsafe {
            let Ok(packet) = jvmti.get_local_object(thread, 0, 1) else {
                return;
            };
            if packet.is_null() {
                return;
            }
            let cls = jni.get_object_class(packet);
            let is_im = self.payload_out_class(jvmti, cls);
            // Replay: every outbound packet, not only plugin messages. The plugin-message
            // record below is skipped when this one took the packet.
            let recorded = self.replay_packet(jni, Direction::Outbound, packet);
            if !is_im {
                jni.delete_local_ref(cls);
                jni.delete_local_ref(packet);
                return;
            }
            let channel = read_string_field(jni, cls, packet, c"a").unwrap_or_else(|| "<null>".into());
            let bytes = read_buffer_len(jni, cls, packet, c"b", c"Lem;");
            // Replay needs the payload bytes, not just the length; bounded, non-consuming.
            let replay_bytes = if self.config().replay.is_some() {
                read_buffer_bytes(
                    jni,
                    cls,
                    packet,
                    c"b",
                    c"Lem;",
                    replay_recording::MAX_RECORD_BYTES,
                )
            } else {
                None
            };
            let net_handler = jvmti.get_local_object(thread, 0, 0).ok().filter(|h| !h.is_null());
            jni.delete_local_ref(cls);
            jni.delete_local_ref(packet);
            let count = self
                .hooks
                .lock()
                .map(|mut state| {
                    state.payloads_out += 1;
                    state.payloads_out
                })
                .unwrap_or(0);
            eprintln!(
                "[ojbs-agent] payload-out #{count} channel={channel} bytes={}",
                bytes.map(|b| b.to_string()).unwrap_or_else(|| "?".into())
            );
            // Replay: the outbound plugin message, and the session opens on MC|Brand
            // (the client's once-per-join marker, independent of the Apollo register).
            if !recorded {
                self.replay_payload(Direction::Outbound, &channel, replay_bytes.as_deref());
            }
            if channel == "MC|Brand" && self.config().replay.is_some() {
                let join = read_join_info(jni, net_handler.unwrap_or(std::ptr::null_mut()));
                self.replay_join(join);
            }
            // The client sends `MC|Brand` once per join: register our Apollo channels and send
            // the Apollo `PlayerHandshakeMessage` right there so Apollo servers see us as a
            // Lunar-compatible client. The handshake latch resets for each join.
            if channel == "MC|Brand" && self.config().apollo_register {
                if let Some(handler) = net_handler {
                    self.apollo_handshake_sent.store(false, Ordering::SeqCst);
                    self.send_apollo_register(jni, handler);
                    self.send_apollo_handshake(jni, handler);
                } else {
                    eprintln!("[ojbs-agent] apollo: REGISTER skipped (no NetHandlerPlayClient)");
                }
            }
            if let Some(handler) = net_handler {
                jni.delete_local_ref(handler);
            }
        }
    }

    /// Injected send failure is logged once (a missing class/method in some environment keeps
    /// the game running silently after that).
    fn send_custom_payload(
        &self,
        jni: &JniEnvRef<'_>,
        net_handler: jni::jobject,
        channel: &str,
        payload: &[u8],
    ) -> bool {
        match unsafe { send_custom_payload_raw(jni, net_handler, channel, payload) } {
            Ok(()) => true,
            Err(reason) => {
                if !self.apollo_send_failure_logged.swap(true, Ordering::SeqCst) {
                    eprintln!(
                        "[ojbs-agent] apollo: send {channel} failed: {reason} (further send failures silenced)"
                    );
                }
                false
            }
        }
    }

    /// Send `C17PacketCustomPayload("REGISTER", lunar:apollo\0apollo:json\0lunarclient:pm)`.
    fn send_apollo_register(&self, jni: &JniEnvRef<'_>, net_handler: jni::jobject) -> bool {
        let payload = apollo_client::register_payload();
        let ok = self.send_custom_payload(
            jni,
            net_handler,
            apollo_client::REGISTER_CHANNEL,
            &payload,
        );
        if ok {
            eprintln!(
                "[ojbs-agent] apollo: sent REGISTER {}",
                apollo_client::REGISTER_PAYLOAD.replace('\0', "\\0")
            );
        }
        ok
    }

    /// Send `Any.pack(PlayerHandshakeMessage)` on `lunar:apollo`, at most once per join.
    /// The atomic latch is taken before any JNI call so no lock is held across JNI and a
    /// re-entrant payload event cannot double-send.
    fn send_apollo_handshake(&self, jni: &JniEnvRef<'_>, net_handler: jni::jobject) -> bool {
        if self.apollo_handshake_sent.swap(true, Ordering::SeqCst) {
            return false;
        }
        let payload = apollo_client::player_handshake_any();
        let ok = self.send_custom_payload(jni, net_handler, apollo_client::CHANNEL, &payload);
        if ok {
            eprintln!(
                "[ojbs-agent] apollo: sent PlayerHandshakeMessage channel={} type={} bytes={}",
                apollo_client::CHANNEL,
                apollo_client::PLAYER_HANDSHAKE_TYPE,
                payload.len()
            );
        }
        ok
    }

    /// Tick probe at breakpoint on `ave.s()V`. With `state=<file>` configured, every second
    /// tick (10 Hz at 20 TPS) reads the local player/world through JNI and hands a snapshot to
    /// the state writer thread.
    fn on_tick(&self, _jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, thread: jni::jthread) {
        unsafe {
            let Ok(this) = _jvmti.get_local_object(thread, 0, 0) else {
                return;
            };
            if this.is_null() {
                return;
            }
            let count = self
                .hooks
                .lock()
                .map(|mut state| {
                    state.ticks += 1;
                    state.ticks
                })
                .unwrap_or(0);
            if count % 20 == 0 {
                eprintln!("[ojbs-agent] tick #{count}");
            }
            if self.config().state.is_some() && count % 2 == 0 {
                let snapshot = read_game_state(_jvmti, jni, this);
                self.queue_state(snapshot, count);
            }
            if self.config().cosmetics && count % APPEARANCE_TICK_INTERVAL == 0 {
                let (local_uuid, uuids) = read_appearance_uuids(jni, this);
                if let Ok(mut state) = self.appearance_display.lock() {
                    state.self_uuid = local_uuid;
                }
                if !uuids.is_empty() {
                    self.queue_cosmetics(uuids);
                }
            }
            self.replay_tick(jni, this);
            jni.delete_local_ref(this);
        }
    }

    /// Hand collected UUIDs to the background appearance worker, spawning it on first use.
    fn queue_cosmetics(&self, uuids: Vec<String>) {
        let config = self.config();
        let (Some(cache_path), Some(snapshot_path)) = (
            config.appearance_cache.clone(),
            config.appearance.clone(),
        ) else {
            return;
        };
        let Ok(mut guard) = self.cosmetic_sink.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(spawn_cosmetic_worker(
                cache_path,
                snapshot_path,
                Arc::clone(&self.appearance_display),
                Arc::clone(&self.render_scene),
                Arc::clone(&self.preview_assets),
            ));
        }
        let Some(sink) = guard.as_ref() else {
            return;
        };
        match sink.tx.try_send(CosmeticJob::Refresh(uuids)) {
            Ok(()) => {}
            // A refresh is already pending; the next 20-tick boundary retries.
            Err(mpsc::TrySendError::Full(_)) => {}
            Err(mpsc::TrySendError::Disconnected(_)) => {
                eprintln!("[ojbs-agent] cosmetics worker stopped; appearance refresh disabled");
            }
        }
    }

    /// Stop the appearance worker and wait briefly for its current cycle to finish.
    fn flush_cosmetics(&self) {
        let sink = self
            .cosmetic_sink
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        let Some(sink) = sink else {
            return;
        };
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = sink.tx.send(CosmeticJob::Stop(ack_tx)).is_ok();
        let stopped = sent && ack_rx.recv_timeout(Duration::from_secs(2)).is_ok();
        if stopped {
            if let Some(worker) = sink.worker {
                let _ = worker.join();
            }
        } else {
            eprintln!("[ojbs-agent] cosmetics flush timed out; leaving the worker to finish");
        }
    }

    // -- replay capture -----------------------------------------------------

    /// Run `f` on the replay recorder, creating it on first use.
    ///
    /// Hooks only enqueue into the recorder's bounded ring; the writer thread does
    /// the IO. A recorder panic is caught and disables replay for the session so a
    /// broken recorder can never break the hook that fed it.
    fn with_replay(&self, f: impl FnOnce(&mut ReplayRecorder<SystemClock, ReplaySink>)) {
        let Some(spec) = self.config().replay.clone() else {
            return;
        };
        let Ok(mut state) = self.replay.lock() else {
            return;
        };
        if state.closed {
            return;
        }
        if state.recorder.is_none() {
            state.recorder = Some(ReplayRecorder::new(
                spec.clone(),
                SystemClock::new(),
                replay_recording::spawn_replay_writer(spec),
            ));
        }
        let Some(recorder) = state.recorder.as_mut() else {
            return;
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(recorder)));
        if outcome.is_err() {
            state.fail();
        }
    }

    /// Open a replay session. The first join signal wins; later ones while
    /// recording (dimension change, repeated REGISTER) are ignored by the recorder.
    fn replay_join(&self, join: JoinInfo) {
        self.with_replay(|recorder| {
            recorder.on_world_join(join);
        });
    }

    /// One intercepted plugin message, inbound or outbound.
    fn replay_payload(&self, direction: Direction, channel: &str, payload: Option<&[u8]>) {
        let Some(payload) = payload else {
            return;
        };
        if channel == "<null>" {
            // The channel field was unreadable; a wrong label is worse than no record.
            return;
        }
        self.with_replay(|recorder| {
            recorder.on_custom_payload(direction, channel, payload);
        });
    }

    /// Whether a replay session is open (the tick join/leave trigger reads this).
    fn replay_recording(&self) -> bool {
        self.replay
            .lock()
            .ok()
            .and_then(|state| state.recorder.as_ref().map(|recorder| recorder.state()))
            .is_some_and(|state| state == RecorderState::Recording)
    }

    /// Per-tick replay housekeeping: join/leave from world presence, then the
    /// snapshot cadence and ring flush. Only cheap field reads and bounded enqueues.
    fn replay_tick(&self, jni: &JniEnvRef<'_>, minecraft: jni::jobject) {
        if self.config().replay.is_none() {
            return;
        }
        let (world, player) = unsafe { world_flags(jni, minecraft) };
        match replay_action(self.replay_recording(), world_presence(world, player)) {
            ReplayAction::Start => {
                let join = unsafe { read_join_info_from_mc(jni, minecraft) };
                self.replay_join(join);
            }
            ReplayAction::Stop => self.replay_leave(),
            ReplayAction::None => {}
        }
        self.with_replay(|recorder| {
            recorder.on_tick();
        });
    }

    /// Stop the session at a world leave without waiting for the file write, then
    /// drop the recorder so the next join opens a fresh file.
    fn replay_leave(&self) {
        let Ok(mut state) = self.replay.lock() else {
            return;
        };
        if let Some(recorder) = state.recorder.as_mut() {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                recorder.stop_detached(StopReason::WorldLeave)
            }));
            if outcome.is_err() {
                state.fail();
                return;
            }
        }
        state.recorder = None;
    }

    /// Final stop for VM death / agent unload: writes the file and waits for it.
    fn replay_stop(&self) {
        let Ok(mut state) = self.replay.lock() else {
            return;
        };
        if state.closed {
            return;
        }
        if let Some(recorder) = state.recorder.as_mut() {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                recorder.stop(StopReason::VmDeath)
            }));
            if outcome.is_err() {
                state.fail();
                return;
            }
        }
        state.closed = true;
        state.recorder = None;
    }

    /// Whether the inbound whole-packet breakpoint is armed. When it is, the
    /// plugin-message path skips its own record so one packet is never recorded twice.
    fn replay_in_armed(&self) -> bool {
        self.replay_in_methods
            .lock()
            .map(|methods| !methods.is_empty())
            .unwrap_or(false)
    }

    /// Arm the inbound whole-packet breakpoint (`ek.a(ChannelHandlerContext, ff)` head).
    ///
    /// This is the producer shared by replay and the state tracker, so it is tracked in
    /// `replay_in_methods` instead of `HookState`/`HookKind`. A failure logs one line and
    /// leaves replay on the plugin-message path; it never aborts the VM.
    fn arm_packet_in(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, class: jni::jclass) {
        let mid = unsafe { jni.get_method_id_cstr(class, PACKET_IN_METHOD, PACKET_IN_SIGNATURE) };
        let Some(mid) = mid else {
            clear_exc(jni);
            eprintln!(
                "[ojbs-agent] packet-in: inbound hook not armed: ek.{}{} not found",
                PACKET_IN_METHOD.to_string_lossy(),
                PACKET_IN_SIGNATURE.to_string_lossy()
            );
            return;
        };
        let start = match unsafe { jvmti.get_method_location(mid) } {
            Ok((start, _end)) => start,
            Err(e) => {
                eprintln!("[ojbs-agent] packet-in: inbound hook location failed: {e:?}");
                return;
            }
        };
        if let Err(e) = unsafe { jvmti.set_breakpoint(mid, start) } {
            eprintln!("[ojbs-agent] packet-in: inbound hook set_breakpoint failed: {e:?}");
            return;
        }
        if let Ok(mut methods) = self.replay_in_methods.lock() {
            methods.insert(mid as usize);
        }
        eprintln!(
            "[ojbs-agent] packet-in: inbound packet hook armed at ek.{}{}#{start}",
            PACKET_IN_METHOD.to_string_lossy(),
            PACKET_IN_SIGNATURE.to_string_lossy()
        );
    }

    /// Inbound packet breakpoint: `ek.a(ChannelHandlerContext, ff)` head. Local slot 2 is
    /// the `ff` packet. One bounded capture (id, state, re-serialized body) feeds the replay
    /// recorder and the world tracker; both only enqueue. Every failure is silent and
    /// leaves the game untouched.
    fn on_packet_in(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, thread: jni::jthread) {
        let want_replay = self.config().replay.is_some();
        let want_tracker = self.config().state.is_some();
        if !want_replay && !want_tracker {
            return;
        }
        unsafe {
            let Ok(packet) = jvmti.get_local_object(thread, 0, PACKET_IN_SLOT) else {
                return;
            };
            if packet.is_null() {
                return;
            }
            let recording = want_replay && self.replay_recording();
            if recording || want_tracker {
                if let Some((packet_id, state, body)) =
                    capture_packet(jni, Direction::Inbound, packet)
                {
                    if recording {
                        self.with_replay(|recorder| {
                            recorder.on_packet_state(
                                Direction::Inbound,
                                state.unwrap_or(PacketState::Play),
                                packet_id,
                                &body,
                            );
                        });
                    }
                    // Only play-state packets are typed clientbound play packets; a login
                    // or status body would just fail the decoder.
                    if want_tracker && state == Some(PacketState::Play) {
                        self.queue_tracked_packet(packet_id, body);
                    }
                }
            }
            jni.delete_local_ref(packet);
        }
    }

    /// Record one whole packet into the replay ring (used by the plugin-message path, which
    /// holds the `ff` packet but not the inbound breakpoint).
    ///
    /// Returns whether the recorder accepted the record. Runs on the game thread and only
    /// enqueues; any unreadable part drops the packet instead of throwing.
    fn replay_packet(&self, jni: &JniEnvRef<'_>, direction: Direction, packet: jni::jobject) -> bool {
        if !self.replay_recording() {
            return false;
        }
        let Some((packet_id, state, body)) =
            (unsafe { capture_packet(jni, direction, packet) })
        else {
            return false;
        };
        let state = state.unwrap_or(PacketState::Play);
        let mut recorded = false;
        self.with_replay(|recorder| {
            recorded = recorder.on_packet_state(direction, state, packet_id, &body);
        });
        recorded
    }

    /// Hand one inbound play packet to the tracker thread, spawning it on first use. The
    /// bounded channel means a slow tracker drops packets instead of stalling Netty.
    fn queue_tracked_packet(&self, id: i32, body: Vec<u8>) {
        let Ok(mut guard) = self.tracker_sink.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(state_writer::spawn_tracker_worker(
                state_writer::default_world_config(),
                Arc::clone(&self.tracker_summary),
            ));
        }
        let Some(sink) = guard.as_ref() else {
            return;
        };
        match sink.tx.try_send(TrackerJob::Packet { id, body }) {
            Ok(()) => {}
            Err(mpsc::TrySendError::Full(_)) => self.note_tracker_loss("queue full"),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                self.note_tracker_loss("worker stopped")
            }
        }
    }

    /// Throttled loss report: at packet rate an unthrottled line would flood stderr.
    fn note_tracker_loss(&self, reason: &str) {
        let lost = self.tracker_drops.fetch_add(1, Ordering::Relaxed) + 1;
        if lost == 1 || lost % 1000 == 0 {
            eprintln!("[ojbs-agent] tracker {reason}; {lost} packets lost");
        }
    }

    /// Publish the tracker's final summary and stop the worker.
    fn flush_tracker(&self) {
        let sink = self
            .tracker_sink
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        let Some(sink) = sink else {
            return;
        };
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = sink.tx.send(TrackerJob::Stop(ack_tx)).is_ok();
        let stopped = sent && ack_rx.recv_timeout(Duration::from_secs(2)).is_ok();
        if stopped {
            if let Some(worker) = sink.worker {
                let _ = worker.join();
            }
        } else {
            eprintln!("[ojbs-agent] tracker flush timed out; leaving the worker to finish");
        }
    }

    /// Locker preview bridge, run once per frame before `Boot.onFrame` draws the screen:
    /// drain the request ring, rebuild the rows when the request changed, then push pending
    /// rows. Both wrapper halves are optional (an older helper skips the bridge).
    fn update_preview(&self, jni: &JniEnvRef<'_>, boot: jni::jclass, ids: render::PreviewPushIds) {
        if !ids.supports_drain() || !ids.supports_push() {
            return;
        }
        // Nothing to resolve against yet: leave the request in the ring (the worker fills the
        // table on its first run) instead of burning it on an empty answer.
        if self
            .preview_assets
            .lock()
            .map(|table| table.len() == 0)
            .unwrap_or(true)
        {
            return;
        }
        let drained = unsafe {
            render::drain_preview_edits(
                jni,
                boot,
                ids.drain_edits as jni::jmethodID,
                MAX_PREVIEW_EDITS,
            )
        };
        if let Some(entries) = drained {
            let last = self
                .preview
                .lock()
                .ok()
                .and_then(|state| state.last_request.clone());
            if let Some(entry) = render::newest_preview_request(&entries, last.as_deref()) {
                let request = render::parse_preview_request(entry);
                let rows = match request {
                    Some(request) => {
                        let Ok(mut state) = self.preview.lock() else {
                            return;
                        };
                        let Ok(table) = self.preview_assets.lock() else {
                            return;
                        };
                        let root = cosmetic_lunar_root();
                        build_preview_rows(&mut state, &table, root.as_deref(), &request)
                    }
                    None => Vec::new(),
                };
                if let Ok(mut state) = self.preview.lock() {
                    state.last_request = Some(entry.clone());
                    state.pending_rows = Some(rows);
                }
            }
        }
        let rows = self
            .preview
            .lock()
            .ok()
            .and_then(|mut state| state.pending_rows.take());
        if let Some(rows) = rows {
            let pushed = unsafe {
                render::push_preview_quads(jni, boot, ids.set_quads as jni::jmethodID, &rows)
            };
            if !pushed {
                if let Ok(mut state) = self.preview.lock() {
                    state.pending_rows = Some(rows);
                }
            }
        }
    }

    /// Per-frame render helper at breakpoint on `ave.h()V` (`updateDisplay`, after world +
    /// vanilla HUD + current screen render, immediately before `Display.update()`). On the
    /// first frame this lazily defines `ojbs.ingame.Boot` and initializes the embedded Java 8
    /// helper (`java/ojbs-helper`), then calls `Boot.onFrame(ave)` every frame. The helper
    /// draws the HUD and opens its `axu` menu on RSHIFT; it never throws (and this wrapper
    /// clears any JNI exception as belt-and-braces).
    fn on_frame(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, thread: jni::jthread) {
        unsafe {
            let Ok(this) = jvmti.get_local_object(thread, 0, 0) else {
                return;
            };
            if this.is_null() {
                return;
            }
            let helper = {
                let Ok(mut state) = self.render.lock() else {
                    jni.delete_local_ref(this);
                    return;
                };
                if !state.attempted {
                    state.attempted = true;
                    state.helper = render::init_helper(jni);
                    if state.helper.is_some() {
                        eprintln!("[ojbs-agent] frame helper ready (ave.h()V -> OjbsHelper.onFrame)");
                    } else {
                        eprintln!("[ojbs-agent] frame helper init failed; frame hook disabled");
                    }
                }
                state.helper.as_ref().map(|h| {
                    (
                        h.boot(),
                        h.on_frame(),
                        h.set_hud_cosmetics(),
                        h.set_cosmetics_panel(),
                        h.world_ids(),
                        h.apollo_ids(),
                        h.preview_ids(),
                        state.last_pushed_revision,
                        state.last_scene_revision,
                        state.last_waypoint_revision,
                        state.last_waypoint_signature,
                        state.waypoint_frames,
                    )
                })
            };
            if let Some((
                boot,
                on_frame,
                set_hud,
                set_panel,
                world,
                apollo,
                preview,
                last_pushed,
                last_scene,
                last_waypoint_revision,
                last_waypoint_signature,
                waypoint_frames,
            )) = helper
            {
                // Push the worker-derived appearance strings before drawing this frame. The
                // revision is recorded only when both helper calls completed without throwing,
                // so a failed push is retried on the next frame.
                let pending = self.appearance_display.lock().ok().map(|state| {
                    (
                        state.display.revision,
                        state.display.hud_line.clone(),
                        state.display.panel_text.clone(),
                    )
                });
                if let Some((revision, hud_line, panel_text)) = pending {
                    if revision != 0
                        && revision != last_pushed
                        && render::supports_cosmetics(set_hud, set_panel)
                        && render::push_cosmetics_strings(
                            jni,
                            boot,
                            set_hud,
                            set_panel,
                            &hud_line,
                            &panel_text,
                        )
                    {
                        if let Ok(mut state) = self.render.lock() {
                            state.last_pushed_revision = revision;
                        }
                        if last_pushed == 0 {
                            eprintln!(
                                "[ojbs-agent] cosmetics: pushed display revision {revision} to helper"
                            );
                        }
                    }
                }
                // Push the decoded in-world scene before drawing this frame when the worker
                // bumped its revision. The revision is recorded only when every texture and
                // attachment call completed without throwing, so a failed push is retried on
                // the next frame.
                let pending_scene = self.render_scene.lock().ok().and_then(|state| {
                    let revision = state.revision;
                    if revision != 0 && revision != last_scene {
                        Some((revision, Arc::clone(&state.scene)))
                    } else {
                        None
                    }
                });
                if let Some((revision, scene)) = pending_scene {
                    if world.supports_scene()
                        && render::push_world_scene(jni, boot, world, &scene)
                    {
                        if let Ok(mut state) = self.render.lock() {
                            state.last_scene_revision = revision;
                        }
                        if last_scene == 0 {
                            eprintln!(
                                "[ojbs-agent] cosmetics: pushed world scene revision {revision} ({} textures, {} models, {} attachments)",
                                scene.textures.len(),
                                scene.models.len(),
                                scene.attachments.len()
                            );
                        }
                    }
                }
                // Push the Apollo 3D waypoint set when it changed (or on a slow re-check so
                // expiring beams disappear). Reading the state clones small bounded vectors;
                // it runs at most once per change / re-check, never per frame.
                let apollo_revision = self.apollo_render_revision.load(Ordering::Relaxed);
                let waypoint_due = world.supports_waypoints()
                    && (apollo_revision != last_waypoint_revision || waypoint_frames == 0);
                if waypoint_due {
                    let waypoints: Vec<ojbs_core::apollo::DisplayWaypoint> = self
                        .apollo_waypoints
                        .lock()
                        .map(|state| state.visible().cloned().collect())
                        .unwrap_or_default();
                    let beams = self.apollo_modules.beams();
                    let borders = self.apollo_modules.borders();
                    let push = build_waypoint_push(&waypoints, &beams, &borders);
                    let signature = waypoint_signature(
                        &push.beams,
                        &push.borders,
                        &push.highlights,
                        &push.labels,
                    );
                    let pushed = signature == last_waypoint_signature
                        || render::push_waypoints(
                            jni,
                            boot,
                            world,
                            &push.beams,
                            &push.borders,
                            &push.highlights,
                            &push.labels,
                        );
                    if let Ok(mut state) = self.render.lock() {
                        if pushed {
                            state.last_waypoint_revision = apollo_revision;
                            state.last_waypoint_signature = signature;
                            state.waypoint_frames = WAYPOINT_RECHECK_FRAMES;
                        } else {
                            state.waypoint_frames = 0;
                        }
                    }
                } else if waypoint_frames > 0 {
                    // Count down to the next forced re-read (expiry of beams/borders). One
                    // short lock per frame, no allocation.
                    if let Ok(mut state) = self.render.lock() {
                        let next = waypoint_frames - 1;
                        if state.waypoint_frames == waypoint_frames {
                            state.waypoint_frames = next;
                        }
                    }
                }
                // Apollo module families (holograms, markers, nametags, glow, limb masks,
                // entity overrides, height limit, TNT countdown, vignette, cooldowns,
                // notifications, titles, team roster): one bounded projection per revision,
                // then per-family signature gating so unchanged data is never re-pushed.
                // The gating state is copied out first: no lock is held across JNI. The
                // per-frame read only takes the copy-able part; the pushed-entry lists are
                // cloned inside the (rare) revision-changed branch.
                let gating = self.render.lock().ok().map(|state| {
                    (
                        state.apollo.last_revision,
                        state.apollo.signatures,
                        state.apollo.disabled,
                    )
                });
                if let Some((last_apollo_revision, last_apollo_signatures, apollo_disabled)) =
                    gating
                {
                    if !apollo_disabled && apollo_revision != last_apollo_revision {
                        if !apollo.any_present() {
                            // No Apollo wrapper in this helper build: settle once, no
                            // projection and no JNI per frame.
                            if let Ok(mut state) = self.render.lock() {
                                state.apollo.last_revision = apollo_revision;
                            }
                        } else {
                            let (pushed_notifications, pushed_cooldowns) =
                                match self.render.lock() {
                                    Ok(state) => (
                                        state.apollo.pushed_notifications.clone(),
                                        state.apollo.pushed_cooldowns.clone(),
                                    ),
                                    Err(_) => (Vec::new(), Vec::new()),
                                };
                            let push = self.apollo_modules.render_push();
                            let now = render::ApolloPushSignatures::of(&push);
                            let mask = render::ApolloPushMask::pending(&now, &last_apollo_signatures);
                            let new_notifications: Vec<apollo_modules::NotificationPush> = push
                                .notifications
                                .iter()
                                .filter(|entry| {
                                    !pushed_notifications
                                        .contains(&render::notification_key(entry))
                                })
                                .cloned()
                                .collect();
                            let removed_cooldowns: Vec<String> = pushed_cooldowns
                                .iter()
                                .filter(|name| {
                                    !push.cooldowns.iter().any(|entry| &entry.name == *name)
                                })
                                .cloned()
                                .collect();
                            let done = if mask.is_empty() {
                                mask
                            } else {
                                render::push_apollo_extras(
                                    jni,
                                    boot,
                                    apollo,
                                    &push,
                                    mask,
                                    &new_notifications,
                                    &removed_cooldowns,
                                )
                            };
                            if let Ok(mut state) = self.render.lock() {
                                state.apollo.signatures = render::merge_signatures(
                                    &last_apollo_signatures,
                                    &now,
                                    &done,
                                );
                                if done.get(render::ApolloFamily::Notifications) {
                                    state.apollo.pushed_notifications = push
                                        .notifications
                                        .iter()
                                        .map(render::notification_key)
                                        .collect();
                                }
                                if done.get(render::ApolloFamily::Cooldowns) {
                                    state.apollo.pushed_cooldowns = push
                                        .cooldowns
                                        .iter()
                                        .map(|entry| entry.name.clone())
                                        .collect();
                                }
                                if done == mask {
                                    state.apollo.last_revision = apollo_revision;
                                    state.apollo.errors = 0;
                                } else {
                                    state.apollo.errors += 1;
                                    if state.apollo.errors >= MAX_CONSECUTIVE_ERRORS
                                        && !state.apollo.disabled
                                    {
                                        state.apollo.disabled = true;
                                        eprintln!(
                                            "[ojbs-agent] apollo extras disabled after {} consecutive failures",
                                            state.apollo.errors
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                // Team markers: the Apollo team snapshot projected onto
                // OjbsWorld.setTeamMarkers (uuid|name|x|y|z|health|maxHealth|colorArgb|
                // dimension). Rebuilt only when the Apollo revision moves, pushed only when
                // the row set changed; an empty set is pushed once to clear the helper.
                let team_gating = self.render.lock().ok().map(|state| {
                    (
                        state.apollo.last_team_revision,
                        state.apollo.last_team_signature,
                        state.apollo.team_disabled,
                    )
                });
                if let Some((last_team_revision, last_team_signature, team_disabled)) =
                    team_gating
                {
                    if !team_disabled && apollo_revision != last_team_revision {
                        let rows = render::team_marker_rows(&self.apollo_modules.team_members());
                        let signature = render::team_marker_signature(&rows);
                        let pushed = if !world.supports_team_markers() {
                            // The embedded Boot predates setTeamMarkers: settle once.
                            true
                        } else if !render::team_marker_due(signature, last_team_signature) {
                            true
                        } else {
                            render::push_team_markers(jni, boot, world.set_team_markers, &rows)
                        };
                        if let Ok(mut state) = self.render.lock() {
                            if pushed {
                                state.apollo.last_team_revision = apollo_revision;
                                state.apollo.last_team_signature = signature;
                                state.apollo.team_errors = 0;
                            } else {
                                state.apollo.team_errors += 1;
                                if state.apollo.team_errors >= MAX_CONSECUTIVE_ERRORS
                                    && !state.apollo.team_disabled
                                {
                                    state.apollo.team_disabled = true;
                                    eprintln!(
                                        "[ojbs-agent] team markers disabled after {} consecutive failures",
                                        state.apollo.team_errors
                                    );
                                }
                            }
                        }
                    }
                }
                // Locker preview: drain requests, rebuild rows, push them before the screen
                // draws this frame.
                self.update_preview(jni, boot, preview);
                jni.call_static_void_method(boot, on_frame, &[jni::jvalue { l: this }]);
                if jni.exception_check() {
                    jni.exception_clear();
                    let n = self.counters.frame_exceptions.fetch_add(1, Ordering::Relaxed);
                    if n == 0 || n % 600 == 0 {
                        eprintln!("[ojbs-agent] frame helper threw a JNI exception (#{})", n + 1);
                    }
                }
            }
            jni.delete_local_ref(this);
        }
    }

    /// Per-entity render callback at breakpoint on `biu.a(Lpk;DDDFFZ)Z` (`RenderManager`,
    /// the per-entity dispatcher: one call per rendered entity with the interpolated,
    /// camera-relative position and partial ticks). Reads the arguments from the JVMTI locals
    /// with [`hooks::EntityRenderSlots::BIU`] and forwards them to `Boot.onEntityRender`,
    /// which anchors that player's cosmetics on the entity pass instead of the per-frame
    /// player-list pass.
    ///
    /// The helper is initialized lazily here too (a launch with `hooks=entity` alone never
    /// arms the frame hook). Every failure clears its JNI exception; after
    /// `MAX_CONSECUTIVE_ERRORS` consecutive failures - or a helper build without
    /// `Boot.onEntityRender` - the callback disables itself. No disk I/O.
    fn on_entity_render(&self, jvmti: &JvmtiRef<'_>, jni: &JniEnvRef<'_>, thread: jni::jthread) {
        let slots = hooks::EntityRenderSlots::BIU;
        unsafe {
            let Ok(entity) = jvmti.get_local_object(thread, 0, slots.entity as jni::jint) else {
                return;
            };
            if entity.is_null() {
                return;
            }
            let (x, y, z) = (
                jvmti.get_local_double(thread, 0, slots.x as jni::jint),
                jvmti.get_local_double(thread, 0, slots.y as jni::jint),
                jvmti.get_local_double(thread, 0, slots.z as jni::jint),
            );
            let (Ok(x), Ok(y), Ok(z)) = (x, y, z) else {
                jni.delete_local_ref(entity);
                return;
            };
            let Ok(partial_ticks) =
                jvmti.get_local_float(thread, 0, slots.partial_ticks as jni::jint)
            else {
                jni.delete_local_ref(entity);
                return;
            };
            if let Ok(mut state) = self.hooks.lock() {
                state.entity_renders += 1;
            }
            let helper = {
                let Ok(mut state) = self.render.lock() else {
                    jni.delete_local_ref(entity);
                    return;
                };
                if !state.entity_disabled && !state.attempted {
                    state.attempted = true;
                    state.helper = render::init_helper(jni);
                    match &state.helper {
                        Some(_) => eprintln!(
                            "[ojbs-agent] render helper ready (biu.a -> OjbsWorld.onEntityRender)"
                        ),
                        None => {
                            eprintln!(
                                "[ojbs-agent] render helper init failed; entity hook disabled"
                            );
                            state.entity_disabled = true;
                        }
                    }
                }
                if state.entity_disabled {
                    None
                } else {
                    state.helper.as_ref().map(|h| (h.boot(), h.on_entity_render()))
                }
            };
            let Some((boot, mid)) = helper else {
                jni.delete_local_ref(entity);
                return;
            };
            if mid.is_null() {
                if let Ok(mut state) = self.render.lock() {
                    if !state.entity_disabled {
                        state.entity_disabled = true;
                        eprintln!(
                            "[ojbs-agent] entity hook disabled: helper has no Boot.onEntityRender"
                        );
                    }
                }
                jni.delete_local_ref(entity);
                return;
            }
            let args = [
                jni::jvalue { l: entity },
                jni::jvalue { d: x },
                jni::jvalue { d: y },
                jni::jvalue { d: z },
                jni::jvalue { f: partial_ticks },
            ];
            jni.call_static_void_method(boot, mid, &args);
            let failed = jni.exception_check();
            if failed {
                jni.exception_clear();
            }
            if let Ok(mut state) = self.render.lock() {
                if failed {
                    state.entity_errors += 1;
                    if state.entity_errors >= MAX_CONSECUTIVE_ERRORS && !state.entity_disabled {
                        state.entity_disabled = true;
                        eprintln!(
                            "[ojbs-agent] entity hook disabled after {} consecutive failures",
                            state.entity_errors
                        );
                    }
                } else {
                    state.entity_errors = 0;
                }
            }
            jni.delete_local_ref(entity);
        }
    }

    /// Hand a snapshot to the background state writer, spawning it on first use. The tracker
    /// summary is cloned under its lock and cross-checked against the direct reads here; the
    /// writer thread only serializes.
    fn queue_state(&self, snapshot: GameState, tick: u64) {
        let Some(path) = self.config().state.clone() else {
            return;
        };
        let tracker = self.tracker_snapshot(&snapshot, tick);
        let Ok(mut guard) = self.state_sink.lock() else {
            return;
        };
        if guard.is_none() {
            *guard = Some(spawn_state_worker(path));
        }
        let Some(sink) = guard.as_ref() else {
            return;
        };
        match sink.tx.try_send(StateJob::Snapshot {
            state: snapshot,
            tracker,
        }) {
            Ok(()) => {}
            // A queued snapshot is superseded by the next tick; dropping is correct.
            Err(mpsc::TrySendError::Full(_)) => {}
            Err(mpsc::TrySendError::Disconnected(_)) => {
                eprintln!("[ojbs-agent] state worker stopped; state snapshots disabled");
            }
        }
    }

    /// The tracker summary for one state snapshot: the shared projection plus the tick
    /// counter and the cross-check against the directly read player fields.
    fn tracker_snapshot(&self, direct: &GameState, tick: u64) -> TrackerSnapshot {
        let mut summary = match self.tracker_summary.lock() {
            Ok(shared) => shared.clone(),
            Err(_) => return TrackerSnapshot::default(),
        };
        summary.tick_counter = tick;
        summary.player.cross_check(direct);
        summary
    }

    /// Stop the state writer and wait briefly for the queued snapshot to land.
    fn flush_state(&self) {
        let sink = self.state_sink.lock().ok().and_then(|mut guard| guard.take());
        let Some(sink) = sink else {
            return;
        };
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = sink.tx.send(StateJob::Stop(ack_tx)).is_ok();
        let stopped = sent && ack_rx.recv_timeout(Duration::from_secs(1)).is_ok();
        if stopped {
            if let Some(worker) = sink.worker {
                let _ = worker.join();
            }
        } else {
            eprintln!("[ojbs-agent] state writer did not stop in time; leaving it to finish");
        }
    }
}

/// Append `uuid` (already canonical) unless duplicate or at `cap`.
fn push_unique_uuid(out: &mut Vec<String>, uuid: String, cap: usize) -> bool {
    if out.len() >= cap || out.contains(&uuid) {
        return false;
    }
    out.push(uuid);
    true
}

/// Collect the local player UUID (`ave.h` → `bew`, inherited `pk.aq` / `pk.aK()`) followed by
/// nearby player UUIDs (`ave.f` → `bdb`, inherited `adm.f` `Ljava/util/List;` of `pk`).
///
/// Every read is defensive: a missing field/method clears the JNI exception and yields an
/// empty or partial list; nulls, non-player entries (`wn.bH` / `wn.cd()` check), self and
/// duplicates are skipped, and the result is capped at 32 nearby + local. All local refs are
/// released.
///
/// Returns `(local_uuid, uuids)`: the local player's canonical UUID (when `ave.h` resolved)
/// separately from the local-first deduped collection, so display formatting can label self.
unsafe fn read_appearance_uuids(
    jni: &JniEnvRef<'_>,
    minecraft: jni::jobject,
) -> (Option<String>, Vec<String>) {
    unsafe {
        let cap = MAX_APPEARANCE_NEARBY_PLAYERS + 1;
        let mut out: Vec<String> = Vec::new();
        let mut local: Option<String> = None;
        let mc_cls = jni.get_object_class(minecraft);
        if mc_cls.is_null() {
            clear_exc(jni);
            return (local, out);
        }

        // Local player: `ave.h` (`Lbew;`).
        if let Some(fid) = jni.get_field_id_cstr(mc_cls, c"h", c"Lbew;") {
            let player = jni.get_object_field(minecraft, fid);
            clear_exc(jni);
            if !player.is_null() {
                if let Some(uuid) = read_entity_uuid(jni, player) {
                    local = Some(uuid.clone());
                    push_unique_uuid(&mut out, uuid, cap);
                }
                jni.delete_local_ref(player);
            }
        } else {
            clear_exc(jni);
        }

        // Nearby players: `ave.f` (`Lbdb;`), field `f` (`Ljava/util/List;`, declared on `adm`).
        if let Some(wf) = jni.get_field_id_cstr(mc_cls, c"f", c"Lbdb;") {
            let world = jni.get_object_field(minecraft, wf);
            clear_exc(jni);
            if !world.is_null() {
                let wcls = jni.get_object_class(world);
                if !wcls.is_null() {
                    if let Some(lf) = jni.get_field_id_cstr(wcls, c"f", c"Ljava/util/List;") {
                        let list = jni.get_object_field(world, lf);
                        clear_exc(jni);
                        if !list.is_null() {
                            collect_nearby_uuids(jni, list, &mut out, cap);
                            jni.delete_local_ref(list);
                        }
                    } else {
                        clear_exc(jni);
                    }
                    jni.delete_local_ref(wcls);
                } else {
                    clear_exc(jni);
                }
                jni.delete_local_ref(world);
            }
        } else {
            clear_exc(jni);
        }

        clear_exc(jni);
        jni.delete_local_ref(mc_cls);
        (local, out)
    }
}

/// `List.toArray()` + bounded array walk; each element must resolve as a player UUID.
unsafe fn collect_nearby_uuids(
    jni: &JniEnvRef<'_>,
    list: jni::jobject,
    out: &mut Vec<String>,
    cap: usize,
) {
    unsafe {
        let lcls = jni.get_object_class(list);
        if lcls.is_null() {
            clear_exc(jni);
            return;
        }
        let to_array = jni.get_method_id_cstr(lcls, c"toArray", c"()[Ljava/lang/Object;");
        let Some(to_array) = to_array else {
            clear_exc(jni);
            jni.delete_local_ref(lcls);
            return;
        };
        let array = jni.call_object_method(list, to_array, &[]);
        if jni.exception_check() {
            clear_exc(jni);
            jni.delete_local_ref(lcls);
            return;
        }
        if !array.is_null() {
            let raw_len = jni.get_array_length(array as jni::jarray);
            let len = raw_len.clamp(0, MAX_APPEARANCE_NEARBY_PLAYERS as i32);
            for i in 0..len {
                if out.len() >= cap {
                    break;
                }
                let elem = jni.get_object_array_element(array as jni::jobjectArray, i);
                if jni.exception_check() {
                    clear_exc(jni);
                    continue;
                }
                if elem.is_null() {
                    continue;
                }
                if let Some(uuid) = read_entity_uuid(jni, elem) {
                    push_unique_uuid(out, uuid, cap);
                }
                jni.delete_local_ref(elem);
            }
            jni.delete_local_ref(array);
        }
        jni.delete_local_ref(lcls);
    }
}

/// Read a player UUID from a `wn` (EntityPlayer) instance: verifies the player by its
/// GameProfile field `bH` / getter `cd()`, then reads `pk.aq` (`Ljava/util/UUID;`) with
/// fallback `pk.aK()Ljava/util/UUID;` and calls `java.util.UUID.toString()Ljava/lang/String;`.
unsafe fn read_entity_uuid(jni: &JniEnvRef<'_>, entity: jni::jobject) -> Option<String> {
    unsafe {
        let cls = jni.get_object_class(entity);
        if cls.is_null() {
            clear_exc(jni);
            return None;
        }
        let mut refs: Vec<jni::jobject> = vec![cls];
        let result = (|| -> Option<String> {
            let has_profile_field = jni
                .get_field_id_cstr(cls, c"bH", c"Lcom/mojang/authlib/GameProfile;")
                .is_some();
            if !has_profile_field {
                clear_exc(jni);
            }
            let has_profile_getter = jni
                .get_method_id_cstr(cls, c"cd", c"()Lcom/mojang/authlib/GameProfile;")
                .is_some();
            if !has_profile_getter {
                clear_exc(jni);
            }
            if !has_profile_field && !has_profile_getter {
                return None;
            }

            let mut uuid: jni::jobject = std::ptr::null_mut();
            if let Some(fid) = jni.get_field_id_cstr(cls, c"aq", c"Ljava/util/UUID;") {
                uuid = jni.get_object_field(entity, fid);
                if jni.exception_check() {
                    clear_exc(jni);
                    uuid = std::ptr::null_mut();
                }
            } else {
                clear_exc(jni);
            }
            if uuid.is_null() {
                if let Some(mid) = jni.get_method_id_cstr(cls, c"aK", c"()Ljava/util/UUID;") {
                    uuid = jni.call_object_method(entity, mid, &[]);
                    if jni.exception_check() {
                        clear_exc(jni);
                        uuid = std::ptr::null_mut();
                    }
                } else {
                    clear_exc(jni);
                }
            }
            if uuid.is_null() {
                return None;
            }
            refs.push(uuid);
            let ucls = jni.get_object_class(uuid);
            if ucls.is_null() {
                clear_exc(jni);
                return None;
            }
            refs.push(ucls);
            let to_string = match jni.get_method_id_cstr(ucls, c"toString", c"()Ljava/lang/String;") {
                Some(mid) => mid,
                None => {
                    clear_exc(jni);
                    return None;
                }
            };
            let text_obj = jni.call_object_method(uuid, to_string, &[]);
            if jni.exception_check() {
                clear_exc(jni);
                return None;
            }
            if text_obj.is_null() {
                return None;
            }
            refs.push(text_obj);
            let text = jni.get_string_lossy(text_obj)?;
            normalize_uuid(&text)
        })();
        for r in refs.into_iter().rev() {
            jni.delete_local_ref(r);
        }
        if result.is_none() {
            clear_exc(jni);
        }
        result
    }
}

/// `ave.f` (world) / `ave.h` (player) presence for the replay join/leave trigger.
unsafe fn world_flags(jni: &JniEnvRef<'_>, minecraft: jni::jobject) -> (bool, bool) {
    unsafe {
        let mc_cls = jni.get_object_class(minecraft);
        if mc_cls.is_null() {
            clear_exc(jni);
            return (false, false);
        }
        let mut world = false;
        if let Some(fid) = jni.get_field_id_cstr(mc_cls, c"f", c"Lbdb;") {
            let obj = jni.get_object_field(minecraft, fid);
            world = !obj.is_null();
            if !obj.is_null() {
                jni.delete_local_ref(obj);
            }
        }
        clear_exc(jni);
        let mut player = false;
        if let Some(fid) = jni.get_field_id_cstr(mc_cls, c"h", c"Lbew;") {
            let obj = jni.get_object_field(minecraft, fid);
            player = !obj.is_null();
            if !obj.is_null() {
                jni.delete_local_ref(obj);
            }
        }
        clear_exc(jni);
        jni.delete_local_ref(mc_cls);
        (world, player)
    }
}

/// Join labels for the replay metadata, read through `bcy` (NetHandlerPlayClient):
/// - server address: `bcy.f` (`ave`) -> `ave.Q` (`bde`) -> `b` (`String`)
/// - world name: `bcy.g` (`bdb`) -> `bdb.x` (`ato`, WorldInfo) -> `k()` (`String`)
/// - player: `bcy.d` (`GameProfile`) -> `getName()` / `getId().toString()`
///
/// Every read is defensive: a missing field clears its exception and leaves that
/// label empty, and every local reference is released.
unsafe fn read_join_info(jni: &JniEnvRef<'_>, net_handler: jni::jobject) -> JoinInfo {
    let mut info = JoinInfo::default();
    unsafe {
        if net_handler.is_null() {
            return info;
        }
        let cls = jni.get_object_class(net_handler);
        if cls.is_null() {
            clear_exc(jni);
            return info;
        }

        // Server address (null in singleplayer / before a server is picked).
        if let Some(fid) = jni.get_field_id_cstr(cls, c"f", c"Lave;") {
            let mc = jni.get_object_field(net_handler, fid);
            clear_exc(jni);
            if !mc.is_null() {
                let mc_cls = jni.get_object_class(mc);
                if let Some(sf) = jni.get_field_id_cstr(mc_cls, c"Q", c"Lbde;") {
                    let server = jni.get_object_field(mc, sf);
                    clear_exc(jni);
                    if !server.is_null() {
                        let scls = jni.get_object_class(server);
                        info.server = read_string_field(jni, scls, server, c"b");
                        jni.delete_local_ref(scls);
                        jni.delete_local_ref(server);
                    }
                }
                clear_exc(jni);
                jni.delete_local_ref(mc_cls);
                jni.delete_local_ref(mc);
            }
        } else {
            clear_exc(jni);
        }

        // World name.
        if let Some(fid) = jni.get_field_id_cstr(cls, c"g", c"Lbdb;") {
            let world = jni.get_object_field(net_handler, fid);
            clear_exc(jni);
            if !world.is_null() {
                let wcls = jni.get_object_class(world);
                if let Some(inf) = jni.get_field_id_cstr(wcls, c"x", c"Lato;") {
                    let world_info = jni.get_object_field(world, inf);
                    clear_exc(jni);
                    if !world_info.is_null() {
                        info.world = component_text(jni, world_info, c"k");
                        jni.delete_local_ref(world_info);
                    }
                }
                clear_exc(jni);
                jni.delete_local_ref(wcls);
                jni.delete_local_ref(world);
            }
        } else {
            clear_exc(jni);
        }

        // Player profile: name and UUID.
        if let Some(fid) = jni.get_field_id_cstr(cls, c"d", c"Lcom/mojang/authlib/GameProfile;") {
            let profile = jni.get_object_field(net_handler, fid);
            clear_exc(jni);
            if !profile.is_null() {
                let pcls = jni.get_object_class(profile);
                info.player_name = component_text(jni, profile, c"getName");
                if let Some(mid) = jni.get_method_id_cstr(pcls, c"getId", c"()Ljava/util/UUID;") {
                    let uuid = jni.call_object_method(profile, mid, &[]);
                    clear_exc(jni);
                    if !uuid.is_null() {
                        info.player_uuid = component_text(jni, uuid, c"toString");
                        jni.delete_local_ref(uuid);
                    }
                }
                clear_exc(jni);
                jni.delete_local_ref(pcls);
                jni.delete_local_ref(profile);
            }
        } else {
            clear_exc(jni);
        }

        clear_exc(jni);
        jni.delete_local_ref(cls);
    }
    info
}

/// [`read_join_info`] for a callback that holds the `Minecraft` instance: `ave.u()` is the
/// net handler.
unsafe fn read_join_info_from_mc(jni: &JniEnvRef<'_>, minecraft: jni::jobject) -> JoinInfo {
    unsafe {
        let mc_cls = jni.get_object_class(minecraft);
        if mc_cls.is_null() {
            clear_exc(jni);
            return JoinInfo::default();
        }
        let handler = match jni.get_method_id_cstr(mc_cls, c"u", c"()Lbcy;") {
            Some(mid) => {
                let handler = jni.call_object_method(minecraft, mid, &[]);
                clear_exc(jni);
                handler
            }
            None => {
                clear_exc(jni);
                std::ptr::null_mut()
            }
        };
        let info = read_join_info(jni, handler);
        if !handler.is_null() {
            jni.delete_local_ref(handler);
        }
        jni.delete_local_ref(mc_cls);
        info
    }
}

/// Read a live [`GameState`] from the `Minecraft` instance (`ave`).
///
/// Field map (verified against the 1.8.9 obfuscated jar):
/// - `ave.ao` static int — debug FPS counter (`%d fps` debug string)
/// - `ave.Q` `bde` — current server data: `b` = server IP, `e` = ping in ms
/// - `ave.h` `bew` — the local player; `pk` fields `s/t/u` doubles = live x/y/z (current
///   `posX/Y/Z`; `p/q/r` is the previous-tick copy), `y/z` floats = yaw/pitch; `pr.bn()F` =
///   health; `wn.bB/bC/bD` = xp level/total/progress; `wn.bY()F` = armor fraction;
///   `wn.cl()Lxg;` = FoodStats (`xg.a` food, `xg.b` saturation); `pr.bl()` returns the active
///   `pf` potion effects (`a/b/c` = id/duration/amplifier)
/// - `ave.f` `bdb` — the world; `adm.t` `anm` = world provider, `anm.q()I` = dimension id;
///   `adm.x` `ato` = world info, `ato.k()String` = world name, `ato.g()J` = total world time
///   (ticks, 24000 per day → 1-based `day`)
/// - `java.lang.Runtime.getRuntime()` — `totalMemory()/freeMemory()/maxMemory()` → heap MB
///
/// Failing to find any one field leaves that field at its default; only a null player flips
/// `in_game` off.
unsafe fn read_game_state(
    _jvmti: &JvmtiRef<'_>,
    jni: &JniEnvRef<'_>,
    minecraft: jni::jobject,
) -> GameState {
    let mut state = GameState {
        updated_ms: ojbs_core::game_state::now_ms(),
        ..Default::default()
    };
    unsafe {
        let mc_cls = jni.get_object_class(minecraft);

        if let Some(fid) = jni.get_static_field_id_cstr(mc_cls, c"ao", c"I") {
            state.fps = jni.get_static_int_field(mc_cls, fid);
        }
        clear_exc(jni);

        // Server data (null in singleplayer).
        if let Some(fid) = jni.get_field_id_cstr(mc_cls, c"Q", c"Lbde;") {
            let server = jni.get_object_field(minecraft, fid);
            clear_exc(jni);
            if !server.is_null() {
                let scls = jni.get_object_class(server);
                if let Some(f) = jni.get_field_id_cstr(scls, c"b", c"Ljava/lang/String;") {
                    let ip = jni.get_object_field(server, f);
                    clear_exc(jni);
                    if !ip.is_null() {
                        state.server = jni.get_string_lossy(ip).unwrap_or_default();
                        jni.delete_local_ref(ip);
                    }
                }
                if let Some(f) = jni.get_field_id_cstr(scls, c"e", c"J") {
                    let ping = jni.get_long_field(server, f);
                    state.ping = if (0..=i32::MAX as i64).contains(&ping) {
                        ping as i32
                    } else {
                        -1
                    };
                }
                clear_exc(jni);
                jni.delete_local_ref(scls);
                jni.delete_local_ref(server);
            }
        }
        clear_exc(jni);

        // Local player.
        if let Some(fid) = jni.get_field_id_cstr(mc_cls, c"h", c"Lbew;") {
            let player = jni.get_object_field(minecraft, fid);
            clear_exc(jni);
            if !player.is_null() {
                let pcls = jni.get_object_class(player);
                // Live position (`Entity.posX/Y/Z` = `pk.s/t/u`); `p/q/r` is the previous-tick
                // copy and lags one tick behind.
                if let Some(f) = jni.get_field_id_cstr(pcls, c"s", c"D") {
                    state.x = jni.get_double_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"t", c"D") {
                    state.y = jni.get_double_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"u", c"D") {
                    state.z = jni.get_double_field(player, f);
                }
                // Velocity (`Entity.motionX/Y/Z` = `pk.v/w/x`, blocks per tick).
                if let Some(f) = jni.get_field_id_cstr(pcls, c"v", c"D") {
                    state.motion_x = jni.get_double_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"w", c"D") {
                    state.motion_y = jni.get_double_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"x", c"D") {
                    state.motion_z = jni.get_double_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"y", c"F") {
                    state.yaw = jni.get_float_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"z", c"F") {
                    state.pitch = jni.get_float_field(player, f);
                }
                if let Some(mid) = jni.get_method_id_cstr(pcls, c"bn", c"()F") {
                    state.health = jni.call_float_method(player, mid, &[]);
                }
                clear_exc(jni);

                // XP: experienceLevel / experienceTotal / progress (`wn.bB`, `bC`, `bD`).
                if let Some(f) = jni.get_field_id_cstr(pcls, c"bB", c"I") {
                    state.xp_level = jni.get_int_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"bC", c"I") {
                    state.xp_total = jni.get_int_field(player, f);
                }
                if let Some(f) = jni.get_field_id_cstr(pcls, c"bD", c"F") {
                    state.xp_progress = jni.get_float_field(player, f);
                }
                clear_exc(jni);

                // Armor: fraction of non-empty armor slots (`wn.bY()F`).
                if let Some(mid) = jni.get_method_id_cstr(pcls, c"bY", c"()F") {
                    state.armor = jni.call_float_method(player, mid, &[]);
                }
                clear_exc(jni);

                // Held item (`wn.bZ()Lzx;` = getCurrentEquippedItem): display name `zx.q()`,
                // stack size `zx.b`.
                if let Some(mid) = jni.get_method_id_cstr(pcls, c"bZ", c"()Lzx;") {
                    let stack = jni.call_object_method(player, mid, &[]);
                    clear_exc(jni);
                    if !stack.is_null() {
                        let scls = jni.get_object_class(stack);
                        if let Some(g) = jni.get_method_id_cstr(scls, c"q", c"()Ljava/lang/String;") {
                            let name = jni.call_object_method(stack, g, &[]);
                            clear_exc(jni);
                            if !name.is_null() {
                                state.held_item = jni.get_string_lossy(name).unwrap_or_default();
                                jni.delete_local_ref(name);
                            }
                        }
                        if let Some(f) = jni.get_field_id_cstr(scls, c"b", c"I") {
                            state.held_count = jni.get_int_field(stack, f);
                        }
                        clear_exc(jni);
                        jni.delete_local_ref(scls);
                        jni.delete_local_ref(stack);
                    }
                }
                clear_exc(jni);

                // FoodStats (`wn.cl()Lxg;`): `a` = food level (0..20), `b` = saturation.
                if let Some(mid) = jni.get_method_id_cstr(pcls, c"cl", c"()Lxg;") {
                    let food = jni.call_object_method(player, mid, &[]);
                    clear_exc(jni);
                    if !food.is_null() {
                        let fcls = jni.get_object_class(food);
                        if let Some(f) = jni.get_field_id_cstr(fcls, c"a", c"I") {
                            state.food = jni.get_int_field(food, f) as f32;
                        }
                        if let Some(f) = jni.get_field_id_cstr(fcls, c"b", c"F") {
                            state.saturation = jni.get_float_field(food, f);
                        }
                        clear_exc(jni);
                        jni.delete_local_ref(fcls);
                        jni.delete_local_ref(food);
                    }
                }
                clear_exc(jni);

                // Active potion effects: `wn.bl()` (inherited from `pr`) returns a Collection
                // of `pf` (PotionEffect); `a()` = potion id, `b()` = duration ticks, `c()` =
                // amplifier. Copy into the snapshot array and release every local ref.
                if let Some(mid) = jni.get_method_id_cstr(pcls, c"bl", c"()Ljava/util/Collection;") {
                    let collection = jni.call_object_method(player, mid, &[]);
                    clear_exc(jni);
                    if !collection.is_null() {
                        let ccls = jni.get_object_class(collection);
                        if let Some(tmid) = jni.get_method_id_cstr(
                            ccls,
                            c"toArray",
                            c"()[Ljava/lang/Object;",
                        ) {
                            let array = jni.call_object_method(collection, tmid, &[]);
                            clear_exc(jni);
                            if !array.is_null() {
                                let len =
                                    jni.get_array_length(array as jni::jarray).clamp(0, 32);
                                for i in 0..len {
                                    let effect = jni.get_object_array_element(
                                        array as jni::jobjectArray,
                                        i,
                                    );
                                    if effect.is_null() {
                                        continue;
                                    }
                                    let ecls = jni.get_object_class(effect);
                                    let mut e = ojbs_core::PotionEffect::default();
                                    if let Some(g) = jni.get_method_id_cstr(ecls, c"a", c"()I") {
                                        e.id = jni.call_int_method(effect, g, &[]);
                                    }
                                    if let Some(g) = jni.get_method_id_cstr(ecls, c"b", c"()I") {
                                        e.duration = jni.call_int_method(effect, g, &[]);
                                    }
                                    if let Some(g) = jni.get_method_id_cstr(ecls, c"c", c"()I") {
                                        e.amplifier = jni.call_int_method(effect, g, &[]);
                                    }
                                    clear_exc(jni);
                                    jni.delete_local_ref(ecls);
                                    jni.delete_local_ref(effect);
                                    state.effects.push(e);
                                }
                                jni.delete_local_ref(array);
                            }
                        }
                        clear_exc(jni);
                        jni.delete_local_ref(ccls);
                        jni.delete_local_ref(collection);
                    }
                }
                clear_exc(jni);
                state.in_game = true;

                // World: dimension + level name.
                if let Some(wf) = jni.get_field_id_cstr(mc_cls, c"f", c"Lbdb;") {
                    let world = jni.get_object_field(minecraft, wf);
                    clear_exc(jni);
                    if !world.is_null() {
                        let wcls = jni.get_object_class(world);
                        if let Some(pf) = jni.get_field_id_cstr(wcls, c"t", c"Lanm;") {
                            let provider = jni.get_object_field(world, pf);
                            clear_exc(jni);
                            if !provider.is_null() {
                                let prov_cls = jni.get_object_class(provider);
                                if let Some(mid) = jni.get_method_id_cstr(prov_cls, c"q", c"()I") {
                                    state.dimension = jni.call_int_method(provider, mid, &[]);
                                }
                                clear_exc(jni);
                                jni.delete_local_ref(prov_cls);
                                jni.delete_local_ref(provider);
                            }
                        }
                        if let Some(inf) = jni.get_field_id_cstr(wcls, c"x", c"Lato;") {
                            let wi = jni.get_object_field(world, inf);
                            clear_exc(jni);
                            if !wi.is_null() {
                                let wi_cls = jni.get_object_class(wi);
                                if let Some(mid) =
                                    jni.get_method_id_cstr(wi_cls, c"k", c"()Ljava/lang/String;")
                                {
                                    let name = jni.call_object_method(wi, mid, &[]);
                                    clear_exc(jni);
                                    if !name.is_null() {
                                        state.world = jni.get_string_lossy(name).unwrap_or_default();
                                        jni.delete_local_ref(name);
                                    }
                                }
                                // Total world time in ticks (`WorldInfo.getTotalWorldTime`):
                                // 24000 ticks per in-game day, day 1 on a fresh world.
                                if let Some(mid) = jni.get_method_id_cstr(wi_cls, c"g", c"()J") {
                                    let total = jni.call_long_method(wi, mid, &[]);
                                    state.day = ((total.max(0) / 24000).min(i32::MAX as i64) + 1) as i32;
                                }
                                clear_exc(jni);
                                jni.delete_local_ref(wi_cls);
                                jni.delete_local_ref(wi);
                            }
                        }
                        clear_exc(jni);
                        jni.delete_local_ref(wcls);
                        jni.delete_local_ref(world);
                    }
                }
                clear_exc(jni);

                // Scoreboard sidebar (`World.getScoreboard()` = `adm.Z()Lauo;`, display slot 1,
                // objective title `auk.d()`, scores `auo.i(auk)` collection of `aum` with
                // player name `aum.e()`). Bounded to the HUD caps.
                if let Some(wf) = jni.get_field_id_cstr(mc_cls, c"f", c"Lbdb;") {
                    let world = jni.get_object_field(minecraft, wf);
                    clear_exc(jni);
                    if !world.is_null() {
                        let wcls = jni.get_object_class(world);
                        if let Some(mid) = jni.get_method_id_cstr(wcls, c"Z", c"()Lauo;") {
                            let board = jni.call_object_method(world, mid, &[]);
                            clear_exc(jni);
                            if !board.is_null() {
                                let bcls = jni.get_object_class(board);
                                if let Some(mid) = jni.get_method_id_cstr(bcls, c"a", c"(I)Lauk;") {
                                    let objective =
                                        jni.call_object_method(board, mid, &[jni::jvalue { i: 1 }]);
                                    clear_exc(jni);
                                    if !objective.is_null() {
                                        let ocls = jni.get_object_class(objective);
                                        if let Some(g) =
                                            jni.get_method_id_cstr(ocls, c"d", c"()Ljava/lang/String;")
                                        {
                                            let title = jni.call_object_method(objective, g, &[]);
                                            clear_exc(jni);
                                            if !title.is_null() {
                                                state.sidebar_title =
                                                    jni.get_string_lossy(title).unwrap_or_default();
                                                jni.delete_local_ref(title);
                                            }
                                        }
                                        if let Some(g) = jni.get_method_id_cstr(
                                            bcls,
                                            c"i",
                                            c"(Lauk;)Ljava/util/Collection;",
                                        ) {
                                            let scores = jni.call_object_method(
                                                board,
                                                g,
                                                &[jni::jvalue { l: objective }],
                                            );
                                            clear_exc(jni);
                                            if !scores.is_null() {
                                                let scls = jni.get_object_class(scores);
                                                if let Some(tmid) = jni.get_method_id_cstr(
                                                    scls,
                                                    c"toArray",
                                                    c"()[Ljava/lang/Object;",
                                                ) {
                                                    let array = jni
                                                        .call_object_method(scores, tmid, &[]);
                                                    clear_exc(jni);
                                                    if !array.is_null() {
                                                        let len = jni
                                                            .get_array_length(array as jni::jarray)
                                                            .clamp(
                                                                0,
                                                                ojbs_core::game_state::MAX_SIDEBAR_LINES
                                                                    as i32,
                                                            );
                                                        for i in 0..len {
                                                            let entry = jni
                                                                .get_object_array_element(
                                                                    array as jni::jobjectArray,
                                                                    i,
                                                                );
                                                            if entry.is_null() {
                                                                continue;
                                                            }
                                                            let ecls =
                                                                jni.get_object_class(entry);
                                                            if let Some(g) = jni.get_method_id_cstr(
                                                                ecls,
                                                                c"e",
                                                                c"()Ljava/lang/String;",
                                                            ) {
                                                                let name = jni.call_object_method(
                                                                    entry, g, &[],
                                                                );
                                                                clear_exc(jni);
                                                                if !name.is_null() {
                                                                    state.sidebar_lines.push(
                                                                        jni.get_string_lossy(name)
                                                                            .unwrap_or_default(),
                                                                    );
                                                                    jni.delete_local_ref(name);
                                                                }
                                                            }
                                                            clear_exc(jni);
                                                            jni.delete_local_ref(ecls);
                                                            jni.delete_local_ref(entry);
                                                        }
                                                        jni.delete_local_ref(array);
                                                    }
                                                }
                                                clear_exc(jni);
                                                jni.delete_local_ref(scls);
                                                jni.delete_local_ref(scores);
                                            }
                                        }
                                        clear_exc(jni);
                                        jni.delete_local_ref(ocls);
                                        jni.delete_local_ref(objective);
                                    }
                                }
                                clear_exc(jni);
                                jni.delete_local_ref(bcls);
                                jni.delete_local_ref(board);
                            }
                        }
                        clear_exc(jni);
                        jni.delete_local_ref(wcls);
                        jni.delete_local_ref(world);
                    }
                }
                clear_exc(jni);

                // Tab-list players (`Minecraft.getNetHandler()` = `ave.u()Lbcy;`, then
                // `bcy.d()` Collection of `bdc`; each `bdc.a()` GameProfile, `getName()`).
                if let Some(mid) = jni.get_method_id_cstr(mc_cls, c"u", c"()Lbcy;") {
                    let handler = jni.call_object_method(minecraft, mid, &[]);
                    clear_exc(jni);
                    if !handler.is_null() {
                        let hcls = jni.get_object_class(handler);
                        if let Some(g) =
                            jni.get_method_id_cstr(hcls, c"d", c"()Ljava/util/Collection;")
                        {
                            let infos = jni.call_object_method(handler, g, &[]);
                            clear_exc(jni);
                            if !infos.is_null() {
                                let icls = jni.get_object_class(infos);
                                if let Some(tmid) = jni.get_method_id_cstr(
                                    icls,
                                    c"toArray",
                                    c"()[Ljava/lang/Object;",
                                ) {
                                    let array = jni.call_object_method(infos, tmid, &[]);
                                    clear_exc(jni);
                                    if !array.is_null() {
                                        let len = jni
                                            .get_array_length(array as jni::jarray)
                                            .clamp(
                                                0,
                                                ojbs_core::game_state::MAX_TAB_PLAYERS as i32,
                                            );
                                        for i in 0..len {
                                            let info = jni.get_object_array_element(
                                                array as jni::jobjectArray,
                                                i,
                                            );
                                            if info.is_null() {
                                                continue;
                                            }
                                            let ncls = jni.get_object_class(info);
                                            if let Some(g) = jni.get_method_id_cstr(
                                                ncls,
                                                c"a",
                                                c"()Lcom/mojang/authlib/GameProfile;",
                                            ) {
                                                let profile = jni.call_object_method(info, g, &[]);
                                                clear_exc(jni);
                                                if !profile.is_null() {
                                                    let pcls = jni.get_object_class(profile);
                                                    if let Some(nm) = jni.get_method_id_cstr(
                                                        pcls,
                                                        c"getName",
                                                        c"()Ljava/lang/String;",
                                                    ) {
                                                        let name = jni.call_object_method(
                                                            profile, nm, &[],
                                                        );
                                                        clear_exc(jni);
                                                        if !name.is_null() {
                                                            state.tab_players.push(
                                                                jni.get_string_lossy(name)
                                                                    .unwrap_or_default(),
                                                            );
                                                            jni.delete_local_ref(name);
                                                        }
                                                    }
                                                    clear_exc(jni);
                                                    jni.delete_local_ref(pcls);
                                                    jni.delete_local_ref(profile);
                                                }
                                            }
                                            clear_exc(jni);
                                            jni.delete_local_ref(ncls);
                                            jni.delete_local_ref(info);
                                        }
                                        jni.delete_local_ref(array);
                                    }
                                }
                                clear_exc(jni);
                                jni.delete_local_ref(icls);
                                jni.delete_local_ref(infos);
                            }
                        }
                        clear_exc(jni);
                        jni.delete_local_ref(hcls);
                        jni.delete_local_ref(handler);
                    }
                }
                clear_exc(jni);
                jni.delete_local_ref(pcls);
                jni.delete_local_ref(player);
            }
        }
        clear_exc(jni);

        // JVM heap (`java.lang.Runtime`): used = total - free, ceiling = max (fallback total).
        if let Some(rt_cls) = jni.find_class_cstr(c"java/lang/Runtime") {
            if let Some(gm) =
                jni.get_static_method_id_cstr(rt_cls, c"getRuntime", c"()Ljava/lang/Runtime;")
            {
                let runtime = jni.call_static_object_method(rt_cls, gm, &[]);
                clear_exc(jni);
                if !runtime.is_null() {
                    let rc = jni.get_object_class(runtime);
                    let mut total = 0i64;
                    let mut max = 0i64;
                    let mut free = 0i64;
                    if let Some(m) = jni.get_method_id_cstr(rc, c"totalMemory", c"()J") {
                        total = jni.call_long_method(runtime, m, &[]);
                    }
                    if let Some(m) = jni.get_method_id_cstr(rc, c"maxMemory", c"()J") {
                        max = jni.call_long_method(runtime, m, &[]);
                    }
                    if let Some(m) = jni.get_method_id_cstr(rc, c"freeMemory", c"()J") {
                        free = jni.call_long_method(runtime, m, &[]);
                    }
                    clear_exc(jni);
                    let used = (total - free).max(0) / (1024 * 1024);
                    let ceiling = if max > 0 { max } else { total };
                    state.memory_used_mb = used.min(u32::MAX as i64) as u32;
                    state.memory_total_mb = (ceiling.max(0) / (1024 * 1024)).min(u32::MAX as i64) as u32;
                    jni.delete_local_ref(rc);
                    jni.delete_local_ref(runtime);
                }
            }
            clear_exc(jni);
            jni.delete_local_ref(rt_cls);
        }
        clear_exc(jni);
        jni.delete_local_ref(mc_cls);
    }
    state
}

fn clear_exc(jni: &JniEnvRef<'_>) {
    if jni.exception_check() {
        jni.exception_clear();
    }
}

/// Chat text as a waypoint name: trimmed, single-line, capped at 64 chars on a char boundary.
fn short_name(text: &str) -> &str {
    const MAX: usize = 64;
    let trimmed = text.trim();
    if trimmed.len() <= MAX {
        return trimmed;
    }
    let mut end = MAX;
    while end > 0 && !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    &trimmed[..end]
}

fn coords_label(c: hooks::Coords) -> String {
    c.label()
}

/// Truncate a server-controlled type name for the bounded unsupported-type log set.
fn bounded_type_name(name: &str) -> &str {
    if name.len() <= MAX_UNSUPPORTED_TYPE_NAME {
        return name;
    }
    let mut end = MAX_UNSUPPORTED_TYPE_NAME;
    while end > 0 && !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// Call a no-argument method returning `String` on `obj` and convert the result.
unsafe fn component_text(jni: &JniEnvRef<'_>, obj: jni::jobject, name: &CStr) -> Option<String> {
    unsafe {
        let cls = jni.get_object_class(obj);
        let mid = jni.get_method_id_cstr(cls, name, c"()Ljava/lang/String;");
        let Some(mid) = mid else {
            clear_exc(jni);
            return None;
        };
        let result = jni.call_object_method(obj, mid, &[]);
        if jni.exception_check() {
            clear_exc(jni);
            return None;
        }
        if result.is_null() {
            return None;
        }
        let text = jni.get_string(result);
        jni.delete_local_ref(result);
        text
    }
}

unsafe fn read_string_field(
    jni: &JniEnvRef<'_>,
    cls: jni::jclass,
    obj: jni::jobject,
    field: &CStr,
) -> Option<String> {
    unsafe {
        let fid = jni.get_field_id_cstr(cls, field, c"Ljava/lang/String;");
        let Some(fid) = fid else {
            clear_exc(jni);
            return None;
        };
        let value = jni.get_object_field(obj, fid);
        if jni.exception_check() {
            clear_exc(jni);
            return None;
        }
        if value.is_null() {
            return None;
        }
        let text = jni.get_string(value);
        jni.delete_local_ref(value);
        text
    }
}

/// Read an `em` (PacketBuffer) field's readable bytes without disturbing its reader index:
/// `getBytes(readerIndex(), byte[])` (Netty ByteBuf, non-consuming). Refuses buffers larger
/// than `max_bytes` before allocating anything, so a bogus length from game memory can never
/// become an unbounded allocation. All local references created here are released.
unsafe fn read_buffer_bytes(
    jni: &JniEnvRef<'_>,
    cls: jni::jclass,
    obj: jni::jobject,
    field: &CStr,
    descriptor: &CStr,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    unsafe {
        let fid = match jni.get_field_id_cstr(cls, field, descriptor) {
            Some(fid) => fid,
            None => {
                clear_exc(jni);
                return None;
            }
        };
        let buf = jni.get_object_field(obj, fid);
        if jni.exception_check() {
            clear_exc(jni);
            return None;
        }
        if buf.is_null() {
            return None;
        }
        let result = read_buffer_object_bytes(jni, buf, max_bytes);
        jni.delete_local_ref(buf);
        result
    }
}

/// [`read_buffer_bytes`] for a Netty `ByteBuf` / `em` (PacketBuffer) already in hand:
/// non-consuming `getBytes(readerIndex(), byte[])`, bounded by `max_bytes` before any
/// allocation. The caller keeps ownership of `buf`; every reference created here is released.
unsafe fn read_buffer_object_bytes(
    jni: &JniEnvRef<'_>,
    buf: jni::jobject,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    unsafe {
        if buf.is_null() {
            return None;
        }
        let mut refs: Vec<jni::jobject> = Vec::new();
        let result = (|| -> Option<Vec<u8>> {
            let buf_cls = jni.get_object_class(buf);
            if buf_cls.is_null() {
                return None;
            }
            refs.push(buf_cls);
            let len_mid = jni.get_method_id_cstr(buf_cls, c"readableBytes", c"()I")?;
            let len = jni.call_int_method(buf, len_mid, &[]);
            if jni.exception_check() {
                return None;
            }
            if len <= 0 || len as usize > max_bytes {
                return None;
            }
            let idx_mid = jni.get_method_id_cstr(buf_cls, c"readerIndex", c"()I")?;
            let idx = jni.call_int_method(buf, idx_mid, &[]);
            if jni.exception_check() {
                return None;
            }
            let arr = jni.new_byte_array(len)?;
            refs.push(arr as jni::jobject);
            let get_mid = jni.get_method_id_cstr(
                buf_cls,
                c"getBytes",
                c"(I[B)Lio/netty/buffer/ByteBuf;",
            )?;
            let out = jni.call_object_method(
                buf,
                get_mid,
                &[
                    jni::jvalue { i: idx as jni::jint },
                    jni::jvalue { l: arr as jni::jobject },
                ],
            );
            if jni.exception_check() {
                return None;
            }
            if !out.is_null() {
                jni.delete_local_ref(out);
            }
            let mut raw: Vec<jni::jbyte> = vec![0; len as usize];
            jni.get_byte_array_region(arr, 0, len, &mut raw);
            if jni.exception_check() {
                return None;
            }
            Some(raw.into_iter().map(|b| b as u8).collect())
        })();
        for r in refs.into_iter().rev() {
            jni.delete_local_ref(r);
        }
        if result.is_none() {
            clear_exc(jni);
        }
        result
    }
}

/// Send `C17PacketCustomPayload(channel, payload)` through the client's
/// `NetHandlerPlayClient.addToSendQueue` (`bcy.a(ff)`).
///
/// Constructs the packet exactly like the game would: `Unpooled.wrappedBuffer(byte[])` →
/// `em(ByteBuf)` → `im(String, em)` → `bcy.a(ff)`. Every local reference created here is
/// released (in reverse order) and any pending JVM exception is cleared before returning, so a
/// missing class/method degrades to an `Err(reason)` and never throws into the game.
unsafe fn send_custom_payload_raw(
    jni: &JniEnvRef<'_>,
    net_handler: jni::jobject,
    channel: &str,
    payload: &[u8],
) -> Result<(), &'static str> {
    unsafe {
        if net_handler.is_null() {
            return Err("no NetHandlerPlayClient");
        }
        let mut refs: Vec<jni::jobject> = Vec::new();
        let result = (|| -> Result<(), &'static str> {
            let arr = jni
                .new_byte_array(payload.len() as jni::jsize)
                .ok_or("NewByteArray failed")?;
            refs.push(arr as jni::jobject);
            let bytes: Vec<jni::jbyte> = payload.iter().map(|&b| b as i8).collect();
            if !bytes.is_empty() {
                jni.set_byte_array_region(arr, 0, bytes.len() as jni::jsize, &bytes);
                if jni.exception_check() {
                    return Err("SetByteArrayRegion threw");
                }
            }
            let unpooled = jni
                .find_class_cstr(c"io/netty/buffer/Unpooled")
                .ok_or("class io/netty/buffer/Unpooled not found")?;
            refs.push(unpooled);
            let wrap = jni
                .get_static_method_id_cstr(
                    unpooled,
                    c"wrappedBuffer",
                    c"([B)Lio/netty/buffer/ByteBuf;",
                )
                .ok_or("Unpooled.wrappedBuffer([B) not found")?;
            let buf = jni.call_static_object_method(
                unpooled,
                wrap,
                &[jni::jvalue { l: arr as jni::jobject }],
            );
            if buf.is_null() || jni.exception_check() {
                return Err("Unpooled.wrappedBuffer threw");
            }
            refs.push(buf);
            let em_cls = jni.find_class_cstr(c"em").ok_or("class em not found")?;
            refs.push(em_cls);
            let em_ctor = jni
                .get_method_id_cstr(em_cls, c"<init>", c"(Lio/netty/buffer/ByteBuf;)V")
                .ok_or("em.<init>(ByteBuf) not found")?;
            let em = jni
                .new_object(em_cls, em_ctor, &[jni::jvalue { l: buf }])
                .ok_or("em.<init>(ByteBuf) threw")?;
            if jni.exception_check() {
                return Err("em.<init>(ByteBuf) threw");
            }
            refs.push(em);
            let im_cls = jni.find_class_cstr(c"im").ok_or("class im not found")?;
            refs.push(im_cls);
            let im_ctor = jni
                .get_method_id_cstr(im_cls, c"<init>", c"(Ljava/lang/String;Lem;)V")
                .ok_or("im.<init>(String, em) not found")?;
            let channel_str = jni.new_string_utf(channel).ok_or("NewStringUTF failed")?;
            refs.push(channel_str as jni::jobject);
            let pkt = jni
                .new_object(
                    im_cls,
                    im_ctor,
                    &[
                        jni::jvalue { l: channel_str as jni::jobject },
                        jni::jvalue { l: em },
                    ],
                )
                .ok_or("im.<init>(String, em) threw")?;
            if jni.exception_check() {
                return Err("im.<init>(String, em) threw");
            }
            refs.push(pkt);
            let nh_cls = jni.get_object_class(net_handler);
            if nh_cls.is_null() {
                return Err("NetHandlerPlayClient class unavailable");
            }
            refs.push(nh_cls);
            let send = jni
                .get_method_id_cstr(nh_cls, c"a", c"(Lff;)V")
                .ok_or("NetHandlerPlayClient.a(Lff;)V not found")?;
            jni.call_void_method(net_handler, send, &[jni::jvalue { l: pkt }]);
            if jni.exception_check() {
                return Err("NetHandlerPlayClient.a(Lff;)V threw");
            }
            Ok(())
        })();
        for r in refs.into_iter().rev() {
            jni.delete_local_ref(r);
        }
        if result.is_err() {
            clear_exc(jni);
        }
        result
    }
}

/// Read an `em` (PacketBuffer) field and ask `readableBytes()` for its payload size.
unsafe fn read_buffer_len(
    jni: &JniEnvRef<'_>,
    cls: jni::jclass,
    obj: jni::jobject,
    field: &CStr,
    descriptor: &CStr,
) -> Option<i32> {
    unsafe {
        let fid = jni.get_field_id_cstr(cls, field, descriptor);
        let Some(fid) = fid else {
            clear_exc(jni);
            return None;
        };
        let buf = jni.get_object_field(obj, fid);
        if jni.exception_check() {
            clear_exc(jni);
            return None;
        }
        if buf.is_null() {
            return None;
        }
        let buf_cls = jni.get_object_class(buf);
        let mid = jni.get_method_id_cstr(buf_cls, c"readableBytes", c"()I");
        let Some(mid) = mid else {
            clear_exc(jni);
            jni.delete_local_ref(buf);
            return None;
        };
        let len = jni.call_int_method(buf, mid, &[]);
        if jni.exception_check() {
            clear_exc(jni);
            jni.delete_local_ref(buf);
            return None;
        }
        jni.delete_local_ref(buf);
        Some(len)
    }
}

// ---------------------------------------------------------------------------
// Whole-packet capture (replay)
// ---------------------------------------------------------------------------
//
// 1.8.9 names, verified with `javap` against the vanilla jar:
// - `ek` = NetworkManager (`SimpleChannelInboundHandler<ff>`); its
//   `a(ChannelHandlerContext, ff)` is the inbound `channelRead0` body. At the
//   breakpoint the locals are 0 = `this`, 1 = ctx, 2 = the packet.
// - `ff` = Packet: `a(em)` reads, `b(em)` writes the body, `a(ep)` handles.
// - `em` = PacketBuffer (`extends io.netty.buffer.ByteBuf`), `em(ByteBuf)` ctor.
// - `fg` = EnumPacketDirection: `a` = SERVERBOUND, `b` = CLIENTBOUND.
// - `el` = EnumConnectionState: `a(fg, ff)` is the packet id (`Integer`, null
//   when unregistered), `a(ff)` the packet's state, `a()` its state id.

/// Inbound packet breakpoint target: `NetworkManager.channelRead0` body.
const PACKET_IN_METHOD: &CStr = c"a";
const PACKET_IN_SIGNATURE: &CStr = c"(Lio/netty/channel/ChannelHandlerContext;Lff;)V";
/// Local slot of the `ff` packet in `ek.a(ChannelHandlerContext, ff)` (0 = this).
const PACKET_IN_SLOT: jni::jint = 2;
/// Initial size of the scratch `PacketBuffer` a packet body is re-serialized into.
const PACKET_SCRATCH_BYTES: i32 = 1024;

/// Static field of `fg` holding the enum constant for a packet direction.
///
/// `fg` = EnumPacketDirection, declared `SERVERBOUND` (`a`) then `CLIENTBOUND`
/// (`b`); the pipeline builds its decoder with `fg.b` and its encoder with
/// `fg.a` (verified in `ek$5`/`ek$6`).
fn packet_direction_field(direction: Direction) -> &'static CStr {
    match direction {
        Direction::Inbound => c"b",
        Direction::Outbound => c"a",
    }
}

/// The `fg` enum constant for `direction` (`fg.a` / `fg.b`).
unsafe fn packet_direction_constant(
    jni: &JniEnvRef<'_>,
    direction: Direction,
) -> Option<jni::jobject> {
    unsafe {
        let Some(fg_cls) = jni.find_class_cstr(c"fg") else {
            clear_exc(jni);
            return None;
        };
        let value = (|| -> Option<jni::jobject> {
            let fid =
                jni.get_static_field_id_cstr(fg_cls, packet_direction_field(direction), c"Lfg;")?;
            let value = jni.get_static_object_field(fg_cls, fid);
            if value.is_null() {
                None
            } else {
                Some(value)
            }
        })();
        jni.delete_local_ref(fg_cls);
        if value.is_none() {
            clear_exc(jni);
        }
        value
    }
}

/// The wire id of `packet` in `direction`: `el.a(fg, ff)` (null = unregistered).
unsafe fn packet_id(
    jni: &JniEnvRef<'_>,
    direction: Direction,
    packet: jni::jobject,
) -> Option<i32> {
    unsafe {
        let mut refs: Vec<jni::jobject> = Vec::new();
        let result = (|| -> Option<i32> {
            let el_cls = jni.find_class_cstr(c"el")?;
            refs.push(el_cls);
            let id_mid =
                jni.get_static_method_id_cstr(el_cls, c"a", c"(Lfg;Lff;)Ljava/lang/Integer;")?;
            let fg = packet_direction_constant(jni, direction)?;
            refs.push(fg);
            let boxed = jni.call_static_object_method(
                el_cls,
                id_mid,
                &[jni::jvalue { l: fg }, jni::jvalue { l: packet }],
            );
            if jni.exception_check() || boxed.is_null() {
                return None;
            }
            refs.push(boxed);
            let cls = jni.get_object_class(boxed);
            refs.push(cls);
            let int_value = jni.get_method_id_cstr(cls, c"intValue", c"()I")?;
            let id = jni.call_int_method(boxed, int_value, &[]);
            if jni.exception_check() {
                return None;
            }
            Some(id)
        })();
        for r in refs.into_iter().rev() {
            jni.delete_local_ref(r);
        }
        if result.is_none() {
            clear_exc(jni);
        }
        result
    }
}

/// The connection state `packet` belongs to: `el.a(ff).a()` (mapped by
/// `replay_recording::PacketState::from_connection_state_id`).
unsafe fn packet_connection_state_id(jni: &JniEnvRef<'_>, packet: jni::jobject) -> Option<i32> {
    unsafe {
        let mut refs: Vec<jni::jobject> = Vec::new();
        let result = (|| -> Option<i32> {
            let el_cls = jni.find_class_cstr(c"el")?;
            refs.push(el_cls);
            let state_mid = jni.get_static_method_id_cstr(el_cls, c"a", c"(Lff;)Lel;")?;
            let state =
                jni.call_static_object_method(el_cls, state_mid, &[jni::jvalue { l: packet }]);
            if jni.exception_check() || state.is_null() {
                return None;
            }
            refs.push(state);
            let scls = jni.get_object_class(state);
            refs.push(scls);
            let id_mid = jni.get_method_id_cstr(scls, c"a", c"()I")?;
            let id = jni.call_int_method(state, id_mid, &[]);
            if jni.exception_check() {
                return None;
            }
            Some(id)
        })();
        for r in refs.into_iter().rev() {
            jni.delete_local_ref(r);
        }
        if result.is_none() {
            clear_exc(jni);
        }
        result
    }
}

/// Re-serialize `packet`'s body with `ff.b(em)` into a fresh `PacketBuffer` and copy it out,
/// bounded by `max_bytes`.
///
/// The real packet is never touched: `b(em)` only writes into the scratch buffer, which is a
/// new `Unpooled.buffer` wrapped in `em(ByteBuf)`. A write failure (any `IOException`) is
/// cleared and yields `None`; every local reference is released on all paths.
unsafe fn serialize_packet(
    jni: &JniEnvRef<'_>,
    packet: jni::jobject,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    unsafe {
        let mut refs: Vec<jni::jobject> = Vec::new();
        let result = (|| -> Option<Vec<u8>> {
            let unpooled = jni.find_class_cstr(c"io/netty/buffer/Unpooled")?;
            refs.push(unpooled);
            let buffer_mid = jni.get_static_method_id_cstr(
                unpooled,
                c"buffer",
                c"(I)Lio/netty/buffer/ByteBuf;",
            )?;
            let byte_buf = jni.call_static_object_method(
                unpooled,
                buffer_mid,
                &[jni::jvalue {
                    i: PACKET_SCRATCH_BYTES,
                }],
            );
            if jni.exception_check() || byte_buf.is_null() {
                return None;
            }
            refs.push(byte_buf);
            let em_cls = jni.find_class_cstr(c"em")?;
            refs.push(em_cls);
            let em_ctor =
                jni.get_method_id_cstr(em_cls, c"<init>", c"(Lio/netty/buffer/ByteBuf;)V")?;
            let em = jni.new_object(em_cls, em_ctor, &[jni::jvalue { l: byte_buf }])?;
            if jni.exception_check() {
                return None;
            }
            refs.push(em);
            let packet_cls = jni.get_object_class(packet);
            refs.push(packet_cls);
            let write_mid = jni.get_method_id_cstr(packet_cls, c"b", c"(Lem;)V")?;
            jni.call_void_method(packet, write_mid, &[jni::jvalue { l: em }]);
            if jni.exception_check() {
                return None;
            }
            read_buffer_object_bytes(jni, em, max_bytes)
        })();
        for r in refs.into_iter().rev() {
            jni.delete_local_ref(r);
        }
        if result.is_none() {
            clear_exc(jni);
        }
        result
    }
}

/// One bounded read of a packet for every whole-packet consumer: the wire id
/// (`el.a(fg, ff)`), the connection state (`el.a(ff).a()`, when readable) and the body
/// re-serialized by `ff.b(em)` into a scratch buffer (never touching the real packet).
unsafe fn capture_packet(
    jni: &JniEnvRef<'_>,
    direction: Direction,
    packet: jni::jobject,
) -> Option<(i32, Option<PacketState>, Vec<u8>)> {
    unsafe {
        let packet_id = packet_id(jni, direction, packet)?;
        let state =
            packet_connection_state_id(jni, packet).and_then(PacketState::from_connection_state_id);
        let body = serialize_packet(jni, packet, replay_recording::MAX_RECORD_BYTES)?;
        Some((packet_id, state, body))
    }
}

impl Agent for OjbsAgent {
    fn on_load(&self, context: AgentLoadContext<'_>) -> jni::jint {
        let options = context.options_lossy().map(|s| s.to_string()).unwrap_or_default();
        let mut config = parse_config(&options);
        if let Some(warning) = config.resolve_cosmetics(
            ojbs_cosmetics::default_cache_path(),
            ojbs_cosmetics::default_snapshot_path(),
        ) {
            eprintln!("[ojbs-agent] {warning}");
        }
        if let Some(error) = &config.replay_error {
            eprintln!("[ojbs-agent] replay option ignored: {error}");
        }
        eprintln!(
            "[ojbs-agent] load inspect={:?} show={:?} log_classes={} log_methods={} dump={:?} hooks={:?} apollo={:?} apollo_state={:?} cosmetics={} appearance={:?} appearance_cache={:?} rules={:?} rules_enabled={} transform={:?} replay={:?}",
            config.inspect,
            config.show,
            config.log_classes,
            config.log_methods,
            config.dump.as_ref().map(|p| p.display().to_string()),
            config.hooks,
            config.apollo.as_ref().map(|p| p.display().to_string()),
            config.apollo_state.as_ref().map(|p| p.display().to_string()),
            config.cosmetics,
            config.appearance.as_ref().map(|p| p.display().to_string()),
            config.appearance_cache.as_ref().map(|p| p.display().to_string()),
            config.rules.as_ref().map(|p| p.display().to_string()),
            config.rules_enabled,
            config.transform,
            config.replay.as_ref().map(|s| s.path.display().to_string()),
        );
        let _ = self.config.set(config.clone());

        // Transform rules: the Lunar rule file (embedded by default, `rules=<file>` to
        // override, `rules=off` to disable) followed by explicit `transform=` entries.
        // Arming never fails: unparsable or unbindable rules are skipped with a reason, and
        // the class hook keeps the original bytes whenever a rule cannot complete.
        let mut transform_armed = false;
        if config.rules_enabled || !config.transform.is_empty() {
            let mut lines = Vec::new();
            if config.rules_enabled {
                let loaded = match &config.rules {
                    Some(path) => std::fs::read_to_string(path).map_err(|error| {
                        format!("rules file {} not read: {error}", path.display())
                    }),
                    None => Ok(transformer::EMBEDDED_LUNAR_RULES.to_string()),
                };
                match loaded {
                    Ok(text) => lines.extend(transformer::parse_rules_text(&text)),
                    Err(error) => {
                        eprintln!("[ojbs-agent] {error}; falling back to the embedded Lunar rules");
                        lines.extend(transformer::parse_rules_text(
                            transformer::EMBEDDED_LUNAR_RULES,
                        ));
                    }
                }
            }
            lines.extend(
                config
                    .transform
                    .iter()
                    .map(|spec| transformer::RuleLine::new(None, spec.clone())),
            );
            let (registry, report) = transformer::arm_rules(&lines);
            for line in report.summary_lines() {
                eprintln!("[ojbs-agent] {line}");
            }
            if !registry.is_empty() {
                transform_armed = true;
                let _ = self.transformer.set(transformer::Transformer::new(registry));
            }
        }

        let Ok(jvmti) = context.vm().jvmti() else {
            eprintln!("[ojbs-agent] GetEnv(JVMTI) failed");
            return jni::JNI_ERR;
        };

        // Capabilities: class-file-load hook (inspection/transforms), breakpoints (runtime
        // hooks armed from ClassPrepare), and local-variable access (reading `this`/args).
        //
        // Only a missing JVMTI environment is fatal. Everything past this point degrades: a
        // rejected capability or event class logs which feature is off and lets the game run.
        // Returning JNI_ERR here would abort VM startup over an optional hook.
        let mut missing: Vec<&str> = Vec::new();
        if let Err(e) = jvmti.add_capabilities_with(|caps| {
            caps.set_can_generate_all_class_hook_events(true);
            if config.hooks.any() {
                caps.set_can_generate_breakpoint_events(true);
                caps.set_can_access_local_variables(true);
            }
        }) {
            eprintln!("[ojbs-agent] AddCapabilities rejected: {e:?} (inspection and hooks disabled)");
            missing.push("capabilities");
        }
        if let Err(e) = jvmti.set_default_agent_callbacks() {
            eprintln!("[ojbs-agent] SetEventCallbacks failed: {e:?} (agent callbacks disabled)");
            missing.push("callbacks");
        } else {
            if let Err(e) = jvmti.enable_class_file_load_hook_events() {
                eprintln!("[ojbs-agent] class hook enable failed: {e:?} (inspection disabled)");
                missing.push("class-hook");
            }
            if let Err(e) = jvmti.enable_vm_lifecycle_events() {
                eprintln!("[ojbs-agent] vm lifecycle enable failed: {e:?}");
                missing.push("vm-lifecycle");
            }
            // ClassPrepare is needed by the runtime hooks and by the transform pipeline
            // (it is where the callback host is defined in the patched class's own loader).
            if config.hooks.any() || transform_armed {
                let mut events = vec![jvmti::JVMTI_EVENT_CLASS_PREPARE];
                if config.hooks.any() {
                    events.push(jvmti::JVMTI_EVENT_BREAKPOINT);
                }
                if let Err(e) = jvmti.enable_events_global(&events) {
                    eprintln!("[ojbs-agent] hook events enable failed: {e:?} (runtime hooks disabled)");
                    missing.push("hook-events");
                }
            }
        }
        if let Some(dir) = &config.dump {
            if let Err(e) = std::fs::create_dir_all(dir) {
                eprintln!("[ojbs-agent] cannot create dump dir {}: {e}", dir.display());
            }
        }
        if missing.is_empty() {
            eprintln!("[ojbs-agent] hooks armed (capabilities granted)");
        } else {
            eprintln!(
                "[ojbs-agent] running degraded: {} unavailable ({})",
                missing.join(", "),
                missing.len()
            );
        }
        jni::JNI_OK
    }

    fn vm_init(&self, context: CallbackContext<'_>, _event: ThreadEvent) {
        // The patch rules call into `ojbs/Hooks`; define it in the application loader now,
        // before any game class loads, so linking the first patched class can resolve it.
        if self.transformer.get().is_some() {
            if let Some(jni) = context.jni() {
                unsafe { render::ensure_callback_classes_in_system_loader(jni) };
            }
        }
        eprintln!(
            "[ojbs-agent] VM initialized (classes seen so far: {})",
            self.counters.seen.load(Ordering::Relaxed)
        );
    }

    fn class_prepare(&self, context: CallbackContext<'_>, event: ClassEvent) {
        let Some(jni) = context.jni() else {
            return;
        };
        let jvmti = context.jvmti();
        let class = event.class();
        let Ok((signature, _)) = (unsafe { jvmti.get_class_signature(class) }) else {
            return;
        };
        let internal = signature.trim_start_matches('L').trim_end_matches(';');
        // Helper classes are defined by us, never patched: skipping them also keeps the
        // DefineClass below from re-entering this callback for `ojbs/Hooks`.
        if internal.starts_with("ojbs/") {
            return;
        }
        // A transformed class calls into `ojbs/Hooks`; define the callback host in this
        // class's own loader before the class is initialized (ClassPrepare runs first).
        if self
            .transformed_names
            .lock()
            .map(|names| names.contains(internal))
            .unwrap_or(false)
        {
            unsafe { render::ensure_callback_classes(jni, class) };
        }
        let config = self.config();
        if !config.hooks.any() {
            return;
        }
        if let Ok(mut state) = self.hooks.lock() {
            state.classes_prepared += 1;
        }
        match internal {
            "bcy" => {
                if config.hooks.chat {
                    self.arm(jvmti, jni, class, c"a", c"(Lfy;)V", HookKind::Chat);
                }
                if config.hooks.payload_in {
                    self.arm(jvmti, jni, class, c"a", c"(Lgg;)V", HookKind::PayloadIn);
                }
                if config.hooks.payload_out {
                    self.arm(jvmti, jni, class, c"a", c"(Lff;)V", HookKind::PayloadOut);
                }
            }
            "ave" => {
                if config.hooks.tick {
                    self.arm(jvmti, jni, class, c"s", c"()V", HookKind::Tick);
                }
                if config.hooks.frame {
                    self.arm(jvmti, jni, class, c"h", c"()V", HookKind::Frame);
                }
            }
            // NetworkManager: the inbound packet stream. Armed for replay (every packet)
            // and for the state tracker (the play packets it decodes).
            "ek" => {
                if wants_packet_in(config) {
                    self.arm_packet_in(jvmti, jni, class);
                }
            }
            // RenderManager per-entity dispatcher: one breakpoint per rendered entity with
            // the interpolated camera-relative position already computed. `biv.a` (generic
            // Render.doRender) and `bln.a` (RenderPlayer.doRender) are called from inside
            // this method, so arming them too would draw every entity two or three times.
            "biu" => {
                if config.hooks.entity {
                    self.arm(
                        jvmti,
                        jni,
                        class,
                        c"a",
                        c"(Lpk;DDDFFZ)Z",
                        HookKind::EntityRender,
                    );
                }
            }
            _ => {}
        }
    }

    fn breakpoint(&self, context: CallbackContext<'_>, event: LocationEvent) {
        let method = event.method() as usize;
        let kind = self
            .hooks
            .lock()
            .ok()
            .and_then(|state| state.lookup(method));
        let replay_in = kind.is_none()
            && self
                .replay_in_methods
                .lock()
                .map(|methods| methods.contains(&method))
                .unwrap_or(false);
        if kind.is_none() && !replay_in {
            return;
        }
        let Some(jni) = context.jni() else {
            return;
        };
        let jvmti = context.jvmti();
        let thread = event.thread();
        // One frame per callback: these run on long-lived threads (render, Netty,
        // server) where locals are not freed until the thread detaches, so every
        // per-packet / per-entity local must die with this invocation.
        native::with_local_frame(jni, HOOK_LOCAL_FRAME_CAPACITY, || match kind {
            Some(HookKind::Chat) => self.on_chat(jvmti, jni, thread),
            Some(HookKind::PayloadIn) => self.on_payload_in(jvmti, jni, thread),
            Some(HookKind::PayloadOut) => self.on_payload_out(jvmti, jni, thread),
            Some(HookKind::Tick) => self.on_tick(jvmti, jni, thread),
            Some(HookKind::Frame) => self.on_frame(jvmti, jni, thread),
            Some(HookKind::EntityRender) => self.on_entity_render(jvmti, jni, thread),
            None => self.on_packet_in(jvmti, jni, thread),
        })
    }

    fn class_file_load_hook<'callback>(
        &self,
        context: CallbackContext<'callback>,
        mut event: ClassFileLoadHookEvent<'callback>,
    ) {
        self.counters.seen.fetch_add(1, Ordering::Relaxed);
        let Ok(Some(name)) = event.name_str() else {
            return;
        };
        let config = self.config();
        let data = event.class_data();
        if data.is_empty() {
            return;
        }

        // Inspection first: it only borrows `data`, while applying a transform needs the
        // event mutably to hand the new bytes back through JVMTI `Allocate`.
        if !config.quiet && config.inspect_match(&name) {
            self.counters.inspected.fetch_add(1, Ordering::Relaxed);
            self.counters
                .bytes
                .fetch_add(data.len() as u64, Ordering::Relaxed);

            if let Some(dir) = &config.dump {
                let out = dir.join(format!("{name}.class"));
                if let Some(parent) = out.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::write(&out, data).is_ok() {
                    self.counters.dumped.fetch_add(1, Ordering::Relaxed);
                }
            }

            match ojbs_decomp::classfile::ClassFile::parse(data) {
                Ok(class) => {
                    self.counters.parsed.fetch_add(1, Ordering::Relaxed);
                    if config.show_match(&name) {
                        eprintln!(
                            "[ojbs-agent] class {name} bytes={} major={} fields={} methods={}",
                            data.len(),
                            class.major,
                            class.fields.len(),
                            class.methods.len()
                        );
                        if config.log_methods {
                            for method in &class.methods {
                                eprintln!("[ojbs-agent]   {} {}", method.name, method.descriptor);
                            }
                        }
                    }
                }
                Err(e) => {
                    self.counters.parse_failed.fetch_add(1, Ordering::Relaxed);
                    eprintln!("[ojbs-agent] parse failed {name}: {e}");
                }
            }
        }

        // Transform last: a rule failure logs once inside the transformer and leaves the
        // original bytes in place, so the JVM only ever sees a class it can verify.
        if let Some(transformer) = self.transformer.get() {
            let transformed = transformer.transform(&name, data);
            if let Some(bytes) = transformed {
                match event.set_transformed_class(&context, &bytes) {
                    Ok(()) => {
                        self.counters.transformed.fetch_add(1, Ordering::Relaxed);
                        // ClassPrepare for this class (before it is initialized) defines the
                        // callback host in the same loader.
                        if let Ok(mut names) = self.transformed_names.lock() {
                            names.insert(name.to_string());
                        }
                    }
                    Err(e) => {
                        if !self.transform_set_failed.swap(true, Ordering::Relaxed) {
                            eprintln!(
                                "[ojbs-agent] transform allocation failed for {name}: {e:?} (original kept)"
                            );
                        }
                    }
                }
            }
        }
    }

    fn vm_death(&self, _context: CallbackContext<'_>) {
        // Finish the replay file before the VM goes away (idempotent with unload).
        self.replay_stop();
        let (armed, chat, pin, pout, ticks, entities) = self
            .hooks
            .lock()
            .map(|s| {
                (
                    s.armed,
                    s.chat_messages,
                    s.payloads_in,
                    s.payloads_out,
                    s.ticks,
                    s.entity_renders,
                )
            })
            .unwrap_or((0, 0, 0, 0, 0, 0));
        eprintln!(
            "[ojbs-agent] VM exiting: seen={} inspected={} parsed={} parse_failed={} bytes={} dumped={} transformed={} armed={armed} chat={chat} payload_in={pin} payload_out={pout} ticks={ticks} entities={entities}",
            self.counters.seen.load(Ordering::Relaxed),
            self.counters.inspected.load(Ordering::Relaxed),
            self.counters.parsed.load(Ordering::Relaxed),
            self.counters.parse_failed.load(Ordering::Relaxed),
            self.counters.bytes.load(Ordering::Relaxed),
            self.counters.dumped.load(Ordering::Relaxed),
            self.counters.transformed.load(Ordering::Relaxed),
        );
    }

    fn on_unload(&self, _context: AgentUnloadContext<'_>) {
        // Finish the replay file first: it is the only output with a pending write.
        self.replay_stop();
        // Drain queued waypoint writes before the VM goes away; the worker owns the store.
        self.flush_waypoints();
        self.flush_state();
        self.flush_tracker();
        self.flush_apollo();
        self.flush_apollo_state();
        self.flush_cosmetics();
        eprintln!("[ojbs-agent] unloaded");
    }
}

export_agent!(OjbsAgent);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config() {
        let config = parse_config("");
        assert_eq!(config.inspect, vec!["net/minecraft/", "com/moonsworth/"]);
        assert!(!config.log_classes);
        assert!(!config.quiet);
        assert!(config.dump.is_none());
        assert!(config.hooks.chat && config.hooks.payload_in && config.hooks.payload_out);
        assert!(!config.hooks.tick);
        assert!(config.inspect_match("net/minecraft/client/main/Main"));
        assert!(config.inspect_match("com/moonsworth/lunar/Foo"));
        assert!(!config.inspect_match("java/lang/String"));
    }

    #[test]
    fn parses_keys_and_prefixes() {
        let config = parse_config(
            "inspect=net.minecraft.client|avq,show=net/minecraft/client/Minecraft,methods,dump=C:/tmp/classes",
        );
        assert_eq!(config.inspect, vec!["net/minecraft/client", "avq"]);
        assert_eq!(config.show, vec!["net/minecraft/client/Minecraft"]);
        assert!(!config.log_classes);
        assert!(config.log_methods);
        assert_eq!(config.dump, Some(PathBuf::from("C:/tmp/classes")));
        assert!(config.inspect_match("net/minecraft/client/Minecraft"));
        assert!(config.inspect_match("avq"));
        assert!(!config.inspect_match("avx"));
        assert!(config.show_match("net/minecraft/client/Minecraft"));
        assert!(config.show_match("net/minecraft/client/Minecraft$1"));
        assert!(!config.show_match("net/minecraft/client/Other"));

        // log=all turns every inspected class into a shown class.
        let all = parse_config("log=all");
        assert!(all.log_classes && all.log_methods);
        assert!(all.show_match("net/minecraft/client/Other"));
    }

    #[test]
    fn quiet_flag_and_log_classes() {
        let quiet = parse_config("quiet,dump=");
        assert!(quiet.quiet);
        assert!(quiet.dump.is_none());
        let classes = parse_config("log=classes");
        assert!(classes.log_classes && !classes.log_methods);
        assert!(classes.show_match("net/minecraft/anything"));
    }

    #[test]
    fn hooks_option() {
        let chat_only = parse_config("hooks=chat");
        assert!(chat_only.hooks.chat);
        assert!(!chat_only.hooks.payload_in && !chat_only.hooks.payload_out && !chat_only.hooks.tick);
        let none = parse_config("hooks=none");
        assert!(!none.hooks.any());
        let all = parse_config("hooks=all");
        assert!(all.hooks.any() && all.hooks.tick);
        // `|` and `+` separate names inside the value; `,` separates options.
        let config = parse_config("hooks=chat|send|tick,dump=C:/tmp/d");
        assert!(config.hooks.chat && config.hooks.payload_out && !config.hooks.payload_in && config.hooks.tick);
        assert_eq!(config.dump, Some(PathBuf::from("C:/tmp/d")));
    }

    #[test]
    fn transform_option() {
        assert!(parse_config("").transform.is_empty(), "transforms are off by default");
        let config = parse_config("transform=noop|string:ojbs=>OJBS");
        assert_eq!(
            config.transform,
            vec!["noop".to_string(), "string:ojbs=>OJBS".to_string()]
        );
        assert!(parse_config("transform=").transform.is_empty());
        assert_eq!(parse_config("dump=C:/tmp/x").transform, Vec::<String>::new());
    }

    #[test]
    fn rules_option() {
        let default = parse_config("");
        assert!(default.rules.is_none(), "no file override");
        assert!(default.rules_enabled, "the embedded Lunar set is armed by default");
        let file = parse_config("rules=C:/tmp/lunar.rules");
        assert_eq!(file.rules, Some(PathBuf::from("C:/tmp/lunar.rules")));
        assert!(file.rules_enabled);
        let alias = parse_config("patches=C:/tmp/lunar.rules");
        assert_eq!(alias.rules, file.rules, "patches= is an alias");
        assert!(!parse_config("rules=off").rules_enabled);
        assert_eq!(parse_config("rules=").rules, None);
    }

    #[test]
    fn state_option_enables_tick_hook() {
        let off = parse_config("");
        assert_eq!(off.state, None);
        assert!(!off.hooks.tick, "tick stays off unless asked for or needed by state=");
        assert!(off.hooks.chat && off.hooks.payload_in && off.hooks.payload_out);

        let on = parse_config("state=C:/tmp/state.json");
        assert_eq!(on.state, Some(PathBuf::from("C:/tmp/state.json")));
        assert!(on.hooks.tick, "state= arms the tick hook automatically");
        assert!(on.hooks.chat, "other default hooks stay on");

        let none = parse_config("hooks=none,state=C:/tmp/s.json");
        assert!(none.hooks.tick && !none.hooks.chat && !none.hooks.payload_in);
        let empty = parse_config("state=");
        assert_eq!(empty.state, None);
    }

    #[test]
    fn state_option_arms_the_inbound_packet_hook() {
        assert!(!wants_packet_in(&parse_config("")), "no whole-packet consumer by default");
        assert!(
            wants_packet_in(&parse_config("state=C:/tmp/s.json")),
            "the tracker decodes the inbound play stream"
        );
        assert!(wants_packet_in(&parse_config("replay=C:/tmp/s.mcpr")));
        assert!(wants_packet_in(&parse_config(
            "state=C:/tmp/s.json,replay=C:/tmp/r.mcpr"
        )));
    }

    #[test]
    fn replay_option_arms_tick_and_merges_continuation_fields() {
        let off = parse_config("");
        assert!(off.replay.is_none());
        assert!(off.replay_error.is_none());
        assert!(!off.hooks.tick, "tick stays off unless asked for or needed by replay=");

        let on = parse_config("replay=C:/replays/session.rewind");
        let spec = on.replay.expect("replay spec");
        assert_eq!(spec.path, PathBuf::from("C:/replays/session.rewind"));
        assert!(on.hooks.tick, "replay= arms the tick hook automatically");
        assert!(on.hooks.payload_in && on.hooks.payload_out, "default hooks stay on");

        // The JVM splits agent options on ',': limit= / snapshot= arrive separately and are
        // re-joined with the replay path.
        let merged = parse_config("replay=C:/r/s.mcpr,limit=50,snapshot=10");
        let spec = merged.replay.expect("merged spec");
        assert_eq!(spec.limit, 50);
        assert_eq!(spec.snapshot_interval_ms, 10_000);

        let bad = parse_config("replay=session.mp4");
        assert!(bad.replay.is_none());
        assert!(bad.replay_error.is_some(), "a bad value is reported, never guessed");
    }

    #[test]
    fn replay_join_leave_trigger() {
        // First world load starts one recording.
        assert_eq!(
            replay_action(false, world_presence(true, true)),
            ReplayAction::Start
        );
        // Re-fires while recording (dimension change, repeated REGISTER) do not restart.
        assert_eq!(
            replay_action(true, world_presence(true, true)),
            ReplayAction::None
        );
        // A world object without a player is a transition, not a leave.
        assert_eq!(
            replay_action(true, world_presence(true, false)),
            ReplayAction::None
        );
        assert_eq!(
            replay_action(false, world_presence(true, false)),
            ReplayAction::None
        );
        // Disconnect stops exactly once.
        assert_eq!(
            replay_action(true, world_presence(false, false)),
            ReplayAction::Stop
        );
        assert_eq!(
            replay_action(false, world_presence(false, false)),
            ReplayAction::None
        );
    }

    // -- whole-packet replay capture -----------------------------------------
    //
    // Headless limits: the JNI half (`packet_id`, `packet_connection_state_id`,
    // `serialize_packet`, `on_packet_in`) needs a live 1.8.9 JVM with the agent attached,
    // so it has no unit test here; the recorder half it feeds is covered by
    // `replay_recording`'s mock clock/sink tests. The pure constants are pinned below.

    #[test]
    fn packet_capture_target_and_direction_fields_are_pinned() {
        // `ek.a(ChannelHandlerContext, ff)` is an instance method: this = 0, ctx = 1,
        // packet = 2.
        assert_eq!(PACKET_IN_METHOD.to_bytes(), b"a");
        assert_eq!(
            PACKET_IN_SIGNATURE.to_bytes(),
            b"(Lio/netty/channel/ChannelHandlerContext;Lff;)V"
        );
        assert_eq!(PACKET_IN_SLOT, 2);
        // fg = EnumPacketDirection: a = SERVERBOUND (encoder), b = CLIENTBOUND (decoder).
        assert_eq!(packet_direction_field(Direction::Inbound).to_bytes(), b"b");
        assert_eq!(packet_direction_field(Direction::Outbound).to_bytes(), b"a");
    }

    #[test]
    fn apollo_options() {
        let cfg = parse_config("apollo=C:/tmp/apollo.json");
        assert_eq!(cfg.apollo, Some(PathBuf::from("C:/tmp/apollo.json")));
        assert!(cfg.apollo_register, "REGISTER lunar:apollo is on by default");
        assert_eq!(parse_config("register=off").apollo_register, false);
        assert_eq!(parse_config("register=0").apollo_register, false);
        assert_eq!(parse_config("register=true").apollo_register, true);
        assert_eq!(parse_config("apollo=").apollo, None);
        assert_eq!(parse_config("").apollo, None);
        assert_eq!(
            parse_config("apollo-state=C:/tmp/apollo-state.json").apollo_state,
            Some(PathBuf::from("C:/tmp/apollo-state.json"))
        );
        assert_eq!(parse_config("apollo-state=").apollo_state, None);
        assert_eq!(parse_config("").apollo_state, None, "module snapshot is off by default");
    }

    #[test]
    fn apply_apollo_ext_feeds_waypoints_and_modules() {
        let agent = OjbsAgent::default();
        let waypoint = apollo::ApolloAnyMessage::Waypoint(apollo::ApolloMessage::Display(
            apollo::DisplayWaypoint {
                name: "Rally".into(),
                ..Default::default()
            },
        ));
        agent.apply_apollo_ext(&waypoint);
        assert_eq!(agent.apollo_waypoints.lock().unwrap().len(), 1);

        let beam = apollo::ApolloAnyMessage::Beam(apollo::BeamMessage::Display(
            apollo::DisplayBeaconBeam {
                id: "spawn".into(),
                ..Default::default()
            },
        ));
        agent.apply_apollo_ext(&beam);
        assert_eq!(agent.apollo_modules.beams().len(), 1);
        assert!(
            agent.apollo_state_sink.lock().unwrap().is_none(),
            "no writer is spawned without apollo-state="
        );
    }

    #[test]
    fn apollo_state_option_persists_module_snapshot() {
        let dir =
            std::env::temp_dir().join(format!("ojbs-agent-apollo-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("apollo-state.json");
        let agent = OjbsAgent::default();
        agent
            .config
            .set(parse_config(&format!("apollo-state={}", path.display())))
            .unwrap();
        agent.apply_apollo_ext(&apollo::ApolloAnyMessage::Beam(
            apollo::BeamMessage::Display(apollo::DisplayBeaconBeam {
                id: "spawn".into(),
                ..Default::default()
            }),
        ));
        agent.flush_apollo_state();
        let snapshot = ApolloModuleSnapshot::load(&path).expect("snapshot written on flush");
        assert_eq!(snapshot.beams.len(), 1);
        assert_eq!(snapshot.beams[0].id, "spawn");
        assert!(snapshot.updated_ms > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bounded_type_name_truncates_on_char_boundary() {
        assert_eq!(bounded_type_name("short.Type"), "short.Type");
        let long = format!("a.{}", "é".repeat(MAX_UNSUPPORTED_TYPE_NAME));
        let cut = bounded_type_name(&long);
        assert!(cut.len() <= MAX_UNSUPPORTED_TYPE_NAME);
        assert!(cut.is_char_boundary(cut.len()));
        assert!(!cut.is_empty());
    }

    #[test]
    fn unsupported_apollo_types_log_once_and_stay_bounded() {
        let agent = OjbsAgent::default();
        assert!(agent.should_log_unsupported("a.B"));
        assert!(!agent.should_log_unsupported("a.B"), "same type logs once");
        assert!(agent.should_log_unsupported("c.D"));
        for i in 0..MAX_LOGGED_UNSUPPORTED_TYPES {
            agent.should_log_unsupported(&format!("filler.{i}"));
        }
        assert!(
            !agent.should_log_unsupported("overflow.Type"),
            "bounded set stops growing"
        );
        assert_eq!(
            agent.apollo_unsupported.lock().unwrap().len(),
            MAX_LOGGED_UNSUPPORTED_TYPES
        );
    }

    #[test]
    fn hook_state_lookup_uses_method_address() {
        let mut state = HookState::default();
        state.breakpoints.insert(0x1000, HookKind::Chat);
        assert_eq!(state.lookup(0x1000), Some(HookKind::Chat));
        assert_eq!(state.lookup(0x2000), None);
    }

    #[test]
    fn waypoint_options_and_short_name() {
        let cfg = parse_config(
            "waypoints=C:/tmp/wp.json,server=mp:astralmc.cc,world=world_nether,dimension=-1,hooks=chat",
        );
        assert_eq!(cfg.waypoints, Some(PathBuf::from("C:/tmp/wp.json")));
        assert_eq!(cfg.server, "mp:astralmc.cc");
        assert_eq!(cfg.world, "world_nether");
        assert_eq!(cfg.dimension, -1);
        assert_eq!(
            parse_config("hooks=chat").waypoints, None,
            "persistence stays off unless waypoints= is passed"
        );
        assert_eq!(short_name("  [F] Rally  "), "[F] Rally");
        let long = "é".repeat(40);
        let cut = short_name(&long);
        assert!(cut.len() <= 64 && cut.is_char_boundary(cut.len()));
        assert_eq!(short_name("plain"), "plain");
    }

    #[test]
    fn cosmetics_options_parse_and_arm_tick() {
        let off = parse_config("");
        assert!(!off.cosmetics);
        assert_eq!(off.appearance, None);
        assert_eq!(off.appearance_cache, None);
        assert!(!off.hooks.tick, "cosmetics is off by default and touches nothing");

        for value in ["on", "true", "1", "yes", "enable", "enabled", "ON"] {
            let cfg = parse_config(&format!("cosmetics={value}"));
            assert!(cfg.cosmetics, "cosmetics={value} enables refresh");
            assert!(cfg.hooks.tick, "cosmetics=on arms the tick hook automatically");
        }
        for value in ["off", "false", "0", "no", "none", ""] {
            let cfg = parse_config(&format!("cosmetics={value}"));
            assert!(!cfg.cosmetics, "cosmetics={value} stays off");
            assert!(!cfg.hooks.tick);
        }

        let cfg = parse_config(
            "cosmetics=on,appearance=C:/tmp/resolved.json,appearance-cache=C:/tmp/cache.json,hooks=none",
        );
        assert!(cfg.cosmetics);
        assert!(cfg.hooks.tick && !cfg.hooks.chat && !cfg.hooks.payload_in);
        assert_eq!(cfg.appearance, Some(PathBuf::from("C:/tmp/resolved.json")));
        assert_eq!(cfg.appearance_cache, Some(PathBuf::from("C:/tmp/cache.json")));

        let empty = parse_config("cosmetics=on,appearance=,appearance-cache=");
        assert_eq!(empty.appearance, None);
        assert_eq!(empty.appearance_cache, None);
    }

    #[test]
    fn resolve_cosmetics_fills_defaults_or_disables() {
        let appdata_cache = Some(PathBuf::from("C:/AppData/ojbs/appearance-cache.json"));
        let appdata_snapshot = Some(PathBuf::from("C:/AppData/ojbs/appearance-resolved.json"));

        // Defaults from APPDATA when explicit paths are absent.
        let mut cfg = parse_config("cosmetics=on");
        assert_eq!(
            cfg.resolve_cosmetics(appdata_cache.clone(), appdata_snapshot.clone()),
            None
        );
        assert!(cfg.cosmetics);
        assert_eq!(cfg.appearance_cache, appdata_cache);
        assert_eq!(cfg.appearance, appdata_snapshot);

        // Explicit paths win over defaults and survive missing APPDATA.
        let mut cfg = parse_config(
            "cosmetics=on,appearance=C:/x/res.json,appearance-cache=C:/x/cache.json",
        );
        assert_eq!(cfg.resolve_cosmetics(None, None), None);
        assert!(cfg.cosmetics);
        assert_eq!(cfg.appearance, Some(PathBuf::from("C:/x/res.json")));
        assert_eq!(cfg.appearance_cache, Some(PathBuf::from("C:/x/cache.json")));

        // Missing APPDATA with a partial explicit path disables cosmetics with one message.
        let mut cfg = parse_config("cosmetics=on,appearance=C:/x/res.json");
        let warning = cfg.resolve_cosmetics(None, None);
        assert!(warning.is_some());
        assert!(!cfg.cosmetics, "missing cache path disables refresh");
        assert_eq!(cfg.appearance_cache, None);

        // cosmetics=off is left alone even when defaults exist.
        let mut cfg = parse_config("");
        assert_eq!(
            cfg.resolve_cosmetics(appdata_cache, appdata_snapshot),
            None
        );
        assert!(!cfg.cosmetics);
        assert_eq!(cfg.appearance, None);
        assert_eq!(cfg.appearance_cache, None);
    }

    #[test]
    fn uuid_collection_helper_dedupes_normalized_and_caps() {
        let mut out = Vec::new();
        assert!(push_unique_uuid(&mut out, "3a870b6c-7b93-40e7-acb4-26f566360637".into(), 3));
        assert!(!push_unique_uuid(&mut out, "3a870b6c-7b93-40e7-acb4-26f566360637".into(), 3));
        assert!(push_unique_uuid(&mut out, "00000000-0000-0000-0000-000000000000".into(), 3));
        assert!(push_unique_uuid(&mut out, "11111111-1111-1111-1111-111111111111".into(), 3));
        assert!(!push_unique_uuid(&mut out, "22222222-2222-2222-2222-222222222222".into(), 3));
        assert_eq!(out.len(), 3);
        assert_eq!(normalize_uuid("3A870B6C7B9340E7ACB426F566360637").as_deref(), Some(out[0].as_str()));
    }

    #[test]
    fn publish_display_derives_worker_strings_and_keeps_revision_stable() {
        let dir = std::env::temp_dir().join(format!("ojbs-agent-display-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cache_path = dir.join("appearance-cache.json");
        let snapshot_path = dir.join("appearance-resolved.json");

        let self_uuid = "11111111-1111-1111-1111-111111111111";
        let mut cache = ojbs_core::cosmetics::AppearanceCache::default();
        cache.insert(
            self_uuid,
            Some(ojbs_core::cosmetics::CosmeticsUser {
                uuid: self_uuid.into(),
                username: "SelfPlayer".into(),
                cosmetics: vec![ojbs_core::cosmetics::EquippedCosmeticRef {
                    id: 10022,
                    name: "Viper Timberline".into(),
                    category: "cloak".into(),
                    image_url: String::new(),
                }],
                ..Default::default()
            }),
            1_000,
        );
        cache.save(&cache_path).unwrap();

        let refresher =
            ojbs_cosmetics::AppearanceRefresher::load(cache_path, snapshot_path, None);
        let shared = Mutex::new(AppearanceDisplayState {
            self_uuid: Some(self_uuid.into()),
            display: Default::default(),
        });
        let scenes = Mutex::new(RenderSceneState::default());
        let mut cache = TextureCache::default();
        let mut models = ModelCache::default();
        publish_display(&shared, &scenes, &mut cache, &mut models, &refresher, None, 2_000, 0.0);
        {
            let state = shared.lock().unwrap();
            assert_eq!(state.display.revision, 1);
            assert_eq!(state.display.hud_line, "Cosmetics: Viper Timberline");
            assert_eq!(
                state.display.panel_text,
                "SelfPlayer (you) - 1 equipped\n  #10022 Viper Timberline [cloak] unknown asset=missing"
            );
        }
        // Republishing identical state keeps the revision stable (no redundant JNI push).
        publish_display(&shared, &scenes, &mut cache, &mut models, &refresher, None, 2_100, 0.1);
        assert_eq!(shared.lock().unwrap().display.revision, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // -- Locker preview bridge ----------------------------------------------

    fn preview_catalog() -> ojbs_core::cosmetics::CosmeticCatalog {
        use ojbs_core::cosmetics::{CosmeticCatalog, CosmeticCatalogEntry};
        CosmeticCatalog::from_entries(vec![
            CosmeticCatalogEntry {
                id: 1,
                resource: "lunar:cosmetics/cloaks/a.webp".into(),
                category: "cloak".into(),
                ..Default::default()
            },
            CosmeticCatalogEntry {
                id: 2,
                resource: "lunar:cosmetics/models/gek/hats/b.gek.json".into(),
                category: "hat".into(),
                geckolib_cosmetic: true,
                ..Default::default()
            },
        ])
    }

    #[test]
    fn preview_asset_table_fills_once_from_the_catalogue() {
        let mut table = PreviewAssetTable::default();
        table.fill_from_catalog(&preview_catalog());
        assert_eq!(table.len(), 2);
        assert_eq!(table.get(1).unwrap().category, "cloak");
        assert!(!table.get(1).unwrap().geckolib);
        assert!(table.get(2).unwrap().geckolib);
        assert!(table.get(99).is_none());
        // A later refresh never replaces the mirrored table.
        table.fill_from_catalog(&ojbs_core::cosmetics::CosmeticCatalog::from_entries(vec![]));
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn preview_asset_resolves_flat_image_and_caches_the_result() {
        use ojbs_render::model_parts::BodyPart;
        use ojbs_render::preview::{FlatKind, PreviewSource};

        let dir = std::env::temp_dir().join(format!("ojbs-agent-preview-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cloak = dir
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("cosmetics")
            .join("cloaks");
        std::fs::create_dir_all(&cloak).unwrap();
        std::fs::write(cloak.join("a.webp"), b"not decoded here").unwrap();

        let mut table = PreviewAssetTable::default();
        table.entries.insert(
            7,
            PreviewAssetRef {
                resource: "lunar:cosmetics/cloaks/a.webp".into(),
                category: "cloak".into(),
                geckolib: false,
            },
        );
        let mut state = PreviewState::default();
        let asset = state.asset_for(7, &table, Some(&dir)).expect("flat asset resolves");
        match asset.source {
            PreviewSource::Flat(flat) => {
                assert_eq!(flat.kind, FlatKind::Cloak);
                assert_eq!(flat.part, BodyPart::Body);
            }
            other => panic!("expected a flat source, got {other:?}"),
        }
        assert!(state.assets.contains_key(&7), "asset cached by id");
        // A missing id caches the negative result too (no repeated filesystem work).
        assert!(state.asset_for(8, &table, Some(&dir)).is_none());
        assert!(state.assets.contains_key(&8));
        // No Lunar root: a fresh state resolves nothing and does not panic.
        let mut rootless = PreviewState::default();
        assert!(rootless.asset_for(7, &table, None).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_request_builds_bounded_rows_through_the_bridge() {
        let dir = std::env::temp_dir().join(format!("ojbs-agent-preview-rows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cloak = dir
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("cosmetics")
            .join("cloaks");
        std::fs::create_dir_all(&cloak).unwrap();
        std::fs::write(cloak.join("a.webp"), b"not decoded here").unwrap();

        let mut table = PreviewAssetTable::default();
        table.entries.insert(
            7,
            PreviewAssetRef {
                resource: "lunar:cosmetics/cloaks/a.webp".into(),
                category: "cloak".into(),
                geckolib: false,
            },
        );
        let mut state = PreviewState::default();
        let request =
            render::parse_preview_request("preview|request|7|CLOAK|30|-10|1.5").expect("request");
        let rows = build_preview_rows(&mut state, &table, Some(&dir), &request);
        assert_eq!(rows.len(), 1, "one cloak quad");
        assert_eq!(rows[0].split('|').count(), 25);
        assert!(rows[0].starts_with("p|0|body|flat|"));

        // Unknown cosmetic: empty rows (the Java pane keeps its 2D fallback).
        let missing =
            render::parse_preview_request("preview|request|99|DUMMY|0|0|1").expect("request");
        assert!(build_preview_rows(&mut state, &table, Some(&dir), &missing).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
