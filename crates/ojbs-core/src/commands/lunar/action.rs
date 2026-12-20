//! Typed actions and the handler stubs that produce them.
//!
//! A handler does no I/O: it reads the [`Invocation`] and returns what the client should
//! do, so the agent renders chat, opens a route, sends a server command or runs a debug
//! path from one match on [`LunarAction`]. The SkyBlock chat-command pack is data-driven
//! and returns its own [`SkyblockAction`] template.

use super::model::{ArgKind, ArgValue, Invocation};

/// What a debug FPS-data command asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FpsDataAction {
    /// Collect and upload a profile (`local` keeps it on disk).
    Query { local: bool },
    /// Start a constant collection window.
    StartConstant,
    /// Start a rolling window of `length` samples.
    StartRolling { length: u32 },
    /// Stop and save/upload (`local` keeps it on disk).
    Stop { local: bool },
}

/// What an item-model command asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemModelAction {
    /// Drop the held item's override.
    Remove,
    /// Keep the Hypixel model.
    Whitelist,
    /// Set the model of the held item.
    Set(String),
}

/// The typed result of one client command.
#[derive(Debug, Clone, PartialEq)]
pub enum LunarAction {
    /// Forward a line to the server as a chat command.
    SendChat(String),
    /// Send the player's coordinates to a channel; `None` is the bare prefix.
    SendCoords { mode: Option<&'static str> },
    /// Run a route subcommand with its free-form tail.
    Route {
        subcommand: &'static str,
        tail: String,
    },
    /// Open the profile viewer for a player.
    OpenProfile { name: String },
    /// Look up tier data for a player, or the local player when absent.
    LookupTiers { username: Option<String> },
    /// Inject fake chat lines into the chat-tab classifier.
    SimulateTabs { kind: &'static str, count: u32 },
    /// FPS performance-data collection.
    FpsData(FpsDataAction),
    /// Heap dump request.
    HeapDump { all: bool },
    /// Benchmark one optimization by name.
    TestOptimization { name: String },
    /// FPS benchmark; `categories` is the per-category variant.
    TestFps { categories: bool },
    /// Disconnect-profile debug action.
    DisconnectProfile,
    /// Item-model override action.
    ItemModel(ItemModelAction),
    /// Dungeon waypoint maintenance.
    DungeonWaypoints { delete_all: bool },
    /// Blacklist a player from creating temporary chat waypoints.
    BlacklistChatWaypoint { username: String },
    /// Parser smoke test: echo the bound value with its kind.
    EchoParsed { kind: ArgKind, value: ArgValue },
    /// A legacy `EventCommand` handler, carrying its root and raw tail.
    Legacy {
        root: &'static str,
        tail: String,
    },
    /// The command matched but its effect is not ported yet.
    Unwired,
    /// Print a command's usage.
    Usage { command: &'static str },
}

/// The typed result of one SkyBlock chat command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkyblockAction {
    /// Forward the template to the server, filling `{player}` / `{sender}`.
    SendChat(&'static str),
    /// Print the sender's coordinates.
    Coordinates,
    /// Print a fixed line.
    Print(&'static str),
    /// Print a random coin side.
    CoinFlip,
    /// Print a random Magic 8 Ball answer.
    EightBall,
    /// Roll `1..=sides` (default 6).
    Dice,
    /// Print the local frame rate.
    Fps,
    /// Print the local ping.
    Ping,
    /// Queue a dungeon or Kuudra instance; `None` on the bare command.
    QueueInstance(Option<&'static str>),
    /// Print the local date and time.
    Time,
    /// Print the server ticks per second.
    Tps,
}

/// `/warp [destination]`
pub fn handle_warp(inv: &Invocation) -> LunarAction {
    match inv.string("destination") {
        Some(destination) => LunarAction::SendChat(format!("/warp {destination}")),
        None => LunarAction::SendChat("/warp".to_string()),
    }
}

/// `/sendcoords [all|party|guild|officer|coop]`
pub fn handle_sendcoords(inv: &Invocation) -> LunarAction {
    let mode = match inv.arg("mode").map(|arg| &arg.value) {
        Some(ArgValue::Enum(value)) => Some(*value),
        _ => None,
    };
    LunarAction::SendCoords { mode }
}

/// `/route <subcommand> [args]`
pub fn handle_route(inv: &Invocation) -> LunarAction {
    LunarAction::Route {
        subcommand: inv.path.last().copied().unwrap_or("help"),
        tail: inv.string("args").unwrap_or("").to_string(),
    }
}

/// `/pv <name>` and `/lcpv <name>`
pub fn handle_profile(inv: &Invocation) -> LunarAction {
    LunarAction::OpenProfile {
        name: inv.string("name").unwrap_or("").to_string(),
    }
}

/// `/lctiers [username]`
pub fn handle_tiers(inv: &Invocation) -> LunarAction {
    LunarAction::LookupTiers {
        username: inv.string("username").map(str::to_string),
    }
}

/// `/tabsim <type> [count]`
pub fn handle_tabsim(inv: &Invocation) -> LunarAction {
    let kind = match inv.arg("type").map(|arg| &arg.value) {
        Some(ArgValue::Enum(value)) => *value,
        _ => "",
    };
    LunarAction::SimulateTabs {
        kind,
        count: u32::try_from(inv.int("count").unwrap_or(1)).unwrap_or(1).max(1),
    }
}

/// `/lcfpsdata [local]`
pub fn handle_fpsdata(inv: &Invocation) -> LunarAction {
    LunarAction::FpsData(FpsDataAction::Query {
        local: inv.flag("local"),
    })
}

/// `/lcstartfpsdata [constant|rolling <length>]`
pub fn handle_start_fpsdata(inv: &Invocation) -> LunarAction {
    let action = match inv.string("mode") {
        Some("rolling") => FpsDataAction::StartRolling {
            length: u32::try_from(inv.int("length").unwrap_or(0)).unwrap_or(0),
        },
        _ => FpsDataAction::StartConstant,
    };
    LunarAction::FpsData(action)
}

/// `/lcstopfpsdata [local]`
pub fn handle_stop_fpsdata(inv: &Invocation) -> LunarAction {
    LunarAction::FpsData(FpsDataAction::Stop {
        local: inv.flag("local"),
    })
}

/// `/lcheapdump [all]`
pub fn handle_heap_dump(inv: &Invocation) -> LunarAction {
    LunarAction::HeapDump {
        all: inv.flag("all"),
    }
}

/// `/testopti <opti>`
pub fn handle_testopti(inv: &Invocation) -> LunarAction {
    LunarAction::TestOptimization {
        name: inv.string("opti").unwrap_or("").to_string(),
    }
}

/// `/testfps`
pub fn handle_testfps(_inv: &Invocation) -> LunarAction {
    LunarAction::TestFps { categories: false }
}

/// `/testfpscategories`
pub fn handle_testfpscategories(_inv: &Invocation) -> LunarAction {
    LunarAction::TestFps { categories: true }
}

/// `/disconnectprofile`
pub fn handle_disconnectprofile(_inv: &Invocation) -> LunarAction {
    LunarAction::DisconnectProfile
}

/// `/lcitem [remove|whitelist|<item>]`
pub fn handle_lcitem(inv: &Invocation) -> LunarAction {
    let action = match inv.string("item") {
        Some("remove") => ItemModelAction::Remove,
        Some("whitelist") => ItemModelAction::Whitelist,
        Some(item) => ItemModelAction::Set(item.to_string()),
        None => return LunarAction::Usage { command: "lcitem" },
    };
    LunarAction::ItemModel(action)
}

/// `/lcdwp [deleteall]`
pub fn handle_lcdwp(inv: &Invocation) -> LunarAction {
    LunarAction::DungeonWaypoints {
        delete_all: inv.flag("deleteall"),
    }
}

/// `/chatwaypointblacklist <username>`
pub fn handle_chatwaypointblacklist(inv: &Invocation) -> LunarAction {
    LunarAction::BlacklistChatWaypoint {
        username: inv.string("username").unwrap_or("").to_string(),
    }
}

/// `/testcmd word|greedy|username|int|double|time <v>`
pub fn handle_testcmd(inv: &Invocation) -> LunarAction {
    match inv.arg("value") {
        Some(arg) => LunarAction::EchoParsed {
            kind: arg.kind,
            value: arg.value.clone(),
        },
        None => LunarAction::Unwired,
    }
}

/// Every legacy `EventCommand` root: report the root and its joined tail.
pub fn handle_legacy(inv: &Invocation) -> LunarAction {
    LunarAction::Legacy {
        root: inv.command,
        tail: inv.args_text().join(" "),
    }
}
