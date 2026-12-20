//! Lunar's command inventory as data.
//!
//! Three families, matching the research doc (`research/120-lunar-client-commands-re.md`):
//! the 19 modern `ClientCommand` registrations, the legacy `EventCommand` roots, and the
//! SkyBlock bang pack. Names, argument shapes and feedback keys come from that document;
//! details it marks as not recovered are left as inert tails rather than invented.

use super::action::{
    handle_chatwaypointblacklist, handle_disconnectprofile, handle_fpsdata, handle_heap_dump,
    handle_lcdwp, handle_lcitem, handle_legacy, handle_profile, handle_route, handle_sendcoords,
    handle_start_fpsdata, handle_stop_fpsdata, handle_tabsim, handle_testcmd, handle_testfps,
    handle_testfpscategories, handle_testopti, handle_tiers, handle_warp, SkyblockAction,
};
use super::model::{
    ArgKind, ArgSpec, CommandDef, CommandOrigin, SkyblockAlias, SkyblockCommandDef, Subcommand,
};

/// Free-form tail used by route/debug subcommands whose children were not recovered.
const ARG_TAIL: ArgSpec = ArgSpec::optional("args", ArgKind::Greedy);

const SENDCOORDS_MODES: &[&str] = &["all", "party", "guild", "officer", "coop"];

/// Chat-tab classifier types observed by the `tabsim` debug command.
const TABSIM_TYPES: &[&str] = &[
    "PARTY",
    "GUILD",
    "OFFICER",
    "COOP",
    "PM",
    "VANILLA_PM",
    "SOCIAL",
    "MULTILINE_SOCIAL",
    "GUILD_LIST",
    "SYSTEM",
    "LOBBY",
    "NPC",
    "SPOOF",
    "STAFF",
];

const LOCAL: &[&str] = &["local"];
const ALL: &[&str] = &["all"];
const DELETEALL: &[&str] = &["deleteall"];
const FPS_WINDOW: &[&str] = &["constant", "rolling"];
const LCITEM_WORDS: &[&str] = &["remove", "whitelist"];
const WATER_ACTIONS: &[&str] = &["start", "stop", "help"];

/// FPS-debug feedback keys shared by the four performance commands.
const FPS_FEEDBACK: &[&str] = &[
    "heapDumping",
    "heapDumpSaved",
    "heapDumpFailed",
    "heapDumpInProgress",
    "invalidRollingLength",
    "collectingConstant",
    "collectingRolling",
    "collectingTimed",
    "alreadyCollecting",
    "notAuthenticated",
    "uploading",
    "uploaded",
    "uploadFailed",
    "savedLocally",
];

// --- modern commands -------------------------------------------------------------------

const WARP: CommandDef = CommandDef::new(
    "warp",
    CommandOrigin::Modern,
    "Sends /warp or /warp <destination> to the server.",
    "/warp [destination]",
    handle_warp,
)
.with_args(&[ArgSpec::optional("destination", ArgKind::String)]);

const SENDCOORDS: CommandDef = CommandDef::new(
    "sendcoords",
    CommandOrigin::Modern,
    "Sends your coordinates to a chat channel.",
    "/sendcoords [all|party|guild|officer|coop]",
    handle_sendcoords,
)
.with_args(&[ArgSpec::optional_choice("mode", SENDCOORDS_MODES)]);

const ROUTE_SUBCOMMANDS: &[Subcommand] = &[
    Subcommand::new("help", "show route help").with_args(&[ARG_TAIL]),
    Subcommand::new("save", "save the active route").with_args(&[ARG_TAIL]),
    Subcommand::new("start", "start a route").with_args(&[ARG_TAIL]),
    Subcommand::new("clone", "clone a route").with_args(&[ARG_TAIL]),
    Subcommand::new("cancel", "cancel the active route").with_args(&[ARG_TAIL]),
    Subcommand::new("reset", "reset the active route").with_args(&[ARG_TAIL]),
    Subcommand::new("info", "show route info").with_args(&[ARG_TAIL]),
    Subcommand::new("show", "show a route").with_args(&[ARG_TAIL]),
    Subcommand::new("delete", "delete a route").with_args(&[ARG_TAIL]),
    Subcommand::new("select", "select a route").with_args(&[ARG_TAIL]),
    Subcommand::new("deselect", "deselect the active route").with_args(&[ARG_TAIL]),
    Subcommand::new("section", "section commands").with_args(&[ARG_TAIL]),
    Subcommand::new("list", "list routes").with_args(&[ARG_TAIL]),
    // meta/sectionmeta/whitelist/blacklist are nested groups in Lunar; their children
    // were not recovered, so each accepts an inert free-form tail.
    Subcommand::new("meta", "route metadata").with_args(&[ARG_TAIL]),
    Subcommand::new("sectionmeta", "section metadata").with_args(&[ARG_TAIL]),
    Subcommand::new("whitelist", "route whitelist").with_args(&[ARG_TAIL]),
    Subcommand::new("blacklist", "route blacklist").with_args(&[ARG_TAIL]),
];

const ROUTE: CommandDef = CommandDef::new(
    "route",
    CommandOrigin::Modern,
    "Manages dungeon routes.",
    "/route <subcommand> [args]",
    handle_route,
)
.with_subcommands(ROUTE_SUBCOMMANDS)
.with_feedback(&[
    "help",
    "failedNoRouteActive",
    "failedUnknownMetaValue",
    "failedToRunUsageRouteMetaHidden",
]);

const PV: CommandDef = CommandDef::new(
    "pv",
    CommandOrigin::Modern,
    "Opens the SkyBlock profile viewer (Lunar alias disabled).",
    "/pv <name>",
    handle_profile,
)
.with_args(&[ArgSpec::required("name", ArgKind::Player)]);

const LCPV: CommandDef = CommandDef::new(
    "lcpv",
    CommandOrigin::Modern,
    "Opens the SkyBlock profile viewer (Lunar alias enabled).",
    "/lcpv <name>",
    handle_profile,
)
.with_args(&[ArgSpec::required("name", ArgKind::Player)]);

const LCTIERS: CommandDef = CommandDef::new(
    "lctiers",
    CommandOrigin::Modern,
    "Shows a player's tier-tagger tiers.",
    "/lctiers [username]",
    handle_tiers,
)
.with_args(&[ArgSpec::optional("username", ArgKind::Player)])
.with_feedback(&[
    "[TierTagger] {name}'s tiers ({provider}):",
    "Overall: #{pos} ({points}) {tier}",
    "[TierTagger] Failed to look up {name}.",
    "[TierTagger] Couldn't find player {name}.",
]);

const TABSIM: CommandDef = CommandDef::new(
    "tabsim",
    CommandOrigin::Modern,
    "Injects fake chat lines into the chat-tab classifier.",
    "/tabsim <type> [count]",
    handle_tabsim,
)
.with_args(&[
    ArgSpec::choice("type", TABSIM_TYPES),
    ArgSpec::optional("count", ArgKind::Int),
]);

const LCFPSDATA: CommandDef = CommandDef::new(
    "lcfpsdata",
    CommandOrigin::Modern,
    "Collects and uploads an FPS performance profile.",
    "/lcfpsdata [local]",
    handle_fpsdata,
)
.with_args(&[ArgSpec::optional_choice("local", LOCAL)])
.with_feedback(FPS_FEEDBACK);

const LCSTARTFPSDATA: CommandDef = CommandDef::new(
    "lcstartfpsdata",
    CommandOrigin::Modern,
    "Starts an FPS performance collection window.",
    "/lcstartfpsdata [constant|rolling <length>]",
    handle_start_fpsdata,
)
.with_args(&[
    ArgSpec::optional_choice("mode", FPS_WINDOW),
    ArgSpec::optional("length", ArgKind::Int),
])
.with_feedback(FPS_FEEDBACK);

const LCSTOPFPSDATA: CommandDef = CommandDef::new(
    "lcstopfpsdata",
    CommandOrigin::Modern,
    "Stops the FPS performance collection and saves it.",
    "/lcstopfpsdata [local]",
    handle_stop_fpsdata,
)
.with_args(&[ArgSpec::optional_choice("local", LOCAL)])
.with_feedback(FPS_FEEDBACK);

const LCHEAPDUMP: CommandDef = CommandDef::new(
    "lcheapdump",
    CommandOrigin::Modern,
    "Requests a heap dump.",
    "/lcheapdump [all]",
    handle_heap_dump,
)
.with_args(&[ArgSpec::optional_choice("all", ALL)])
.with_feedback(FPS_FEEDBACK);

const TESTOPTI: CommandDef = CommandDef::new(
    "testopti",
    CommandOrigin::Modern,
    "Benchmarks one optimization.",
    "/testopti <opti>",
    handle_testopti,
)
// Optimization names were not recovered (INERT): the argument parses as free text.
.with_args(&[ArgSpec::required("opti", ArgKind::String)])
.with_feedback(&[
    "Testing {name}... (this will take ~20 seconds)",
    "Unknown optimization {name}",
    "Test failed for unknown reason!",
]);

const TESTFPS: CommandDef = CommandDef::new(
    "testfps",
    CommandOrigin::Modern,
    "Runs the FPS benchmark.",
    "/testfps",
    handle_testfps,
)
.with_feedback(&[
    "Testing fps... (this will take ~20 seconds)",
    "Fps test finished, ~{n} fps",
]);

const TESTFPSCATEGORIES: CommandDef = CommandDef::new(
    "testfpscategories",
    CommandOrigin::Modern,
    "Runs the per-category FPS benchmark.",
    "/testfpscategories",
    handle_testfpscategories,
)
.with_feedback(&[
    "Testing fps... (this will take ~20 seconds)",
    "Fps test finished, ~{n} fps",
]);

const DISCONNECTPROFILE: CommandDef = CommandDef::new(
    "disconnectprofile",
    CommandOrigin::Modern,
    "Disconnects the profiler (MC version 7 and newer only).",
    "/disconnectprofile",
    handle_disconnectprofile,
)
.with_feedback(&["profileDisconnectSuccess", "profileDisconnectUnavailable"]);

const LCITEM: CommandDef = CommandDef::new(
    "lcitem",
    CommandOrigin::Modern,
    "Overrides the model of the held SkyBlock item.",
    "/lcitem [remove|whitelist|<item>]",
    handle_lcitem,
)
.with_args(&[ArgSpec::optional("item", ArgKind::String).suggesting(LCITEM_WORDS)])
.with_feedback(&[
    "usage",
    "holdToOverride",
    "overrideSet",
    "saveFailed",
    "unknownItem",
    "holdToWhitelist",
    "whitelisted",
    "whitelistRemoved",
    "holdToRemove",
    "overrideRemoved",
    "noOverride",
    "invalidOverride",
    "unknownItemOnVersion",
    "invalidSkyBlockId",
]);

const LCDWP: CommandDef = CommandDef::new(
    "lcdwp",
    CommandOrigin::Modern,
    "Manages saved dungeon waypoints.",
    "/lcdwp [deleteall]",
    handle_lcdwp,
)
.with_args(&[ArgSpec::optional_choice("deleteall", DELETEALL)])
.with_feedback(&[
    "usage",
    "nothingToDelete",
    "deletedAll",
    "clearedDungeonWaypoints",
]);

const CHATWAYPOINTBLACKLIST: CommandDef = CommandDef::new(
    "chatwaypointblacklist",
    CommandOrigin::Modern,
    "Stops a player from creating temporary chat waypoints.",
    "/chatwaypointblacklist <username>",
    handle_chatwaypointblacklist,
)
.with_args(&[ArgSpec::required("username", ArgKind::Player)])
.with_feedback(&[
    "chatWaypointBlacklistInvalidUsage",
    "chatWaypointBlacklistAdded",
]);

const TESTCMD_SUBCOMMANDS: &[Subcommand] = &[
    Subcommand::new("word", "parse a word")
        .with_args(&[ArgSpec::required("value", ArgKind::String)]),
    Subcommand::new("greedy", "parse the rest of the line")
        .with_args(&[ArgSpec::required("value", ArgKind::Greedy)]),
    Subcommand::new("username", "parse a player name")
        .with_args(&[ArgSpec::required("value", ArgKind::Player)]),
    Subcommand::new("int", "parse an integer")
        .with_args(&[ArgSpec::required("value", ArgKind::Int)]),
    Subcommand::new("double", "parse a double")
        .with_args(&[ArgSpec::required("value", ArgKind::Double)]),
    Subcommand::new("time", "parse a duration")
        .with_args(&[ArgSpec::required("value", ArgKind::Duration)]),
];

const TESTCMD: CommandDef = CommandDef::new(
    "testcmd",
    CommandOrigin::Modern,
    "Parser smoke test: prints the parsed argument.",
    "/testcmd <word|greedy|username|int|double|time> <value>",
    handle_testcmd,
)
.with_subcommands(TESTCMD_SUBCOMMANDS)
.with_feedback(&["word:", "greedy:", "username:", "int:", "double:", "time:"]);

// --- legacy EventCommand roots ----------------------------------------------------------

const LC_WAYPOINT_CHAT: CommandDef = CommandDef::new(
    "lc_waypoint_chat",
    CommandOrigin::Legacy,
    "Creates a waypoint from a clicked chat coordinate.",
    "/lc_waypoint_chat [x] [y] [z]",
    handle_legacy,
)
.with_args(&[
    ArgSpec::optional("x", ArgKind::Int),
    ArgSpec::optional("y", ArgKind::Int),
    ArgSpec::optional("z", ArgKind::Int),
]);

/// The four screenshot upload roots share one shape: `<file> [uuid]`.
const UPLOAD_ARGS: &[ArgSpec] = &[
    ArgSpec::required("file", ArgKind::String),
    ArgSpec::optional("uuid", ArgKind::String),
];

const fn upload_command(
    name: &'static str,
    summary: &'static str,
    usage: &'static str,
) -> CommandDef {
    CommandDef::new(name, CommandOrigin::Legacy, summary, usage, handle_legacy)
        .with_args(UPLOAD_ARGS)
}

const LC_UPLOAD_SCREENSHOT: CommandDef = upload_command(
    "lc_upload_screenshot",
    "Opens the screenshot upload UI.",
    "/lc_upload_screenshot <file> [uuid]",
);
const LC_UPLOAD_SCREENSHOT_TWEET: CommandDef = upload_command(
    "lc_upload_screenshot_tweet",
    "Uploads a screenshot with the tweet flag.",
    "/lc_upload_screenshot_tweet <file> [uuid]",
);
const LC_UPLOAD_SCREENSHOT_COPY: CommandDef = upload_command(
    "lc_upload_screenshot_copy",
    "Uploads a screenshot and copies it to the clipboard.",
    "/lc_upload_screenshot_copy <file> [uuid]",
);
const LC_UPLOAD_SCREENSHOT_DELETE: CommandDef = upload_command(
    "lc_upload_screenshot_delete",
    "Deletes a screenshot file.",
    "/lc_upload_screenshot_delete <file> [uuid]",
);

const LOCRAW: CommandDef = CommandDef::new(
    "locraw",
    CommandOrigin::Legacy,
    "Sends /locraw and parses the server location reply.",
    "/locraw",
    handle_legacy,
);

const SBDM_WATER: CommandDef = CommandDef::new(
    "sbdm-water",
    CommandOrigin::Legacy,
    "Dungeon-map water-board solution recorder.",
    "/sbdm-water <start|stop|help>",
    handle_legacy,
)
.with_args(&[ArgSpec::choice("action", WATER_ACTIONS)]);

const SBDM_GRAPH_SUBCOMMANDS: &[Subcommand] = &[
    Subcommand::new("add", "add a path or typed node").with_args(&[ARG_TAIL]),
    Subcommand::new("connect", "connect two nodes").with_args(&[ARG_TAIL]),
    Subcommand::new("disconnect", "disconnect two nodes").with_args(&[ARG_TAIL]),
    Subcommand::new("remove", "remove a node").with_args(&[ARG_TAIL]),
    Subcommand::new("build", "build the graph").with_args(&[ARG_TAIL]),
    Subcommand::new("load", "load a graph").with_args(&[ARG_TAIL]),
    Subcommand::new("a", "set node A").with_args(&[ARG_TAIL]),
    Subcommand::new("b", "set node B").with_args(&[ARG_TAIL]),
    Subcommand::new("help", "show graph help").with_args(&[ARG_TAIL]),
];

const SBDM_GRAPH: CommandDef = CommandDef::new(
    "sbdm-graph",
    CommandOrigin::Legacy,
    "Dungeon-map graph builder.",
    "/sbdm-graph <subcommand> [args]",
    handle_legacy,
)
.with_subcommands(SBDM_GRAPH_SUBCOMMANDS);

const METAL_DETECTOR_SUBCOMMANDS: &[Subcommand] = &[
    Subcommand::new("generate", "generate a metal-detector path").with_args(&[ARG_TAIL]),
    Subcommand::new("addLookingAt", "add the looked-at block").with_args(&[ARG_TAIL]),
];

const SBDM_SUBCOMMANDS: &[Subcommand] = &[Subcommand::new(
    "metalDetector",
    "metal-detector path debugging",
)
.with_subcommands(METAL_DETECTOR_SUBCOMMANDS)];

const SBDM: CommandDef = CommandDef::new(
    "sbdm",
    CommandOrigin::Legacy,
    "Dungeon-map debug roots.",
    "/sbdm metalDetector <generate|addLookingAt> [args]",
    handle_legacy,
)
.with_subcommands(SBDM_SUBCOMMANDS);

const PUBLISH: CommandDef = CommandDef::new(
    "publish",
    CommandOrigin::Legacy,
    "Opens a LAN/hosted world.",
    "/publish",
    handle_legacy,
);

/// Every Lunar client command: 19 modern registrations then the legacy roots.
pub static CLIENT_COMMANDS: &[CommandDef] = &[
    WARP,
    SENDCOORDS,
    ROUTE,
    PV,
    LCPV,
    LCTIERS,
    TABSIM,
    LCFPSDATA,
    LCSTARTFPSDATA,
    LCSTOPFPSDATA,
    LCHEAPDUMP,
    TESTOPTI,
    TESTFPS,
    TESTFPSCATEGORIES,
    DISCONNECTPROFILE,
    LCITEM,
    LCDWP,
    CHATWAYPOINTBLACKLIST,
    TESTCMD,
    LC_WAYPOINT_CHAT,
    LC_UPLOAD_SCREENSHOT,
    LC_UPLOAD_SCREENSHOT_TWEET,
    LC_UPLOAD_SCREENSHOT_COPY,
    LC_UPLOAD_SCREENSHOT_DELETE,
    LOCRAW,
    SBDM_WATER,
    SBDM_GRAPH,
    SBDM,
    PUBLISH,
];

// --- SkyBlock bang pack -----------------------------------------------------------------

const QUEUE_INSTANCE_ALIASES: &[SkyblockAlias] = &[
    SkyblockAlias::with(
        "f1",
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_ONE")),
    ),
    SkyblockAlias::with(
        "f2",
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_TWO")),
    ),
    SkyblockAlias::with(
        "f3",
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_THREE")),
    ),
    SkyblockAlias::with(
        "f4",
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_FOUR")),
    ),
    SkyblockAlias::with(
        "f5",
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_FIVE")),
    ),
    SkyblockAlias::with(
        "f6",
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_SIX")),
    ),
    SkyblockAlias::with(
        "f7",
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_SEVEN")),
    ),
    SkyblockAlias::with(
        "m1",
        SkyblockAction::QueueInstance(Some("MASTER_CATACOMBS_FLOOR_ONE")),
    ),
    SkyblockAlias::with(
        "m2",
        SkyblockAction::QueueInstance(Some("MASTER_CATACOMBS_FLOOR_TWO")),
    ),
    SkyblockAlias::with(
        "m3",
        SkyblockAction::QueueInstance(Some("MASTER_CATACOMBS_FLOOR_THREE")),
    ),
    SkyblockAlias::with(
        "m4",
        SkyblockAction::QueueInstance(Some("MASTER_CATACOMBS_FLOOR_FOUR")),
    ),
    SkyblockAlias::with(
        "m5",
        SkyblockAction::QueueInstance(Some("MASTER_CATACOMBS_FLOOR_FIVE")),
    ),
    SkyblockAlias::with(
        "m6",
        SkyblockAction::QueueInstance(Some("MASTER_CATACOMBS_FLOOR_SIX")),
    ),
    SkyblockAlias::with(
        "m7",
        SkyblockAction::QueueInstance(Some("MASTER_CATACOMBS_FLOOR_SEVEN")),
    ),
    SkyblockAlias::with("t1", SkyblockAction::QueueInstance(Some("KUUDRA_NORMAL"))),
    SkyblockAlias::with("t2", SkyblockAction::QueueInstance(Some("KUUDRA_HOT"))),
    SkyblockAlias::with("t3", SkyblockAction::QueueInstance(Some("KUUDRA_BURNING"))),
    SkyblockAlias::with("t4", SkyblockAction::QueueInstance(Some("KUUDRA_FIERY"))),
    SkyblockAlias::with("t5", SkyblockAction::QueueInstance(Some("KUUDRA_INFERNAL"))),
];

/// The `!` chat-command pack, in the research doc's table order.
pub static SKYBLOCK_COMMANDS: &[SkyblockCommandDef] = &[
    SkyblockCommandDef::new(
        "warp",
        SkyblockAction::SendChat("/p warp"),
        "Warps your current party.",
    )
    .with_aliases(&[SkyblockAlias::plain("w")]),
    SkyblockCommandDef::new(
        "partytransfer",
        SkyblockAction::SendChat("/p transfer {sender}"),
        "Transfers your party to the message sender.",
    )
    .with_aliases(&[SkyblockAlias::plain("pt"), SkyblockAlias::plain("ptme")]),
    SkyblockCommandDef::new(
        "invite",
        SkyblockAction::SendChat("/p invite {player}"),
        "Invites the supplied player to your party.",
    )
    .with_aliases(&[SkyblockAlias::plain("inv")])
    .with_args(&[ArgSpec::required("player", ArgKind::Player)]),
    SkyblockCommandDef::new(
        "allinvite",
        SkyblockAction::SendChat("/p settings allinvite"),
        "Enables the all invite setting in your party.",
    )
    .with_aliases(&[SkyblockAlias::plain("allinv")]),
    SkyblockCommandDef::new(
        "kick",
        SkyblockAction::SendChat("/p kick {player}"),
        "Kicks the supplied player from your party.",
    )
    .with_aliases(&[SkyblockAlias::plain("k")])
    .with_args(&[ArgSpec::required("player", ArgKind::Player)]),
    SkyblockCommandDef::new(
        "coords",
        SkyblockAction::Coordinates,
        "Sends your current position.",
    )
    .with_aliases(&[SkyblockAlias::plain("pos")]),
    SkyblockCommandDef::new(
        "boop",
        SkyblockAction::SendChat("/boop {player}"),
        "Boops the supplied player.",
    )
    .with_args(&[ArgSpec::required("player", ArgKind::Player)]),
    SkyblockCommandDef::new("coinflip", SkyblockAction::CoinFlip, "Flips a coin.")
        .with_aliases(&[SkyblockAlias::plain("cf")]),
    SkyblockCommandDef::new(
        "eightball",
        SkyblockAction::EightBall,
        "Asks the Magic 8 Ball.",
    )
    .with_aliases(&[SkyblockAlias::plain("8ball")]),
    SkyblockCommandDef::new(
        "dice",
        SkyblockAction::Dice,
        "Rolls a dice, or up to a supplied number.",
    )
    .with_aliases(&[SkyblockAlias::plain("roll")])
    .with_args(&[ArgSpec::optional("sides", ArgKind::Int)]),
    SkyblockCommandDef::new("fps", SkyblockAction::Fps, "Sends your current frames per second."),
    SkyblockCommandDef::new("ping", SkyblockAction::Ping, "Sends your current ping."),
    SkyblockCommandDef::new(
        "queueinstance",
        SkyblockAction::QueueInstance(None),
        "Queues into a Dungeon or Kuudra instance.",
    )
    .with_aliases(QUEUE_INSTANCE_ALIASES),
    SkyblockCommandDef::new(
        "time",
        SkyblockAction::Time,
        "Sends your current date and time.",
    )
    .with_aliases(&[SkyblockAlias::plain("date")]),
    SkyblockCommandDef::new(
        "tps",
        SkyblockAction::Tps,
        "Sends the current server ticks per second.",
    ),
];
