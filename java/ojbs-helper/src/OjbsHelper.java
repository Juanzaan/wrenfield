import org.lwjgl.BufferUtils;
import org.lwjgl.input.Keyboard;
import org.lwjgl.input.Mouse;
import org.lwjgl.opengl.ARBSync;
import org.lwjgl.opengl.Display;
import org.lwjgl.opengl.EXTFramebufferObject;
import org.lwjgl.opengl.GL11;
import org.lwjgl.opengl.GLContext;
import org.lwjgl.opengl.GLSync;

import java.io.File;
import java.nio.ByteBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/**
 * ojbs in-game helper — default package, compiled with {@code --release 8} (major 52).
 *
 * Called from the ojbs-agent via JNI at the {@code ave.h()V} ({@code updateDisplay}) entry
 * breakpoint: GL context is current, world + GuiIngame + current screen have already drawn,
 * {@code Display.update()} has not swapped yet.
 *
 * JNI contract (class {@code OjbsHelper}, loaded by a dedicated ClassLoader — see README):
 *   public static void onFrame(Object minecraftObj)   descriptor (Ljava/lang/Object;)V
 *   public static void openMenu(Object minecraftObj)  descriptor (Ljava/lang/Object;)V
 *   public static void setHudEnabled(boolean)         descriptor (Z)V
 *   public static void setHudEditorOpen(boolean)     descriptor (Z)V
 *   public static void setHudCosmetics(String)        descriptor (Ljava/lang/String;)V
 *   public static void setCosmeticsPanel(String)      descriptor (Ljava/lang/String;)V
 *   public static String getHudCosmetics()            descriptor ()Ljava/lang/String;
 *   public static String getCosmeticsPanel()          descriptor ()Ljava/lang/String;
 *   public static int frameCount;                     static field I
 *   public static boolean hudEnabled;                 static field Z
 *
 * Mod menu model (pushed by the agent, edit ring drained back; formats on MOD_ROW_FIELDS /
 * OPTION_SPEC_FIELDS):
 *   public static void setModTable(String[])             descriptor ([Ljava/lang/String;)V
 *   public static String[] getModTable()                 descriptor ()[Ljava/lang/String;
 *   public static void setOptionSpec(String, String[])   descriptor (Ljava/lang/String;[Ljava/lang/String;)V
 *   public static String[] getOptionSpec(String)         descriptor (Ljava/lang/String;)[Ljava/lang/String;
 *   public static void addModEdit(String, String, String) descriptor (Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V
 *   public static String[] getModEdits()                 descriptor ()[Ljava/lang/String;
 *   public static void clearModEdits()                   descriptor ()V
 *   public static void setProfileName(String)            descriptor (Ljava/lang/String;)V
 *   public static boolean getSetting(int) / setSetting(int, boolean)
 *
 * Apollo HUD data (server-pushed via reflection): setCooldown / removeCooldown /
 * clearCooldowns, setNotification / clearNotifications, setTitle / clearTitle,
 * setBeam / clearBeams, setBorder / clearBorders, setTeamMembers, plus matching getters.
 * Every setter is null/blank/range safe and every store is fixed-size (see MAX_* caps).
 *
 * Sound hooks (ojbs-core::sound owns every id and config value; this side only plays):
 *   public static void setSoundVolume(int)              descriptor (I)V
 *   public static void setSoundVolumeFor(String, int)   descriptor (Ljava/lang/String;I)V
 *   public static void playSound(String, float, float)  descriptor (Ljava/lang/String;FF)V
 *   public static void playUiButton()                   descriptor ()V
 *   public static void playKillSound()                  descriptor ()V
 *   public static void playNotification(String)         descriptor (Ljava/lang/String;)V
 *   public static void playTrack(String)                descriptor (Ljava/lang/String;)V
 *   public static void stopTrack()                      descriptor ()V
 *
 * Client commands (research/120): executeClientCommand(String) runs one '/'-prefixed
 * line and returns its feedback; getCommandCompletions(String) returns tab values for
 * the text before the cursor; pollChatOutgoing() carries the server-bound line and
 * pollPendingAction() what a stubbed handler queued for the agent.
 *
 * onFrame never throws into the game: every failure is caught, counted, and after
 * MAX_CONSECUTIVE_ERRORS in a row the helper disables itself for the life of the JVM.
 *
 * Verified against 1.8.9.jar:
 *   ave.A()Lave;  ave.k Lavn;  ave.m Laxu;  ave.a(Laxu;)V;  ave.n()V
 *   avr.<init>(Lave;)V  avr.a()I  avr.b()I
 *   avn.a(Ljava/lang/String;)I  avn.a(Ljava/lang/String;FFI)I (with shadow)  avn.a I (font height)
 *   axu is abstract; OjbsScreen extends it (see OjbsScreen.java).
 */
public final class OjbsHelper {

    public static final String VERSION = "0.1.0";

    /** ARGB accent used for the brand and menu highlights. */
    public static final int ACCENT = 0xFF4E96FF;
    /** ARGB primary text on dark panels. */
    public static final int TEXT = 0xFFE8EAED;

    private static final int MAX_CONSECUTIVE_ERRORS = 5;

    /** Number of frames processed by {@link #onFrame(Object)} since class load. */
    public static int frameCount;
    /** HUD visibility toggle; the menu stays reachable via RSHIFT / {@link #openMenu(Object)}. */
    public static boolean hudEnabled = true;
    /** True while the HUD editor is open (pushed by the agent via setHudEditorOpen). */
    private static boolean hudEditorOpen;

    /**
     * Compact single-line cosmetics summary drawn as a second panel under the watermark.
     * Empty hides the line. Written by the agent via reflection (volatile: any thread).
     */
    private static volatile String hudCosmetics = "";
    /**
     * Multi-line appearance panel for the Cosmetics mod-menu tab ({@code \n} separated).
     * Empty makes the screen show its placeholder. Written by the agent via reflection.
     */
    private static volatile String cosmeticsPanel = "";

    // ---- Apollo HUD data ---------------------------------------------------------------
    // Server-pushed panels. The agent writes through the static setters (any thread); the
    // render thread snapshots under APOLLO_LOCK and draws. Every store is a fixed-size
    // array, so a hostile or buggy server can only ever fill a bounded amount of memory.

    /** Maximum stored cooldown entries. */
    public static final int MAX_COOLDOWNS = 32;
    /** Maximum stored notification cards (bounded ring). */
    public static final int MAX_NOTIFICATIONS = 8;
    /** Maximum stored beams. */
    public static final int MAX_BEAMS = 32;
    /** Maximum stored borders. */
    public static final int MAX_BORDERS = 32;
    /** Maximum stored team member names. */
    public static final int MAX_TEAM_MEMBERS = 32;
    /** Maximum characters kept from a name or id. */
    public static final int MAX_NAME_LENGTH = 64;
    /** Maximum characters kept from free text (title, notification body). */
    public static final int MAX_TEXT_LENGTH = 256;

    private static final long TICK_MILLIS = 50L;
    private static final long FADE_OUT_MILLIS = 600L;
    private static final long DEFAULT_NOTIFICATION_MILLIS = 4000L;
    private static final long DEFAULT_TITLE_MILLIS = 2000L;
    private static final float MIN_TITLE_SCALE = 0.5f;
    private static final float MAX_TITLE_SCALE = 4.0f;
    private static final Object APOLLO_LOCK = new Object();

    private static final String[] cooldownNames = new String[MAX_COOLDOWNS];
    private static final long[] cooldownEnds = new long[MAX_COOLDOWNS];
    private static final long[] cooldownStarts = new long[MAX_COOLDOWNS];
    private static final int[] cooldownColors = new int[MAX_COOLDOWNS];
    private static int cooldownCount;

    // Ring: notifHead is the newest slot, (notifHead + 1) % MAX is the oldest.
    private static final String[] notifTitles = new String[MAX_NOTIFICATIONS];
    private static final String[] notifDescs = new String[MAX_NOTIFICATIONS];
    private static final long[] notifEnds = new long[MAX_NOTIFICATIONS];
    private static int notifHead = -1;
    private static int notifCount;

    // Title/subtitle: one string, '\n' separates the title from subtitle lines.
    private static volatile String titleText = "";
    private static volatile long titleEndMillis;
    private static volatile float titleScale = 1.0f;

    // Stored for the future world pass; nothing is drawn in-world from these yet.
    private static final String[] beamIds = new String[MAX_BEAMS];
    private static final int[] beamX = new int[MAX_BEAMS];
    private static final int[] beamY = new int[MAX_BEAMS];
    private static final int[] beamZ = new int[MAX_BEAMS];
    private static final int[] beamColors = new int[MAX_BEAMS];
    private static int beamCount;

    private static final String[] borderIds = new String[MAX_BORDERS];
    private static final int[] borderX = new int[MAX_BORDERS];
    private static final int[] borderY = new int[MAX_BORDERS];
    private static final int[] borderZ = new int[MAX_BORDERS];
    private static final int[] borderColors = new int[MAX_BORDERS];
    private static int borderCount;

    private static final String[] teamNames = new String[MAX_TEAM_MEMBERS];
    private static int teamCount;

    // Render-thread scratch (never touched off the render thread). Snapshot arrays keep the
    // draw pass lock-free after the copy.
    private static final String[] snapCooldownNames = new String[MAX_COOLDOWNS];
    private static final long[] snapCooldownEnds = new long[MAX_COOLDOWNS];
    private static final long[] snapCooldownStarts = new long[MAX_COOLDOWNS];
    private static final int[] snapCooldownColors = new int[MAX_COOLDOWNS];
    private static final String[] snapNotifTitles = new String[MAX_NOTIFICATIONS];
    private static final String[] snapNotifDescs = new String[MAX_NOTIFICATIONS];
    private static final long[] snapNotifEnds = new long[MAX_NOTIFICATIONS];
    private static final String[] wrapLines = new String[2];

    private static boolean disabled;
    private static int consecutiveErrors;
    private static boolean errorLogged;
    private static boolean disabledLogged;

    private static boolean hotkeyHeld;
    private static boolean instanceofLogged;
    private static long lastFrameNanos;
    private static double smoothedFrameNanos;
    private static int fps;

    private static final StringBuilder STATS = new StringBuilder(32);

    // ---- Lunar HUD framework -------------------------------------------------------------
    // Port of Lunar's HUD element model (research/56). Every element is drawn inside
    // push/scale/pop; offsets are stored in GUI units and divided by the element scale at
    // resolve time; the anchor origin is evaluated in unscaled space, so scaling keeps the
    // element pinned to its anchor edge. Text is Minecraft's font with a per-element shadow
    // flag and a hard alpha floor of 4; panels are 4 px rounded rects built from three flat
    // rects plus four 4-segment quarter discs. All state is parallel arrays: the helper has
    // a fixed class list and no per-element object exists.

    /** The ten HUD anchors, in Lunar's enum order ({@code pvwphlfjzuztll}). */
    public static final int HUD_ANCHOR_TOP_LEFT = 0;
    public static final int HUD_ANCHOR_TOP_CENTER = 1;
    public static final int HUD_ANCHOR_TOP_RIGHT = 2;
    public static final int HUD_ANCHOR_MIDDLE_LEFT = 3;
    public static final int HUD_ANCHOR_MIDDLE_CENTER = 4;
    public static final int HUD_ANCHOR_MIDDLE_RIGHT = 5;
    public static final int HUD_ANCHOR_BOTTOM_LEFT = 6;
    public static final int HUD_ANCHOR_BOTTOM_CENTER_LEFT = 7;
    public static final int HUD_ANCHOR_BOTTOM_CENTER_RIGHT = 8;
    public static final int HUD_ANCHOR_BOTTOM_RIGHT = 9;

    /** Anchor count: exactly ten. */
    public static final int HUD_ANCHOR_COUNT = 10;
    /** Screen-edge padding for the anchor origin (Lunar {@code PAD}). */
    public static final float HUD_PAD = 2.0f;
    /** Horizontal reach of the two bottom-centre anchors around the hotbar centre. */
    public static final float HUD_BOTTOM_CENTER_REACH = 30.0f;
    /** Corner radius of a rounded HUD panel (Lunar {@code buflxrwbahuufm}). */
    public static final float HUD_CORNER_RADIUS = 4.0f;
    /** Default panel fill. */
    public static final int HUD_PANEL_COLOR = 0x6F000000;
    /** Default panel border. */
    public static final int HUD_BORDER_COLOR = 0x9F000000;
    /** Default border thickness. */
    public static final float HUD_BORDER_THICKNESS = 0.5f;
    /** Default text colour. */
    public static final int HUD_TEXT_COLOR = -1;
    /** Scoreboard header and body fill (Lunar {@code 0x50000000}). */
    public static final int HUD_SCOREBOARD_COLOR = 0x50000000;
    /** Boss bar tint on 1.8.9: white, the vanilla texture is already coloured. */
    public static final int HUD_BOSSBAR_COLOR = -1;
    /** Boss bar tint on old Minecraft, where the bar texture is grey. */
    public static final int HUD_BOSSBAR_COLOR_OLD_MC = 0xFFF249F2;
    /** Text alpha is never allowed below this (Lunar {@code omctotdwnnhozj}). */
    public static final int HUD_TEXT_ALPHA_FLOOR = 4;
    /** HUD framebuffer redraw floor: at most 20 redraws per second. */
    public static final long HUD_CACHE_THROTTLE_MILLIS = 50L;
    /**
     * Number of HUD elements carried by the helper: 23 Lunar-style, 11 OneClient additions,
     * 32 Lunar parity elements from research/82 (indices 34..65), 4 more Lunar ids
     * closed in the second parity pass (indices 66..69: hurt-cam, cooldowns,
     * audio-subtitles, replay-indicator), and the WebOSR webui host at index 70.
     */
    public static final int HUD_ELEMENT_COUNT = 71;
    /** Maximum scoreboard rows Lunar keeps. */
    public static final int HUD_MAX_SCOREBOARD_ROWS = 15;

    // ---- Lunar HUD defaults (research/data/lunar-hud-defaults.json) ----------------------
    /** Fields in one Lunar defaults row: index|id|anchor|dx|dy|scale|bg|border|shadow|rounded. */
    private static final int HUD_DEFAULT_FIELDS = 10;
    /** Table rows that carry a Lunar JSON row (33 of the 70 elements). */
    private static final int HUD_JSON_ROW_COUNT = 33;
    /** sum(dx) over those rows; only knockback-ground-graph is non-zero (70). */
    private static final int HUD_JSON_DX_SUM = 70;
    /** sum(dy): bossbar 1 + potion-counter 62 - action-bar 61 + knockback 70. */
    private static final int HUD_JSON_DY_SUM = 72;
    /** sum(scale * 100): every Lunar element ships scale 1.0, so 33 rows = 3300. */
    private static final int HUD_JSON_SCALE_SUM = 3300;
    /** Anchor histogram in HUD_ANCHOR_* order (topLeft ... bottomRight). */
    private static final int[] HUD_JSON_ANCHOR_COUNTS = {14, 5, 6, 1, 1, 2, 0, 1, 1, 2};
    /** A JSON field with no value: the framework default stands. */
    private static final char HUD_JSON_KEEP = '.';
    /** Lunar id column for an element with no JSON row. */
    private static final String HUD_NO_LUNAR_ROW = "-";

    // ---- Vanilla HUD footprint measurement and merging ----------------------------------
    // OneConfig's design (research/89 item 6): measure what vanilla actually drew, then let
    // the HUD merge around it. The helper cannot hook GL, so every rectangle is recomputed
    // from ScaledResolution and the known 1.8.9 draw code in avo (GuiIngame): hotbar and
    // selected slot, health rows, armour, food, air, mount health, XP bar and level, jump
    // bar, boss bar, sidebar, chat, crosshair, title/subtitle, action bar and held item name.
    // 1.8.9 draws active potion effects only inside container screens (ayw), never in the
    // HUD, so "potion-icons" is exposed but never gets a rect here.
    //
    // Rects are stored in display pixels - the same space as hudRectX/Y - and are clamped
    // to the screen. The per-frame snapshot is what the editor and tests read.

    /** Our element is shifted clear of every vanilla footprint it overlaps. */
    public static final int HUD_MERGE_MOVE = 0;
    /** The overlapping vanilla element is claimed hidden (the agent reads the flag). */
    public static final int HUD_MERGE_HIDE = 1;
    /** Our element draws over the vanilla footprint: no movement, no claim. */
    public static final int HUD_MERGE_OVERLAY = 2;

    private static final int VANILLA_HOTBAR = 0;
    private static final int VANILLA_HEALTH = 1;
    private static final int VANILLA_ARMOR = 2;
    private static final int VANILLA_FOOD = 3;
    private static final int VANILLA_AIR = 4;
    private static final int VANILLA_MOUNT = 5;
    private static final int VANILLA_XP = 6;
    private static final int VANILLA_JUMP = 7;
    private static final int VANILLA_BOSS = 8;
    private static final int VANILLA_SCOREBOARD = 9;
    private static final int VANILLA_CHAT = 10;
    private static final int VANILLA_CROSSHAIR = 11;
    private static final int VANILLA_TITLE = 12;
    private static final int VANILLA_ACTION = 13;
    private static final int VANILLA_HELD = 14;
    private static final int VANILLA_POTION = 15;

    /** Vanilla HUD elements the footprint pass knows about. */
    public static final int VANILLA_HUD_COUNT = 16;
    private static final String[] vanillaHudIds = {
        "hotbar", "health", "armor", "food", "air", "mount-health", "xp-bar", "jump-bar",
        "boss-bar", "scoreboard", "chat", "crosshair", "title", "action-bar", "selected-item",
        "potion-icons"
    };
    // Chat is measured but excluded from merging by default: it appears and disappears with
    // every message, so edge elements would jump. potion-icons has no HUD renderer in 1.8.9.
    // Every other footprint takes part; setVanillaHudElementEnabled overrides.
    private static final boolean[] vanillaHudEnabled = new boolean[VANILLA_HUD_COUNT];
    private static final boolean[] vanillaHudHidden = new boolean[VANILLA_HUD_COUNT];
    private static final boolean[] vanillaHudFrameHidden = new boolean[VANILLA_HUD_COUNT];
    private static final boolean[] vanillaHudSupported = new boolean[VANILLA_HUD_COUNT];
    private static final boolean[] vanillaHudRectValid = new boolean[VANILLA_HUD_COUNT];
    private static final float[] vanillaHudRectX = new float[VANILLA_HUD_COUNT];
    private static final float[] vanillaHudRectY = new float[VANILLA_HUD_COUNT];
    private static final float[] vanillaHudRectW = new float[VANILLA_HUD_COUNT];
    private static final float[] vanillaHudRectH = new float[VANILLA_HUD_COUNT];
    // Rolling window of the last 15 sidebar row widths, matching the rows vanilla keeps.
    private static final int[] vanillaScoreWidths = new int[HUD_MAX_SCOREBOARD_ROWS];

    private static final int[] hudElementMerge = new int[HUD_ELEMENT_COUNT];
    private static final float[] hudMergeShiftX = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudMergeShiftY = new float[HUD_ELEMENT_COUNT];
    private static final int HUD_MERGE_MAX_PASSES = 4;
    private static boolean hudVanillaMergeEnabled = true;

    // GuiIngame/GuiNewChat state the helper cannot read through public members (all private
    // in 1.8.9): action bar text and time, title/subtitle and time, held item and time, chat
    // lines. Resolved once by name+type; a miss only hides that footprint.
    private static boolean vanillaFieldsProbed;
    private static java.lang.reflect.Field vanillaActionTextField;
    private static java.lang.reflect.Field vanillaActionTimeField;
    private static java.lang.reflect.Field vanillaTitleTextField;
    private static java.lang.reflect.Field vanillaTitleSubField;
    private static java.lang.reflect.Field vanillaTitleTimeField;
    private static java.lang.reflect.Field vanillaHeldItemField;
    private static java.lang.reflect.Field vanillaHeldTimeField;
    private static java.lang.reflect.Field vanillaChatLinesField;

    private static final int HUD_MAX_ELEMENT_LINES = 16;
    private static final int HUD_MAX_POTION_LINES = 12;
    private static final int HUD_MAX_STAFF_LINES = 12;
    private static final int HUD_ALIGN_LEFT = 0;
    private static final int HUD_ALIGN_CENTER = 1;
    private static final int HUD_ALIGN_RIGHT = 2;
    private static final int HUD_CHROMA_WAVE = 0;
    private static final int HUD_CHROMA_SHIFT = 1;
    private static final int HUD_CLICK_RING = 64;
    // The ping bar group is 5 bars, 1 px wide on a 2 px pitch, 7 tall, drawn at 2x.
    private static final int HUD_PING_BARS_WIDTH = 18;
    private static final int HUD_PING_BARS_HEIGHT = 14;

    // ---- Mapping table: Lunar's 52-entry HUD inventory -> our elements ------------------
    // Source: research/82 §2 (inventory), research/56 §2-§3 (defaults and draw math).
    // Status legend, per element:
    //   DRAW    - mapped, and the content matches what the jar slice documents.
    //   PARTIAL - mapped, path exists, content/options still diverge (reason in the row).
    //   MISSING - no path before this pass. Rows 66..69 close the four that were missing.
    //   OURS    - no Lunar counterpart; kept deliberately and never removed by a parity pass.
    // Indices on the left are our hudElementIds positions.
    //
    //   #  Lunar ID                          -> our id / index                 status
    //   1  FPS                                -> fps / 6                        DRAW
    //   2  CPS                                -> cps / 2                        DRAW
    //   3  KEYSTROKES                         -> keystrokes / 3                 PARTIAL (no per-key options)
    //   4  COORDINATES                        -> coordinates / 4                DRAW
    //   5  POTION_EFFECTS                     -> potion-effects / 9            DRAW (rows, icons, durations)
    //   6  ARMORSTATUS                        -> armor-status / 8              PARTIAL (sheet icons, durability, protection child)
    //   7  SCOREBOARD                         -> scoreboard / 18               PARTIAL (row source is the objective)
    //                                            + scoreboard-compact / 65      (alias, compact variant)
    //   8  BOSSBAR                            -> bossbar / 34                  PARTIAL (own bar, not vanilla texture)
    //   9  ACTION_BAR                         -> action-bar / 35               DRAW
    //  10  CHAT                               -> chat / 64                     PARTIAL (overlay is separate from element)
    //  11  CROSSHAIR                          -> crosshair / 37                PARTIAL (no bow/attack dynamics)
    //  12  HURT_CAM                           -> hurt-cam / 66                 PARTIAL (readout; camera transform not a HUD panel)
    //  13  ITEM_PHYSICS                       -> item-physics / 38             PARTIAL (hand preview only)
    //  14  PING                               -> ping / 7                      DRAW
    //  15  SERVER_ADDRESS                     -> server-address / 13           DRAW
    //  16  COOLDOWNS                          -> cooldowns / 67                DRAW
    //  17  TITLES                             -> titles / 36                   PARTIAL (Apollo title source)
    //  18  TEAM_VIEW                          -> team-view / 39                DRAW (marker rows, health bar, edge arrows)
    //  19  WEATHER_CHANGER                    -> weather-changer / 40          PARTIAL (readout only)
    //  20  MEMORY                             -> memory / 14                   DRAW
    //  21  CLOCK                              -> clock / 1                     DRAW
    //  22  REACH_DISPLAY                      -> reach / 17                    DRAW
    //  23  COMBO                              -> combo / 41                    DRAW
    //  24  DIRECTION_HUD                      -> direction / 5                 DRAW (modern + legacy strips)
    //  25  ITEM_COUNTER                       -> item_counter / 20             PARTIAL (icon added; counts are stack counts)
    //  26  SATURATION                         -> saturation / 10               DRAW
    //  27  DAY_COUNTER                        -> day-counter / 12              DRAW
    //  28  POTION_COUNTER                     -> potion-counter / 11           DRAW
    //  29  PLAYTIME                           -> playtime / 15                 DRAW
    //  30  MOMENTUM                           -> velocity / 16                 DRAW
    //  31  FOV                                -> fov / 42                      DRAW
    //  32  INVENTORY_MOD                      -> inventory-mod / 43            PARTIAL (hotbar strip only)
    //  33  TAB                                -> tab / 44                      PARTIAL (player list + head placeholder)
    //  34  NAMETAG                            -> nametag / 45                  PARTIAL (roster; Lunar body not in slice)
    //  35  TOOLTIP_PREVIEW                    -> tooltip / 46                  PARTIAL (held-item variant)
    //  36  PVP_INFO                           -> pvp-info / 47                 PARTIAL (health/melee text)
    //  37  STOPWATCH                          -> stopwatch / 48                DRAW
    //  38  MARKERS                            -> markers / 49                  PARTIAL (player markers only)
    //  39  LOCATOR_BAR                        -> locator-bar / 50              PARTIAL (Lunar body not in slice)
    //  40  MINIMAP                            -> minimap / 51                  PARTIAL (radar + marker pins, no map image)
    //  41  WAILA                              -> waila / 52                    PARTIAL (Lunar body not in slice)
    //  42  AUDIO_SUBTITLES                    -> audio-subtitles / 68          PARTIAL (sound feed via reflection)
    //  43  KNOCKBACK_GROUND_GRAPH             -> knockback-ground-graph / 53   DRAW
    //  44  KNOCKBACK_JUMP_TIMING              -> knockback-jump-timing / 54    DRAW
    //  45  COSMETICS_DEBUG_WAILA              -> cosmetics-debug-waila / 55    DRAW
    //  46  HYPIXEL_BEDWARS_*                  -> hypixel-bedwars / 56          PARTIAL (one family element)
    //  47  SKYBLOCK_*                         -> skyblock / 57                 PARTIAL (one family element)
    //  48  REPLAYMOD_RECORDING_INDICATOR_CHILD -> replay-indicator / 69        PARTIAL (recording state via reflection)
    //  49  TOTEM_ANIMATION_OVERLAY_CHILD      -> totem-animation / 58          DRAW
    //  50  STICKY_NOTES                       -> sticky-notes / 59             DRAW
    //  51  HOTBAR_CUSTOMIZER                  -> hotbar-customizer / 60        DRAW
    //  52  INVENTORY_HUD                     -> inventory-hud / 61            DRAW
    //
    // OURS (no Lunar counterpart, kept on purpose):
    //   watermark / 0, staff_list / 19, xp_bar / 21, food_bar / 22,
    //   tps / 23, mouse-strokes / 24, block-place-count / 25, item-tracker / 26,
    //   item-lore / 27, in-game-time / 28, custom-text / 29, c-counter / 30,
    //   entity-counter / 31, inventory-grid / 32, player-preview / 33,
    //   potion-timers / 62, arrow-counter / 63.
    //
    // Counts before the second parity pass (66 elements): 0 DRAW, 48 PARTIAL, 4 MISSING,
    // 17 OURS (+1 alias). Counts after (70 elements): 27 DRAW, 25 PARTIAL, 0 MISSING,
    // 17 OURS (+1 alias). DRAW is content only; the editor/option surface of a row can
    // still be PARTIAL, which is exactly the matrix's "none reaches FULL".
    // ---- Source map: element id -> Lunar source -> our draw -> status --------------------
    // Lunar 2.22.35 source tree (src/main + src/reference). Status vocabulary:
    //   EXACT - format/geometry ported from the source method named.
    //   INERT - source behaviour known but its data is not reachable from the helper; the
    //           draw path exists and the value stays at the Lunar default/zero. The exact
    //           helper getter still needed is named.
    //   OURS  - no Lunar counterpart (or Lunar has no HUD element); default DISABLED.
    //
    //   fps (6)            Fps#registerOptions                  case 6            EXACT
    //   cps (2)            Cps.Data#registerOptions             case 2            EXACT (separator line, Cps$Data#renderDecoration)
    //   coordinates (4)    CoordinatesHud$Data#render             case 4            EXACT X/Y/Z/direction/C/biome layout
    //   ping (7)           PingHud.Data#method3                 hudDrawPing       EXACT bars/text/spike marker (median window)
    //   clock (1)          Clock#method1 (SimpleDateFormat)     case 1            EXACT
    //   memory (14)        Memory.Data#getText                  case 14           EXACT (3 display modes)
    //   day-counter (12)   DayCounter.Data#registerOptions      case 12           EXACT count + useWorldType split
    //   potion-counter(11) PotionCounter.Data#method2           case 11           EXACT
    //   playtime (15)      Playtime (TimeFormat.DEFAULT)        case 15           EXACT
    //   saturation (10)    SaturationHud#method2                case 10           EXACT
    //   combo (41)         Combo#method2                        case 41           EXACT
    //   reach (17)         ReachDisplay#method2                 case 17           EXACT format + real range/pointed entity
    //   server-address(13) ServerAddress.Data#method5           case 13           EXACT text + favicon
    //   bossbar (34)       Bossbar.Data#method7                 case 34           EXACT text and icons.png bar; INERT multi-entry list
    //   scoreboard (18)    Scoreboard (gtsytwlbifmrwl)          hudDrawScoreboard EXACT geometry; INERT synthetic "Lunar Client" objective
    //   potion-effects (9) PotionEffects + Potioneffects3*      case 9           EXACT rows/durations/blink; icons + row sheet bound
    //   armor-status (8)   Armorstatus + ArmorStatusHud         case 8            EXACT sheet icons/durability/protection child
    //   keystrokes (3)     Keystrokes/wopwowcpwtdbjs            hudDrawKeystrokes EXACT W/A/S/D/SPACE/LMB/RMB; INERT mouse tracker
    //   action-bar (35)    ActionBar                            case 35           EXACT vanilla action text
    //   titles (36)        Titles                               case 36           EXACT title/subtitle; showInHudEditor gate via setHudEditorOpen
    //   crosshair (37)     Crosshair                            case 37           EXACT bars/dot + vanilla sprite; INERT dynamic bow/attack
    //   tab (44)           Tab                                  hudDrawTabList    EXACT 0x80000000 panel + head placeholder; INERT header/footer colours
    //   direction (5)      DirectionHud (NORMAL = Directionhud3) case 5            EXACT 280px modern + 65px legacy strips
    //   item-counter (20)  ItemCounter + ItemCounterElement     case 20           EXACT held item/count; childScale applied in hudGetScale
    //   stopwatch (48)     Stopwatch                            case 48           EXACT H:MM:SS (TimeFormat.DEFAULT); INERT timer list
    //   chat (64)          Chat (iuribgnvrjlohh)                case 64           INERT - overlay is separate from the element
    //   hurt-cam (66)      HurtCam                              case 66           INERT - camera effect, not a HUD panel
    //   item-physics (38)  ItemPhysics                          case 38           INERT - render transform, not a HUD panel
    //   cooldowns (67)     Cooldowns (Apollo)                   case 67           INERT - needs Apollo cooldown payload
    //   titles editor      see titles above
    //   team-view (39)     TeamView                             case 39           DRAW - marker rows, health bars, edge arrows (ojbs-core teamview semantics)
    //   weather-changer(40)WeatherChanger                       case 40           INERT - world effect, no HUD element in Lunar
    //   fov (42)           Fov (FOV changer, no HUD element)    case 42           OURS
    //   velocity (16)      Momentum                             case 16           EXACT "<round> m/s"; average follows Momentum#method4
    //   nametag (45)       Nametag                              case 45           INERT - world-space renderer, not a HUD panel
    //   tooltip-preview(46)TooltipPreview                       case 46           EXACT held-item; INERT shulker/map/ender variants
    //   pvp-info (47)      PvpInfo                              case 47           INERT - melee/health/projectile stat children
    //   markers (49)       Markers                              case 49           INERT - world markers; helper has players only
    //   locator-bar (50)   LocatorBar                           case 50           INERT - Lunar body not in tree
    //   minimap (51)       Minimap                              case 51           radar + waypoint pins; INERT map image
    //   waila (52)         WailaHud                             case 52           EXACT block name/coords; INERT correct tool/break time/light (bridge getters)
    //   knockback-* (53,54) KnockbackTrainer                     cases 53,54       INERT - graph/timing bodies not verified
    //   cosmetics-debug(55)CosmeticsDebugWaila                  case 55           OURS debug readout
    //   hypixel-bedwars(56)HypixelBedwars* family               case 56           INERT - family element
    //   skyblock (57)      Skyblock* family                     case 57           INERT - family element
    //   totem-animation(58)TotemAnimationOverlayChild           case 58           INERT - overlay body not verified
    //   sticky-notes (59)  StickyNotes                          case 59           INERT - draw body not in tree
    //   hotbar-customizer(60) HotbarCustomizer                  case 60           INERT - draw body not in tree
    //   inventory-hud (61) InventoryHud                         case 61           INERT - draw body not in tree
    //   audio-subtitles(68)AudioSubtitles.Data#method3          case 68           EXACT list; INERT direction arrows
    //   replay-indicator(69) RewindRecordingIndicatorChild     case 69           EXACT REC state; INERT icon
    //   scoreboard-compact(65) alias of scoreboard             case 65           OURS alias
    //   potion-timers (62), arrow-counter (63), xp_bar (21), food_bar (22),
    //   watermark (0), staff_list (19), and OneClient additions 23..33              OURS

    private static final String[] hudElementIds = {
        "watermark", "clock", "cps", "keystrokes", "coordinates", "direction", "fps",
        "ping", "armor-status", "potion-effects", "saturation", "potion-counter",
        "day-counter", "server-address", "memory", "playtime", "velocity", "reach",
        "scoreboard", "staff_list", "item_counter", "xp_bar", "food_bar",
        // OneClient/EvergreenHUD additions (research/71 §6, indices 23..33).
        "tps", "mouse-strokes", "block-place-count", "item-tracker", "item-lore",
        "in-game-time", "custom-text", "c-counter", "entity-counter", "inventory-grid",
        "player-preview",
        // Lunar parity elements (research/82 matrix rows with no path before this pass).
        // Indices 34..65; each one is bounded and fail-soft like the rest of the table.
        "bossbar", "action-bar", "titles", "crosshair", "item-physics", "team-view",
        "weather-changer", "combo", "fov", "inventory-mod", "tab", "nametag",
        "tooltip", "pvp-info", "stopwatch", "markers", "locator-bar", "minimap",
        "waila", "knockback-ground-graph", "knockback-jump-timing", "cosmetics-debug-waila",
        "hypixel-bedwars", "skyblock", "totem-animation", "sticky-notes", "hotbar-customizer",
        "inventory-hud", "potion-timers", "arrow-counter", "chat", "scoreboard-compact",
        // Second parity pass: the four Lunar ids research/82 still listed as MISSING.
        "hurt-cam", "cooldowns", "audio-subtitles", "replay-indicator",
        // WebOSR host for Lunar's HTML UI (research/132); opt-in via -Dojbs.webui=on.
        "webui"
    };
    // Draw-path audit (research/82): one boolean per element, filled once in <clinit>.
    // A false entry means the id is empty, duplicated or has no measure/draw case; the
    // init logs the count once instead of failing at render time. Path kinds: text lines
    // (the shared hudDrawLines), a custom body (an explicit case in the draw switch), or
    // custom geometry (a body that also owns its panel).
    private static final boolean[] hudElementHasDrawPath = new boolean[HUD_ELEMENT_COUNT];
    private static final byte HUD_PATH_LINES = 0;
    private static final byte HUD_PATH_BODY = 1;
    private static final byte HUD_PATH_GEOMETRY = 2;
    private static final byte HUD_PATH_NONE = -1;
    private static final boolean[] hudElementEnabled = new boolean[HUD_ELEMENT_COUNT];
    private static final int[] hudElementAnchor = new int[HUD_ELEMENT_COUNT];
    private static final float[] hudElementX = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudElementY = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudElementScale = new float[HUD_ELEMENT_COUNT];
    private static final int[] hudElementAlign = new int[HUD_ELEMENT_COUNT];
    private static final boolean[] hudElementBackground = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudElementBorder = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudElementShadow = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudElementRounded = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudElementChroma = new boolean[HUD_ELEMENT_COUNT];
    private static final int[] hudElementChromaSpeed = new int[HUD_ELEMENT_COUNT];
    private static final int[] hudElementChromaType = new int[HUD_ELEMENT_COUNT];
    private static final int[] hudElementTextColor = new int[HUD_ELEMENT_COUNT];
    private static final int[] hudElementPanelColor = new int[HUD_ELEMENT_COUNT];
    private static final int[] hudElementBorderColor = new int[HUD_ELEMENT_COUNT];

    // Per-frame scratch for the element being drawn (render thread only).
    private static final String[] hudElementLines = new String[HUD_MAX_ELEMENT_LINES];
    private static final int[] hudElementLineColors = new int[HUD_MAX_ELEMENT_LINES];
    private static final int[] hudElementLineWidths = new int[HUD_MAX_ELEMENT_LINES];
    private static int hudElementLineCount;
    // The measure pass runs for every element before the draw pass starts, so the shared
    // scratch above cannot survive to the draw. Each element's produced lines are stored
    // here at the end of its measure and reloaded by its draw.
    private static final String[] hudStoredLines =
            new String[HUD_ELEMENT_COUNT * HUD_MAX_ELEMENT_LINES];
    private static final int[] hudStoredLineColors =
            new int[HUD_ELEMENT_COUNT * HUD_MAX_ELEMENT_LINES];
    private static final int[] hudStoredLineCounts = new int[HUD_ELEMENT_COUNT];
    private static int hudElementContentWidth;
    private static int hudElementContentHeight;
    private static boolean hudElementVisible;
    /** Element whose body is drawing right now; -1 outside an element. Render thread only. */
    private static int hudCurrentElement = -1;

    // Drawn rects in display pixels, one row per element, for the occlusion pass.
    private static final float[] hudRectX = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudRectY = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudRectW = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudRectH = new float[HUD_ELEMENT_COUNT];
    private static final boolean[] hudClipTop = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudClipBottom = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudClipLeft = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudClipRight = new boolean[HUD_ELEMENT_COUNT];
    private static boolean hudClipDirty = true;
    private static long hudClipMillis;

    // ---- HUD engine caches (research/73 §6) ---------------------------------------------
    // Per-element measurement cache: the measure pass hashes the content it produced and
    // skips font measuring when the hash and the layout generation are unchanged.
    private static int hudLayoutGeneration = 1;
    private static final int[] hudMeasureGen = new int[HUD_ELEMENT_COUNT];
    private static final int[] hudMeasureHash = new int[HUD_ELEMENT_COUNT];
    private static final int[] hudMeasureW = new int[HUD_ELEMENT_COUNT];
    private static final int[] hudMeasureH = new int[HUD_ELEMENT_COUNT];
    private static final boolean[] hudMeasureVisible = new boolean[HUD_ELEMENT_COUNT];
    private static final int[] hudMeasureLineWidths =
            new int[HUD_ELEMENT_COUNT * HUD_MAX_ELEMENT_LINES];
    private static boolean hudElementChanged;

    // Bounded font width cache (PolyPatcher's 5000-entry policy, smaller here). Cleared
    // when the font instance changes or a resource pack reload swaps glyph widths.
    private static final int HUD_WIDTH_CACHE_CAP = 4096;
    private static final java.util.HashMap<String, Integer> hudWidthCache =
            new java.util.HashMap<String, Integer>(512);
    private static avn hudWidthCacheFont;

    // Font string display-list cache (research/70 R1). Lunar's FontRendererCacheMixin caches
    // each rendered string as GL display lists keyed by (text, color, shadow), 200-tick TTL,
    // trimmed every 50 ticks. Here the map is a plain HashMap of per-string record arrays
    // (no fastutil, no inner classes: the agent only embeds OjbsHelper.class) and the byte
    // budget is an estimate, because OpenGL cannot report a display list's size. Ticks are
    // rendered HUD frames. No unit harness exists for the helper (GL11 is final and native,
    // avn comes from the signed jar), so this is verified by the build and at runtime.
    private static final int HUD_TEXT_CACHE_TTL_TICKS = 200;
    private static final int HUD_TEXT_CACHE_TRIM_INTERVAL = 50;
    private static final int HUD_TEXT_CACHE_MAX_ENTRIES = 512;
    private static final int HUD_TEXT_CACHE_MAX_BYTES = 4 * 1024 * 1024;
    // One glyph pass is 4 vertices of (2f position + 2f uv + 4b color) = 80 bytes.
    private static final int HUD_TEXT_CACHE_GLYPH_BYTES = 80;
    private static final int HUD_TEXT_CACHE_BASE_BYTES = 64;
    // Per-string record: { color, shadow flag, display list, estimated bytes, last tick }.
    private static final int HUD_TEXT_REC_COLOR = 0;
    private static final int HUD_TEXT_REC_SHADOW = 1;
    private static final int HUD_TEXT_REC_LIST = 2;
    private static final int HUD_TEXT_REC_BYTES = 3;
    private static final int HUD_TEXT_REC_TICK = 4;

    /** String -> one record per (color, shadow) variant; every store is capped. */
    private static final java.util.HashMap<String, java.util.ArrayList<int[]>> hudTextCache =
            new java.util.HashMap<String, java.util.ArrayList<int[]>>(256);
    private static avn hudTextCacheFont;
    private static int hudTextCacheSize;
    private static int hudTextCacheBytes;
    private static int hudTextCacheTick;
    private static int hudTextCacheGuiSignature;
    private static boolean hudTextCacheInvalid = true;
    private static int hudTextCacheHits;
    private static int hudTextCacheMisses;

    // One-char strings and the corner arc table, built once (Lunar builds its table per JVM).
    private static final String[] HUD_ASCII = new String[128];
    private static final float[] HUD_ARC_X = new float[5];
    private static final float[] HUD_ARC_Y = new float[5];

    // Solid-geometry batch: one begin/end per contiguous run instead of 7+ per panel.
    private static final int HUD_SOLID_CAP = 8192;
    private static final float[] hudSolidXy = new float[HUD_SOLID_CAP * 2];
    private static final int[] hudSolidColor = new int[HUD_SOLID_CAP];
    private static int hudSolidCount;
    private static boolean hudBatchActive;
    private static int hudColor = -1;

    // ---- HUD sheets ------------------------------------------------------------------
    // Vanilla sheets bind through the game's TextureManager (hudBindGameTexture). Lunar's
    // own sheets are not installed in a vanilla resource pack, so they load from hud/ on
    // disk (or the classpath) as GL textures. Every local sheet is cached for the JVM
    // life; a miss is remembered and logged once, so a missing file costs one line, not
    // one line per frame, and every caller falls back to its procedural shape.
    private static final int HUD_TEX_CACHE = 16;
    private static final String[] HUD_TEX_ROOTS = {
        "java/ojbs-helper/assets/lunar-gui/hud/",
        "assets/lunar-gui/hud/",
        "lunar-gui/hud/",
        "hud/"
    };
    private static final String HUD_TEX_COMPASS = "icons/compass.png";
    private static final String HUD_TEX_COMPASS_MODERN = "icons/compass-modern.png";
    private static final String HUD_TEX_POTIONS = "misc/potions_inventory_legacy.png";
    private static final String HUD_TEX_MARKER_NORMAL = "markers/normal.png";
    private static final String HUD_TEX_MARKER_DANGER = "markers/danger.png";
    private static final String HUD_TEX_MARKER_INFO = "markers/info.png";
    private static final String HUD_TEX_MARKER_INTEREST = "markers/interest.png";
    private static final String HUD_TEX_TAB_HEAD = "icons/assets/man-user-16x16.png";
    private static final String[] hudTexPath = new String[HUD_TEX_CACHE];
    private static final int[] hudTexGlId = new int[HUD_TEX_CACHE];
    private static final int[] hudTexWidth = new int[HUD_TEX_CACHE];
    private static final int[] hudTexHeight = new int[HUD_TEX_CACHE];
    private static final boolean[] hudTexMissing = new boolean[HUD_TEX_CACHE];
    private static int hudTexCount;

    // Potion rows produced by hudPotionLines: line span, status icon index, ambient flag
    // and icon alpha per row. Rebuilt on every measure and draw of element 9.
    private static final int[] hudPotionRowLineStart = new int[HUD_MAX_POTION_LINES];
    private static final int[] hudPotionRowLineCount = new int[HUD_MAX_POTION_LINES];
    private static final int[] hudPotionRowIcon = new int[HUD_MAX_POTION_LINES];
    private static final boolean[] hudPotionRowAmbient = new boolean[HUD_MAX_POTION_LINES];
    private static final int[] hudPotionRowAlpha = new int[HUD_MAX_POTION_LINES];
    private static int hudPotionRowCount;

    // Adaptive redraw + dirty-rect repaint.
    private static final long HUD_REDRAW_BACKSTOP_MILLIS = 1000L;
    private static boolean hudFullRedraw = true;
    private static float hudDirtyMinX = Float.MAX_VALUE;
    private static float hudDirtyMinY = Float.MAX_VALUE;
    private static float hudDirtyMaxX = -Float.MAX_VALUE;
    private static float hudDirtyMaxY = -Float.MAX_VALUE;
    private static final float[] hudLastRectX = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudLastRectY = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudLastRectW = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudLastRectH = new float[HUD_ELEMENT_COUNT];
    private static final boolean[] hudLastRectValid = new boolean[HUD_ELEMENT_COUNT];
    private static final float[] hudDrawX = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudDrawY = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudDrawW = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudDrawH = new float[HUD_ELEMENT_COUNT];
    private static final float[] hudDrawScale = new float[HUD_ELEMENT_COUNT];
    private static boolean hudPartialRedrawActive;
    private static long hudLastFullRedrawMillis;
    private static float hudRepaintMinX;
    private static float hudRepaintMinY;
    private static float hudRepaintMaxX;
    private static float hudRepaintMaxY;

    // ---- OneClient HUD elements (research/71 §6) ----------------------------------------
    // One flat option store; each element interprets its own slots (see the constants
    // below). Values are strings so the agent can push any option through one setter.
    private static final int HUD_OPTION_SLOTS = 48;
    private static final String[] hudOptionValues =
            new String[HUD_ELEMENT_COUNT * HUD_OPTION_SLOTS];
    private static final int MAX_HUD_OPTION_LENGTH = 96;

    // ---- Pushed option specs: per-element presentation store -----------------------------
    // Each mod row in the pushed table owns a HUD element; its option lines use the 9-field
    // wire form (type|key|display|value|min|max|step|enumValues|flags, see
    // crates/ojbs-core/src/options/wire.rs). One column per presentation option is stored
    // here, and the draw-side arrays are updated from it unless the matching setter was
    // called: setter override > pushed option > built-in default.
    private static final int HUD_WIRE_SLOTS = 16;
    private static final int WIRE_SCALE = 0;
    private static final int WIRE_BACKGROUND = 1;
    private static final int WIRE_BORDER = 2;
    private static final int WIRE_TEXT_SHADOW = 3;
    private static final int WIRE_CHROMA = 4;
    private static final int WIRE_CHROMA_SPEED = 5;
    private static final int WIRE_CHROMA_TYPE = 6;
    private static final int WIRE_TEXT_COLOR = 7;
    private static final int WIRE_BACKGROUND_COLOR = 8;
    private static final int WIRE_BORDER_COLOR = 9;
    private static final int WIRE_OFFSET_X = 10;
    private static final int WIRE_OFFSET_Y = 11;
    private static final int WIRE_ANCHOR = 12;
    private static final int WIRE_BORDER_THICKNESS = 13;
    private static final int WIRE_ENABLED = 14;
    private static final int WIRE_ROUNDED = 15;

    /** Raw pushed values, one row per element, one column per {@code WIRE_*} slot. */
    private static final String[] hudWireValues =
            new String[HUD_ELEMENT_COUNT * HUD_WIRE_SLOTS];
    /** Longest accepted option line, matching wire.rs {@code MAX_LINE_BYTES}. */
    private static final int HUD_WIRE_MAX_LINE = 64 * 1024;
    private static final float HUD_SCALE_MIN = 0.25f;
    private static final float HUD_SCALE_MAX = 5.0f;
    private static final float HUD_OFFSET_LIMIT = 10000.0f;
    private static final float HUD_THICKNESS_MAX = 8.0f;

    // Setter overrides: a setter sets its flag and later pushed options leave that field
    // alone, so API calls always win over the mod table.
    private static final boolean[] hudEnabledOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudAnchorOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudOffsetOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudScaleOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudBackgroundOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudBorderOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudShadowOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudRoundedOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudChromaOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudChromaSpeedOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudChromaTypeOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudTextColorOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudPanelColorOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudBorderColorOverride = new boolean[HUD_ELEMENT_COUNT];
    private static final boolean[] hudThicknessOverride = new boolean[HUD_ELEMENT_COUNT];
    /** Per-element border thickness; defaults to {@link #HUD_BORDER_THICKNESS}. */
    private static final float[] hudBorderThickness = new float[HUD_ELEMENT_COUNT];
    /** OPT_* slot provenance: 0 built-in default, 1 setter override, 2 pushed option. */
    private static final byte[] hudOptionSource =
            new byte[HUD_ELEMENT_COUNT * HUD_OPTION_SLOTS];

    /** Normalized mod ids that do not contain their element's name, pairs. */
    private static final String[] HUD_MOD_ALIASES = {
        "directionhud", "direction",
        "combocounter", "combo",
        "tablist", "tab",
        "nametags", "nametag",
        "clickcps", "cps"
    };

    /** Shared option slot ids. A slot only means something for the element that reads it. */
    public static final int OPT_FORMAT = 0;
    public static final int OPT_DECIMALS = 1;
    public static final int OPT_COLOR_BY_VALUE = 2;
    public static final int OPT_WINDOW = 3;
    public static final int OPT_SHOW_LABEL = 4;
    public static final int OPT_INTERVAL = 5;
    public static final int OPT_DISPLAY_TIME = 6;
    public static final int OPT_MAX_ENTRIES = 7;
    public static final int OPT_SHOW_ICON = 8;
    public static final int OPT_SHOW_NAME = 9;
    public static final int OPT_NEWEST_FIRST = 10;
    public static final int OPT_COMBINE = 11;
    public static final int OPT_GAINED_COLOR = 12;
    public static final int OPT_LOST_COLOR = 13;
    public static final int OPT_MAX_LINES = 14;
    public static final int OPT_LINE_COLOR = 15;
    public static final int OPT_TWELVE_HOUR = 16;
    public static final int OPT_TEXT = 17;
    public static final int OPT_CASE = 18;
    public static final int OPT_COLOR = 19;
    public static final int OPT_PREFIX = 20;
    public static final int OPT_SHOW_TOTAL = 21;
    public static final int OPT_SHOW_TYPES = 22;
    public static final int OPT_MAX_TYPES = 23;
    public static final int OPT_TYPE = 24;
    public static final int OPT_SHOW_TITLE = 25;
    public static final int OPT_SLOT_BOUNDS = 26;
    public static final int OPT_SLOT_COLOR = 27;
    public static final int OPT_SLOT_RADIUS = 28;
    public static final int OPT_DOT_TYPE = 29;
    public static final int OPT_SCALE = 30;
    public static final int OPT_SNAKE_MS = 31;
    public static final int OPT_DOT_RADIUS = 32;
    public static final int OPT_SNAKE_THICKNESS = 33;
    public static final int OPT_DRAW_HEAD = 34;
    public static final int OPT_DOT_COLOR = 35;
    public static final int OPT_HEAD_COLOR = 36;
    public static final int OPT_RAW_INPUT = 37;
    public static final int OPT_PAPER_DOLL = 38;
    public static final int OPT_NAMETAG = 39;
    public static final int OPT_ROTATION = 40;
    public static final int OPT_PITCH = 41;
    public static final int OPT_MODEL_SCALE = 42;
    public static final int OPT_REMOVE_EMPTY = 43;
    public static final int OPT_MODEL_W = 44;
    public static final int OPT_MODEL_H = 45;
    /** Bracket wrapper around a text element (Lunar's shared template, default on). */
    public static final int OPT_BRACKETS = 46;

    // Team view reads shared slots; the alias names document what each slot means there.
    // Presentation options (background, scale, anchor/offsets, text-shadow) come from the
    // shared wire columns and need no slot of their own.
    private static final int OPT_TEAM_SHOW_HEALTH = OPT_SHOW_ICON;      // 8
    private static final int OPT_TEAM_SHOW_DISTANCE = OPT_SHOW_NAME;    // 9
    private static final int OPT_TEAM_SHOW_DIMENSION = OPT_SHOW_TYPES;  // 22
    private static final int OPT_TEAM_SORT = OPT_TYPE;                  // 24
    private static final int OPT_TEAM_SHOW_EDGES = OPT_SHOW_TITLE;      // 25

    // TPS: sample the world tick counter once per second into an 8-slot ring.
    private static long hudTpsLastTicks;
    private static long hudTpsLastMillis;
    private static final float[] hudTpsRing = new float[8];
    private static int hudTpsRingHead;
    private static int hudTpsRingCount;
    private static float hudTpsValue = 20.0f;
    private static float hudTpsAverage = 20.0f;
    private static float hudTpsLow = 20.0f;

    // Mouse strokes: a bounded ring of mouse deltas with timestamps.
    private static final int HUD_MOUSE_POINTS = 128;
    private static final float[] hudMouseX = new float[HUD_MOUSE_POINTS];
    private static final float[] hudMouseY = new float[HUD_MOUSE_POINTS];
    private static final long[] hudMouseTime = new long[HUD_MOUSE_POINTS];
    private static int hudMouseHead;
    private static int hudMouseCount;
    private static float hudMouseLastX;
    private static float hudMouseLastY;

    // Block place count: a flag per right-click ring slot (was the held item a block).
    private static final boolean[] hudRightClickBlock = new boolean[HUD_CLICK_RING];

    // Item tracker: per-tick inventory diff into a bounded entry list.
    private static final int HUD_TRACKER_SLOTS = 36;
    private static final int HUD_TRACKER_MAX = 10;
    private static final String[] hudTrackerPrevNames = new String[HUD_TRACKER_SLOTS];
    private static final int[] hudTrackerPrevCounts = new int[HUD_TRACKER_SLOTS];
    private static long hudTrackerLastTick = -1L;
    private static final String[] hudTrackerLabels = new String[HUD_TRACKER_MAX];
    private static final int[] hudTrackerDeltas = new int[HUD_TRACKER_MAX];
    private static final long[] hudTrackerBorn = new long[HUD_TRACKER_MAX];
    private static final zx[] hudTrackerStacks = new zx[HUD_TRACKER_MAX];
    private static int hudTrackerCount;
    private static final String[] hudTrackerLines = new String[HUD_TRACKER_MAX];
    private static final int[] hudTrackerLineColors = new int[HUD_TRACKER_MAX];
    private static final int[] hudTrackerOrder = new int[HUD_TRACKER_MAX];

    // Custom text, capped at 4 lines of 64 chars.
    private static volatile String hudCustomText = "ojbs";

    // Entity counter, refreshed every 500 ms.
    private static final int HUD_ENTITY_TYPES = 16;
    private static final int HUD_ENTITY_SCAN_CAP = 512;
    private static final String[] hudEntityNames = new String[HUD_ENTITY_TYPES];
    private static final int[] hudEntityCounts = new int[HUD_ENTITY_TYPES];
    private static int hudEntityTypeCount;
    private static int hudEntityTotal;
    private static long hudEntityLastMillis;
    private static final int[] hudEntitySorted = new int[HUD_ENTITY_TYPES];

    // Ender-chest inventory field, resolved once by type (the field name is obfuscated).
    private static java.lang.reflect.Field hudEnderField;
    private static boolean hudEnderFieldResolved;

    // Keystroke press animation: one float per key, fade starts after 75 ms.
    private static final int HUD_KEY_COUNT = 7;
    private static final float[] hudKeyAnim = new float[HUD_KEY_COUNT];
    private static final long[] hudKeyReleasedAt = new long[HUD_KEY_COUNT];
    private static long hudAnimLastMillis;

    // Scoreboard scratch, copied under one bounded pass.
    private static final String[] hudScoreboardNames = new String[HUD_MAX_SCOREBOARD_ROWS];
    private static final int[] hudScoreboardScores = new int[HUD_MAX_SCOREBOARD_ROWS];
    private static final int[] hudPotionSeconds = new int[HUD_MAX_POTION_LINES];
    private static int hudScoreboardRowCount;
    private static String hudScoreboardTitle;
    // Coordinates: the cardinal marker drawn beside the vertical X/Y/Z block.
    private static String hudCoordMarker = "";
    private static float hudCoordMarkerY;

    private static float hudGuiScale;
    private static boolean hudUseMinecraftGuiScale;
    private static boolean hudClock24h;
    private static int hudPotionMode;
    private static boolean hudScoreboardLockToVanilla;
    private static long hudSessionStartMillis;
    private static Object hudSessionWorld;

    // Framebuffer cache (research/36 §2): HUD drawn into an FBO at display resolution,
    // throttled to 50 ms with a dirty flag, then replayed as one fullscreen blit.
    private static boolean hudCacheEnabled = true;
    private static int hudFbo;
    private static int hudFboTexture;
    private static int hudFboWidth;
    private static int hudFboHeight;
    private static boolean hudFboSupported;
    private static boolean hudFboFailed;
    private static boolean hudCacheDirty = true;
    private static long hudCacheLastMillis;

    // Click rings for the CPS element.
    private static final long[] hudLeftClicks = new long[HUD_CLICK_RING];
    private static final long[] hudRightClicks = new long[HUD_CLICK_RING];
    private static int hudLeftClickHead;
    private static int hudRightClickHead;
    private static boolean hudLastLeftDown;
    private static boolean hudLastRightDown;
    private static long hudLastAttackMillis;
    private static double hudLastAttackDistance;
    private static boolean hudHasAttack;
    // Last attack record, sampled on the click edge from EntityRenderer's pointed entity
    // (bfk.n, falling back to ave.i). Distance is eyes -> nearest hitbox point; the range is
    // the real client interaction reach (PlayerControllerMP), never a fixed constant.
    private static double hudLastAttackRange = 3.0;
    private static boolean hudLastAttackWithinRange;
    private static boolean hudLastAttackTargetPlayer;

    // Ping spike detection: the last HUD_PING_SAMPLES pings, one sample per second, median
    // over the window, spike when the current value is more than twice the median.
    private static final int HUD_PING_SAMPLES = 15;
    private static final int HUD_PING_SPIKE_MIN_SAMPLES = 5;
    private static final int[] hudPingSamples = new int[HUD_PING_SAMPLES];
    private static final int[] hudPingScratch = new int[HUD_PING_SAMPLES];
    private static int hudPingSampleHead;
    private static int hudPingSampleCount;
    private static long hudPingSampleMillis;
    private static int hudPingCurrent = -1;
    private static int hudPingMedian = -1;
    private static boolean hudPingSpike;

    // ---- Lunar parity elements (research/82, indices 34..65) ----------------------------
    // Every store is fixed-size: a hostile server or a broken reflection can only fill a
    // bounded amount of memory, and each draw path fails soft back to hiding its element.

    private static final int HUD_KB_SAMPLES = 64;
    private static final float[] hudKbSpeed = new float[HUD_KB_SAMPLES];
    private static int hudKbHead;
    private static int hudKbCount;
    private static long hudKbLastMillis;

    // Momentum averaging ring (research/56 §3.17, averagingPeriod default 8).
    private static final int HUD_VEL_SAMPLES = 16;
    private static final float[] hudVelSamples = new float[HUD_VEL_SAMPLES];
    private static int hudVelHead;
    private static int hudVelCount;
    // Momentum#method4's own average: (average + sample) / 2 once per 1000/period ms.
    private static double hudVelAverageValue;
    private static long hudVelAverageMillis;

    // CPS separator line (Cps$Data#renderDecoration).
    private static boolean hudCpsSeparatorVisible;
    private static float hudCpsTextWidth;
    private static float hudCpsRightWidth;
    private static float hudCpsSuffixWidth;

    private static final int HUD_POTION_IDS = 32;
    private static final int[] hudPotionMaxTicks = new int[HUD_POTION_IDS];

    private static int hudCombo;
    private static int hudComboBest;
    private static long hudComboLastMillis;

    private static long hudTotemUntilMillis;
    private static long hudTotemStartMillis;
    private static int hudTotemLastCount = -1;
    private static float hudTotemLastHealth = -1.0f;
    private static final boolean[] hudPotionActive = new boolean[HUD_POTION_IDS];

    private static long hudStopwatchStartMillis;
    private static long hudStopwatchAccumMillis;
    private static boolean hudStopwatchRunning;
    private static int hudStopwatchLastAuto;

    // Reflection handles: one lazy resolve each, never more than one lookup per JVM.
    private static boolean hudOverlayFieldsResolved;
    private static java.lang.reflect.Field hudActionField;
    private static java.lang.reflect.Field hudActionTimeField;
    private static java.lang.reflect.Field hudActionVisibleField;
    private static java.lang.reflect.Field hudTitleField;
    private static java.lang.reflect.Field hudSubtitleField;
    private static java.lang.reflect.Field hudTitleTimeField;
    private static java.lang.reflect.Field hudTitleColorField;
    private static java.lang.reflect.Field hudSubtitleColorField;
    private static java.lang.reflect.Field hudBossField;
    private static java.lang.reflect.Field hudTabHeaderField;
    private static java.lang.reflect.Field hudTabFooterField;
    private static boolean hudHealthFieldResolved;
    private static java.lang.reflect.Field hudHealthField;
    private static boolean hudFovResolved;
    private static java.lang.reflect.Method hudFovMethod;
    // Game-data reflection, resolved once. Targets verified against 1.8.9.jar with javap:
    //   bfr.o  private bga  RenderGlobal.viewFrustum
    //   bfk.n  private pk   EntityRenderer.pointedEntity
    //   OjbsScreen.hudEditMode  private boolean (the HUD layout editor session flag)
    private static boolean hudGameFieldsResolved;
    private static java.lang.reflect.Field hudViewFrustumField;
    private static java.lang.reflect.Field hudPointedEntityField;
    private static boolean hudEditorFieldResolved;
    private static java.lang.reflect.Field hudEditorModeField;

    // Server favicon: one texture re-uploaded only when ServerData's icon string changes.
    private static final int HUD_SERVER_ICON_MAX = 64;
    private static final int HUD_SERVER_ICON_MAX_CHARS = 256 * 1024;
    private static int hudServerIconGlId;
    private static int hudServerIconW;
    private static int hudServerIconH;
    private static String hudServerIconSource = "";

    // ArmorstatusProtection line, rebuilt on every armour measure (EPF from the worn
    // pieces), hashed by the element's live signature so an enchant change repaints.
    private static String hudArmorProtectionText = "";

    private static final String[] hudTabNames = new String[80];
    private static final int[] hudTabPings = new int[80];
    private static final int[] hudTabColors = new int[80];
    private static int hudTabCount;
    private static String hudTabHeader;
    private static String hudTabFooter;
    private static int hudTabColW;
    private static int hudTabColumns;
    private static int hudTabRows;

    private static final int HUD_POTION_TIMER_MAX = 12;
    private static final int[] hudPotionTimerIds = new int[HUD_POTION_TIMER_MAX];
    private static final int[] hudPotionTimerLeft = new int[HUD_POTION_TIMER_MAX];
    private static final int[] hudPotionTimerTop = new int[HUD_POTION_TIMER_MAX];
    private static int hudPotionTimerCount;

    // ---- Team view: in-world team markers -> HUD list + screen-edge arrows ---------------
    // Rows come from OjbsWorld's team marker store (uuid|name|x|y|z|health|maxHealth|
    // colorArgb|dimension), read once per layout pass into fixed parallel arrays. The list
    // is sorted into a bounded index order and drawn as one text row per teammate plus a
    // health bar; off-view teammates get a small arrow on the screen border. Semantics
    // mirror crates/ojbs-core/src/teamview.rs: yaw-relative bearing, dimension mismatch
    // means no distance/bearing, 0.5/0.25 health thresholds, nearest-first order (the
    // distance here is the full 3D separation, like OjbsWorld's own team labels).
    private static final int TEAM_VIEW_MAX = 64;
    private static final int TEAM_VIEW_DIM_ANY = Integer.MIN_VALUE;
    private static final int TEAM_VIEW_DIM_UNKNOWN = Integer.MAX_VALUE;
    private static final int TEAM_VIEW_SORT_DISTANCE = 0;
    private static final int TEAM_VIEW_SORT_NAME = 1;
    private static final int TEAM_VIEW_SORT_HEALTH = 2;
    private static final int TEAM_VIEW_SIDES = 4;
    private static final int TEAM_VIEW_EDGE_MARGIN = 12;
    private static final float TEAM_VIEW_ARROW = 6.0f;

    private static final String[] teamViewNames = new String[TEAM_VIEW_MAX];
    private static final String[] teamViewLabels = new String[TEAM_VIEW_MAX];
    private static final int[] teamViewColors = new int[TEAM_VIEW_MAX];
    private static final float[] teamViewDistances = new float[TEAM_VIEW_MAX];
    private static final float[] teamViewHealth = new float[TEAM_VIEW_MAX];
    private static final float[] teamViewBearings = new float[TEAM_VIEW_MAX];
    private static final boolean[] teamViewHasBearing = new boolean[TEAM_VIEW_MAX];
    private static final int[] teamViewOrder = new int[TEAM_VIEW_MAX];
    private static final int[] teamViewSideCount = new int[TEAM_VIEW_SIDES];
    private static int teamViewCount;
    private static double teamViewLocalX;
    private static double teamViewLocalY;
    private static double teamViewLocalZ;
    private static float teamViewYaw;
    private static int teamViewPlayerDimension = TEAM_VIEW_DIM_UNKNOWN;
    private static boolean teamViewLocalKnown;
    private static boolean teamViewShowHealth;
    private static final StringBuilder TEAM_VIEW_SCRATCH = new StringBuilder(96);

    private static boolean hudItemPrevTexture;
    private static boolean hudItemPrevDepth;
    private static boolean hudItemPrevLighting;

    private static final String[] HUD_BEDWARS_KEYS = {
        "bed wars", "bedwars", "kills", "beds", "wins", "final", "streak", "winstreak"
    };
    private static final String[] HUD_SKYBLOCK_KEYS = {
        "skyblock", "purse", "bits", "defense", "mana", "health", "speed", "strength",
        "wisdom", "profile"
    };

    // HSB scratch for chroma (no allocation per character).
    private static float hudHsbHue;
    private static float hudHsbSaturation;
    private static float hudHsbBrightness;

    static {
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            hudElementEnabled[i] = true;
            hudElementScale[i] = 1.0f;
            hudElementAlign[i] = HUD_ALIGN_LEFT;
            hudElementBackground[i] = true;
            hudElementShadow[i] = true;
            hudElementRounded[i] = true;
            hudElementChromaSpeed[i] = 40;
            hudElementChromaType[i] = HUD_CHROMA_WAVE;
            hudBorderThickness[i] = HUD_BORDER_THICKNESS;
            hudElementTextColor[i] = HUD_TEXT_COLOR;
            hudElementPanelColor[i] = HUD_PANEL_COLOR;
            hudElementBorderColor[i] = HUD_BORDER_COLOR;
        }
        // ---- Lunar HUD defaults ----------------------------------------------------------
        // Single source: research/data/lunar-hud-defaults.json. crates/ojbs-core/src/
        // modules.rs applies the same table; change the JSON first, then regenerate this
        // block, never hand-edit one side.
        //
        // One row per helper element:
        //   index|Lunar element id|anchor|dx|dy|scale|background|border|textShadow|rounded
        // - anchor is Lunar's persisted id, all ten values used verbatim. modules.rs's
        //   five-value Anchor cannot express topCenter, middleLeft, middleRight,
        //   bottomCenterLeft or bottomCenterRight; the helper has all ten internally.
        // - dx/dy are Lunar's raw offsets, applied as origin + offset. Never convert to
        //   inward-positive: that is a second implementation of the same maths and the
        //   place a bottom-centre sign bug hides.
        // - scale is HudElementBase's default; every Lunar element ships 1.0.
        // - T/F apply a declared boolean. '.' means the JSON is null, so the framework
        //   default stands (background on, border off, text shadow on, rounded on).
        // - '-' as the Lunar id means the element has no JSON row: ours-only, or a
        //   family aggregate (hypixel-bedwars, skyblock) with no single row. Its own
        //   geometry stands.
        // enabled is deliberately not in this table: it follows the sparse port profile
        // below, exactly like modules.rs's SPARSE_PROFILE_ON.
        String[] lunarDefaults = {
            // Lunar HUD rows 0..22.
            "0|-|topLeft|14|14|1|.|.|.|.",                          // watermark (ours)
            "1|CLOCK|topRight|0|0|1|.|.|.|.",                       // clock
            "2|CPS|topLeft|0|0|1|T|F|T|.",                          // cps
            "3|KEYSTROKES|topLeft|0|0|1|.|F|F|.",                   // keystrokes
            "4|COORDINATES|topLeft|0|0|1|T|F|T|.",                  // coordinates
            "5|DIRECTION_HUD|topCenter|0|0|1|F|F|F|.",              // direction
            "6|FPS|topLeft|0|0|1|.|.|.|.",                          // fps
            "7|PING_HUD|topLeft|0|0|1|T|F|T|.",                     // ping
            "8|class:ArmorStatusHud|bottomRight|0|0|1|.|.|.|.",     // armor-status
            "9|class:Potioneffects4|middleLeft|0|0|1|.|.|.|.",      // potion-effects
            "10|SATURATION_HUD_CHILD|topRight|0|0|1|.|.|.|.",       // saturation
            "11|POTION_COUNTER|topCenter|0|62|1|T|F|T|.",           // potion-counter
            "12|DAY_COUNTER|topCenter|0|0|1|T|F|T|.",                // day-counter
            "13|SERVER_ADDRESS|topLeft|0|0|1|T|F|T|.",              // server-address
            "14|MEMORY|topRight|0|0|1|T|F|T|.",                     // memory
            "15|PLAYTIME|topLeft|0|0|1|.|.|.|.",                    // playtime
            "16|MOMENTUM|topLeft|0|0|1|.|.|.|.",                    // velocity
            "17|REACH_DISPLAY|topLeft|0|0|1|.|.|.|.",               // reach
            "18|SCOREBOARD|middleRight|0|0|1|.|F|F|.",              // scoreboard
            "19|-|bottomRight|-24|-160|1|.|.|.|.",                   // staff_list
            "20|ITEM_COUNTER|topLeft|0|0|1|T|F|.|.",                // item_counter
            "21|-|bottomLeft|20|-152|1|.|.|.|.",                     // xp_bar
            "22|-|bottomLeft|20|-184|1|.|.|.|.",                     // food_bar
            // OneClient additions, 23..33 (research/71 §6; no Lunar row).
            "23|-|topRight|-14|230|1|.|.|.|.",                       // tps
            "24|-|bottomRight|-24|-220|1|.|.|.|.",                   // mouse-strokes
            "25|-|bottomLeft|20|-216|1|.|.|.|.",                     // block-place-count
            "26|-|bottomRight|-24|-260|1|.|.|.|.",                   // item-tracker
            "27|-|topLeft|14|358|1|.|.|.|.",                         // item-lore
            "28|-|topLeft|14|394|1|.|.|.|.",                         // in-game-time
            "29|-|topLeft|14|430|1|.|.|.|.",                         // custom-text
            "30|-|topLeft|14|466|1|.|.|.|.",                         // c-counter
            "31|-|topLeft|14|502|1|.|.|.|.",                         // entity-counter
            "32|-|bottomRight|-24|-300|1|.|.|.|.",                   // inventory-grid
            "33|-|bottomRight|-24|-380|1|.|.|.|.",                   // player-preview
            // Lunar parity elements, 34..65 (research/82).
            "34|BOSSBAR|topCenter|0|1|1|.|.|.|.",                    // bossbar
            "35|ACTION_BAR|bottomCenterRight|0|-61|1|.|.|.|.",       // action-bar
            "36|TITLES|middleCenter|0|0|1|.|.|.|.",                  // titles
            "37|-|middleCenter|0|0|1|.|.|.|.",                       // crosshair
            "38|-|topRight|-14|14|1|.|.|.|.",                        // item-physics
            "39|-|topLeft|14|14|1|.|.|.|.",                          // team-view
            "40|-|topLeft|14|50|1|.|.|.|.",                          // weather-changer
            "41|COMBO|topRight|0|0|1|.|.|.|.",                       // combo
            "42|-|topLeft|14|122|1|.|.|.|.",                         // fov
            "43|-|bottomLeft|20|-20|1|.|.|.|.",                      // inventory-mod
            "44|-|topCenter|0|60|1|.|.|.|.",                         // tab-list
            "45|-|topLeft|14|158|1|.|.|.|.",                         // nametag
            "46|-|topRight|-14|266|1|.|.|.|.",                       // tooltip-preview
            "47|class:PvpInfoStatHud|topRight|0|0|1|T|F|T|.",       // pvp-info
            "48|-|topLeft|14|230|1|.|.|.|.",                         // stopwatch
            "49|-|bottomRight|-24|-120|1|.|.|.|.",                   // markers
            "50|-|topCenter|0|30|1|.|.|.|.",                         // locator-bar
            "51|MINIMAP|topRight|0|0|1|.|T|.|.",                     // minimap
            "52|WAILA|topLeft|0|0|1|T|F|T|.",                        // waila
            "53|KNOCKBACK_GROUND_GRAPH|topLeft|70|70|1|.|.|.|.",     // knockback-ground-graph
            "54|-|middleCenter|0|-22|1|.|.|.|.",                     // knockback-jump-timing
            "55|-|topLeft|14|338|1|.|.|.|.",                         // cosmetics-debug-waila (ours)
            "56|-|topLeft|14|266|1|.|.|.|.",                         // hypixel-bedwars (family)
            "57|-|topLeft|14|302|1|.|.|.|.",                         // skyblock (family)
            "58|TOTEM_ANIMATION_OVERLAY_CHILD|topCenter|0|0|1|.|.|.|.", // totem-animation
            "59|-|bottomLeft|20|-120|1|.|.|.|.",                     // sticky-notes
            "60|-|bottomCenterRight|0|-20|1|.|.|.|.",                // hotbar-customizer
            "61|INVENTORY_HUD|topLeft|0|0|1|T|.|.|.",                // inventory-hud
            "62|-|middleLeft|14|14|1|.|.|.|.",                       // potion-timers (ours)
            "63|-|topLeft|14|374|1|.|.|.|.",                         // arrow-counter (ours)
            "64|-|bottomLeft|20|-200|1|.|.|.|.",                     // chat
            "65|SCOREBOARD|middleRight|0|0|1|.|F|F|.",              // scoreboard-compact (alias)
            // Second parity pass, 66..69 (research/82 rows that were MISSING).
            "66|-|topLeft|14|410|1|.|.|.|.",                         // hurt-cam (readout)
            "67|COOLDOWNS|bottomCenterLeft|0|0|1|.|.|.|.",           // cooldowns
            "68|AUDIO_SUBTITLES|bottomRight|0|0|1|T|F|F|.",          // audio-subtitles
            "69|REPLAYMOD_RECORDING_INDICATOR_CHILD|topLeft|0|0|1|.|.|F|.", // replay-indicator
            // WebOSR host (ours): no Lunar HUD row, no panel of its own, bare quad.
            "70|-|topLeft|0|0|1|F|F|F|.",
        };
        hudApplyLunarDefaults(lunarDefaults);
        // Enabled is the sparse HUD port profile, the same set modules.rs ships
        // (SPARSE_PROFILE_ON): coordinates, direction, armor-status, potion-effects,
        // saturation and scoreboard are on; every other HUD mod is off. bossbar and
        // titles are catalog rows in modules.rs, not implemented HUD rows, so they are
        // set here directly - the JSON's constructor default is on for both.
        boolean[] lunarEnabled = new boolean[HUD_ELEMENT_COUNT];
        lunarEnabled[4] = true;    // coordinates
        lunarEnabled[5] = true;    // direction-hud
        lunarEnabled[8] = true;    // armorstatus
        lunarEnabled[9] = true;    // potion-effects
        lunarEnabled[18] = true;   // scoreboard
        lunarEnabled[34] = true;   // bossbar (catalog row in modules.rs)
        lunarEnabled[36] = true;   // titles (catalog row in modules.rs)
        // SPARSE_PROFILE_OVERRIDES, mirrored from modules.rs: the two deliberate
        // divergences from the JSON's constructor defaults. PING_HUD ships on and
        // stays off here; SATURATION_HUD_CHILD ships off and stays on here.
        lunarEnabled[7] = false;   // ping
        lunarEnabled[10] = true;   // saturation
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            hudElementEnabled[i] = lunarEnabled[i];
        }
        // Per-element option defaults, same values as research/71 §6.
        hudOptionDefault(23, OPT_FORMAT, "TPS: #tps");
        hudOptionDefault(23, OPT_DECIMALS, "1");
        hudOptionDefault(23, OPT_COLOR_BY_VALUE, "false");
        hudOptionDefault(23, OPT_WINDOW, "1");
        hudOptionDefault(24, OPT_DOT_TYPE, "DOT");
        hudOptionDefault(24, OPT_SCALE, "60");
        hudOptionDefault(24, OPT_SNAKE_MS, "750");
        hudOptionDefault(24, OPT_DOT_RADIUS, "9");
        hudOptionDefault(24, OPT_SNAKE_THICKNESS, "5");
        hudOptionDefault(24, OPT_DRAW_HEAD, "true");
        hudOptionDefault(24, OPT_DOT_COLOR, "0xFFFF5555");
        hudOptionDefault(24, OPT_HEAD_COLOR, "0xFF55FFFF");
        hudOptionDefault(24, OPT_RAW_INPUT, "false");
        hudOptionDefault(25, OPT_INTERVAL, "1000");
        hudOptionDefault(25, OPT_SHOW_LABEL, "true");
        hudOptionDefault(26, OPT_DISPLAY_TIME, "5");
        hudOptionDefault(26, OPT_MAX_ENTRIES, "5");
        hudOptionDefault(26, OPT_SHOW_ICON, "true");
        hudOptionDefault(26, OPT_SHOW_NAME, "true");
        hudOptionDefault(26, OPT_NEWEST_FIRST, "true");
        hudOptionDefault(26, OPT_COMBINE, "true");
        hudOptionDefault(26, OPT_GAINED_COLOR, "0xFF55FF55");
        hudOptionDefault(26, OPT_LOST_COLOR, "0xFFFF5555");
        hudOptionDefault(27, OPT_SHOW_NAME, "true");
        hudOptionDefault(27, OPT_REMOVE_EMPTY, "true");
        hudOptionDefault(27, OPT_MAX_LINES, "0");
        hudOptionDefault(27, OPT_LINE_COLOR, "-1");
        hudOptionDefault(28, OPT_TWELVE_HOUR, "false");
        hudOptionDefault(28, OPT_SHOW_LABEL, "false");
        hudOptionDefault(29, OPT_TEXT, "ojbs");
        hudOptionDefault(29, OPT_CASE, "NONE");
        hudOptionDefault(29, OPT_COLOR, "-1");
        hudOptionDefault(30, OPT_PREFIX, "C: ");
        hudOptionDefault(31, OPT_SHOW_TOTAL, "true");
        hudOptionDefault(31, OPT_SHOW_TYPES, "false");
        hudOptionDefault(31, OPT_MAX_TYPES, "5");
        hudOptionDefault(32, OPT_TYPE, "PLAYER");
        hudOptionDefault(32, OPT_SHOW_TITLE, "true");
        hudOptionDefault(32, OPT_SLOT_BOUNDS, "false");
        hudOptionDefault(32, OPT_SLOT_COLOR, "0x60000000");
        hudOptionDefault(32, OPT_SLOT_RADIUS, "0");
        hudOptionDefault(33, OPT_PAPER_DOLL, "false");
        hudOptionDefault(33, OPT_NAMETAG, "false");
        hudOptionDefault(33, OPT_ROTATION, "180");
        hudOptionDefault(33, OPT_PITCH, "0");
        hudOptionDefault(33, OPT_MODEL_SCALE, "30");
        hudOptionDefault(33, OPT_MODEL_W, "40");
        hudOptionDefault(33, OPT_MODEL_H, "60");
        // Lunar parity elements: each element interprets its own slots (research/56 §2).
        hudOptionDefault(34, OPT_SHOW_NAME, "true");        // renderBossText
        hudOptionDefault(34, OPT_SHOW_LABEL, "true");       // renderBar
        hudOptionDefault(34, OPT_MAX_ENTRIES, "1");
        hudOptionDefault(35, OPT_SHOW_LABEL, "false");      // lockToVanillaPosition
        hudOptionDefault(36, OPT_SHOW_TITLE, "true");
        hudOptionDefault(36, OPT_SHOW_NAME, "true");        // showSubtitle
        hudOptionDefault(36, OPT_SHOW_LABEL, "true");       // keepTitleCentered
        hudOptionDefault(5, OPT_TYPE, "NORMAL");             // compass style (LEGACY = compass.png)
        hudOptionDefault(9, OPT_SCALE, "1");                  // potion icon scale
        hudOptionDefault(37, OPT_SCALE, "1");               // thickness
        hudOptionDefault(37, OPT_MODEL_W, "4");            // bar width
        hudOptionDefault(37, OPT_MODEL_H, "4");            // bar height
        hudOptionDefault(37, OPT_INTERVAL, "0");            // gap
        hudOptionDefault(37, OPT_DOT_RADIUS, "3");          // dot size
        hudOptionDefault(37, OPT_SLOT_COLOR, "0x88000000"); // outline colour
        hudOptionDefault(37, OPT_COMBINE, "true");          // gridStretch
        hudOptionDefault(37, OPT_TYPE, "VANILLA");          // VANILLA sheet crosshair / CUSTOM bars
        hudOptionDefault(38, OPT_ROTATION, "0.5");          // rotationSpeed
        hudOptionDefault(39, OPT_MAX_ENTRIES, "12");
        hudOptionDefault(39, OPT_TEAM_SHOW_HEALTH, "true");
        hudOptionDefault(39, OPT_TEAM_SHOW_DISTANCE, "true");
        hudOptionDefault(39, OPT_TEAM_SHOW_DIMENSION, "true");
        hudOptionDefault(39, OPT_TEAM_SORT, "distance");
        hudOptionDefault(39, OPT_TEAM_SHOW_EDGES, "true");
        hudOptionDefault(41, OPT_INTERVAL, "4000");         // combo timeout ms (80 ticks)
        hudOptionDefault(42, OPT_DECIMALS, "0");
        hudOptionDefault(43, OPT_TYPE, "HOTBAR");
        hudOptionDefault(44, OPT_MAX_ENTRIES, "20");
        hudOptionDefault(45, OPT_MAX_ENTRIES, "8");
        hudOptionDefault(46, OPT_TYPE, "HELD");
        hudOptionDefault(48, OPT_INTERVAL, "0");            // stopwatch auto-reset seconds
        hudOptionDefault(49, OPT_MAX_ENTRIES, "8");
        hudOptionDefault(50, OPT_MAX_ENTRIES, "16");
        hudOptionDefault(51, OPT_SCALE, "64");
        hudOptionDefault(51, OPT_DOT_RADIUS, "32");
        hudOptionDefault(52, OPT_MAX_LINES, "2");
        hudOptionDefault(53, OPT_SCALE, "70");
        hudOptionDefault(56, OPT_MAX_LINES, "8");
        hudOptionDefault(57, OPT_MAX_LINES, "8");
        hudOptionDefault(59, OPT_TEXT, "note");
        hudOptionDefault(59, OPT_COLOR, "0xFF3A2E00");
        hudOptionDefault(62, OPT_MAX_ENTRIES, "8");
        hudOptionDefault(63, OPT_SHOW_LABEL, "true");
        hudOptionDefault(64, OPT_MAX_LINES, "8");
        hudOptionDefault(65, OPT_SHOW_LABEL, "false");
        // ---- Lunar option defaults, exact values from research/56 §2-§3 ------------------
        // The shared slot ids carry Lunar's option names per element; the draw reads the
        // same slot it documents. One slot means something different per element by design.
        hudOptionDefault(6, OPT_SHOW_NAME, "true");          // showFPSText
        hudOptionDefault(6, OPT_NEWEST_FIRST, "false");       // reverseOrder
        hudOptionDefault(2, OPT_SHOW_NAME, "true");           // showCPSText
        hudOptionDefault(2, OPT_NEWEST_FIRST, "false");       // reverseText
        hudOptionDefault(2, OPT_SHOW_ICON, "false");          // rightClick
        hudOptionDefault(2, OPT_COLOR_BY_VALUE, "false");     // ignoreCancelledClicks
        hudOptionDefault(2, OPT_LINE_COLOR, "0xFF202020");    // lineColor
        hudOptionDefault(3, OPT_TYPE, "FULL");                // FULL / COMPACT
        hudOptionDefault(3, OPT_SHOW_NAME, "true");           // mouse tracker
        hudOptionDefault(4, OPT_DECIMALS, "2");               // decimalPlaces
        hudOptionDefault(4, OPT_SHOW_LABEL, "true");          // showLabel
        hudOptionDefault(4, OPT_SHOW_NAME, "true");           // cardinalDirection
        hudOptionDefault(4, OPT_COMBINE, "true");             // directionAffect
        hudOptionDefault(4, OPT_SHOW_TOTAL, "false");         // decimalCoordinates
        hudOptionDefault(7, OPT_SHOW_LABEL, "true");          // background
        hudOptionDefault(7, OPT_SHOW_ICON, "false");          // icon
        hudOptionDefault(7, OPT_NEWEST_FIRST, "true");        // brackets
        hudOptionDefault(7, OPT_COLOR_BY_VALUE, "true");      // dynamicPingColor
        hudOptionDefault(9, OPT_TYPE, "NORMAL");              // NORMAL / MINIMAL / VANILLA
        hudOptionDefault(9, OPT_SHOW_NAME, "true");           // potionBlink
        hudOptionDefault(9, OPT_INTERVAL, "10");              // blinkDuration (ticks)
        hudOptionDefault(8, OPT_SHOW_ICON, "true");           // itemCount
        hudOptionDefault(8, OPT_SHOW_NAME, "false");          // itemName
        hudOptionDefault(8, OPT_COMBINE, "true");             // damageOverlay
        hudOptionDefault(8, OPT_TYPE, "NORMAL");              // vanillaMode
        hudOptionDefault(8, OPT_SHOW_TOTAL, "true");          // hotbarAnchor
        hudOptionDefault(18, OPT_LINE_COLOR, "0x50000000");   // headerColor
        hudOptionDefault(18, OPT_SHOW_LABEL, "true");         // displayToggleMessage
        hudOptionDefault(18, OPT_SHOW_NAME, "true");          // synthetic objective when none
        hudOptionDefault(1, OPT_TWELVE_HOUR, "true");         // militaryTime=false
        hudOptionDefault(1, OPT_SHOW_LABEL, "true");          // showAmPm
        hudOptionDefault(17, OPT_INTERVAL, "4000");           // discard after 4 s (80 ticks)
        hudOptionDefault(17, OPT_SHOW_NAME, "false");         // hideZero (Lunar default false)
        hudOptionDefault(17, OPT_NEWEST_FIRST, "false");      // reverseOrder
        hudOptionDefault(14, OPT_TYPE, "PERCENTAGE");         // Memory.displayMode
        hudOptionDefault(4, OPT_FORMAT, "VERTICAL");          // Coordinates.mode
        hudOptionDefault(4, OPT_SHOW_TYPES, "true");           // showC (active renderers)
        hudOptionDefault(4, OPT_MAX_TYPES, "true");            // showBiome
        hudOptionDefault(8, OPT_MAX_LINES, "false");           // protection child
        hudOptionDefault(12, OPT_SHOW_TOTAL, "false");         // useWorldType (day cycle time)
        hudOptionDefault(16, OPT_SHOW_TOTAL, "false");        // useGroundSpeed
        hudOptionDefault(16, OPT_SHOW_NAME, "false");         // useAverageVelocity
        hudOptionDefault(16, OPT_WINDOW, "8");                // averagingPeriod
        hudOptionDefault(10, OPT_SHOW_LABEL, "true");         // showSaturationOverlay
        hudOptionDefault(10, OPT_COLOR, "0xFFFFC600");        // saturationColor
        hudOptionDefault(10, OPT_COMBINE, "false");           // useInverseColor
        hudOptionDefault(20, OPT_SHOW_ICON, "true");          // renderItemIcon
        hudOptionDefault(13, OPT_SHOW_ICON, "true");          // serverIcon
        hudOptionDefault(66, OPT_INTERVAL, "1.0");            // hurtShakingIntensity
        hudOptionDefault(66, OPT_SHOW_LABEL, "false");        // disableHurtCam
        hudOptionDefault(67, OPT_MAX_ENTRIES, "8");
        hudOptionDefault(67, OPT_SHOW_ICON, "true");
        hudOptionDefault(68, OPT_MAX_LINES, "4");
        hudOptionDefault(68, OPT_DISPLAY_TIME, "3000");
        hudOptionDefault(69, OPT_SHOW_LABEL, "true");
        // Draw-path audit: one boolean per element, checked once at class init. The table
        // is also read by the draw switch's default branch, so an element that promises a
        // custom body and loses its case is caught instead of drawing a wrong panel.
        int hudDrawPathMisses = 0;
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            String id = hudElementIds[i];
            boolean duplicate = false;
            for (int j = 0; j < i; j++) {
                if (id != null && id.equals(hudElementIds[j])) {
                    duplicate = true;
                    break;
                }
            }
            byte path = hudElementPathOf(i);
            hudElementHasDrawPath[i] = id != null && !id.isEmpty() && !duplicate
                    && path != HUD_PATH_NONE;
            if (!hudElementHasDrawPath[i]) {
                hudDrawPathMisses++;
            }
        }
        if (hudDrawPathMisses > 0) {
            System.err.println("[ojbs] hud: " + hudDrawPathMisses
                    + " element(s) have no draw path; they stay hidden");
        }
        // One-char strings and the quarter-disc arc table, built once per JVM.
        for (int c = 0; c < HUD_ASCII.length; c++) {
            HUD_ASCII[c] = String.valueOf((char) c);
        }
        for (int k = 0; k <= 4; k++) {
            HUD_ARC_X[k] = (float) Math.cos(k * Math.PI / 8.0);
            HUD_ARC_Y[k] = (float) Math.sin(k * Math.PI / 8.0);
        }
        // Scoreboard draws its own header/body panels and text inset: Lunar body 0x50000000.
        hudElementBackground[18] = false;
        hudElementShadow[18] = false;
        hudElementPanelColor[18] = HUD_SCOREBOARD_COLOR;
        // Direction HUD defaults: background off, text shadow off (DirectionHud).
        hudElementBackground[5] = false;
        hudElementShadow[5] = false;
        // Armor status draws its own panel with Lunar's 4 px total pad.
        hudElementBackground[8] = false;
        // Parity elements that draw their own geometry instead of a text panel.
        hudElementBackground[34] = false; // bossbar draws the Lunar bar itself
        hudElementBackground[37] = false; // crosshair is bare bars
        hudElementBackground[38] = false; // held-item preview
        hudElementBackground[44] = false; // tab list draws its own 0x80000000 panel
        hudElementBackground[46] = false; // tooltip draws the vanilla tooltip panel
        hudElementBackground[51] = false; // minimap draws its own frame
        hudElementBackground[53] = false; // knockback graph draws its own axes
        hudElementBackground[58] = false; // totem animation is an overlay
        hudElementBackground[59] = false; // sticky note is its own yellow panel
        hudElementBackground[60] = false; // hotbar strip draws slot boxes
        hudElementBackground[65] = false; // compact scoreboard draws its own panel
        hudElementShadow[34] = false;
        hudElementShadow[65] = false; // Lunar scoreboard text has no shadow
        // Vanilla merge: elements dodge vanilla footprints by default, chat excluded so
        // transient messages never move the HUD. Every switch is overridable through the
        // setHudElementMergeMode / setVanillaHudElementEnabled API.
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            hudElementMerge[i] = HUD_MERGE_MOVE;
        }
        for (int i = 0; i < VANILLA_HUD_COUNT; i++) {
            vanillaHudEnabled[i] = i != VANILLA_CHAT;
        }
    }

    // Scratch buffers for GL state save/restore. Allocated lazily on the first drawHud call
    // (render thread only), never in <clinit>, so class initialization does not touch LWJGL
    // and the string setters work in a headless VM without LWJGL on the classpath.
    private static FloatBuffer colorBuf;
    private static FloatBuffer lineBuf;
    private static IntBuffer intBuf;

    private OjbsHelper() {
    }

    public static void setHudEnabled(boolean enabled) {
        hudEnabled = enabled;
        hudMarkDirty();
    }

    /**
     * Editor-open flag pushed by the agent while the HUD editor is up. Lunar forces
     * hidden elements visible in the editor ({@code axqoekpmypkney(editor=true)}) and
     * injects dummy potion entries; TITLES is the one element that honours its own
     * {@code showInHudEditor} option instead.
     */
    public static void setHudEditorOpen(boolean open) {
        hudEditorOpen = open;
        hudMarkDirty();
    }

    public static boolean getHudEditorOpen() {
        return hudEditorOpen;
    }

    /** Single trimmed line under the watermark; null or blank hides it. Never throws. */
    public static void setHudCosmetics(String line) {
        String value = line == null ? "" : line.trim();
        int nl = value.indexOf('\n');
        if (nl >= 0) {
            value = value.substring(0, nl).trim();
        }
        int cr = value.indexOf('\r');
        if (cr >= 0) {
            value = value.substring(0, cr).trim();
        }
        if (value.length() > 96) {
            value = value.substring(0, 93) + "...";
        }
        hudCosmetics = value;
        hudMarkDirty();
    }

    public static String getHudCosmetics() {
        return hudCosmetics;
    }

    /** Multi-line appearance panel text ({@code \n} separated); null becomes empty. Never throws. */
    public static void setCosmeticsPanel(String text) {
        if (text == null) {
            cosmeticsPanel = "";
            return;
        }
        cosmeticsPanel = text.replace("\r\n", "\n").replace('\r', '\n');
        hudMarkDirty();
    }

    public static String getCosmeticsPanel() {
        return cosmeticsPanel;
    }

    // ---- Mod menu model ------------------------------------------------------------------
    // The helper has no handle on the Rust registry, so the menu model is pushed in from the
    // agent: mod rows, per-mod option specs and the pending edit list Rust drains later.
    // Every store is bounded and every setter is null-safe; OjbsScreen only reads snapshots.

    /** Maximum mod rows accepted by {@link #setModTable(String[])}; also the editor capacity. */
    public static final int MAX_MODS = 96;
    /** Maximum option specs accepted per mod by {@link #setOptionSpec(String, String[])}. */
    public static final int MAX_OPTION_SPECS = 256;
    /** Maximum pending edits kept by {@link #addModEdit(String, String, String)}. */
    public static final int MAX_MOD_EDITS = 64;

    private static final int MAX_MENU_ID_LENGTH = 32;
    private static final int MAX_MENU_NAME_LENGTH = 48;
    private static final int MAX_MENU_VALUE_LENGTH = 64;
    /** Mod row: {@code id|name|enabled|category|optionCount|keybind}. */
    public static final int MOD_ROW_FIELDS = 6;
    /**
     * Option spec: {@code key|type|value|default|min|max|label}.
     * <ul>
     *   <li>{@code boolean}: value {@code true|false}, min/max ignored.</li>
     *   <li>{@code int} (also {@code integer}, {@code long}, {@code short}, {@code byte}):
     *       value in min..max, step 1.</li>
     *   <li>{@code float} (also {@code number}, {@code double}): value in min..max, step
     *       {@code (max-min)/100} floored at 0.01.</li>
     *   <li>{@code enum}: value is the selected choice, default is the comma-separated
     *       choice list, min/max are the first/last choice indexes.</li>
     *   <li>{@code color}: value is an ARGB hex string; {@code colour} is accepted as an
     *       alias so the screen's HSV picker sees the row.</li>
     * </ul>
     */
    public static final int OPTION_SPEC_FIELDS = 7;
    /**
     * The 9-field wire form ({@code type|key|display|value|min|max|step|enumValues|flags},
     * see {@code crates/ojbs-core/src/options/wire.rs}) is also accepted: it is decoded,
     * its value is applied to the matching HUD element, and it is folded onto the 7-field
     * row above for the screen.
     */
    public static final int OPTION_SPEC_WIRE_FIELDS = 9;

    private static final Object MENU_LOCK = new Object();
    private static volatile String[] modTable = defaultModTable();
    private static volatile int modTableRevision = 1;
    private static final String[] optionModIds = new String[MAX_MODS];
    private static final String[][] optionSpecs = new String[MAX_MODS][];
    private static volatile int optionRevision = 1;
    private static final String[] modEdits = new String[MAX_MOD_EDITS];
    private static volatile int modEditCount;

    /** Profile name shown in the menu header; blank falls back to "Default". */
    private static volatile String profileName = "Default";

    // Menu settings flipped from the Settings tab (index order matches getSettingLabel).
    public static boolean settingCompactRows;
    public static boolean settingShowCounts = true;
    public static boolean settingShowBadges = true;
    public static boolean settingFooterHints = true;

    /** Replaces the mod table. Rows are {@code id|name|enabled|category|optionCount|keybind};
     *  malformed rows are dropped, at most {@link #MAX_MODS} are kept, and an empty result
     *  restores the built-in 23-mod default. Never throws. */
    public static void setModTable(String[] rows) {
        String[] clean = new String[MAX_MODS];
        int n = 0;
        boolean pushed = false;
        if (rows != null) {
            for (int i = 0; i < rows.length && n < MAX_MODS; i++) {
                String row = sanitizeModRow(rows[i]);
                if (row != null) {
                    clean[n++] = row;
                    pushed = true;
                }
            }
        }
        if (n == 0) {
            String[] defaults = defaultModTable();
            for (int i = 0; i < defaults.length && n < MAX_MODS; i++) {
                clean[n++] = defaults[i];
            }
        }
        String[] snapshot = new String[n];
        System.arraycopy(clean, 0, snapshot, 0, n);
        synchronized (MENU_LOCK) {
            modTable = snapshot;
            modTableRevision++;
        }
        if (pushed) {
            // Only a caller-pushed table drives element visibility; restoring the
            // built-in default table is a menu reset, not a HUD change.
            hudApplyModTable(snapshot);
        }
    }

    /**
     * Mirrors each pushed mod row onto its HUD element: the row's enabled flag becomes the
     * element's visibility unless {@link #setHudElementEnabled(String, boolean)} was called.
     * Ids match exactly, then by alphanumeric form ("armorstatus" covers "armor-status"),
     * then through {@link #HUD_MOD_ALIASES}. Bounded by {@link #MAX_MODS} rows.
     */
    private static void hudApplyModTable(String[] rows) {
        if (rows == null) {
            return;
        }
        boolean changed = false;
        for (int r = 0; r < rows.length && r < MAX_MODS; r++) {
            String row = rows[r];
            if (row == null) {
                continue;
            }
            String[] fields = row.split("\\|", -1);
            int i = hudIndexOfMod(fields.length > 0 ? fields[0] : null);
            if (i < 0 || hudEnabledOverride[i]) {
                continue;
            }
            boolean on = fields.length > 2 && "true".equalsIgnoreCase(fields[2].trim());
            if (hudElementEnabled[i] != on) {
                hudElementEnabled[i] = on;
                changed = true;
            }
        }
        if (changed) {
            hudMarkDirty();
        }
    }

    /** Copy of the current mod table (never null, never the internal array). */
    public static String[] getModTable() {
        String[] table = modTable;
        String[] copy = new String[table.length];
        System.arraycopy(table, 0, copy, 0, table.length);
        return copy;
    }

    /** Bumped on every {@link #setModTable(String[])} so the screen can reparse lazily. */
    public static int getModTableRevision() {
        return modTableRevision;
    }

    /** Stores one mod's option specs (capped at {@link #MAX_OPTION_SPECS}); null clears it. */
    public static void setOptionSpec(String modId, String[] specs) {
        String id = sanitizeId(modId);
        if (id == null) {
            return;
        }
        String[] clean = null;
        if (specs != null) {
            String[] tmp = new String[Math.min(specs.length, MAX_OPTION_SPECS)];
            int n = 0;
            for (int i = 0; i < specs.length && n < tmp.length; i++) {
                String spec = sanitizeOptionSpec(id, specs[i]);
                if (spec != null) {
                    tmp[n++] = spec;
                }
            }
            clean = new String[n];
            System.arraycopy(tmp, 0, clean, 0, n);
        }
        synchronized (MENU_LOCK) {
            int slot = indexOfModLocked(id);
            if (slot < 0) {
                slot = firstFreeOptionSlotLocked();
                if (slot < 0) {
                    return;
                }
                optionModIds[slot] = id;
            }
            optionSpecs[slot] = clean;
            optionRevision++;
        }
        // A pushed spec can change scale, colours, visibility or offsets, all of which the
        // HUD reads straight from the element arrays.
        hudMarkDirty();
    }

    /** Copy of one mod's option specs; falls back to the 4 generic defaults. Never null. */
    public static String[] getOptionSpec(String modId) {
        String id = sanitizeId(modId);
        if (id != null) {
            synchronized (MENU_LOCK) {
                int slot = indexOfModLocked(id);
                if (slot >= 0 && optionSpecs[slot] != null) {
                    String[] spec = optionSpecs[slot];
                    String[] copy = new String[spec.length];
                    System.arraycopy(spec, 0, copy, 0, spec.length);
                    return copy;
                }
            }
        }
        return defaultOptionSpec();
    }

    /** Bumped on every {@link #setOptionSpec(String, String[])}. */
    public static int getOptionRevision() {
        return optionRevision;
    }

    /**
     * Records one pending edit as {@code id|key|value}. Repeating the same id+key replaces the
     * earlier value in place; when the 64-entry ring is full the oldest entry is dropped.
     * Null or blank parts are ignored. Never throws.
     */
    public static void addModEdit(String modId, String key, String value) {
        String id = sanitizeId(modId);
        String k = sanitizeId(key);
        String v = sanitizeValue(value);
        if (id == null || k == null || v == null) {
            return;
        }
        String entry = id + "|" + k + "|" + v;
        String prefix = id + "|" + k + "|";
        synchronized (MENU_LOCK) {
            for (int i = 0; i < modEditCount; i++) {
                if (modEdits[i] != null && modEdits[i].startsWith(prefix)) {
                    modEdits[i] = entry;
                    return;
                }
            }
            if (modEditCount >= MAX_MOD_EDITS) {
                System.arraycopy(modEdits, 1, modEdits, 0, MAX_MOD_EDITS - 1);
                modEditCount = MAX_MOD_EDITS - 1;
            }
            modEdits[modEditCount++] = entry;
        }
    }

    /** Snapshot of the pending edits, entry 0 oldest; Rust drains and then clears them. */
    public static String[] getModEdits() {
        synchronized (MENU_LOCK) {
            String[] copy = new String[modEditCount];
            System.arraycopy(modEdits, 0, copy, 0, modEditCount);
            return copy;
        }
    }

    public static int getModEditCount() {
        return modEditCount;
    }

    public static void clearModEdits() {
        synchronized (MENU_LOCK) {
            for (int i = 0; i < MAX_MOD_EDITS; i++) {
                modEdits[i] = null;
            }
            modEditCount = 0;
        }
    }

    /** Header profile name, capped at 32 chars; blank becomes "Default". Never throws. */
    public static void setProfileName(String name) {
        String clean = cleanLine(name, MAX_MENU_ID_LENGTH);
        profileName = clean == null ? "Default" : clean;
    }

    public static String getProfileName() {
        return profileName;
    }

    // ---- Mod menu settings ---------------------------------------------------------------

    public static final int SETTING_COUNT = 4;

    public static boolean getSetting(int index) {
        switch (index) {
            case 0: return settingCompactRows;
            case 1: return settingShowCounts;
            case 2: return settingShowBadges;
            case 3: return settingFooterHints;
            default: return false;
        }
    }

    public static void setSetting(int index, boolean value) {
        switch (index) {
            case 0: settingCompactRows = value; break;
            case 1: settingShowCounts = value; break;
            case 2: settingShowBadges = value; break;
            case 3: settingFooterHints = value; break;
            default: break;
        }
    }

    public static String getSettingLabel(int index) {
        switch (index) {
            case 0: return "Compact rows";
            case 1: return "Show counts";
            case 2: return "Show badges";
            case 3: return "Footer hints";
            default: return "";
        }
    }

    public static String getSettingHint(int index) {
        switch (index) {
            case 0: return "16 px rows instead of 20";
            case 1: return "Option count on each mod row";
            case 2: return "First-letter badge on each mod row";
            case 3: return "Key hints in the footer";
            default: return "";
        }
    }

    // ---- Mod menu internals --------------------------------------------------------------

    private static String[] defaultModTable() {
        return new String[] {
            "fps|FPS|true|HUD|3|",
            "cps|CPS|true|HUD|3|",
            "keystrokes|Keystrokes|true|HUD|4|",
            "armorstatus|Armor Status|true|HUD|4|",
            "potioneffects|Potion Effects|true|HUD|5|",
            "coordinates|Coordinates|false|HUD|3|",
            "directionhud|Direction HUD|false|HUD|2|",
            "ping|Ping|true|HUD|3|",
            "bossbar|Boss Bar|true|HUD|2|",
            "chat|Chat|true|HUD|3|",
            "scoreboard|Scoreboard|true|HUD|2|",
            "tab|Tab List|true|HUD|2|",
            "combocounter|Combo Counter|false|Combat|3|",
            "attackindicator|Attack Indicator|true|Combat|4|",
            "crosshair|Crosshair|true|Render|3|",
            "hitbox|Hitbox|false|Render|3|",
            "nametag|Nametags|true|Render|2|",
            "zoom|Zoom|true|Render|3|C",
            "freelook|Freelook|false|Render|3|V",
            "waypoints|Waypoints|true|Server|3|",
            "togglesneak|Toggle Sneak|false|Mechanic|2|",
            "togglesprint|Toggle Sprint|false|Mechanic|2|",
            "debugoverlay|Debug Overlay|false|Dev|2|"
        };
    }

    private static String[] defaultOptionSpec() {
        return new String[] {
            "show|boolean|true|true|0|1|Show",
            "scale|float|1.0|1.0|0.5|2.0|Scale",
            "mode|enum|Normal|Normal,Compact,Minimal|0|2|Mode",
            "offset|int|0|0|-50|50|Offset"
        };
    }

    private static String sanitizeModRow(String row) {
        if (row == null) {
            return null;
        }
        String[] f = row.split("\\|", -1);
        String id = sanitizeId(f.length > 0 ? f[0] : null);
        if (id == null) {
            return null;
        }
        String name = sanitizeDisplay(f.length > 1 ? f[1] : null, MAX_MENU_NAME_LENGTH);
        if (name == null) {
            name = id;
        }
        boolean enabled = f.length > 2 && "true".equalsIgnoreCase(f[2].trim());
        String category = sanitizeDisplay(f.length > 3 ? f[3] : null, MAX_MENU_ID_LENGTH);
        if (category == null) {
            category = "Misc";
        }
        int count = 0;
        if (f.length > 4) {
            try {
                count = Integer.parseInt(f[4].trim());
            } catch (NumberFormatException ignored) {
                count = 0;
            }
        }
        if (count < 0) {
            count = 0;
        } else if (count > MAX_OPTION_SPECS) {
            count = MAX_OPTION_SPECS;
        }
        String keybind = sanitizeDisplay(f.length > 5 ? f[5] : null, 12);
        if (keybind == null) {
            keybind = "";
        }
        return id + "|" + name + "|" + enabled + "|" + category + "|" + count + "|" + keybind;
    }

    /**
     * One pushed option row. The 9-field wire form is decoded and fed to the element store
     * first (see {@link #sanitizeWireOptionSpec}); the 7-field legacy form keeps its old
     * path. Both return the compact row {@code OjbsScreen} parses:
     * {@code key|type|value|default|min|max|label}.
     */
    private static String sanitizeOptionSpec(String modId, String spec) {
        if (spec == null || spec.length() > HUD_WIRE_MAX_LINE) {
            return null;
        }
        String[] wire = splitWireFields(spec, '|');
        if (wire != null && wire.length == 9) {
            return sanitizeWireOptionSpec(modId, wire);
        }
        // Legacy rows are exactly 7 fields and use no escaping; count the plain way so a
        // literal backslash in a legacy value is not mistaken for a wire escape. Anything
        // else (a broken wire line, a short row) is dropped, never reinterpreted.
        int fields = 1;
        for (int i = 0; i < spec.length(); i++) {
            if (spec.charAt(i) == '|') {
                fields++;
            }
        }
        return fields == 7 ? sanitizeLegacyOptionSpec(spec) : null;
    }

    private static String sanitizeLegacyOptionSpec(String spec) {
        String[] f = spec.split("\\|", -1);
        String key = sanitizeId(f.length > 0 ? f[0] : null);
        if (key == null) {
            return null;
        }
        String type = f.length > 1 ? f[1].trim().toLowerCase(java.util.Locale.ROOT) : "boolean";
        if ("colour".equals(type)) {
            type = "color";
        }
        // research/81 §4.1: Lunar's installed jar sends every Java numeric as "number"
        // (plus int/float/double/long/short/byte). The screen's editor only knows the
        // int/float widget families, so fold the whole numeric family onto them and the
        // 266 numeric options get sliders with their real min/max instead of toggles.
        if ("number".equals(type) || "double".equals(type) || "float".equals(type)) {
            type = "float";
        } else if ("int".equals(type) || "integer".equals(type) || "long".equals(type)
                || "short".equals(type) || "byte".equals(type)) {
            type = "int";
        } else if (!"boolean".equals(type) && !"enum".equals(type) && !"color".equals(type)) {
            type = "boolean";
        }
        boolean numeric = "int".equals(type) || "float".equals(type);
        String value = sanitizeDisplay(f.length > 2 ? f[2] : null, MAX_MENU_VALUE_LENGTH);
        if (value == null) {
            value = "enum".equals(type) ? "Normal" : "0";
        }
        String def = sanitizeDisplay(f.length > 3 ? f[3] : null, MAX_MENU_VALUE_LENGTH);
        if (def == null) {
            def = value;
        }
        String min = sanitizeNumber(f.length > 4 ? f[4] : null, "0");
        String max = sanitizeNumber(f.length > 5 ? f[5] : null, "1");
        if (numeric) {
            // The spec has no step column; the editor derives it from the range
            // (int step 1, float (max-min)/100 floored at 0.01), so only the range and
            // the clamped value/default travel here.
            double lo = Double.parseDouble(min);
            double hi = Double.parseDouble(max);
            if (hi < lo) {
                double swap = lo;
                lo = hi;
                hi = swap;
            }
            if (hi == lo) {
                hi = lo + ("int".equals(type) ? 1.0 : 0.01);
            }
            value = clampNumeric(value, lo, hi, type);
            def = clampNumeric(def, lo, hi, type);
            min = formatNumeric(lo, type);
            max = formatNumeric(hi, type);
        }
        String label = sanitizeDisplay(f.length > 6 ? f[6] : null, MAX_MENU_NAME_LENGTH);
        if (label == null) {
            label = key;
        }
        return key + "|" + type + "|" + value + "|" + def + "|" + min + "|" + max + "|" + label;
    }

    // ---- 9-field wire option form -------------------------------------------------------
    // Mirrors crates/ojbs-core/src/options/wire.rs: split on unescaped separators, unescape
    // every field, validate the type/value/min/max/step columns, read the reserved flags,
    // then hand the result to the per-element store. Everything is bounded by the line
    // length and caps; a bad line is dropped, never guessed at.

    /**
     * Splits on unescaped separators, mirroring wire.rs {@code split_raw}: a backslash
     * protects the next character and a trailing backslash is an error. Returns null when
     * the text is malformed or has more than 64 fields (no valid option row does).
     */
    private static String[] splitWireFields(String text, char separator) {
        if (text == null) {
            return null;
        }
        int length = text.length();
        int count = 1;
        for (int at = 0; at < length; at++) {
            char c = text.charAt(at);
            if (c == '\\') {
                if (at + 1 >= length) {
                    return null;
                }
                at++;
            } else if (c == separator) {
                count++;
                if (count > 64) {
                    return null;
                }
            }
        }
        String[] parts = new String[count];
        int index = 0;
        int start = 0;
        for (int at = 0; at < length; at++) {
            char c = text.charAt(at);
            if (c == '\\') {
                at++;
            } else if (c == separator) {
                parts[index++] = text.substring(start, at);
                start = at + 1;
            }
        }
        parts[index] = text.substring(start);
        return parts;
    }

    /** Unescapes one field ({@code \\ \| \n \r \, \; \=}); null on an unknown escape. */
    private static String unescapeWireField(String text) {
        if (text == null) {
            return null;
        }
        if (text.indexOf('\\') < 0) {
            return text;
        }
        StringBuilder out = new StringBuilder(text.length());
        int length = text.length();
        for (int at = 0; at < length; at++) {
            char c = text.charAt(at);
            if (c != '\\') {
                out.append(c);
                continue;
            }
            if (at + 1 >= length) {
                return null;
            }
            char next = text.charAt(++at);
            switch (next) {
                case '\\': out.append('\\'); break;
                case '|': out.append('|'); break;
                case 'n': out.append('\n'); break;
                case 'r': out.append('\r'); break;
                case ',': out.append(','); break;
                case ';': out.append(';'); break;
                case '=': out.append('='); break;
                default: return null;
            }
        }
        return out.toString();
    }

    /** Empty text is "unset" (null); otherwise a finite double, or null when invalid. */
    private static Double wireNumber(String text) {
        if (text == null || text.isEmpty()) {
            return null;
        }
        try {
            double value = Double.parseDouble(text.trim());
            if (Double.isNaN(value) || Double.isInfinite(value)) {
                return null;
            }
            return Double.valueOf(value);
        } catch (NumberFormatException ignored) {
            return null;
        }
    }

    /** True for the 28 type tokens of wire version 1. */
    private static boolean isWireType(String token) {
        return "double".equals(token) || "float".equals(token) || "long".equals(token)
                || "int".equals(token) || "short".equals(token) || "byte".equals(token)
                || "toggle".equals(token) || "color".equals(token) || "enum".equals(token)
                || "triState".equals(token) || "text".equals(token) || "sound".equals(token)
                || "button".equals(token) || "label".equals(token) || "unit".equals(token)
                || "keybind".equals(token) || "modifierKeybind".equals(token)
                || "dynamicDropdown".equals(token) || "autoTextHotkey".equals(token)
                || "multiNumber".equals(token) || "list".equals(token) || "set".equals(token)
                || "map".equals(token) || "multiSelect".equals(token)
                || "itemSelect".equals(token) || "dropdown".equals(token)
                || "namedDropdown".equals(token) || "simple".equals(token);
    }

    /** Type-aware check of the value column; a line that fails is dropped, per wire.rs. */
    private static boolean isWireValue(String type, String value) {
        if (type == null || value == null) {
            return false;
        }
        if ("toggle".equals(type)) {
            return isBoolText(value);
        }
        if ("double".equals(type) || "float".equals(type) || "long".equals(type)
                || "int".equals(type) || "short".equals(type) || "byte".equals(type)) {
            return wireNumber(value) != null;
        }
        if ("color".equals(type)) {
            return isColorText(value);
        }
        return true;
    }

    private static boolean isBoolText(String text) {
        if (text == null) {
            return false;
        }
        String v = text.trim();
        return "true".equalsIgnoreCase(v) || "false".equalsIgnoreCase(v)
                || "1".equals(v) || "0".equals(v)
                || "yes".equalsIgnoreCase(v) || "no".equalsIgnoreCase(v)
                || "on".equalsIgnoreCase(v) || "off".equalsIgnoreCase(v);
    }

    private static boolean isColorText(String text) {
        if (text == null) {
            return false;
        }
        String v = text.trim();
        if (v.isEmpty()) {
            return false;
        }
        boolean hash = v.startsWith("#");
        if (hash || v.startsWith("0x") || v.startsWith("0X")) {
            String digits = v.substring(hash ? 1 : 2);
            if (digits.isEmpty() || digits.length() > 8) {
                return false;
            }
            for (int i = 0; i < digits.length(); i++) {
                if (Character.digit(digits.charAt(i), 16) < 0) {
                    return false;
                }
            }
            return true;
        }
        try {
            Long.parseLong(v);
            return true;
        } catch (NumberFormatException ignored) {
            return false;
        }
    }

    /**
     * Decodes one 9-field line: validates escapes, type, value and numeric columns, reads
     * the reserved colour flags, applies the option to its element and returns the row
     * OjbsScreen parses.
     */
    private static String sanitizeWireOptionSpec(String modId, String[] raw) {
        if (raw == null || raw.length != 9) {
            return null;
        }
        String typeToken = unescapeWireField(raw[0]);
        String keyText = unescapeWireField(raw[1]);
        String displayText = unescapeWireField(raw[2]);
        String valueText = unescapeWireField(raw[3]);
        String minText = unescapeWireField(raw[4]);
        String maxText = unescapeWireField(raw[5]);
        String stepText = unescapeWireField(raw[6]);
        String enumText = unescapeWireField(raw[7]);
        String flagsText = unescapeWireField(raw[8]);
        if (typeToken == null || keyText == null || displayText == null || valueText == null
                || minText == null || maxText == null || stepText == null
                || enumText == null || flagsText == null) {
            return null;
        }
        if (!isWireType(typeToken) || !isWireValue(typeToken, valueText)) {
            return null;
        }
        String key = sanitizeId(keyText);
        if (key == null) {
            return null;
        }
        String display = sanitizeDisplay(displayText, MAX_MENU_NAME_LENGTH);
        if (display == null) {
            display = key;
        }
        Double min = wireNumber(minText);
        Double max = wireNumber(maxText);
        Double step = wireNumber(stepText);
        if ((!minText.isEmpty() && min == null) || (!maxText.isEmpty() && max == null)
                || (!stepText.isEmpty() && step == null)) {
            return null;
        }
        boolean chroma = false;
        int chromaSpeed = 40;
        int chromaType = HUD_CHROMA_WAVE;
        if (!flagsText.isEmpty()) {
            String[] flagPairs = splitWireFields(flagsText, ';');
            if (flagPairs != null) {
                for (int f = 0; f < flagPairs.length; f++) {
                    String[] pair = splitWireFields(flagPairs[f], '=');
                    if (pair == null || pair.length != 2) {
                        continue;
                    }
                    String name = unescapeWireField(pair[0]);
                    String flagValue = unescapeWireField(pair[1]);
                    if (name == null || flagValue == null) {
                        continue;
                    }
                    if ("chroma".equals(name)) {
                        chroma = hudParseBool(flagValue, chroma);
                    } else if ("chromaSpeed".equals(name)) {
                        chromaSpeed = hudParseInt(flagValue, chromaSpeed);
                    } else if ("chromaType".equals(name)) {
                        chromaType = "shift".equalsIgnoreCase(flagValue.trim())
                                ? HUD_CHROMA_SHIFT : HUD_CHROMA_WAVE;
                    }
                }
            }
        }
        int element = hudIndexOfMod(modId);
        if (element >= 0) {
            hudStoreWireOption(element, key, valueText, min, max, chroma, chromaSpeed, chromaType);
        }
        return hudWireScreenRow(key, typeToken, valueText, enumText, min, max, display);
    }

    /** The screen widget family for one wire type token. */
    private static String hudWireScreenType(String token) {
        if ("toggle".equals(token)) {
            return "boolean";
        }
        if ("color".equals(token)) {
            return "color";
        }
        if ("enum".equals(token)) {
            return "enum";
        }
        if ("double".equals(token) || "float".equals(token)) {
            return "float";
        }
        if ("long".equals(token) || "int".equals(token) || "short".equals(token)
                || "byte".equals(token)) {
            return "int";
        }
        // Text, keybind, sound, collections: boolean with the real value, so the screen's
        // existing shape recovery picks text/keybind back up.
        return "boolean";
    }

    /** Folds a wire option onto the 7-field row OjbsScreen already parses. */
    private static String hudWireScreenRow(String key, String typeToken, String valueText,
            String enumText, Double min, Double max, String display) {
        String type = hudWireScreenType(typeToken);
        String value = sanitizeDisplay(valueText, MAX_MENU_VALUE_LENGTH);
        if (value == null) {
            value = "enum".equals(type) ? "Normal" : "0";
        }
        String def = value;
        String minText = min == null ? "0" : formatNumeric(min.doubleValue(),
                "int".equals(type) ? "int" : "float");
        String maxText = max == null ? "1" : formatNumeric(max.doubleValue(),
                "int".equals(type) ? "int" : "float");
        if ("enum".equals(type)) {
            String choices = sanitizeDisplay(enumText, MAX_MENU_VALUE_LENGTH);
            if (choices != null && !choices.isEmpty()) {
                def = choices;
                int count = 1;
                for (int i = 0; i < choices.length(); i++) {
                    if (choices.charAt(i) == ',') {
                        count++;
                    }
                }
                minText = "0";
                maxText = Integer.toString(count - 1);
            }
        }
        return key + "|" + type + "|" + value + "|" + def + "|" + minText + "|" + maxText
                + "|" + display;
    }

    /**
     * Applies one decoded option to an element. Presentation keys update the shared draw
     * state (scale, visibility, background, border, shadow, chroma, colours, offsets,
     * anchor, thickness); every other known key is mirrored into the element's OPT_* slot
     * so the per-element draw paths read the pushed value. Setters stay overrides.
     */
    private static void hudStoreWireOption(int i, String key, String value,
            Double min, Double max, boolean chroma, int chromaSpeed, int chromaType) {
        if (i < 0 || i >= HUD_ELEMENT_COUNT) {
            return;
        }
        String norm = normalizeOptionKey(key);
        if (norm == null) {
            return;
        }
        String stored = sanitizeDisplay(value, MAX_HUD_OPTION_LENGTH);
        if (stored == null) {
            stored = "";
        }
        if ("enabled".equals(norm)) {
            hudWireSet(i, WIRE_ENABLED, stored);
            if (!hudEnabledOverride[i]) {
                hudElementEnabled[i] = hudParseBool(stored, hudElementEnabled[i]);
            }
        } else if ("scale".equals(norm)) {
            hudWireSet(i, WIRE_SCALE, stored);
            if (!hudScaleOverride[i]) {
                hudElementScale[i] = hudClamp(hudParseFloat(stored, hudElementScale[i]),
                        min, max, HUD_SCALE_MIN, HUD_SCALE_MAX);
            }
            // Keep an element-specific OPT_SCALE default (box size, map size) intact; a
            // slot with no default follows the pushed scale.
            int slot = i * HUD_OPTION_SLOTS + OPT_SCALE;
            if (hudOptionSource[slot] != 1
                    && (hudOptionSource[slot] == 2 || hudOptionValues[slot] == null)) {
                hudOptionSlot(i, OPT_SCALE, stored);
            }
        } else if ("background".equals(norm)) {
            hudWireSet(i, WIRE_BACKGROUND, stored);
            if (!hudBackgroundOverride[i]) {
                hudElementBackground[i] = hudParseBool(stored, hudElementBackground[i]);
            }
        } else if ("border".equals(norm)) {
            hudWireSet(i, WIRE_BORDER, stored);
            if (!hudBorderOverride[i]) {
                hudElementBorder[i] = hudParseBool(stored, hudElementBorder[i]);
            }
        } else if ("textshadow".equals(norm) || "shadow".equals(norm)) {
            hudWireSet(i, WIRE_TEXT_SHADOW, stored);
            if (!hudShadowOverride[i]) {
                hudElementShadow[i] = hudParseBool(stored, hudElementShadow[i]);
            }
        } else if ("rounded".equals(norm) || "roundedcorners".equals(norm)) {
            hudWireSet(i, WIRE_ROUNDED, stored);
            if (!hudRoundedOverride[i]) {
                hudElementRounded[i] = hudParseBool(stored, hudElementRounded[i]);
            }
        } else if ("chroma".equals(norm)) {
            hudWireSet(i, WIRE_CHROMA, stored);
            if (!hudChromaOverride[i]) {
                hudElementChroma[i] = hudParseBool(stored, hudElementChroma[i]);
            }
        } else if ("chromaspeed".equals(norm)) {
            hudWireSet(i, WIRE_CHROMA_SPEED, stored);
            if (!hudChromaSpeedOverride[i]) {
                int speed = hudParseInt(stored, hudElementChromaSpeed[i]);
                hudElementChromaSpeed[i] = speed < 1 ? 1 : (speed > 100 ? 100 : speed);
            }
        } else if ("chromatype".equals(norm)) {
            hudWireSet(i, WIRE_CHROMA_TYPE, stored);
            if (!hudChromaTypeOverride[i]) {
                hudElementChromaType[i] = "shift".equalsIgnoreCase(stored.trim())
                        ? HUD_CHROMA_SHIFT : HUD_CHROMA_WAVE;
            }
        } else if ("textcolor".equals(norm)) {
            hudWireSet(i, WIRE_TEXT_COLOR, stored);
            if (!hudTextColorOverride[i]) {
                hudElementTextColor[i] = hudParseWireColor(stored, hudElementTextColor[i]);
            }
            hudApplyChroma(i, chroma, chromaSpeed, chromaType);
        } else if ("backgroundcolor".equals(norm)) {
            hudWireSet(i, WIRE_BACKGROUND_COLOR, stored);
            if (!hudPanelColorOverride[i]) {
                hudElementPanelColor[i] = hudParseWireColor(stored, hudElementPanelColor[i]);
            }
        } else if ("bordercolor".equals(norm)) {
            hudWireSet(i, WIRE_BORDER_COLOR, stored);
            if (!hudBorderColorOverride[i]) {
                hudElementBorderColor[i] = hudParseWireColor(stored, hudElementBorderColor[i]);
            }
        } else if ("color".equals(norm) || "colour".equals(norm)) {
            hudWireSet(i, WIRE_TEXT_COLOR, stored);
            if (!hudTextColorOverride[i]) {
                hudElementTextColor[i] = hudParseWireColor(stored, hudElementTextColor[i]);
            }
            hudApplyChroma(i, chroma, chromaSpeed, chromaType);
            hudOptionSlot(i, OPT_COLOR, stored);
        } else if ("x".equals(norm) || "offsetx".equals(norm) || "posx".equals(norm)
                || "positionx".equals(norm)) {
            hudWireSet(i, WIRE_OFFSET_X, stored);
            if (!hudOffsetOverride[i]) {
                hudElementX[i] = hudClamp(hudParseFloat(stored, hudElementX[i]), min, max,
                        -HUD_OFFSET_LIMIT, HUD_OFFSET_LIMIT);
            }
        } else if ("y".equals(norm) || "offsety".equals(norm) || "posy".equals(norm)
                || "positiony".equals(norm)) {
            hudWireSet(i, WIRE_OFFSET_Y, stored);
            if (!hudOffsetOverride[i]) {
                hudElementY[i] = hudClamp(hudParseFloat(stored, hudElementY[i]), min, max,
                        -HUD_OFFSET_LIMIT, HUD_OFFSET_LIMIT);
            }
        } else if ("position".equals(norm) || "anchor".equals(norm)) {
            hudWireSet(i, WIRE_ANCHOR, stored);
            if (!hudAnchorOverride[i]) {
                int anchor = hudAnchorFromWire(stored);
                if (anchor >= 0) {
                    hudElementAnchor[i] = anchor;
                }
            }
        } else if ("borderthickness".equals(norm)) {
            hudWireSet(i, WIRE_BORDER_THICKNESS, stored);
            if (!hudThicknessOverride[i]) {
                hudBorderThickness[i] = hudClamp(hudParseFloat(stored, HUD_BORDER_THICKNESS),
                        min, max, 0.0f, HUD_THICKNESS_MAX);
            }
        } else {
            int slot = hudOptionSlotForKey(norm);
            if (slot < 0 && i == 39) {
                slot = hudTeamOptionSlotForKey(norm);
            }
            if (slot >= 0) {
                hudOptionSlot(i, slot, stored);
            }
        }
    }

    /**
     * Team-view's own option names, folded onto the shared slots the element reads. Only
     * consulted for element 39, so a generic key on another element keeps its old meaning.
     */
    private static int hudTeamOptionSlotForKey(String norm) {
        if ("showhealth".equals(norm) || "healthbar".equals(norm)) return OPT_TEAM_SHOW_HEALTH;
        if ("showdistance".equals(norm) || "distance".equals(norm)) return OPT_TEAM_SHOW_DISTANCE;
        if ("showdimension".equals(norm) || "dimension".equals(norm)) {
            return OPT_TEAM_SHOW_DIMENSION;
        }
        if ("sort".equals(norm) || "sortmode".equals(norm)) return OPT_TEAM_SORT;
        if ("showedges".equals(norm) || "edges".equals(norm)
                || "edgeindicators".equals(norm)) {
            return OPT_TEAM_SHOW_EDGES;
        }
        return -1;
    }

    private static void hudApplyChroma(int i, boolean chroma, int speed, int type) {
        if (!hudChromaOverride[i]) {
            hudElementChroma[i] = chroma;
        }
        if (!hudChromaSpeedOverride[i]) {
            hudElementChromaSpeed[i] = speed < 1 ? 1 : (speed > 100 ? 100 : speed);
        }
        if (!hudChromaTypeOverride[i]) {
            hudElementChromaType[i] = type;
        }
    }

    /** Stores one raw value in the element's wire column. */
    private static void hudWireSet(int i, int slot, String value) {
        if (i < 0 || i >= HUD_ELEMENT_COUNT || slot < 0 || slot >= HUD_WIRE_SLOTS) {
            return;
        }
        hudWireValues[i * HUD_WIRE_SLOTS + slot] = value;
    }

    /**
     * Mirrors a value into an element's OPT_* slot unless a setter already owns it:
     * built-in default and pushed values may be replaced, {@link #setHudElementOption}
     * wins.
     */
    private static void hudOptionSlot(int i, int slot, String value) {
        if (i < 0 || i >= HUD_ELEMENT_COUNT || slot < 0 || slot >= HUD_OPTION_SLOTS) {
            return;
        }
        int at = i * HUD_OPTION_SLOTS + slot;
        if (hudOptionSource[at] == 1) {
            return;
        }
        hudOptionValues[at] = value;
        hudOptionSource[at] = 2;
    }

    /**
     * The OPT_* slot an option key feeds, or -1. Names are normalised (case, '-' and '_'
     * ignored). Scale is handled by the presentation path instead.
     */
    private static int hudOptionSlotForKey(String norm) {
        if ("format".equals(norm)) return OPT_FORMAT;
        if ("decimals".equals(norm) || "decimalplaces".equals(norm)) return OPT_DECIMALS;
        if ("colorbasedonvalue".equals(norm) || "colorbasedonusage".equals(norm)) {
            return OPT_COLOR_BY_VALUE;
        }
        if ("window".equals(norm)) return OPT_WINDOW;
        if ("showlabel".equals(norm) || "labels".equals(norm)) return OPT_SHOW_LABEL;
        if ("interval".equals(norm)) return OPT_INTERVAL;
        if ("displaytime".equals(norm)) return OPT_DISPLAY_TIME;
        if ("maxentries".equals(norm)) return OPT_MAX_ENTRIES;
        if ("showicon".equals(norm)) return OPT_SHOW_ICON;
        if ("showname".equals(norm)) return OPT_SHOW_NAME;
        if ("newestfirst".equals(norm)) return OPT_NEWEST_FIRST;
        if ("combine".equals(norm)) return OPT_COMBINE;
        if ("gainedcolor".equals(norm)) return OPT_GAINED_COLOR;
        if ("lostcolor".equals(norm)) return OPT_LOST_COLOR;
        if ("maxlines".equals(norm)) return OPT_MAX_LINES;
        if ("linecolor".equals(norm)) return OPT_LINE_COLOR;
        if ("twelvehour".equals(norm)) return OPT_TWELVE_HOUR;
        if ("text".equals(norm)) return OPT_TEXT;
        if ("case".equals(norm)) return OPT_CASE;
        if ("prefix".equals(norm)) return OPT_PREFIX;
        if ("showtotal".equals(norm)) return OPT_SHOW_TOTAL;
        if ("showtypes".equals(norm)) return OPT_SHOW_TYPES;
        if ("maxtypes".equals(norm)) return OPT_MAX_TYPES;
        if ("type".equals(norm)) return OPT_TYPE;
        if ("showtitle".equals(norm)) return OPT_SHOW_TITLE;
        if ("slotbounds".equals(norm)) return OPT_SLOT_BOUNDS;
        if ("slotcolor".equals(norm)) return OPT_SLOT_COLOR;
        if ("slotradius".equals(norm)) return OPT_SLOT_RADIUS;
        if ("dottype".equals(norm)) return OPT_DOT_TYPE;
        if ("snakems".equals(norm)) return OPT_SNAKE_MS;
        if ("dotradius".equals(norm)) return OPT_DOT_RADIUS;
        if ("snakethickness".equals(norm)) return OPT_SNAKE_THICKNESS;
        if ("drawhead".equals(norm)) return OPT_DRAW_HEAD;
        if ("dotcolor".equals(norm)) return OPT_DOT_COLOR;
        if ("headcolor".equals(norm)) return OPT_HEAD_COLOR;
        if ("rawinput".equals(norm)) return OPT_RAW_INPUT;
        if ("paperdoll".equals(norm)) return OPT_PAPER_DOLL;
        if ("nametag".equals(norm)) return OPT_NAMETAG;
        if ("rotation".equals(norm)) return OPT_ROTATION;
        if ("pitch".equals(norm)) return OPT_PITCH;
        if ("modelscale".equals(norm)) return OPT_MODEL_SCALE;
        if ("removeempty".equals(norm)) return OPT_REMOVE_EMPTY;
        if ("modelw".equals(norm)) return OPT_MODEL_W;
        if ("modelh".equals(norm)) return OPT_MODEL_H;
        return -1;
    }

    /** Lowercase alphanumerics only, capped at 64; null when nothing is left. */
    private static String normalizeOptionKey(String key) {
        if (key == null) {
            return null;
        }
        StringBuilder out = new StringBuilder(Math.min(key.length(), 64));
        for (int i = 0; i < key.length() && out.length() < 64; i++) {
            char c = key.charAt(i);
            if (c >= 'A' && c <= 'Z') {
                c = (char) (c + ('a' - 'A'));
            }
            if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
                out.append(c);
            }
        }
        return out.length() == 0 ? null : out.toString();
    }

    /**
     * Element index for a pushed mod id: exact id first, then the alphanumeric form
     * ("armorstatus" covers "armor-status"), then {@link #HUD_MOD_ALIASES}.
     */
    private static int hudIndexOfMod(String modId) {
        int i = hudIndexOf(modId);
        if (i >= 0) {
            return i;
        }
        String norm = normalizeOptionKey(modId);
        if (norm == null) {
            return -1;
        }
        for (int e = 0; e < HUD_ELEMENT_COUNT; e++) {
            if (norm.equals(normalizeOptionKey(hudElementIds[e]))) {
                return e;
            }
        }
        for (int a = 0; a + 1 < HUD_MOD_ALIASES.length; a += 2) {
            if (norm.equals(HUD_MOD_ALIASES[a])) {
                return hudIndexOf(HUD_MOD_ALIASES[a + 1]);
            }
        }
        return -1;
    }

    /** Anchor text ("TOP_LEFT", "topLeft", ...) to the HUD anchor index; -1 unknown. */
    private static int hudAnchorFromWire(String value) {
        String norm = normalizeOptionKey(value);
        if (norm == null) {
            return -1;
        }
        for (int a = 0; a < HUD_ANCHOR_COUNT; a++) {
            if (norm.equals(normalizeOptionKey(hudAnchorName(a)))) {
                return a;
            }
        }
        if ("bottomcenter".equals(norm)) {
            return HUD_ANCHOR_BOTTOM_CENTER_LEFT;
        }
        if ("center".equals(norm) || "middle".equals(norm)) {
            return HUD_ANCHOR_MIDDLE_CENTER;
        }
        return -1;
    }

    /**
     * ARGB from the wire's {@code #AARRGGBB} (also 0x and decimal). Eight hex digits keep
     * the alpha exactly; six digits are opaque RRGGBB, matching wire.rs's encoder.
     */
    private static int hudParseWireColor(String raw, int fallback) {
        if (raw == null) {
            return fallback;
        }
        String text = raw.trim();
        if (text.isEmpty()) {
            return fallback;
        }
        try {
            boolean hash = text.startsWith("#");
            if (!hash && !text.startsWith("0x") && !text.startsWith("0X")) {
                return (int) Long.parseLong(text);
            }
            String digits = text.substring(hash ? 1 : 2);
            if (digits.isEmpty() || digits.length() > 8) {
                return fallback;
            }
            long value = Long.parseLong(digits, 16);
            if (digits.length() <= 6) {
                value |= 0xFF000000L;
            }
            return (int) value;
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    /** Clamps into the spec's min/max when both are sane, else the fallback range. */
    private static float hudClamp(float value, Double min, Double max,
            float fallbackMin, float fallbackMax) {
        float lo = min == null ? fallbackMin : (float) min.doubleValue();
        float hi = max == null ? fallbackMax : (float) max.doubleValue();
        if (Float.isNaN(lo) || Float.isInfinite(lo)) {
            lo = fallbackMin;
        }
        if (Float.isNaN(hi) || Float.isInfinite(hi)) {
            hi = fallbackMax;
        }
        if (hi < lo) {
            float swap = lo;
            lo = hi;
            hi = swap;
        }
        if (hi <= lo) {
            hi = lo + 1.0f;
        }
        if (!(value >= lo)) {
            return lo;
        }
        return value > hi ? hi : value;
    }

    private static boolean hudParseBool(String text, boolean fallback) {
        if (text == null) {
            return fallback;
        }
        String v = text.trim();
        if ("true".equalsIgnoreCase(v) || "1".equals(v) || "yes".equalsIgnoreCase(v)
                || "on".equalsIgnoreCase(v)) {
            return true;
        }
        if ("false".equalsIgnoreCase(v) || "0".equals(v) || "no".equalsIgnoreCase(v)
                || "off".equalsIgnoreCase(v)) {
            return false;
        }
        return fallback;
    }

    private static int hudParseInt(String text, int fallback) {
        if (text == null) {
            return fallback;
        }
        try {
            return Integer.parseInt(text.trim());
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    private static float hudParseFloat(String text, float fallback) {
        if (text == null) {
            return fallback;
        }
        try {
            float value = Float.parseFloat(text.trim());
            return Float.isNaN(value) || Float.isInfinite(value) ? fallback : value;
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    /** Parses a numeric option string and clamps it into {@code lo..hi}; non-numbers use lo. */
    private static String clampNumeric(String raw, double lo, double hi, String type) {
        double value = lo;
        if (raw != null) {
            try {
                value = Double.parseDouble(raw.trim());
            } catch (NumberFormatException ignored) {
                value = lo;
            }
        }
        if (Double.isNaN(value) || Double.isInfinite(value)) {
            value = lo;
        }
        if (value < lo) {
            value = lo;
        } else if (value > hi) {
            value = hi;
        }
        return formatNumeric(value, type);
    }

    /** Integer types print whole numbers, float types print the shortest exact form. */
    private static String formatNumeric(double value, String type) {
        if ("int".equals(type)) {
            return Long.toString(Math.round(value));
        }
        if (value == Math.floor(value) && Math.abs(value) < 1.0e9) {
            return Long.toString((long) value);
        }
        return Double.toString(value);
    }

    private static String sanitizeNumber(String value, String fallback) {
        if (value != null) {
            String v = value.trim();
            try {
                double d = Double.parseDouble(v);
                if (!Double.isNaN(d) && !Double.isInfinite(d)) {
                    return v;
                }
            } catch (NumberFormatException ignored) {
                // fall through to the fallback
            }
        }
        return fallback;
    }

    private static String sanitizeId(String value) {
        return sanitizeDisplay(value, MAX_MENU_ID_LENGTH);
    }

    private static String sanitizeValue(String value) {
        return sanitizeDisplay(value, MAX_MENU_VALUE_LENGTH);
    }

    /** Trims, folds CR/LF/pipe to spaces and truncates; null when nothing is left. */
    private static String sanitizeDisplay(String value, int maxLength) {
        if (value == null) {
            return null;
        }
        String clean = value.replace('\r', ' ').replace('\n', ' ').replace('|', ' ').trim();
        if (clean.isEmpty()) {
            return null;
        }
        return truncate(clean, maxLength);
    }

    private static int indexOfModLocked(String id) {
        for (int i = 0; i < MAX_MODS; i++) {
            if (id.equals(optionModIds[i])) {
                return i;
            }
        }
        return -1;
    }

    private static int firstFreeOptionSlotLocked() {
        for (int i = 0; i < MAX_MODS; i++) {
            if (optionModIds[i] == null) {
                return i;
            }
        }
        return -1;
    }

    // ---- Apollo HUD data: setters --------------------------------------------------------

    /**
     * Adds or refreshes one cooldown bar. {@code endMillis} is an absolute
     * {@link System#currentTimeMillis()} deadline; a deadline at or before now removes an
     * existing entry of the same name. Blank names are ignored, names are capped at
     * {@link #MAX_NAME_LENGTH}, and at most {@link #MAX_COOLDOWNS} entries are kept.
     */
    public static void setCooldown(String name, long endMillis, int color) {
        String clean = cleanLine(name, MAX_NAME_LENGTH);
        if (clean == null) {
            return;
        }
        long now = System.currentTimeMillis();
        synchronized (APOLLO_LOCK) {
            pruneCooldownsLocked(now);
            int index = findCooldownLocked(clean);
            if (endMillis <= now) {
                if (index >= 0) {
                    removeCooldownAtLocked(index);
                }
                return;
            }
            if (index < 0) {
                if (cooldownCount >= MAX_COOLDOWNS) {
                    // Full: recycle the entry that would expire first.
                    index = soonestExpiringCooldownLocked();
                } else {
                    index = cooldownCount++;
                }
                cooldownStarts[index] = now;
            }
            cooldownNames[index] = clean;
            cooldownEnds[index] = endMillis;
            cooldownColors[index] = normalizeColor(color);
            hudMarkDirty();
        }
    }

    /** Removes the cooldown with exactly this (trimmed, truncated) name. */
    public static void removeCooldown(String name) {
        String clean = cleanLine(name, MAX_NAME_LENGTH);
        if (clean == null) {
            return;
        }
        synchronized (APOLLO_LOCK) {
            int index = findCooldownLocked(clean);
            if (index >= 0) {
                removeCooldownAtLocked(index);
            }
        }
    }

    public static void clearCooldowns() {
        synchronized (APOLLO_LOCK) {
            for (int i = 0; i < MAX_COOLDOWNS; i++) {
                cooldownNames[i] = null;
                cooldownEnds[i] = 0L;
                cooldownStarts[i] = 0L;
                cooldownColors[i] = 0;
            }
            cooldownCount = 0;
        }
    }

    public static int getCooldownCount() {
        synchronized (APOLLO_LOCK) {
            return cooldownCount;
        }
    }

    public static String getCooldownName(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < cooldownCount ? cooldownNames[index] : null;
        }
    }

    public static long getCooldownEndMillis(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < cooldownCount ? cooldownEnds[index] : 0L;
        }
    }

    public static int getCooldownColor(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < cooldownCount ? cooldownColors[index] : 0;
        }
    }

    /**
     * Countdown text at 20 TPS (one tick = 50 ms), rounded up to one decimal so the label
     * only changes on a tick boundary and never shows 0.0 while time remains.
     */
    public static String formatCooldownSeconds(long remainingMillis) {
        long ticks = remainingMillis <= 0L ? 0L : (remainingMillis + TICK_MILLIS - 1L) / TICK_MILLIS;
        long tenths = (ticks + 1L) / 2L;
        StringBuilder sb = new StringBuilder(8);
        sb.append(tenths / 10L).append('.').append(tenths % 10L).append('s');
        return sb.toString();
    }

    /**
     * Pushes one notification card (newest first in the stack). A non-positive
     * {@code endMillis} gets a {@link #DEFAULT_NOTIFICATION_MILLIS} lifetime; a deadline
     * already in the past is dropped. Title is capped at {@link #MAX_NAME_LENGTH},
     * description at {@link #MAX_TEXT_LENGTH}, and only {@link #MAX_NOTIFICATIONS} are kept.
     */
    public static void setNotification(String title, String description, long endMillis) {
        String t = cleanLine(title, MAX_NAME_LENGTH);
        String d = cleanLine(description, MAX_TEXT_LENGTH);
        if (t == null && d == null) {
            return;
        }
        long now = System.currentTimeMillis();
        long end = endMillis <= 0L ? now + DEFAULT_NOTIFICATION_MILLIS : endMillis;
        if (end <= now) {
            return;
        }
        synchronized (APOLLO_LOCK) {
            int slot;
            if (notifCount < MAX_NOTIFICATIONS) {
                slot = notifHead < 0 ? 0 : (notifHead + 1) % MAX_NOTIFICATIONS;
                notifCount++;
            } else {
                // Ring is full: the slot after the newest is the oldest card.
                slot = (notifHead + 1) % MAX_NOTIFICATIONS;
            }
            notifHead = slot;
            notifTitles[slot] = t == null ? "" : t;
            notifDescs[slot] = d == null ? "" : d;
            notifEnds[slot] = end;
            hudMarkDirty();
        }
    }

    public static void clearNotifications() {
        synchronized (APOLLO_LOCK) {
            for (int i = 0; i < MAX_NOTIFICATIONS; i++) {
                notifTitles[i] = null;
                notifDescs[i] = null;
                notifEnds[i] = 0L;
            }
            notifHead = -1;
            notifCount = 0;
        }
    }

    public static int getNotificationCount() {
        synchronized (APOLLO_LOCK) {
            return notifCount;
        }
    }

    /** Index 0 is the newest notification. */
    public static String getNotificationTitle(int index) {
        synchronized (APOLLO_LOCK) {
            int slot = notifSlot(index);
            return slot >= 0 ? notifTitles[slot] : null;
        }
    }

    /** Index 0 is the newest notification. */
    public static String getNotificationDescription(int index) {
        synchronized (APOLLO_LOCK) {
            int slot = notifSlot(index);
            return slot >= 0 ? notifDescs[slot] : null;
        }
    }

    /** Index 0 is the newest notification. */
    public static long getNotificationEndMillis(int index) {
        synchronized (APOLLO_LOCK) {
            int slot = notifSlot(index);
            return slot >= 0 ? notifEnds[slot] : 0L;
        }
    }

    /**
     * Sets the centered title/subtitle. The first line draws large, following lines smaller.
     * Text is capped at {@link #MAX_TEXT_LENGTH}, scale is clamped to
     * [{@link #MIN_TITLE_SCALE}, {@link #MAX_TITLE_SCALE}] (NaN becomes the minimum), and a
     * non-positive deadline gets a {@link #DEFAULT_TITLE_MILLIS} lifetime.
     */
    public static void setTitle(String text, long endMillis, float scale) {
        String value = cleanMultiline(text, MAX_TEXT_LENGTH);
        long now = System.currentTimeMillis();
        long end = endMillis <= 0L ? now + DEFAULT_TITLE_MILLIS : endMillis;
        float s = scale;
        if (!(s >= MIN_TITLE_SCALE)) {
            s = MIN_TITLE_SCALE;
        }
        if (s > MAX_TITLE_SCALE) {
            s = MAX_TITLE_SCALE;
        }
        if (value.isEmpty() || end <= now) {
            clearTitle();
            return;
        }
        synchronized (APOLLO_LOCK) {
            titleScale = s;
            titleEndMillis = end;
            titleText = value;
            hudMarkDirty();
        }
    }

    public static void clearTitle() {
        synchronized (APOLLO_LOCK) {
            titleText = "";
            titleEndMillis = 0L;
            titleScale = 1.0f;
            hudMarkDirty();
        }
    }

    public static String getTitleText() {
        return titleText;
    }

    public static long getTitleEndMillis() {
        return titleEndMillis;
    }

    public static float getTitleScale() {
        return titleScale;
    }

    /** Stores/updates one beam by id (bounded at {@link #MAX_BEAMS}); no world drawing yet. */
    public static void setBeam(String id, int x, int y, int z, int color) {
        String clean = cleanLine(id, MAX_NAME_LENGTH);
        if (clean == null) {
            return;
        }
        synchronized (APOLLO_LOCK) {
            int index = indexOfId(beamIds, beamCount, clean);
            if (index < 0) {
                if (beamCount >= MAX_BEAMS) {
                    index = 0;
                } else {
                    index = beamCount++;
                }
            }
            beamIds[index] = clean;
            beamX[index] = x;
            beamY[index] = y;
            beamZ[index] = z;
            beamColors[index] = normalizeColor(color);
        }
    }

    public static void clearBeams() {
        synchronized (APOLLO_LOCK) {
            for (int i = 0; i < MAX_BEAMS; i++) {
                beamIds[i] = null;
            }
            beamCount = 0;
        }
    }

    public static int getBeamCount() {
        synchronized (APOLLO_LOCK) {
            return beamCount;
        }
    }

    public static String getBeamId(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < beamCount ? beamIds[index] : null;
        }
    }

    public static int getBeamX(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < beamCount ? beamX[index] : 0;
        }
    }

    public static int getBeamY(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < beamCount ? beamY[index] : 0;
        }
    }

    public static int getBeamZ(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < beamCount ? beamZ[index] : 0;
        }
    }

    public static int getBeamColor(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < beamCount ? beamColors[index] : 0;
        }
    }

    /** Stores/updates one border by id (bounded at {@link #MAX_BORDERS}); no world drawing yet. */
    public static void setBorder(String id, int x, int y, int z, int color) {
        String clean = cleanLine(id, MAX_NAME_LENGTH);
        if (clean == null) {
            return;
        }
        synchronized (APOLLO_LOCK) {
            int index = indexOfId(borderIds, borderCount, clean);
            if (index < 0) {
                if (borderCount >= MAX_BORDERS) {
                    index = 0;
                } else {
                    index = borderCount++;
                }
            }
            borderIds[index] = clean;
            borderX[index] = x;
            borderY[index] = y;
            borderZ[index] = z;
            borderColors[index] = normalizeColor(color);
        }
    }

    public static void clearBorders() {
        synchronized (APOLLO_LOCK) {
            for (int i = 0; i < MAX_BORDERS; i++) {
                borderIds[i] = null;
            }
            borderCount = 0;
        }
    }

    public static int getBorderCount() {
        synchronized (APOLLO_LOCK) {
            return borderCount;
        }
    }

    public static String getBorderId(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < borderCount ? borderIds[index] : null;
        }
    }

    public static int getBorderX(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < borderCount ? borderX[index] : 0;
        }
    }

    public static int getBorderY(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < borderCount ? borderY[index] : 0;
        }
    }

    public static int getBorderZ(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < borderCount ? borderZ[index] : 0;
        }
    }

    public static int getBorderColor(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < borderCount ? borderColors[index] : 0;
        }
    }

    /**
     * Replaces the team roster: blank/null entries and duplicates are dropped, names are
     * capped at {@link #MAX_NAME_LENGTH}, and at most {@link #MAX_TEAM_MEMBERS} are kept.
     * A null array clears the roster.
     */
    public static void setTeamMembers(String[] names) {
        synchronized (APOLLO_LOCK) {
            int n = 0;
            if (names != null) {
                for (int i = 0; i < names.length && n < MAX_TEAM_MEMBERS; i++) {
                    String clean = cleanLine(names[i], MAX_NAME_LENGTH);
                    if (clean == null) {
                        continue;
                    }
                    boolean duplicate = false;
                    for (int j = 0; j < n; j++) {
                        if (teamNames[j].equals(clean)) {
                            duplicate = true;
                            break;
                        }
                    }
                    if (!duplicate) {
                        teamNames[n++] = clean;
                    }
                }
            }
            for (int i = n; i < MAX_TEAM_MEMBERS; i++) {
                teamNames[i] = null;
            }
            teamCount = n;
            hudMarkDirty();
        }
    }

    public static int getTeamMemberCount() {
        synchronized (APOLLO_LOCK) {
            return teamCount;
        }
    }

    public static String getTeamMember(int index) {
        synchronized (APOLLO_LOCK) {
            return index >= 0 && index < teamCount ? teamNames[index] : null;
        }
    }

    /** Compact one-line summary of every Apollo store; always safe to call. */
    public static String getApolloDebugLine() {
        synchronized (APOLLO_LOCK) {
            return buildApolloDebugLocked();
        }
    }

    // ---- Apollo HUD data: internals ------------------------------------------------------

    private static int notifSlot(int index) {
        if (index < 0 || index >= notifCount) {
            return -1;
        }
        return (notifHead - index + MAX_NOTIFICATIONS * 2) % MAX_NOTIFICATIONS;
    }

    private static String buildApolloDebugLocked() {
        StringBuilder sb = new StringBuilder(48);
        sb.append("apollo b=").append(beamCount)
                .append(" br=").append(borderCount)
                .append(" team=").append(teamCount)
                .append(" cd=").append(cooldownCount)
                .append(" n=").append(notifCount);
        return sb.toString();
    }

    private static String apolloDebugLineOrNull() {
        synchronized (APOLLO_LOCK) {
            if (beamCount == 0 && borderCount == 0 && teamCount == 0) {
                return null;
            }
            return buildApolloDebugLocked();
        }
    }

    private static int indexOfId(String[] ids, int count, String id) {
        for (int i = 0; i < count; i++) {
            if (id.equals(ids[i])) {
                return i;
            }
        }
        return -1;
    }

    private static int findCooldownLocked(String name) {
        for (int i = 0; i < cooldownCount; i++) {
            if (name.equals(cooldownNames[i])) {
                return i;
            }
        }
        return -1;
    }

    private static int soonestExpiringCooldownLocked() {
        int best = 0;
        for (int i = 1; i < cooldownCount; i++) {
            if (cooldownEnds[i] < cooldownEnds[best]) {
                best = i;
            }
        }
        return best;
    }

    private static void removeCooldownAtLocked(int index) {
        for (int i = index; i < cooldownCount - 1; i++) {
            cooldownNames[i] = cooldownNames[i + 1];
            cooldownEnds[i] = cooldownEnds[i + 1];
            cooldownStarts[i] = cooldownStarts[i + 1];
            cooldownColors[i] = cooldownColors[i + 1];
        }
        int last = cooldownCount - 1;
        cooldownNames[last] = null;
        cooldownEnds[last] = 0L;
        cooldownStarts[last] = 0L;
        cooldownColors[last] = 0;
        cooldownCount = last;
    }

    private static void pruneCooldownsLocked(long now) {
        int write = 0;
        for (int read = 0; read < cooldownCount; read++) {
            if (cooldownEnds[read] <= now) {
                continue;
            }
            if (write != read) {
                cooldownNames[write] = cooldownNames[read];
                cooldownEnds[write] = cooldownEnds[read];
                cooldownStarts[write] = cooldownStarts[read];
                cooldownColors[write] = cooldownColors[read];
            }
            write++;
        }
        for (int i = write; i < cooldownCount; i++) {
            cooldownNames[i] = null;
        }
        cooldownCount = write;
    }

    private static String cleanLine(String text, int maxLength) {
        if (text == null) {
            return null;
        }
        String value = text.replace('\r', ' ').replace('\n', ' ').trim();
        if (value.isEmpty()) {
            return null;
        }
        return truncate(value, maxLength);
    }

    private static String cleanMultiline(String text, int maxLength) {
        if (text == null) {
            return "";
        }
        String value = text.replace("\r\n", "\n").replace('\r', '\n').trim();
        return truncate(value, maxLength);
    }

    private static String truncate(String value, int maxLength) {
        if (value.length() <= maxLength) {
            return value;
        }
        int cut = maxLength;
        // Never split a surrogate pair in half.
        if (cut > 0 && Character.isHighSurrogate(value.charAt(cut - 1))) {
            cut--;
        }
        return value.substring(0, cut);
    }

    private static int normalizeColor(int argb) {
        if (argb == 0) {
            return ACCENT;
        }
        if ((argb >>> 24) == 0) {
            return argb | 0xFF000000;
        }
        return argb;
    }

    /** True once onFrame has tripped its fail-safe and stopped drawing. */
    public static boolean isDisabled() {
        return disabled;
    }

    // ---- Lunar HUD framework: public surface --------------------------------------------

    /** Number of HUD elements carried by the helper. */
    public static int getHudElementCount() {
        return HUD_ELEMENT_COUNT;
    }

    /** Element id at {@code index}, or null when out of range. */
    public static String getHudElementId(int index) {
        return index >= 0 && index < HUD_ELEMENT_COUNT ? hudElementIds[index] : null;
    }

    /** Enables or disables one element by id; unknown ids are ignored. */
    public static void setHudElementEnabled(String id, boolean enabled) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementEnabled[i] = enabled;
        hudEnabledOverride[i] = true;
        hudMarkDirty();
    }

    public static boolean isHudElementEnabled(String id) {
        int i = hudIndexOf(id);
        return i >= 0 && hudElementEnabled[i];
    }

    /** Anchor id string ({@code topLeft} ... {@code bottomRight}); unknown names are ignored. */
    public static void setHudElementAnchor(String id, String anchor) {
        int i = hudIndexOf(id);
        int a = hudAnchorFromName(anchor);
        if (i < 0 || a < 0) {
            return;
        }
        hudElementAnchor[i] = a;
        hudAnchorOverride[i] = true;
        hudMarkDirty();
    }

    /** Anchor id string for one element, never null. */
    public static String getHudElementAnchor(String id) {
        int i = hudIndexOf(id);
        return hudAnchorName(i >= 0 ? hudElementAnchor[i] : HUD_ANCHOR_TOP_LEFT);
    }

    /** Offset in GUI units, applied at {@code 1/scale} exactly like Lunar. */
    public static void setHudElementOffset(String id, float x, float y) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementX[i] = x;
        hudElementY[i] = y;
        hudOffsetOverride[i] = true;
        hudMarkDirty();
    }

    public static float getHudElementX(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudElementX[i] : 0.0f;
    }

    public static float getHudElementY(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudElementY[i] : 0.0f;
    }

    /** Per-element scale option, clamped to Lunar's 0.25..5.0 range. */
    public static void setHudElementScale(String id, float scale) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        float s = scale;
        if (!(s >= 0.25f)) {
            s = 0.25f;
        } else if (s > 5.0f) {
            s = 5.0f;
        }
        hudElementScale[i] = s;
        hudScaleOverride[i] = true;
        hudMarkDirty();
    }

    /** Resolved scale: {@code option / guiScale}, or {@code 1 / guiScale} when locked to MC. */
    public static float getHudElementScale(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudGetScale(i) : 1.0f;
    }

    /**
     * Divisor in {@code scale = option / guiScale}. Zero (the default) follows Minecraft:
     * the divisor is {@code 1 / minecraftGuiScale}, so option 1.0 renders at the same
     * pixel size as the vanilla HUD. A positive value is an explicit override.
     */
    public static void setHudGuiScale(float scale) {
        hudGuiScale = scale;
        hudMarkDirty();
    }

    public static float getHudGuiScale() {
        return hudGuiScale;
    }

    /** When on, every element uses {@code 1 / minecraftGuiScale} instead of the option. */
    public static void setHudUseMinecraftGuiScale(boolean use) {
        hudUseMinecraftGuiScale = use;
        hudMarkDirty();
    }

    public static boolean getHudUseMinecraftGuiScale() {
        return hudUseMinecraftGuiScale;
    }

    /** Toggles the HUD framebuffer cache; off falls back to direct drawing. */
    public static void setHudCacheEnabled(boolean enabled) {
        hudCacheEnabled = enabled;
        hudMarkDirty();
    }

    public static boolean isHudCacheEnabled() {
        return hudCacheEnabled;
    }

    /** True when the HUD is being replayed from the framebuffer cache. */
    public static boolean isHudCacheActive() {
        return hudFboSupported;
    }

    public static void setHudClock24h(boolean use24h) {
        hudClock24h = use24h;
        hudMarkDirty();
    }

    public static boolean isHudClock24h() {
        return hudClock24h;
    }

    /** Potion renderer: {@code normal} (default), {@code minimal} or {@code vanilla}. */
    public static void setHudPotionMode(String mode) {
        if (mode == null) {
            hudPotionMode = 0;
        } else if ("minimal".equalsIgnoreCase(mode.trim())) {
            hudPotionMode = 1;
        } else if ("vanilla".equalsIgnoreCase(mode.trim())) {
            hudPotionMode = 2;
        } else {
            hudPotionMode = 0;
        }
        hudMarkDirty();
    }

    public static String getHudPotionMode() {
        return hudPotionMode == 1 ? "minimal" : (hudPotionMode == 2 ? "vanilla" : "normal");
    }

    /**
     * Pins the scoreboard to the vanilla sidebar slot. The caller is responsible for
     * suppressing the vanilla sidebar while this is on; {@link #isScoreboardReplacingVanilla()}
     * is the flag it reads.
     */
    public static void setHudScoreboardLockToVanilla(boolean lock) {
        hudScoreboardLockToVanilla = lock;
        hudMarkDirty();
    }

    public static boolean isHudScoreboardLockToVanilla() {
        return hudScoreboardLockToVanilla;
    }

    /** True when our scoreboard is meant to replace the vanilla sidebar. */
    public static boolean isScoreboardReplacingVanilla() {
        return hudElementEnabled[18] && hudScoreboardLockToVanilla;
    }

    public static void setHudElementBackground(String id, boolean background) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementBackground[i] = background;
        hudBackgroundOverride[i] = true;
        hudMarkDirty();
    }

    public static boolean isHudElementBackground(String id) {
        int i = hudIndexOf(id);
        return i >= 0 && hudElementBackground[i];
    }

    public static void setHudElementBorder(String id, boolean border) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementBorder[i] = border;
        hudBorderOverride[i] = true;
        hudMarkDirty();
    }

    public static boolean isHudElementBorder(String id) {
        int i = hudIndexOf(id);
        return i >= 0 && hudElementBorder[i];
    }

    public static void setHudElementTextShadow(String id, boolean shadow) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementShadow[i] = shadow;
        hudShadowOverride[i] = true;
        hudMarkDirty();
    }

    public static boolean isHudElementTextShadow(String id) {
        int i = hudIndexOf(id);
        return i >= 0 && hudElementShadow[i];
    }

    public static void setHudElementRoundedCorners(String id, boolean rounded) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementRounded[i] = rounded;
        hudRoundedOverride[i] = true;
        hudMarkDirty();
    }

    public static boolean isHudElementRoundedCorners(String id) {
        int i = hudIndexOf(id);
        return i >= 0 && hudElementRounded[i];
    }

    public static void setHudElementChroma(String id, boolean chroma) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementChroma[i] = chroma;
        hudChromaOverride[i] = true;
        hudMarkDirty();
    }

    public static boolean isHudElementChroma(String id) {
        int i = hudIndexOf(id);
        return i >= 0 && hudElementChroma[i];
    }

    /** Chroma speed 1..100, Lunar's default 40. */
    public static void setHudElementChromaSpeed(String id, int speed) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementChromaSpeed[i] = speed < 1 ? 1 : (speed > 100 ? 100 : speed);
        hudChromaSpeedOverride[i] = true;
        hudMarkDirty();
    }

    public static int getHudElementChromaSpeed(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudElementChromaSpeed[i] : 40;
    }

    /** {@code wave} (default) or {@code shift}, matching Lunar's chroma type enum. */
    public static void setHudElementChromaType(String id, String type) {
        int i = hudIndexOf(id);
        if (i < 0) {
            return;
        }
        hudElementChromaType[i] = type != null && "shift".equalsIgnoreCase(type.trim())
                ? HUD_CHROMA_SHIFT : HUD_CHROMA_WAVE;
        hudChromaTypeOverride[i] = true;
        hudMarkDirty();
    }

    public static String getHudElementChromaType(String id) {
        int i = hudIndexOf(id);
        return i >= 0 && hudElementChromaType[i] == HUD_CHROMA_SHIFT ? "shift" : "wave";
    }

    /** Forces the HUD cache to redraw on the next frame. */
    public static void invalidateHudCache() {
        hudMarkDirty();
    }

    // ---- Vanilla HUD footprint: public surface -------------------------------------------
    // Same shape as the element surface above: typed getters by id, range-checked setters and
    // a per-frame snapshot. Unknown ids and null strings are ignored, never throw.

    /** Merge mode for one of our elements: {@code move}, {@code hide} or {@code overlay}. */
    public static void setHudElementMergeMode(String id, String mode) {
        int i = hudIndexOf(id);
        int m = hudMergeMode(mode);
        if (i < 0 || m < 0) {
            return;
        }
        hudElementMerge[i] = m;
        hudMarkDirty();
    }

    /** Merge mode id for one of our elements, never null. */
    public static String getHudElementMergeMode(String id) {
        int i = hudIndexOf(id);
        return hudMergeName(i >= 0 ? hudElementMerge[i] : HUD_MERGE_MOVE);
    }

    /** Master switch for the merge pass. Off still measures and exposes the footprints. */
    public static void setHudVanillaMergeEnabled(boolean enabled) {
        hudVanillaMergeEnabled = enabled;
        hudMarkDirty();
    }

    public static boolean isHudVanillaMergeEnabled() {
        return hudVanillaMergeEnabled;
    }

    /** Number of vanilla HUD elements tracked by the footprint pass. */
    public static int getVanillaHudElementCount() {
        return VANILLA_HUD_COUNT;
    }

    /** Vanilla element id at {@code index}, or null when out of range. */
    public static String getVanillaHudElementId(int index) {
        return index >= 0 && index < VANILLA_HUD_COUNT ? vanillaHudIds[index] : null;
    }

    /** True when this 1.8.9 build has a measurable renderer for the element. */
    public static boolean isVanillaHudElementSupported(String id) {
        int j = vanillaIndexOf(id);
        return j >= 0 && vanillaHudSupported[j];
    }

    /** Whether this footprint takes part in merging. Unknown ids are ignored. */
    public static void setVanillaHudElementEnabled(String id, boolean enabled) {
        int j = vanillaIndexOf(id);
        if (j < 0) {
            return;
        }
        vanillaHudEnabled[j] = enabled;
        hudMarkDirty();
    }

    public static boolean isVanillaHudElementEnabled(String id) {
        int j = vanillaIndexOf(id);
        return j >= 0 && vanillaHudEnabled[j];
    }

    /**
     * Claims a vanilla element hidden. The helper runs after vanilla has drawn, so it cannot
     * un-draw it itself; the flag is read by the agent exactly like
     * {@link #isScoreboardReplacingVanilla()}, and a hidden footprint stops taking part in
     * merges.
     */
    public static void setVanillaHudElementHidden(String id, boolean hidden) {
        int j = vanillaIndexOf(id);
        if (j < 0) {
            return;
        }
        vanillaHudHidden[j] = hidden;
        hudMarkDirty();
    }

    /** True when the element is configured hidden, claimed by a HIDE element, or replaced. */
    public static boolean isVanillaHudElementHidden(String id) {
        int j = vanillaIndexOf(id);
        if (j < 0) {
            return false;
        }
        if (vanillaHudHidden[j] || vanillaHudFrameHidden[j]) {
            return true;
        }
        return j == VANILLA_SCOREBOARD && isScoreboardReplacingVanilla();
    }

    /** True when the footprint has a rect this frame. */
    public static boolean isVanillaHudElementVisible(String id) {
        int j = vanillaIndexOf(id);
        return j >= 0 && vanillaHudRectValid[j];
    }

    public static float getVanillaHudElementX(String id) {
        int j = vanillaIndexOf(id);
        return j >= 0 ? vanillaHudRectX[j] : 0.0f;
    }

    public static float getVanillaHudElementY(String id) {
        int j = vanillaIndexOf(id);
        return j >= 0 ? vanillaHudRectY[j] : 0.0f;
    }

    public static float getVanillaHudElementWidth(String id) {
        int j = vanillaIndexOf(id);
        return j >= 0 ? vanillaHudRectW[j] : 0.0f;
    }

    public static float getVanillaHudElementHeight(String id) {
        int j = vanillaIndexOf(id);
        return j >= 0 ? vanillaHudRectH[j] : 0.0f;
    }

    /** Our element's resolved rect this frame in display pixels (0 when not drawn). */
    public static float getHudElementRectX(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudRectX[i] : 0.0f;
    }

    public static float getHudElementRectY(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudRectY[i] : 0.0f;
    }

    public static float getHudElementRectWidth(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudRectW[i] : 0.0f;
    }

    public static float getHudElementRectHeight(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudRectH[i] : 0.0f;
    }

    /** Pixels the merge pass shifted our element this frame (0 when it did not move). */
    public static float getHudElementMergeShiftX(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudMergeShiftX[i] : 0.0f;
    }

    public static float getHudElementMergeShiftY(String id) {
        int i = hudIndexOf(id);
        return i >= 0 ? hudMergeShiftY[i] : 0.0f;
    }

    /**
     * Per-frame snapshot, one row per vanilla footprint and one per HUD element:
     * {@code V|id|visible|supported|hidden|x|y|w|h} and
     * {@code E|id|visible|mode|x|y|w|h|shiftX|shiftY}. Numbers are display pixels.
     */
    public static String[] getHudFrameSnapshot() {
        String[] out = new String[VANILLA_HUD_COUNT + HUD_ELEMENT_COUNT];
        int n = 0;
        for (int j = 0; j < VANILLA_HUD_COUNT; j++) {
            out[n++] = "V|" + vanillaHudIds[j]
                    + "|" + (vanillaHudRectValid[j] ? 1 : 0)
                    + "|" + (vanillaHudSupported[j] ? 1 : 0)
                    + "|" + (isVanillaHudElementHidden(vanillaHudIds[j]) ? 1 : 0)
                    + "|" + hudFixed1(vanillaHudRectX[j])
                    + "|" + hudFixed1(vanillaHudRectY[j])
                    + "|" + hudFixed1(vanillaHudRectW[j])
                    + "|" + hudFixed1(vanillaHudRectH[j]);
        }
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            out[n++] = "E|" + hudElementIds[i]
                    + "|" + (hudRectW[i] > 0.0f ? 1 : 0)
                    + "|" + hudMergeName(hudElementMerge[i])
                    + "|" + hudFixed1(hudRectX[i])
                    + "|" + hudFixed1(hudRectY[i])
                    + "|" + hudFixed1(hudRectW[i])
                    + "|" + hudFixed1(hudRectH[i])
                    + "|" + hudFixed1(hudMergeShiftX[i])
                    + "|" + hudFixed1(hudMergeShiftY[i]);
        }
        return out;
    }

    /**
     * Writes the non-default merge configuration through the pending edit ring
     * ({@link #addModEdit}), the same path the editor uses for anchors, offsets and
     * visibility. Only deviations are written so a 60+ element HUD cannot flush the
     * {@link #MAX_MOD_EDITS} ring; call it when the user changes a merge setting, not per frame.
     */
    public static void persistHudMergeConfig() {
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            if (hudElementMerge[i] != HUD_MERGE_MOVE) {
                addModEdit(hudElementIds[i], "merge", hudMergeName(hudElementMerge[i]));
            }
        }
        for (int j = 0; j < VANILLA_HUD_COUNT; j++) {
            if (!vanillaHudEnabled[j] || vanillaHudHidden[j]) {
                addModEdit("vanilla-hud", vanillaHudIds[j],
                        (vanillaHudEnabled[j] ? "on" : "off")
                                + (vanillaHudHidden[j] ? "/hidden" : ""));
            }
        }
    }

    // ---- Lunar HUD framework: anchor model ----------------------------------------------

    /**
     * Applies the per-element defaults generated from
     * {@code research/data/lunar-hud-defaults.json} - the single source shared with
     * {@code crates/ojbs-core/src/modules.rs} - then checks the applied set back against
     * the table. A row is
     * {@code index|Lunar id|anchor|dx|dy|scale|background|border|textShadow|rounded};
     * see the table's comment for the field rules. Self-check: a duplicate index, an
     * unknown anchor, a malformed row, or a row count, offset sum or anchor histogram
     * that no longer matches the JSON's counts is logged.
     */
    private static void hudApplyLunarDefaults(String[] rows) {
        int jsonRows = 0;
        int differs = 0;
        int dxSum = 0;
        int dySum = 0;
        int scaleSum = 0;
        boolean[] seen = new boolean[HUD_ELEMENT_COUNT];
        int[] anchorCounts = new int[HUD_ANCHOR_COUNT];
        for (int r = 0; r < rows.length; r++) {
            String[] f = rows[r].split("\\|", -1);
            if (f.length != HUD_DEFAULT_FIELDS) {
                differs++;
                continue;
            }
            int i = hudParseInt(f[0], -1);
            int anchor = hudAnchorFromName(f[2].trim());
            int dx = hudParseInt(f[3], 0);
            int dy = hudParseInt(f[4], 0);
            if (i < 0 || i >= HUD_ELEMENT_COUNT || anchor < 0 || seen[i]
                    || !hudJsonToggleValid(f[6]) || !hudJsonToggleValid(f[7])
                    || !hudJsonToggleValid(f[8]) || !hudJsonToggleValid(f[9])) {
                differs++;
                System.err.println("[ojbs] hud: bad default row for "
                        + (i >= 0 && i < HUD_ELEMENT_COUNT ? hudElementIds[i] : f[0]));
                continue;
            }
            seen[i] = true;
            hudElementAnchor[i] = anchor;
            hudElementX[i] = dx;
            hudElementY[i] = dy;
            hudElementScale[i] = hudParseFloat(f[5], hudElementScale[i]);
            hudElementBackground[i] = hudJsonToggle(f[6], hudElementBackground[i]);
            hudElementBorder[i] = hudJsonToggle(f[7], hudElementBorder[i]);
            hudElementShadow[i] = hudJsonToggle(f[8], hudElementShadow[i]);
            hudElementRounded[i] = hudJsonToggle(f[9], hudElementRounded[i]);
            if (!hudJsonToggleMatches(f[6], hudElementBackground[i])
                    || !hudJsonToggleMatches(f[7], hudElementBorder[i])
                    || !hudJsonToggleMatches(f[8], hudElementShadow[i])
                    || !hudJsonToggleMatches(f[9], hudElementRounded[i])) {
                differs++;
                System.err.println("[ojbs] hud: " + hudElementIds[i]
                        + " differs from its Lunar default row");
            }
            if (HUD_NO_LUNAR_ROW.equals(f[1])) {
                continue;
            }
            jsonRows++;
            anchorCounts[anchor]++;
            dxSum += dx;
            dySum += dy;
            scaleSum += Math.round(hudElementScale[i] * 100.0f);
        }
        boolean anchorsMatch = true;
        for (int a = 0; a < HUD_ANCHOR_COUNT; a++) {
            if (anchorCounts[a] != HUD_JSON_ANCHOR_COUNTS[a]) {
                anchorsMatch = false;
                break;
            }
        }
        if (jsonRows != HUD_JSON_ROW_COUNT || dxSum != HUD_JSON_DX_SUM
                || dySum != HUD_JSON_DY_SUM || scaleSum != HUD_JSON_SCALE_SUM
                || !anchorsMatch) {
            differs++;
        }
        if (differs > 0) {
            System.err.println("[ojbs] hud: " + differs + " default(s) differ from "
                    + "research/data/lunar-hud-defaults.json (" + jsonRows + "/"
                    + HUD_JSON_ROW_COUNT + " rows, dx " + dxSum + "/" + HUD_JSON_DX_SUM
                    + ", dy " + dySum + "/" + HUD_JSON_DY_SUM + ", scale "
                    + (scaleSum / 100.0f) + "/" + (HUD_JSON_SCALE_SUM / 100.0f) + ", anchors "
                    + (anchorsMatch ? "match" : "differ") + ")");
        }
    }

    private static boolean hudJsonToggle(String value, boolean current) {
        if ("T".equals(value)) {
            return true;
        }
        if ("F".equals(value)) {
            return false;
        }
        return current;
    }

    /** One toggle field: exactly 'T', 'F' or '.' (no value). */
    private static boolean hudJsonToggleValid(String value) {
        return value != null && value.length() == 1
                && (value.charAt(0) == 'T' || value.charAt(0) == 'F'
                        || value.charAt(0) == HUD_JSON_KEEP);
    }

    private static boolean hudJsonToggleMatches(String value, boolean applied) {
        if ("T".equals(value)) {
            return applied;
        }
        if ("F".equals(value)) {
            return !applied;
        }
        return true;
    }

    private static boolean hudIsLeftFamily(int a) {
        return a == HUD_ANCHOR_TOP_LEFT || a == HUD_ANCHOR_MIDDLE_LEFT || a == HUD_ANCHOR_BOTTOM_LEFT;
    }

    private static boolean hudIsCenterFamily(int a) {
        return a == HUD_ANCHOR_TOP_CENTER || a == HUD_ANCHOR_MIDDLE_CENTER;
    }

    private static boolean hudIsRightFamily(int a) {
        return a == HUD_ANCHOR_TOP_RIGHT || a == HUD_ANCHOR_MIDDLE_RIGHT || a == HUD_ANCHOR_BOTTOM_RIGHT;
    }

    private static boolean hudIsTopFamily(int a) {
        return a == HUD_ANCHOR_TOP_LEFT || a == HUD_ANCHOR_TOP_CENTER || a == HUD_ANCHOR_TOP_RIGHT;
    }

    private static boolean hudIsMiddleFamily(int a) {
        return a == HUD_ANCHOR_MIDDLE_LEFT || a == HUD_ANCHOR_MIDDLE_CENTER
                || a == HUD_ANCHOR_MIDDLE_RIGHT;
    }

    private static boolean hudIsBottomFamily(int a) {
        return a >= HUD_ANCHOR_BOTTOM_LEFT;
    }

    private static boolean hudIsBottomCenter(int a) {
        return a == HUD_ANCHOR_BOTTOM_CENTER_LEFT || a == HUD_ANCHOR_BOTTOM_CENTER_RIGHT;
    }

    /** Lunar {@code pvwphlfjzuztll#anchorOriginX}: origin in unscaled GUI space. */
    private static float hudAnchorOriginX(int anchor, float width, float elementWidth) {
        if (anchor == HUD_ANCHOR_BOTTOM_CENTER_LEFT) {
            return width / 2.0f - elementWidth + HUD_BOTTOM_CENTER_REACH;
        }
        if (anchor == HUD_ANCHOR_BOTTOM_CENTER_RIGHT) {
            return width / 2.0f - HUD_BOTTOM_CENTER_REACH;
        }
        if (hudIsLeftFamily(anchor)) {
            return HUD_PAD;
        }
        if (hudIsCenterFamily(anchor)) {
            return width / 2.0f - elementWidth / 2.0f;
        }
        return width - elementWidth - HUD_PAD;
    }

    /** Lunar {@code pvwphlfjzuztll#anchorOriginY}. */
    private static float hudAnchorOriginY(int anchor, float height, float elementHeight) {
        if (hudIsTopFamily(anchor)) {
            return HUD_PAD;
        }
        if (hudIsMiddleFamily(anchor)) {
            return height / 2.0f - elementHeight / 2.0f;
        }
        return height - elementHeight - HUD_PAD;
    }

    /** Lunar {@code pvwphlfjzuztll#edgeRateX}: how the box grows away from its anchor. */
    private static float hudEdgeRateX(int anchor, float elementWidth) {
        if (anchor == HUD_ANCHOR_BOTTOM_CENTER_LEFT) {
            return HUD_BOTTOM_CENTER_REACH - elementWidth;
        }
        if (anchor == HUD_ANCHOR_BOTTOM_CENTER_RIGHT) {
            return -HUD_BOTTOM_CENTER_REACH;
        }
        if (hudIsLeftFamily(anchor)) {
            return HUD_PAD;
        }
        if (hudIsCenterFamily(anchor)) {
            return -elementWidth / 2.0f;
        }
        return -elementWidth - HUD_PAD;
    }

    /** Lunar {@code pvwphlfjzuztll#edgeRateY}. */
    private static float hudEdgeRateY(int anchor, float elementHeight) {
        if (hudIsTopFamily(anchor)) {
            return HUD_PAD;
        }
        if (hudIsMiddleFamily(anchor)) {
            return -elementHeight / 2.0f;
        }
        return -elementHeight - HUD_PAD;
    }

    /** Lunar {@code scalePivotX = origin - edgeRateX * scale}, used by the editor handle. */
    public static float getHudAnchorPivotX(int anchor, float origin, float elementWidth, float scale) {
        if (anchor < 0 || anchor >= HUD_ANCHOR_COUNT) {
            return origin;
        }
        return origin - hudEdgeRateX(anchor, elementWidth) * scale;
    }

    /** Lunar {@code scalePivotY = origin - edgeRateY * scale}. */
    public static float getHudAnchorPivotY(int anchor, float origin, float elementHeight, float scale) {
        if (anchor < 0 || anchor >= HUD_ANCHOR_COUNT) {
            return origin;
        }
        return origin - hudEdgeRateY(anchor, elementHeight) * scale;
    }

    /** Anchor from a click position: thirds per axis, bottom-middle split at W/3 + W/6. */
    public static int getHudAnchorFromMouse(float mouseX, float mouseY, float width, float height) {
        int column;
        if (mouseX < width / 3.0f) {
            column = 0;
        } else if (mouseX < width * 2.0f / 3.0f) {
            column = 1;
        } else {
            column = 2;
        }
        int row;
        if (mouseY < height / 3.0f) {
            row = 0;
        } else if (mouseY < height * 2.0f / 3.0f) {
            row = 1;
        } else {
            row = 2;
        }
        if (row == 2 && column == 1) {
            return mouseX < width / 3.0f + width / 6.0f
                    ? HUD_ANCHOR_BOTTOM_CENTER_LEFT : HUD_ANCHOR_BOTTOM_CENTER_RIGHT;
        }
        if (row == 2 && column == 2) {
            // The bottom row has no plain centre: the pair covers the middle column.
            return HUD_ANCHOR_BOTTOM_RIGHT;
        }
        return row * 3 + column;
    }

    private static int hudAnchorFromName(String name) {
        if (name == null) {
            return -1;
        }
        if (name.equals("topLeft")) return HUD_ANCHOR_TOP_LEFT;
        if (name.equals("topCenter")) return HUD_ANCHOR_TOP_CENTER;
        if (name.equals("topRight")) return HUD_ANCHOR_TOP_RIGHT;
        if (name.equals("middleLeft")) return HUD_ANCHOR_MIDDLE_LEFT;
        if (name.equals("middleCenter")) return HUD_ANCHOR_MIDDLE_CENTER;
        if (name.equals("middleRight")) return HUD_ANCHOR_MIDDLE_RIGHT;
        if (name.equals("bottomLeft")) return HUD_ANCHOR_BOTTOM_LEFT;
        if (name.equals("bottomCenterLeft")) return HUD_ANCHOR_BOTTOM_CENTER_LEFT;
        if (name.equals("bottomCenterRight")) return HUD_ANCHOR_BOTTOM_CENTER_RIGHT;
        if (name.equals("bottomRight")) return HUD_ANCHOR_BOTTOM_RIGHT;
        return -1;
    }

    private static String hudAnchorName(int anchor) {
        switch (anchor) {
            case HUD_ANCHOR_TOP_CENTER: return "topCenter";
            case HUD_ANCHOR_TOP_RIGHT: return "topRight";
            case HUD_ANCHOR_MIDDLE_LEFT: return "middleLeft";
            case HUD_ANCHOR_MIDDLE_CENTER: return "middleCenter";
            case HUD_ANCHOR_MIDDLE_RIGHT: return "middleRight";
            case HUD_ANCHOR_BOTTOM_LEFT: return "bottomLeft";
            case HUD_ANCHOR_BOTTOM_CENTER_LEFT: return "bottomCenterLeft";
            case HUD_ANCHOR_BOTTOM_CENTER_RIGHT: return "bottomCenterRight";
            case HUD_ANCHOR_BOTTOM_RIGHT: return "bottomRight";
            case HUD_ANCHOR_TOP_LEFT:
            default: return "topLeft";
        }
    }

    private static int hudIndexOf(String id) {
        if (id == null) {
            return -1;
        }
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            if (id.equals(hudElementIds[i])) {
                return i;
            }
        }
        return -1;
    }

    // ---- Lunar HUD options: per-element store -------------------------------------------

    private static void hudOptionDefault(int i, int slot, String value) {
        if (i < 0 || i >= HUD_ELEMENT_COUNT || slot < 0 || slot >= HUD_OPTION_SLOTS) {
            return;
        }
        hudOptionValues[i * HUD_OPTION_SLOTS + slot] = value;
    }

    /**
     * Sets one element option by id and slot (the {@code OPT_*} constants). Unknown ids and
     * out-of-range slots are ignored; values are capped and null clears the option back to
     * its default. The layout generation is bumped so cached measurements rebuild.
     */
    public static void setHudElementOption(String id, int slot, String value) {
        int i = hudIndexOf(id);
        if (i < 0 || slot < 0 || slot >= HUD_OPTION_SLOTS) {
            return;
        }
        String clean = value == null ? null : sanitizeDisplay(value, MAX_HUD_OPTION_LENGTH);
        hudOptionValues[i * HUD_OPTION_SLOTS + slot] = clean;
        // An explicit setter owns this slot: pushed specs can no longer replace it.
        hudOptionSource[i * HUD_OPTION_SLOTS + slot] = 1;
        hudMarkDirty();
    }

    /** One element option, or null when unset or out of range. */
    public static String getHudElementOption(String id, int slot) {
        int i = hudIndexOf(id);
        if (i < 0 || slot < 0 || slot >= HUD_OPTION_SLOTS) {
            return null;
        }
        return hudOptionValues[i * HUD_OPTION_SLOTS + slot];
    }

    private static String hudOptString(int i, int slot, String fallback) {
        String value = hudOptionValues[i * HUD_OPTION_SLOTS + slot];
        return value == null ? fallback : value;
    }

    /**
     * Slot of one option by its Lunar name, from the spec order the agent pushed
     * ({@code key|type|...} or the 9-field wire form {@code type|key|...}). The spec
     * order is the slot order, so a named option resolves without guessing indexes.
     * Returns -1 when no spec carries that name.
     */
    private static int hudOptSlot(int i, String name) {
        if (name == null || i < 0 || i >= HUD_ELEMENT_COUNT) {
            return -1;
        }
        String[] specs;
        synchronized (MENU_LOCK) {
            int slot = indexOfModLocked(hudElementIds[i]);
            specs = slot < 0 ? null : optionSpecs[slot];
        }
        if (specs == null) {
            return -1;
        }
        for (int s = 0; s < specs.length; s++) {
            String spec = specs[s];
            if (spec == null) {
                continue;
            }
            String[] fields = spec.split("\\|", -1);
            String key = fields.length >= OPTION_SPEC_WIRE_FIELDS ? fields[1]
                    : (fields.length > 0 ? fields[0] : null);
            if (name.equalsIgnoreCase(key)) {
                return s;
            }
        }
        return -1;
    }

    /** Named boolean option: the spec's slot when present, else the legacy slot. */
    private static boolean hudOptNamedBool(int i, String name, int fallbackSlot, boolean fallback) {
        int slot = hudOptSlot(i, name);
        return hudOptBool(i, slot >= 0 ? slot : fallbackSlot, fallback);
    }

    /** Named integer option: the spec's slot when present, else the legacy slot. */
    private static int hudOptNamedInt(int i, String name, int fallbackSlot, int fallback) {
        int slot = hudOptSlot(i, name);
        return hudOptInt(i, slot >= 0 ? slot : fallbackSlot, fallback);
    }

    /** Named float option: the spec's slot when present, else the legacy slot. */
    private static float hudOptNamedFloat(int i, String name, int fallbackSlot, float fallback) {
        int slot = hudOptSlot(i, name);
        return hudOptFloat(i, slot >= 0 ? slot : fallbackSlot, fallback);
    }

    /** Named string option: the spec's slot when present, else the legacy slot. */
    private static String hudOptNamedString(int i, String name, int fallbackSlot, String fallback) {
        int slot = hudOptSlot(i, name);
        return hudOptString(i, slot >= 0 ? slot : fallbackSlot, fallback);
    }

    /** Named colour option: the spec's slot when present, else the legacy slot. */
    private static int hudOptNamedColor(int i, String name, int fallbackSlot, int fallback) {
        int slot = hudOptSlot(i, name);
        return hudOptColor(i, slot >= 0 ? slot : fallbackSlot, fallback);
    }

    private static int hudOptInt(int i, int slot, int fallback) {
        String value = hudOptionValues[i * HUD_OPTION_SLOTS + slot];
        if (value == null) {
            return fallback;
        }
        try {
            return Integer.parseInt(value.trim());
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    private static float hudOptFloat(int i, int slot, float fallback) {
        String value = hudOptionValues[i * HUD_OPTION_SLOTS + slot];
        if (value == null) {
            return fallback;
        }
        try {
            float parsed = Float.parseFloat(value.trim());
            return Float.isNaN(parsed) || Float.isInfinite(parsed) ? fallback : parsed;
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    private static boolean hudOptBool(int i, int slot, boolean fallback) {
        String value = hudOptionValues[i * HUD_OPTION_SLOTS + slot];
        if (value == null) {
            return fallback;
        }
        if ("true".equalsIgnoreCase(value.trim()) || "1".equals(value.trim())) {
            return true;
        }
        if ("false".equalsIgnoreCase(value.trim()) || "0".equals(value.trim())) {
            return false;
        }
        return fallback;
    }

    private static int hudOptColor(int i, int slot, int fallback) {
        return hudParseColor(hudOptionValues[i * HUD_OPTION_SLOTS + slot], fallback);
    }

    /** Parses {@code -1}, decimal, {@code 0xRRGGBB[AA]} or {@code #RRGGBB[AA]}. */
    private static int hudParseColor(String raw, int fallback) {
        if (raw == null) {
            return fallback;
        }
        String value = raw.trim();
        if (value.isEmpty()) {
            return fallback;
        }
        try {
            int color;
            if (value.startsWith("#")) {
                color = (int) Long.parseLong(value.substring(1), 16);
            } else if (value.startsWith("0x") || value.startsWith("0X")) {
                color = (int) Long.parseLong(value.substring(2), 16);
            } else {
                color = (int) Long.parseLong(value);
            }
            if ((color & 0xFFFFFF) != 0 && (color >>> 24) == 0) {
                color |= 0xFF000000;
            }
            return color;
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    // ---- Lunar HUD framework: scale -----------------------------------------------------

    /** Lunar {@code fffhzjqphggrtu#getScale}. */
    private static float hudGetScale(int i) {
        float mcScale = hudMinecraftGuiScale();
        // Lunar divides by the GUI scale: option / guiScale. An unset hudGuiScale must
        // therefore fall back to the GUI scale itself, not its reciprocal.
        float gui = hudUseMinecraftGuiScale ? mcScale
                : (hudGuiScale > 0.0f ? hudGuiScale : mcScale);
        if (!(gui > 0.0f)) {
            gui = 1.0f;
        }
        float s = hudUseMinecraftGuiScale ? 1.0f / gui : hudElementScale[i] / gui;
        // ItemCounterElement$Data#getScale: the parent's childScale applies only when
        // the element's own scale option is exactly 1.0.
        if (i == 20 && hudElementScale[i] == 1.0f) {
            float child = hudOptNamedFloat(20, "childScale", OPT_SCALE, 1.0f);
            child = child < 0.25f ? 0.25f : (child > 2.0f ? 2.0f : child);
            s *= child;
        }
        return s > 0.0f ? s : 1.0f;
    }

    /** Minecraft's own GUI scale factor, derived from the scaled resolution. */
    private static float hudMinecraftGuiScale() {
        ave mc = ave.A();
        if (mc == null || mc.d <= 0 || mc.e <= 0) {
            return 1.0f;
        }
        int scaledW = new avr(mc).a();
        if (scaledW <= 0) {
            return 1.0f;
        }
        float factor = (float) mc.d / (float) scaledW;
        if (factor < 1.0f) {
            factor = 1.0f;
        } else if (factor > 4.0f) {
            factor = 4.0f;
        }
        return factor;
    }

    // ---- Lunar HUD framework: colour and text -------------------------------------------

    /** Clamps text alpha to Lunar's floor of 4 so transparent text still draws. */
    private static int hudAlphaFloor(int argb) {
        int alpha = (argb >>> 24) & 0xFF;
        if (alpha >= HUD_TEXT_ALPHA_FLOOR) {
            return argb;
        }
        return (argb & 0x00FFFFFF) | (HUD_TEXT_ALPHA_FLOOR << 24);
    }

    /** Per-character chroma, Lunar {@code t ywpacxvzklnav#ethuxiukrobofk(position)}. */
    private static int hudChromaColor(int argb, float position, int speed, int type,
            int width, int height) {
        int alpha = (argb >>> 24) & 0xFF;
        hudRgbToHsb(argb & 0xFFFFFF);
        int s = speed < 1 ? 1 : (speed > 100 ? 100 : speed);
        double f = (100.1 - s) / 100.0;
        if (f <= 0.0) {
            f = 0.001;
        }
        double p = (width + height) - position;
        double nano = System.nanoTime();
        double hue;
        if (type == HUD_CHROMA_SHIFT) {
            hue = (nano / (1.0e10 * f)) % 1.0;
        } else {
            hue = ((nano + p * 2.0e7 * f) / (1.0e10 * f)) % 1.0;
        }
        if (hue < 0.0) {
            hue += 1.0;
        }
        int rgb = hsbToRgb((float) hue, hudHsbSaturation, hudHsbBrightness) & 0xFFFFFF;
        return (alpha << 24) | rgb;
    }

    /** Exact port of {@code java.awt.Color.RGBtoHSB} into scratch fields. */
    private static void hudRgbToHsb(int rgb) {
        int r = (rgb >> 16) & 0xFF;
        int g = (rgb >> 8) & 0xFF;
        int b = rgb & 0xFF;
        int cmax = r > g ? r : g;
        if (b > cmax) {
            cmax = b;
        }
        int cmin = r < g ? r : g;
        if (b < cmin) {
            cmin = b;
        }
        float brightness = ((float) cmax) / 255.0f;
        float saturation = cmax != 0 ? ((float) (cmax - cmin)) / ((float) cmax) : 0.0f;
        float hue;
        if (saturation == 0.0f) {
            hue = 0.0f;
        } else {
            float redc = ((float) (cmax - r)) / ((float) (cmax - cmin));
            float greenc = ((float) (cmax - g)) / ((float) (cmax - cmin));
            float bluec = ((float) (cmax - b)) / ((float) (cmax - cmin));
            if (r == cmax) {
                hue = bluec - greenc;
            } else if (g == cmax) {
                hue = 2.0f + redc - bluec;
            } else {
                hue = 4.0f + greenc - redc;
            }
            hue = hue / 6.0f;
            if (hue < 0.0f) {
                hue = hue + 1.0f;
            }
        }
        hudHsbHue = hue;
        hudHsbSaturation = saturation;
        hudHsbBrightness = brightness;
    }

    /** Exact port of {@code java.awt.Color.HSBtoRGB}. */
    private static int hsbToRgb(float hue, float saturation, float brightness) {
        int r = 0;
        int g = 0;
        int b = 0;
        if (saturation == 0.0f) {
            r = g = b = (int) (brightness * 255.0f + 0.5f);
        } else {
            float h = (hue - (float) Math.floor(hue)) * 6.0f;
            float f = h - (float) Math.floor(h);
            float p = brightness * (1.0f - saturation);
            float q = brightness * (1.0f - saturation * f);
            float t = brightness * (1.0f - saturation * (1.0f - f));
            switch ((int) h) {
                case 0:
                    r = (int) (brightness * 255.0f + 0.5f);
                    g = (int) (t * 255.0f + 0.5f);
                    b = (int) (p * 255.0f + 0.5f);
                    break;
                case 1:
                    r = (int) (q * 255.0f + 0.5f);
                    g = (int) (brightness * 255.0f + 0.5f);
                    b = (int) (p * 255.0f + 0.5f);
                    break;
                case 2:
                    r = (int) (p * 255.0f + 0.5f);
                    g = (int) (brightness * 255.0f + 0.5f);
                    b = (int) (t * 255.0f + 0.5f);
                    break;
                case 3:
                    r = (int) (p * 255.0f + 0.5f);
                    g = (int) (q * 255.0f + 0.5f);
                    b = (int) (brightness * 255.0f + 0.5f);
                    break;
                case 4:
                    r = (int) (t * 255.0f + 0.5f);
                    g = (int) (p * 255.0f + 0.5f);
                    b = (int) (brightness * 255.0f + 0.5f);
                    break;
                case 5:
                    r = (int) (brightness * 255.0f + 0.5f);
                    g = (int) (p * 255.0f + 0.5f);
                    b = (int) (q * 255.0f + 0.5f);
                    break;
                default:
                    break;
            }
        }
        return 0xFF000000 | (r << 16) | (g << 8) | b;
    }

    private static String hudStripFormatting(String text) {
        if (text == null) {
            return "";
        }
        StringBuilder sb = new StringBuilder(text.length());
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c == '\u00a7') {
                i++;
                continue;
            }
            sb.append(c);
        }
        return sb.toString();
    }

    /**
     * One text run with Lunar's text rules: alpha floored at 4, optional shadow, and
     * per-character chroma evaluated at {@code x + y} when the colour animates.
     */
    private static void hudDrawText(avn fr, String text, float x, float y, int argb,
            boolean shadow, boolean chroma, int chromaSpeed, int chromaType,
            int width, int height) {
        if (fr == null || text == null || text.isEmpty()) {
            return;
        }
        if (hudCurrentElement >= 0) {
            // A custom element draw that passes the default white takes the element's
            // pushed text colour; explicit colours are left alone. A pushed shadow and
            // chroma settings replace the call-site defaults the same way.
            int wireBase = hudCurrentElement * HUD_WIRE_SLOTS;
            if (argb == -1) {
                argb = hudElementTextColor[hudCurrentElement];
            }
            if (hudWireValues[wireBase + WIRE_TEXT_SHADOW] != null) {
                shadow = hudElementShadow[hudCurrentElement];
            }
            if (chroma) {
                chromaSpeed = hudElementChromaSpeed[hudCurrentElement];
                chromaType = hudElementChromaType[hudCurrentElement];
            }
        }
        hudFlushSolid();
        int color = hudAlphaFloor(argb);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        try {
            if (chroma) {
                // Chroma derives a per-character colour from position and time, so a cached
                // list would never hit: keep the existing per-character path unchanged.
                String plain = hudStripFormatting(text);
                float cx = x;
                for (int i = 0; i < plain.length(); i++) {
                    char c = plain.charAt(i);
                    String ch = hudChar(c);
                    int cc = hudChromaColor(color, cx + y, chromaSpeed, chromaType, width, height);
                    fr.a(ch, cx, y, cc, shadow);
                    // getCharWidth(char): the advance without a throwaway string measure.
                    cx += fr.a(c);
                }
                return;
            }
            if (hudTextObfuscated(text)) {
                // Vanilla re-randomizes §k glyphs on every draw: a list would freeze them.
                fr.a(text, x, y, color, shadow);
                return;
            }
            int[] cached = hudTextCacheGet(fr, text, color, shadow);
            if (cached != null) {
                hudTextCacheDraw(cached[HUD_TEXT_REC_LIST], x, y);
                return;
            }
            hudTextCacheMisses++;
            int list = hudTextCacheCompile(fr, text, color, shadow);
            if (list == 0) {
                // No display lists in this context (or the font threw): draw direct.
                fr.a(text, x, y, color, shadow);
                return;
            }
            int bytes = hudTextCacheEstimateBytes(text, shadow);
            if (bytes > HUD_TEXT_CACHE_MAX_BYTES) {
                GL11.glDeleteLists(list, 1);
                fr.a(text, x, y, color, shadow);
                return;
            }
            hudTextCachePut(text, color, shadow, list, bytes);
            hudTextCacheDraw(list, x, y);
        } finally {
            GL11.glDisable(GL11.GL_TEXTURE_2D);
        }
    }

    /** One-char string, no allocation for ASCII (chroma and key labels). */
    private static String hudChar(char c) {
        return c < HUD_ASCII.length ? HUD_ASCII[c] : String.valueOf(c);
    }

    /** True when the string contains a §k obfuscated run (randomized per draw). */
    private static boolean hudTextObfuscated(String text) {
        for (int i = 0; i + 1 < text.length(); i++) {
            char c = text.charAt(i);
            if (c == '\u00a7') {
                char code = text.charAt(i + 1);
                if (code == 'k' || code == 'K') {
                    return true;
                }
                i++;
            }
        }
        return false;
    }

    /**
     * Cached {@code FontRenderer.getStringWidth}. The cache is keyed by exact string
     * content and cleared when the font instance changes or it overflows its cap.
     */
    private static int hudWidth(avn fr, String text) {
        if (fr == null || text == null || text.isEmpty()) {
            return 0;
        }
        if (hudWidthCacheFont != fr) {
            hudWidthCache.clear();
            hudWidthCacheFont = fr;
        }
        Integer cached = hudWidthCache.get(text);
        if (cached != null) {
            return cached.intValue();
        }
        int width = fr.a(text);
        if (hudWidthCache.size() >= HUD_WIDTH_CACHE_CAP) {
            hudWidthCache.clear();
        }
        hudWidthCache.put(text, Integer.valueOf(width));
        return width;
    }

    /** Drops cached glyph widths and string display lists (resource pack / font change). */
    public static void hudInvalidateTextMetrics() {
        hudWidthCache.clear();
        hudWidthCacheFont = null;
        // Display lists bake in glyph quads and the font texture id; a reload may replace
        // both. Deletion is deferred to the next HUD frame, which owns the GL context.
        hudTextCacheInvalid = true;
    }

    // ---- Font string display-list cache (research/70 R1) --------------------------------

    /**
     * Per-frame upkeep, render thread only: advances the tick, applies a pending
     * invalidation, drops everything when the GUI-scale signature changed and trims the
     * expired entries every {@link #HUD_TEXT_CACHE_TRIM_INTERVAL} ticks.
     */
    private static void hudTextCacheBeginFrame(int sw, int sh) {
        hudTextCacheTick++;
        if (hudTextCacheInvalid) {
            hudTextCacheDeleteAll();
            hudTextCacheInvalid = false;
        }
        int signature = hudTextCacheSignature(sw, sh);
        if (signature != hudTextCacheGuiSignature) {
            hudTextCacheGuiSignature = signature;
            hudTextCacheDeleteAll();
        }
        if (hudTextCacheTick % HUD_TEXT_CACHE_TRIM_INTERVAL == 0) {
            hudTextCacheTrim();
        }
    }

    /**
     * Identity of the projection the cached quads replay under: display size, the resolved
     * Minecraft GUI scale and the HUD scale options. Any change invalidates the cache.
     */
    private static int hudTextCacheSignature(int sw, int sh) {
        int h = sw;
        h = h * 31 + sh;
        h = h * 31 + Float.floatToIntBits(hudMinecraftGuiScale());
        h = h * 31 + Float.floatToIntBits(hudGuiScale);
        h = h * 31 + (hudUseMinecraftGuiScale ? 1 : 0);
        return h;
    }

    /**
     * Looks one string up; also swaps the font identity and re-arms on a font change.
     * Returns the record array { color, shadow, list, bytes, tick } or null.
     */
    private static int[] hudTextCacheGet(avn fr, String text, int color, boolean shadow) {
        if (hudTextCacheFont != fr) {
            hudTextCacheDeleteAll();
            hudTextCacheFont = fr;
            return null;
        }
        java.util.ArrayList<int[]> records = hudTextCache.get(text);
        if (records == null) {
            return null;
        }
        for (int i = 0; i < records.size(); i++) {
            int[] record = records.get(i);
            if (record[HUD_TEXT_REC_COLOR] == color
                    && (record[HUD_TEXT_REC_SHADOW] != 0) == shadow) {
                record[HUD_TEXT_REC_TICK] = hudTextCacheTick;
                hudTextCacheHits++;
                return record;
            }
        }
        return null;
    }

    /**
     * Compiles one string at the origin into a display list. Returns 0 when the list could
     * not be created (no display-list support, or the font renderer threw); nothing is
     * cached in that case and the caller draws directly.
     */
    private static int hudTextCacheCompile(avn fr, String text, int color, boolean shadow) {
        int list = GL11.glGenLists(1);
        if (list == 0) {
            return 0;
        }
        boolean compiling = false;
        try {
            GL11.glNewList(list, GL11.GL_COMPILE);
            compiling = true;
            fr.a(text, 0.0f, 0.0f, color, shadow);
        } catch (Throwable t) {
            if (compiling) {
                try {
                    GL11.glEndList();
                } catch (Throwable ignored) {
                    // Context lost mid-compile: the list is discarded below either way.
                }
            }
            try {
                GL11.glDeleteLists(list, 1);
            } catch (Throwable ignored) {
                // Nothing to release in a context that cannot make lists.
            }
            return 0;
        }
        GL11.glEndList();
        return list;
    }

    /** Replays one cached list at (x, y); the list was compiled at the origin. */
    private static void hudTextCacheDraw(int list, float x, float y) {
        GL11.glPushMatrix();
        try {
            GL11.glTranslatef(x, y, 0.0f);
            GL11.glCallList(list);
        } finally {
            GL11.glPopMatrix();
        }
    }

    /**
     * Estimated display-list bytes for one string: a fixed list overhead plus 80 bytes per
     * glyph pass. GL exposes no size query, so this is the accounting unit for the budget.
     */
    private static int hudTextCacheEstimateBytes(String text, boolean shadow) {
        return HUD_TEXT_CACHE_BASE_BYTES
                + text.length() * HUD_TEXT_CACHE_GLYPH_BYTES * (shadow ? 2 : 1);
    }

    /** Inserts one record and enforces the entry-count and byte caps, evicting the LRU. */
    private static void hudTextCachePut(String text, int color, boolean shadow,
            int list, int bytes) {
        java.util.ArrayList<int[]> records = hudTextCache.get(text);
        if (records == null) {
            records = new java.util.ArrayList<int[]>(2);
            hudTextCache.put(text, records);
        }
        records.add(new int[] { color, shadow ? 1 : 0, list, bytes, hudTextCacheTick });
        hudTextCacheSize++;
        hudTextCacheBytes += bytes;
        while (hudTextCacheSize > HUD_TEXT_CACHE_MAX_ENTRIES
                || hudTextCacheBytes > HUD_TEXT_CACHE_MAX_BYTES) {
            if (!hudTextCacheEvictEldest()) {
                break;
            }
        }
    }

    /** Deletes the least-recently-used record. Returns false when the cache is empty. */
    private static boolean hudTextCacheEvictEldest() {
        String eldestText = null;
        java.util.ArrayList<int[]> eldestRecords = null;
        int eldestIndex = -1;
        int eldestTick = 0;
        java.util.Iterator<java.util.Map.Entry<String, java.util.ArrayList<int[]>>> it =
                hudTextCache.entrySet().iterator();
        while (it.hasNext()) {
            java.util.Map.Entry<String, java.util.ArrayList<int[]>> mapEntry = it.next();
            java.util.ArrayList<int[]> records = mapEntry.getValue();
            for (int i = 0; i < records.size(); i++) {
                int tick = records.get(i)[HUD_TEXT_REC_TICK];
                if (eldestIndex < 0 || tick < eldestTick) {
                    eldestText = mapEntry.getKey();
                    eldestRecords = records;
                    eldestIndex = i;
                    eldestTick = tick;
                }
            }
        }
        if (eldestIndex < 0) {
            return false;
        }
        int[] record = eldestRecords.get(eldestIndex);
        if (record[HUD_TEXT_REC_LIST] != 0) {
            GL11.glDeleteLists(record[HUD_TEXT_REC_LIST], 1);
        }
        hudTextCacheBytes -= record[HUD_TEXT_REC_BYTES];
        hudTextCacheSize--;
        // Swap-remove: record order is irrelevant, the LRU order lives in the tick.
        int last = eldestRecords.size() - 1;
        eldestRecords.set(eldestIndex, eldestRecords.get(last));
        eldestRecords.remove(last);
        if (eldestRecords.isEmpty()) {
            hudTextCache.remove(eldestText);
        }
        return true;
    }

    /** Ages the cache: drops records older than the TTL (every 50 ticks from begin-frame). */
    private static void hudTextCacheTrim() {
        int oldest = hudTextCacheTick - HUD_TEXT_CACHE_TTL_TICKS;
        java.util.Iterator<java.util.Map.Entry<String, java.util.ArrayList<int[]>>> it =
                hudTextCache.entrySet().iterator();
        while (it.hasNext()) {
            java.util.ArrayList<int[]> records = it.next().getValue();
            for (int i = records.size() - 1; i >= 0; i--) {
                int[] record = records.get(i);
                if (record[HUD_TEXT_REC_TICK] > oldest) {
                    continue;
                }
                if (record[HUD_TEXT_REC_LIST] != 0) {
                    GL11.glDeleteLists(record[HUD_TEXT_REC_LIST], 1);
                }
                hudTextCacheBytes -= record[HUD_TEXT_REC_BYTES];
                hudTextCacheSize--;
                int last = records.size() - 1;
                records.set(i, records.get(last));
                records.remove(last);
            }
            if (records.isEmpty()) {
                it.remove();
            }
        }
    }

    /** Deletes every cached list. GL thread only: display lists need the context. */
    private static void hudTextCacheDeleteAll() {
        java.util.Iterator<java.util.Map.Entry<String, java.util.ArrayList<int[]>>> it =
                hudTextCache.entrySet().iterator();
        while (it.hasNext()) {
            for (int[] record : it.next().getValue()) {
                if (record[HUD_TEXT_REC_LIST] != 0) {
                    GL11.glDeleteLists(record[HUD_TEXT_REC_LIST], 1);
                }
            }
            it.remove();
        }
        hudTextCache.clear();
        hudTextCacheSize = 0;
        hudTextCacheBytes = 0;
        hudTextCacheFont = null;
    }

    /** Drops every cached string list on the next HUD frame (any thread). */
    public static void clearHudTextCache() {
        hudTextCacheInvalid = true;
    }

    public static int getHudTextCacheEntries() {
        return hudTextCacheSize;
    }

    public static int getHudTextCacheBytes() {
        return hudTextCacheBytes;
    }

    public static int getHudTextCacheHits() {
        return hudTextCacheHits;
    }

    public static int getHudTextCacheMisses() {
        return hudTextCacheMisses;
    }

    // ---- Lunar HUD framework: element drawing -------------------------------------------

    private static void hudMarkDirty() {
        hudCacheDirty = true;
        // Any option/anchor/content push invalidates the measure cache and the clip pass.
        hudLayoutGeneration++;
        hudClipDirty = true;
        hudFullRedraw = true;
    }

    private static void hudAddLine(String text, int color) {
        if (text == null || hudElementLineCount >= HUD_MAX_ELEMENT_LINES) {
            return;
        }
        hudElementLines[hudElementLineCount] = text;
        hudElementLineColors[hudElementLineCount] = color;
        hudElementLineCount++;
    }

    /**
     * Lunar {@code fffhzjqphggrtu#weuzcolpbkacmn}, layout half: measure, resolve the anchor
     * in unscaled space and record the rect. The body draw is a second pass so the clip and
     * dirty-rect passes see every rect before anything is drawn.
     */
    private static void hudLayoutElement(avn fr, ave mc, int i, int sw, int sh) {
        hudRectW[i] = 0.0f;
        if (!hudElementEnabled[i]) {
            return;
        }
        float s = hudGetScale(i);
        hudMeasureElement(fr, mc, i);
        if (!hudElementVisible) {
            return;
        }
        int w = hudElementBackground[i] ? hudElementContentWidth + 8 : hudElementContentWidth;
        int h = hudElementBackground[i] ? hudElementContentHeight + 8 : hudElementContentHeight;
        float unscaledW = sw / s;
        float unscaledH = sh / s;
        float x = hudAnchorOriginX(hudElementAnchor[i], unscaledW, w) + hudElementX[i] / s;
        float y = hudAnchorOriginY(hudElementAnchor[i], unscaledH, h) + hudElementY[i] / s;
        if (i == WEBUI_ELEMENT && "FULL".equals(hudOptString(i, OPT_FORMAT, "PANEL"))) {
            // Fullscreen host: the browser covers the whole framebuffer, anchor ignored.
            x = 0.0f;
            y = 0.0f;
            w = (int) (sw / s);
            h = (int) (sh / s);
        }
        if (i == 18 && hudScoreboardLockToVanilla) {
            // Lunar lockToVanillaPosition: the vanilla sidebar slot.
            x = unscaledW - w - 1.0f;
            y = unscaledH / 2.0f + hudScoreboardRowCount * 9.0f / 3.0f - h;
        }
        if (i == 35 && hudOptBool(35, OPT_SHOW_LABEL, false)) {
            // Lunar action bar lockToVanillaPosition: centred in the vanilla slot.
            x = unscaledW / 2.0f - w / 2.0f;
            y = unscaledH - 68.0f - h;
        }
        hudDrawScale[i] = s;
        hudDrawX[i] = x;
        hudDrawY[i] = y;
        hudDrawW[i] = w;
        hudDrawH[i] = h;
        hudRectX[i] = x * s;
        hudRectY[i] = y * s;
        hudRectW[i] = w * s;
        hudRectH[i] = h * s;
        boolean moved = !hudLastRectValid[i]
                || hudRectX[i] != hudLastRectX[i] || hudRectY[i] != hudLastRectY[i]
                || hudRectW[i] != hudLastRectW[i] || hudRectH[i] != hudLastRectH[i];
        if (hudElementChanged || moved) {
            hudExpandDirty(hudLastRectX[i], hudLastRectY[i], hudLastRectW[i], hudLastRectH[i]);
            hudExpandDirty(hudRectX[i], hudRectY[i], hudRectW[i], hudRectH[i]);
            hudClipDirty = true;
        }
        hudLastRectX[i] = hudRectX[i];
        hudLastRectY[i] = hudRectY[i];
        hudLastRectW[i] = hudRectW[i];
        hudLastRectH[i] = hudRectH[i];
        hudLastRectValid[i] = true;
    }

    /** Body half: push/scale, then draw if the current repaint region covers the element. */
    private static void hudDrawElementNow(avn fr, ave mc, int i) {
        if (hudRectW[i] <= 0.0f) {
            return;
        }
        if (hudPartialRedrawActive && !hudRectIntersectsDirty(
                hudRectX[i], hudRectY[i], hudRectW[i], hudRectH[i])) {
            return;
        }
        GL11.glPushMatrix();
        try {
            GL11.glScalef(hudDrawScale[i], hudDrawScale[i], 1.0f);
            hudCurrentElement = i;
            try {
                hudDrawElementBody(fr, mc, i, hudDrawX[i], hudDrawY[i], (int) hudDrawW[i],
                        (int) hudDrawH[i], hudClipTop[i], hudClipBottom[i], hudClipLeft[i],
                        hudClipRight[i]);
            } finally {
                hudCurrentElement = -1;
            }
        } finally {
            GL11.glPopMatrix();
        }
    }

    /** Expands the pending repaint union by one display-pixel rect. */
    private static void hudExpandDirty(float x, float y, float w, float h) {
        if (w <= 0.0f || h <= 0.0f) {
            return;
        }
        if (x < hudDirtyMinX) {
            hudDirtyMinX = x;
        }
        if (y < hudDirtyMinY) {
            hudDirtyMinY = y;
        }
        if (x + w > hudDirtyMaxX) {
            hudDirtyMaxX = x + w;
        }
        if (y + h > hudDirtyMaxY) {
            hudDirtyMaxY = y + h;
        }
    }

    private static boolean hudRectIntersectsDirty(float x, float y, float w, float h) {
        return w > 0.0f && h > 0.0f
                && x < hudRepaintMaxX && x + w > hudRepaintMinX
                && y < hudRepaintMaxY && y + h > hudRepaintMinY;
    }

    /**
     * Clears either the whole HUD framebuffer or just the union of changed element rects.
     * The union is expanded by 2 px for text shadows, clamped to the screen, and abandoned
     * when it covers most of the screen or once a second for a guaranteed full repaint.
     */
    private static void hudPrepareRepaint(int sw, int sh) {
        boolean partial = !hudFullRedraw
                && hudDirtyMinX <= hudDirtyMaxX && hudDirtyMinY <= hudDirtyMaxY;
        float minX = hudDirtyMinX - 2.0f;
        float minY = hudDirtyMinY - 2.0f;
        float maxX = hudDirtyMaxX + 2.0f;
        float maxY = hudDirtyMaxY + 2.0f;
        if (minX < 0.0f) {
            minX = 0.0f;
        }
        if (minY < 0.0f) {
            minY = 0.0f;
        }
        if (maxX > sw) {
            maxX = sw;
        }
        if (maxY > sh) {
            maxY = sh;
        }
        if (partial && (maxX <= minX || maxY <= minY
                || (maxX - minX) * (maxY - minY) > sw * (float) sh * 0.7f)) {
            partial = false;
        }
        GL11.glClearColor(0.0f, 0.0f, 0.0f, 0.0f);
        if (partial) {
            GL11.glEnable(GL11.GL_SCISSOR_TEST);
            // Scissor origin is bottom-left, the HUD's y axis points down.
            GL11.glScissor((int) minX, (int) (sh - maxY), (int) (maxX - minX),
                    (int) (maxY - minY));
            GL11.glClear(GL11.GL_COLOR_BUFFER_BIT);
        } else {
            GL11.glDisable(GL11.GL_SCISSOR_TEST);
            GL11.glClear(GL11.GL_COLOR_BUFFER_BIT);
        }
        // The draw pass tests against the region just cleared; the pending union resets.
        hudRepaintMinX = minX;
        hudRepaintMinY = minY;
        hudRepaintMaxX = maxX;
        hudRepaintMaxY = maxY;
        hudPartialRedrawActive = partial;
        hudDirtyMinX = Float.MAX_VALUE;
        hudDirtyMinY = Float.MAX_VALUE;
        hudDirtyMaxX = -Float.MAX_VALUE;
        hudDirtyMaxY = -Float.MAX_VALUE;
        hudFullRedraw = false;
        if (!partial) {
            // Only a real full repaint resets the once-a-second backstop clock.
            hudLastFullRedrawMillis = System.currentTimeMillis();
        }
    }

    /**
     * Lunar {@code ervtdafitiwape}: a panel is clipped against the screen edges and every
     * other HUD element. Results are cached for 200 ms.
     */
    private static void hudUpdateClips(int sw, int sh, long now) {
        if (!hudClipDirty && now - hudClipMillis < 200L && now >= hudClipMillis) {
            return;
        }
        hudClipMillis = now;
        hudClipDirty = false;
        for (int a = 0; a < HUD_ELEMENT_COUNT; a++) {
            boolean top = false;
            boolean bottom = false;
            boolean left = false;
            boolean right = false;
            float ax = hudRectX[a];
            float ay = hudRectY[a];
            float aw = hudRectW[a];
            float ah = hudRectH[a];
            if (aw > 0.0f && ah > 0.0f) {
                if (ax < 0.0f) {
                    left = true;
                }
                if (ay < 0.0f) {
                    top = true;
                }
                if (ax + aw > sw) {
                    right = true;
                }
                if (ay + ah > sh) {
                    bottom = true;
                }
                for (int b = 0; b < HUD_ELEMENT_COUNT; b++) {
                    if (b == a) {
                        continue;
                    }
                    float bx = hudRectX[b];
                    float by = hudRectY[b];
                    float bw = hudRectW[b];
                    float bh = hudRectH[b];
                    if (bw <= 0.0f || bh <= 0.0f) {
                        continue;
                    }
                    if (ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by) {
                        if (bx <= ax) {
                            left = true;
                        }
                        if (by <= ay) {
                            top = true;
                        }
                        if (bx + bw >= ax + aw) {
                            right = true;
                        }
                        if (by + bh >= ay + ah) {
                            bottom = true;
                        }
                    }
                }
            }
            hudClipTop[a] = top;
            hudClipBottom[a] = bottom;
            hudClipLeft[a] = left;
            hudClipRight[a] = right;
        }
    }

    // ---- Vanilla HUD footprint: measurement ----------------------------------------------

    private static int vanillaIndexOf(String id) {
        if (id == null) {
            return -1;
        }
        for (int j = 0; j < VANILLA_HUD_COUNT; j++) {
            if (id.equals(vanillaHudIds[j])) {
                return j;
            }
        }
        return -1;
    }

    private static int hudMergeMode(String mode) {
        if (mode == null) {
            return -1;
        }
        String m = mode.trim();
        if ("move".equalsIgnoreCase(m)) {
            return HUD_MERGE_MOVE;
        }
        if ("hide".equalsIgnoreCase(m)) {
            return HUD_MERGE_HIDE;
        }
        if ("overlay".equalsIgnoreCase(m)) {
            return HUD_MERGE_OVERLAY;
        }
        return -1;
    }

    private static String hudMergeName(int mode) {
        return mode == HUD_MERGE_HIDE ? "hide" : (mode == HUD_MERGE_OVERLAY ? "overlay" : "move");
    }

    /**
     * Records one rect in GUI units, converts it to display pixels and unions it with an
     * existing rect for the same element. Off-screen and empty rects are dropped.
     */
    private static void vanillaSetRect(int j, float gx, float gy, float gw, float gh,
            float sx, float sy, int sw, int sh) {
        if (j < 0 || j >= VANILLA_HUD_COUNT || !(gw > 0.0f) || !(gh > 0.0f)) {
            return;
        }
        float x1 = gx * sx;
        float y1 = gy * sy;
        float x2 = (gx + gw) * sx;
        float y2 = (gy + gh) * sy;
        if (Float.isNaN(x1) || Float.isNaN(y1) || Float.isNaN(x2) || Float.isNaN(y2)) {
            return;
        }
        if (x1 < 0.0f) {
            x1 = 0.0f;
        }
        if (y1 < 0.0f) {
            y1 = 0.0f;
        }
        if (x2 > sw) {
            x2 = sw;
        }
        if (y2 > sh) {
            y2 = sh;
        }
        if (!(x2 > x1) || !(y2 > y1)) {
            return;
        }
        if (vanillaHudRectValid[j]) {
            if (x1 > vanillaHudRectX[j]) {
                x1 = vanillaHudRectX[j];
            }
            if (y1 > vanillaHudRectY[j]) {
                y1 = vanillaHudRectY[j];
            }
            if (x2 < vanillaHudRectX[j] + vanillaHudRectW[j]) {
                x2 = vanillaHudRectX[j] + vanillaHudRectW[j];
            }
            if (y2 < vanillaHudRectY[j] + vanillaHudRectH[j]) {
                y2 = vanillaHudRectY[j] + vanillaHudRectH[j];
            }
        }
        vanillaHudRectX[j] = x1;
        vanillaHudRectY[j] = y1;
        vanillaHudRectW[j] = x2 - x1;
        vanillaHudRectH[j] = y2 - y1;
        vanillaHudRectValid[j] = true;
    }

    /**
     * Recomputes every vanilla HUD rectangle from ScaledResolution and the 1.8.9 draw code.
     * Runs on the render thread on redraw frames, right before the merge pass reads it.
     */
    private static void hudMeasureVanillaFootprints(ave mc, avn fr, int sw, int sh) {
        for (int j = 0; j < VANILLA_HUD_COUNT; j++) {
            vanillaHudRectValid[j] = false;
            vanillaHudRectX[j] = 0.0f;
            vanillaHudRectY[j] = 0.0f;
            vanillaHudRectW[j] = 0.0f;
            vanillaHudRectH[j] = 0.0f;
            vanillaHudSupported[j] = true;
        }
        boolean ready = mc != null && fr != null && sw > 0 && sh > 0;
        if (ready && mc.t != null && mc.t.aA) {
            ready = false; // F1 hides the whole vanilla HUD
        }
        vanillaResolveGuiFields();
        if (vanillaTitleTimeField == null) {
            vanillaHudSupported[VANILLA_TITLE] = false;
            vanillaHudSupported[VANILLA_ACTION] = false;
        }
        if (vanillaHeldTimeField == null) {
            vanillaHudSupported[VANILLA_HELD] = false;
        }
        if (vanillaChatLinesField == null) {
            vanillaHudSupported[VANILLA_CHAT] = false;
        }
        vanillaHudSupported[VANILLA_POTION] = false; // no HUD effect renderer in 1.8.9
        if (!ready) {
            return;
        }
        avr sr = new avr(mc);
        int guiW = sr.a();
        int guiH = sr.b();
        if (guiW <= 0 || guiH <= 0) {
            return;
        }
        float sx = (float) sw / (float) guiW;
        float sy = (float) sh / (float) guiH;

        bew player = mc.h;
        boolean inGame = player != null;
        boolean stats = inGame && (mc.c == null || mc.c.b()) && (mc.c == null || !mc.c.a());
        float cx = guiW / 2.0f;
        float cy = guiH / 2.0f;

        // Crosshair: 16x16 at (W/2-7, H/2-7).
        if (inGame) {
            vanillaSetRect(VANILLA_CROSSHAIR, cx - 7.0f, cy - 7.0f, 16.0f, 16.0f,
                    sx, sy, sw, sh);
        }

        // Hotbar: 182x22 strip at (W/2-91, H-22), plus the 24x22 selected-slot ring 1 px up.
        if (inGame) {
            int slot = player.bi == null ? 0 : player.bi.c;
            if (slot < 0) {
                slot = 0;
            } else if (slot > 8) {
                slot = 8;
            }
            float strip = cx - 91.0f;
            float select = strip - 1.0f + slot * 20.0f;
            float left = Math.min(strip, select);
            float right = Math.max(strip + 182.0f, select + 24.0f);
            vanillaSetRect(VANILLA_HOTBAR, left, guiH - 23.0f, right - left, 23.0f,
                    sx, sy, sw, sh);
        }

        if (stats) {
            float y0 = guiH - 39.0f;
            // Hearts wrap into rows above the first one; each row is one row-spacing tall.
            int hearts = (int) Math.ceil((player.bu() + player.bN()) / 2.0);
            if (hearts < 0) {
                hearts = 0;
            } else if (hearts > 20) {
                hearts = 20;
            }
            int rows = (hearts + 9) / 10;
            if (rows < 1) {
                rows = 1;
            }
            int spacing = Math.max(10 - (rows - 2), 3);
            if (hearts > 0) {
                int perRow = Math.min(hearts, 10);
                vanillaSetRect(VANILLA_HEALTH, cx - 91.0f, y0 - (rows - 1) * spacing,
                        (perRow - 1) * 8 + 9, 9.0f, sx, sy, sw, sh);
            }
            float armorY = y0 - (rows - 1) * spacing - 10.0f;
            if (player.br() > 0) {
                vanillaSetRect(VANILLA_ARMOR, cx - 91.0f, armorY, 81.0f, 9.0f,
                        sx, sy, sw, sh);
            }
            if (player.m == null) {
                vanillaSetRect(VANILLA_FOOD, cx + 10.0f, y0, 81.0f, 9.0f, sx, sy, sw, sh);
            } else if (player.m instanceof pr) {
                // Mount health replaces hunger and stacks 10 points per row upwards.
                pr mount = (pr) player.m;
                int points = (int) (mount.bu() + 0.5f) / 2;
                if (points > 30) {
                    points = 30;
                }
                int mrows = (points + 9) / 10;
                if (mrows < 1) {
                    mrows = 1;
                }
                vanillaSetRect(VANILLA_MOUNT, cx + 10.0f, y0 - (mrows - 1) * 10.0f,
                        81.0f, (mrows - 1) * 10.0f + 9.0f, sx, sy, sw, sh);
            }
            // Air bubbles sit on the armour row, right-aligned to the hunger column.
            // Air only drains underwater, and checking the count avoids pk.a(Material),
            // whose overload scan would drag com.mojang.authlib.GameProfile onto the
            // compile classpath the helper does not carry.
            int air = player.az();
            if (air < 300) {
                int bubbles = (air * 10 + 299) / 300;
                if (bubbles < 0) {
                    bubbles = 0;
                } else if (bubbles > 10) {
                    bubbles = 10;
                }
                if (bubbles > 0) {
                    float bx = cx + 91.0f - (bubbles - 1) * 8.0f - 9.0f;
                    vanillaSetRect(VANILLA_AIR, bx, armorY, (bubbles - 1) * 8.0f + 9.0f,
                            9.0f, sx, sy, sw, sh);
                }
            }
            // XP bar at (W/2-91, H-29), 182x5; the level label is centred above it.
            vanillaSetRect(VANILLA_XP, cx - 91.0f, guiH - 29.0f, 182.0f, 5.0f,
                    sx, sy, sw, sh);
            if (player.bB > 0) {
                String level = Integer.toString(player.bB);
                int levelWidth = hudWidth(fr, level);
                vanillaSetRect(VANILLA_XP, cx - levelWidth / 2.0f, guiH - 35.0f,
                        levelWidth, 9.0f, sx, sy, sw, sh);
            }
            if (player.m != null) {
                vanillaSetRect(VANILLA_JUMP, cx - 91.0f, guiH - 29.0f, 182.0f, 5.0f,
                        sx, sy, sw, sh);
            }
        }

        // Boss bar: 182x5 at (W/2-91, 12), name centred 10 px above it.
        if (bfc.c != null && bfc.b > 0) {
            vanillaSetRect(VANILLA_BOSS, cx - 91.0f, 2.0f, 182.0f, 15.0f, sx, sy, sw, sh);
        }

        hudVanillaScoreboard(mc, fr, guiW, guiH, sx, sy, sw, sh);

        // Chat: bottom-left, 2 px in, 20 px up from H-48, scaled by chatScale.
        int chatLines = vanillaChatLineCount(mc);
        if (chatLines > 0 && mc.t != null) {
            float chatScale = mc.t.E;
            if (!(chatScale > 0.0f)) {
                chatScale = 1.0f;
            }
            int chatWidth = Math.round(280.0f * mc.t.F + 40.0f);
            if (chatWidth < 0) {
                chatWidth = 0;
            } else if (chatWidth > 320) {
                chatWidth = 320;
            }
            int chatHeight = Math.round(160.0f * mc.t.G + 20.0f);
            int lines = chatHeight / 9;
            if (lines < 1) {
                lines = 1;
            }
            if (chatLines < lines) {
                lines = chatLines;
            }
            vanillaSetRect(VANILLA_CHAT, 2.0f, guiH - 28.0f - lines * 9.0f * chatScale,
                    chatWidth * chatScale, lines * 9.0f * chatScale, sx, sy, sw, sh);
        }

        if (mc.q != null) {
            // Title (4x) and subtitle (2x), both centred on the screen.
            int titleTime = vanillaIntField(vanillaTitleTimeField, mc.q, 0);
            if (titleTime > 0) {
                String title = vanillaStringField(vanillaTitleTextField, mc.q);
                String subtitle = vanillaStringField(vanillaTitleSubField, mc.q);
                if (!title.isEmpty()) {
                    float tw = hudWidth(fr, title);
                    vanillaSetRect(VANILLA_TITLE, cx - tw * 2.0f, cy - 40.0f, tw * 4.0f,
                            36.0f, sx, sy, sw, sh);
                }
                if (!subtitle.isEmpty()) {
                    float swd = hudWidth(fr, subtitle);
                    vanillaSetRect(VANILLA_TITLE, cx - swd, cy + 10.0f, swd * 2.0f,
                            18.0f, sx, sy, sw, sh);
                }
            }
            // Action bar: centred, 4 px above the H-68 baseline.
            String action = vanillaStringField(vanillaActionTextField, mc.q);
            if (vanillaIntField(vanillaActionTimeField, mc.q, 0) > 0 && !action.isEmpty()) {
                float aw = hudWidth(fr, action);
                vanillaSetRect(VANILLA_ACTION, cx - aw / 2.0f, guiH - 72.0f, aw, 9.0f,
                        sx, sy, sw, sh);
            }
            // Held item name: centred at H-59, dropped 14 px in non-creative modes.
            if (vanillaIntField(vanillaHeldTimeField, mc.q, 0) > 0) {
                zx stack = null;
                try {
                    Object value = vanillaHeldItemField == null ? null : vanillaHeldItemField.get(mc.q);
                    if (value instanceof zx) {
                        stack = (zx) value;
                    }
                } catch (Throwable ignored) {
                    stack = null;
                }
                String name = stack == null ? null : stack.q();
                if (name != null && !name.isEmpty()) {
                    float nw = hudWidth(fr, name);
                    float ny = guiH - 59.0f;
                    if (mc.c != null && !mc.c.b()) {
                        ny += 14.0f;
                    }
                    vanillaSetRect(VANILLA_HELD, cx - nw / 2.0f, ny, nw, 9.0f, sx, sy, sw, sh);
                }
            }
        }
    }

    /**
     * Exact 1.8.9 sidebar footprint: rows right-aligned to W-3, stacked from
     * {@code H/2 + rows*9/3}, with one extra row for the title. Same objective, team
     * formatting and font widths vanilla uses.
     */
    private static void hudVanillaScoreboard(ave mc, avn fr, float guiW, float guiH,
            float sx, float sy, int sw, int sh) {
        if (mc.f == null) {
            return;
        }
        auo board = mc.f.Z();
        if (board == null) {
            return;
        }
        auk objective = board.a(1);
        if (objective == null) {
            return;
        }
        java.util.Collection<?> scores = board.i(objective);
        if (scores == null) {
            return;
        }
        String title = objective.d();
        int maxWidth = hudWidth(fr, title == null ? "" : title);
        // Vanilla keeps the last 15 rows in iteration order: a rolling width window gives
        // the same maximum without storing the rows. The 4096 cap bounds a hostile board.
        int seen = 0;
        java.util.Iterator<?> it = scores.iterator();
        while (it.hasNext() && seen < 4096) {
            Object next = it.next();
            if (!(next instanceof aum)) {
                continue;
            }
            aum score = (aum) next;
            String name = score.e();
            if (name == null || name.startsWith("#")) {
                continue;
            }
            aul team = board.h(name);
            String line = aul.a(team, name) + ": \u00a7c" + score.c();
            vanillaScoreWidths[seen % HUD_MAX_SCOREBOARD_ROWS] = hudWidth(fr, line);
            seen++;
        }
        int rows = Math.min(seen, HUD_MAX_SCOREBOARD_ROWS);
        for (int k = 0; k < rows; k++) {
            int width = vanillaScoreWidths[(seen - rows + k) % HUD_MAX_SCOREBOARD_ROWS];
            if (width > maxWidth) {
                maxWidth = width;
            }
        }
        // Vanilla draws the title inside the row loop, so an empty sidebar is nothing at all.
        if (rows == 0) {
            return;
        }
        int fh = fr.a;
        float bottom = guiH / 2.0f + rows * fh / 3.0f;
        float top = bottom - rows * fh - fh - 1.0f;
        vanillaSetRect(VANILLA_SCOREBOARD, guiW - 5.0f - maxWidth, top, maxWidth + 4.0f,
                bottom - top, sx, sy, sw, sh);
    }

    /** Number of live lines in GuiNewChat, via its private list (0 when unreadable). */
    private static int vanillaChatLineCount(ave mc) {
        if (mc.q == null || vanillaChatLinesField == null) {
            return 0;
        }
        avt chat = mc.q.d();
        if (chat == null) {
            return 0;
        }
        try {
            Object list = vanillaChatLinesField.get(chat);
            return list instanceof java.util.List ? ((java.util.List<?>) list).size() : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    private static void vanillaResolveGuiFields() {
        if (vanillaFieldsProbed) {
            return;
        }
        vanillaFieldsProbed = true;
        try {
            vanillaActionTextField = vanillaField(avo.class, "o", String.class);
            vanillaActionTimeField = vanillaField(avo.class, "p", int.class);
            vanillaTitleTextField = vanillaField(avo.class, "x", String.class);
            vanillaTitleSubField = vanillaField(avo.class, "y", String.class);
            vanillaTitleTimeField = vanillaField(avo.class, "w", int.class);
            vanillaHeldItemField = vanillaField(avo.class, "s", zx.class);
            vanillaHeldTimeField = vanillaField(avo.class, "r", int.class);
            vanillaChatLinesField = vanillaField(avt.class, "i", java.util.List.class);
        } catch (Throwable ignored) {
            // A miss only hides that footprint; never trips the helper fail-safe.
        }
    }

    private static java.lang.reflect.Field vanillaField(Class<?> owner, String name, Class<?> type) {
        try {
            java.lang.reflect.Field f = owner.getDeclaredField(name);
            if (f.getType() != type) {
                return null;
            }
            f.setAccessible(true);
            return f;
        } catch (Throwable t) {
            return null;
        }
    }

    private static String vanillaStringField(java.lang.reflect.Field f, Object owner) {
        if (f == null || owner == null) {
            return "";
        }
        try {
            Object value = f.get(owner);
            return value instanceof String ? (String) value : "";
        } catch (Throwable t) {
            return "";
        }
    }

    private static int vanillaIntField(java.lang.reflect.Field f, Object owner, int fallback) {
        if (f == null || owner == null) {
            return fallback;
        }
        try {
            return f.getInt(owner);
        } catch (Throwable t) {
            return fallback;
        }
    }

    // ---- Vanilla HUD footprint: merging --------------------------------------------------

    private static boolean hudRectsIntersect(float ax, float ay, float aw, float ah,
            float bx, float by, float bw, float bh) {
        return aw > 0.0f && ah > 0.0f && bw > 0.0f && bh > 0.0f
                && ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by;
    }

    /** A footprint takes part in merging when measured, enabled and not hidden/claimed. */
    private static boolean vanillaHudMergeTarget(int j) {
        if (j < 0 || j >= VANILLA_HUD_COUNT || !vanillaHudRectValid[j] || !vanillaHudEnabled[j]) {
            return false;
        }
        if (vanillaHudHidden[j] || vanillaHudFrameHidden[j]) {
            return false;
        }
        return j != VANILLA_SCOREBOARD || !isScoreboardReplacingVanilla();
    }

    private static int hudFirstVanillaHit(float x, float y, float w, float h) {
        for (int j = 0; j < VANILLA_HUD_COUNT; j++) {
            if (vanillaHudMergeTarget(j) && hudRectsIntersect(x, y, w, h,
                    vanillaHudRectX[j], vanillaHudRectY[j], vanillaHudRectW[j],
                    vanillaHudRectH[j])) {
                return j;
            }
        }
        return -1;
    }

    /**
     * Merge pass, run after the layout pass and before clipping:
     * <ol>
     *   <li>HIDE elements claim every footprint they overlap, so MOVE elements see it gone.</li>
     *   <li>MOVE elements take the smallest on-screen shift that clears each remaining
     *       footprint, at most {@link #HUD_MERGE_MAX_PASSES} obstacles per element.</li>
     * </ol>
     * Deterministic: positions are recomputed from the anchor each frame, never accumulated.
     */
    private static void hudApplyVanillaMerge(int sw, int sh) {
        for (int j = 0; j < VANILLA_HUD_COUNT; j++) {
            vanillaHudFrameHidden[j] = false;
        }
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            hudMergeShiftX[i] = 0.0f;
            hudMergeShiftY[i] = 0.0f;
        }
        if (!hudVanillaMergeEnabled) {
            return;
        }
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            if (hudElementMerge[i] != HUD_MERGE_HIDE || !hudElementEnabled[i]
                    || hudRectW[i] <= 0.0f) {
                continue;
            }
            for (int j = 0; j < VANILLA_HUD_COUNT; j++) {
                if (!vanillaHudMergeTarget(j)) {
                    continue;
                }
                if (hudRectsIntersect(hudRectX[i], hudRectY[i], hudRectW[i], hudRectH[i],
                        vanillaHudRectX[j], vanillaHudRectY[j], vanillaHudRectW[j],
                        vanillaHudRectH[j])) {
                    // No dirty flag here: a claim only changes what the next merge sees,
                    // and a position change is caught by the MOVE pass below.
                    vanillaHudFrameHidden[j] = true;
                }
            }
        }
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            if (hudElementMerge[i] != HUD_MERGE_MOVE || !hudElementEnabled[i]
                    || hudRectW[i] <= 0.0f) {
                continue;
            }
            float x = hudRectX[i];
            float y = hudRectY[i];
            float w = hudRectW[i];
            float h = hudRectH[i];
            float ox = x;
            float oy = y;
            for (int pass = 0; pass < HUD_MERGE_MAX_PASSES; pass++) {
                int hit = hudFirstVanillaHit(x, y, w, h);
                if (hit < 0) {
                    break;
                }
                float vx = vanillaHudRectX[hit];
                float vy = vanillaHudRectY[hit];
                float vw = vanillaHudRectW[hit];
                float vh = vanillaHudRectH[hit];
                float up = vy - (y + h);
                float down = (vy + vh) - y;
                float left = vx - (x + w);
                float right = (vx + vw) - x;
                float best = 0.0f;
                boolean bestX = false;
                float bestSigned = 0.0f;
                for (int candidate = 0; candidate < 4; candidate++) {
                    float delta = candidate == 0 ? up : candidate == 1 ? down
                            : candidate == 2 ? left : right;
                    float nx = x + (candidate >= 2 ? delta : 0.0f);
                    float ny = y + (candidate < 2 ? delta : 0.0f);
                    if (nx < 0.0f || ny < 0.0f || nx + w > sw || ny + h > sh) {
                        continue;
                    }
                    float size = Math.abs(delta);
                    if (size < 0.001f) {
                        continue;
                    }
                    if (best == 0.0f || size < best) {
                        best = size;
                        bestX = candidate >= 2;
                        bestSigned = delta;
                    }
                }
                if (best == 0.0f) {
                    break; // no on-screen position clears this obstacle
                }
                if (bestX) {
                    x += bestSigned;
                } else {
                    y += bestSigned;
                }
            }
            if (x != ox || y != oy) {
                float dx = x - ox;
                float dy = y - oy;
                float scale = hudDrawScale[i];
                if (!(scale > 0.0f)) {
                    scale = 1.0f;
                }
                hudExpandDirty(ox, oy, w, h);
                hudExpandDirty(x, y, w, h);
                hudDrawX[i] += dx / scale;
                hudDrawY[i] += dy / scale;
                hudRectX[i] = x;
                hudRectY[i] = y;
                hudMergeShiftX[i] = dx;
                hudMergeShiftY[i] = dy;
                // The dirty union already covers the old and the new rect; forcing a full
                // redraw here would defeat the cache on every frame this element is shifted.
                hudClipDirty = true;
            }
        }
    }

    /**
     * Draw-path kind for one element, the single source of truth the init audit reads.
     * Every index not named here draws through the shared text-line path. Keep in step
     * with the cases in {@link #hudDrawElementBody}: the default branch there refuses to
     * draw an element whose entry here promises a custom body.
     */
    private static byte hudElementPathOf(int i) {
        switch (i) {
            case 3: case 7: case 8: case 9: case 10: case 18: case 20: case 21: case 22: case 24:
            case 32: case 33: case 34: case 37: case 38: case 39: case 44: case 46: case 50:
            case 51: case 53: case 54: case 58: case 59: case 60: case 61: case 62: case 65:
            case 70:
                return HUD_PATH_GEOMETRY;
            case 5: case 36:
                return HUD_PATH_BODY;
            default:
                return i >= 0 && i < HUD_ELEMENT_COUNT ? HUD_PATH_LINES : HUD_PATH_NONE;
        }
    }

    private static void hudDrawElementBody(avn fr, ave mc, int i, float x, float y, int w, int h,
            boolean clipTop, boolean clipBottom, boolean clipLeft, boolean clipRight) {
        boolean standardPanel = i != 18;
        // Lunar: a fully transparent panel colour takes the unclipped path.
        boolean opaque = (hudElementPanelColor[i] >>> 24) != 0;
        boolean ct = opaque && clipTop;
        boolean cb = opaque && clipBottom;
        boolean cl = opaque && clipLeft;
        boolean cr = opaque && clipRight;
        if (standardPanel && hudElementBackground[i]) {
            hudRoundedRectClipped(x, y, w, h,
                    hudElementRounded[i] ? HUD_CORNER_RADIUS : 0.0f, hudElementPanelColor[i],
                    ct, cb, cl, cr);
        }
        if (standardPanel && hudElementBorder[i]) {
            hudRoundedOutlineClipped(x, y, w, h,
                    hudElementRounded[i] ? HUD_CORNER_RADIUS : 0.0f,
                    hudBorderThickness[i], hudElementBorderColor[i], ct, cb, cl, cr);
        }
        switch (i) {
            case 2:
                hudDrawLines(fr, i, x, y, w, h);
                hudDrawCpsSeparator(fr, x, y, w, h);
                break;
            case 3:
                hudDrawKeystrokes(fr, x, y);
                break;
            case 4:
                hudDrawCoordinates(fr, x, y, w, h);
                break;
            case 5:
                hudDrawDirection(fr, mc, x, y, w, h);
                break;
            case 7:
                hudDrawPing(fr, mc, x, y, w, h);
                break;
            case 8:
                hudDrawArmorStatus(fr, mc, x, y, w, h);
                break;
            case 9:
                hudDrawPotionEffects(fr, mc, x, y, w, h);
                break;
            case 10:
                hudDrawSaturation(fr, mc, x, y, w, h);
                break;
            case 13:
                hudDrawServerAddress(fr, mc, x, y, w, h);
                break;
            case 18:
                hudDrawScoreboard(fr, x, y, w, h);
                break;
            case 20:
                hudDrawItemCounter(fr, mc, x, y, w, h);
                break;
            case 21:
                hudDrawXpBar(fr, mc.h, x, y, w, h);
                break;
            case 22:
                hudDrawFoodBar(fr, mc.h, x, y, w, h);
                break;
            case 24:
                hudDrawMouseStrokes(fr, x, y, w, h);
                break;
            case 26:
                hudDrawItemTracker(fr, mc, x, y, w, h);
                break;
            case 32:
                hudDrawInventoryGrid(fr, mc, x, y, w, h);
                break;
            case 33:
                hudDrawPlayerPreview(fr, mc, x, y, w, h);
                break;
            // ---- Lunar parity elements (research/82, indices 34..65) ------------------
            case 34:
                hudDrawBossbar(fr, mc, x, y, w, h);
                break;
            case 36:
                hudDrawTitles(fr, x, y, w, h);
                break;
            case 37:
                hudDrawCrosshair(fr, mc, x, y, w, h);
                break;
            case 38:
                hudDrawItemPhysics(fr, mc, x, y);
                break;
            case 39:
                hudDrawTeamView(fr, mc, x, y, w, h);
                break;
            case 44:
                hudDrawTabList(fr, x, y, w, h);
                break;
            case 46:
                hudDrawTooltipPreview(fr, mc, x, y, w, h);
                break;
            case 50:
                hudDrawLocatorBar(fr, mc, x, y, w, h);
                break;
            case 51:
                hudDrawMinimap(fr, mc, x, y, w, h);
                break;
            case 53:
                hudDrawKnockbackGraph(fr, x, y, w, h);
                break;
            case 54:
                hudDrawKnockbackTiming(fr, x, y, w, h);
                break;
            case 58:
                hudDrawTotemAnimation(fr, x, y, w, h);
                break;
            case 59:
                hudDrawStickyNotes(fr, x, y, w, h);
                break;
            case 60:
                hudDrawHotbar(fr, mc, x, y);
                break;
            case 61:
                hudDrawInventoryHud(fr, mc, x, y);
                break;
            case 62:
                hudDrawPotionTimers(fr, x, y, w, h);
                break;
            case 65:
                hudDrawScoreboardCompact(fr, x, y, w, h);
                break;
            case 70:
                hudDrawWebUi(fr, x, y, w, h);
                break;
            default:
                if (hudElementPathOf(i) != HUD_PATH_LINES) {
                    // The path table promised a custom body and this switch has no case:
                    // refuse the element instead of drawing a text panel in its place.
                    hudElementHasDrawPath[i] = false;
                    break;
                }
                hudDrawLines(fr, i, x, y, w, h);
                break;
        }
    }

    /**
     * Coordinates block, Lunar geometry: VERTICAL rows start at (5, 5) and advance by
     * fontHeight + 2; HORIZONTAL text starts at (5, background ? 3 : 0). The cardinal
     * marker sits to the right of the vertical block.
     */
    private static void hudDrawCoordinates(avn fr, float x, float y, int w, int h) {
        hudLoadLines(4);
        int n = hudElementLineCount;
        if (n <= 0) {
            return;
        }
        boolean horizontal = "HORIZONTAL".equals(hudOptString(4, OPT_FORMAT, "VERTICAL"));
        int fontHeight = fr.a;
        for (int l = 0; l < n; l++) {
            String line = hudElementLines[l];
            if (line == null) {
                continue;
            }
            float tx = x + 5.0f;
            float ty = horizontal
                    ? y + (hudElementBackground[4] ? 3.0f : 0.0f) + l * (fontHeight + 2)
                    : y + 5.0f + l * (fontHeight + 2);
            hudDrawText(fr, line, tx, ty, hudElementLineColors[l], hudElementShadow[4],
                    hudElementChroma[4], hudElementChromaSpeed[4], hudElementChromaType[4],
                    w, h);
        }
        if (!horizontal && hudCoordMarker != null && !hudCoordMarker.isEmpty()) {
            int markerW = hudWidth(fr, hudCoordMarker);
            hudDrawText(fr, hudCoordMarker, x + w - 3.0f - markerW,
                    y + 5.0f + hudCoordMarkerY, hudElementTextColor[4],
                    hudElementShadow[4], false, 40, HUD_CHROMA_WAVE, w, h);
        }
    }

    /** Text rows: 4 px inset when a background is present, Lunar's 1.88 baseline. */
    private static void hudDrawLines(avn fr, int i, float x, float y, int w, int h) {
        hudLoadLines(i);
        int n = hudElementLineCount;
        if (n <= 0) {
            return;
        }
        int lineH = fr.a;
        int total = n * lineH;
        boolean background = hudElementBackground[i];
        // Coordinates text origin is 3 (horizontal, panel) or 5 (vertical / bare), not 4.
        float inset = background ? 4 : 0;
        if (i == 4) {
            boolean horizontal = "HORIZONTAL".equals(hudOptString(4, OPT_FORMAT, "VERTICAL"));
            inset = horizontal ? (background ? 3.0f : 0.0f) : 5.0f;
        }
        for (int l = 0; l < n; l++) {
            String line = hudElementLines[l];
            if (line == null) {
                continue;
            }
            // Measured once in hudMeasureElement (or restored from its cache).
            int textW = hudElementLineWidths[l];
            float tx;
            if (hudElementAlign[i] == HUD_ALIGN_CENTER) {
                tx = x + w / 2.0f - textW / 2.0f;
            } else if (hudElementAlign[i] == HUD_ALIGN_RIGHT) {
                tx = x + w - inset - textW;
            } else {
                tx = x + inset;
            }
            float ty;
            if (n == 1) {
                ty = y + h / 1.88f - lineH / 2.0f + 0.5f;
            } else {
                ty = y + (h / 2.0f - (total + n) / 2.0f + 1.0f) + l * (lineH + 1);
            }
            hudDrawText(fr, line, tx, ty, hudElementLineColors[l], hudElementShadow[i],
                    hudElementChroma[i], hudElementChromaSpeed[i], hudElementChromaType[i], w, h);
        }
    }

    /**
     * Cps$Data#renderDecoration: a 1x9 separator between the left and right CPS,
     * with its shadow nudge (+0.25, +0.5) when text shadow is on. The line colour is
     * the {@code lineColor} option (Lunar default 0xFF202020).
     */
    private static void hudDrawCpsSeparator(avn fr, float x, float y, int w, int h) {
        if (!hudCpsSeparatorVisible) {
            return;
        }
        float lineX = x + w / 2.04f - hudCpsTextWidth / 2.0f + hudCpsSuffixWidth
                + hudCpsRightWidth;
        float lineY = y + h / 2.0f - 4.5f;
        if (hudElementShadow[2]) {
            hudRoundedRect(lineX + 0.25f, lineY + 0.5f, 1.0f, 9.0f, 0.0f, 0x6F000000);
        }
        hudRoundedRect(lineX, lineY, 1.0f, 9.0f, 0.0f,
                hudOptColor(2, OPT_LINE_COLOR, 0xFF202020));
    }

    /**
     * Keystrokes: Lunar's box solver. W sits one gap right of the A/S/D column start,
     * SPACE spans the row under the middle, and the mouse pair splits the last row.
     * Each box's fill and text colour are animated by a press float: 75 ms in, then
     * the fade-out starts after a 75 ms delay and runs 500 ms.
     */
    private static void hudDrawKeystrokes(avn fr, float x, float y) {
        int box = (int) hudOptFloat(3, OPT_SCALE, 18.0f);
        box = box < 10 ? 10 : (box > 32 ? 32 : box);
        int gap = 1;
        long now = System.currentTimeMillis();
        long deltaMillis = hudAnimLastMillis == 0L ? 16L : now - hudAnimLastMillis;
        hudAnimLastMillis = now;
        if (deltaMillis < 0L) {
            deltaMillis = 0L;
        } else if (deltaMillis > 100L) {
            deltaMillis = 100L;
        }
        float dt = deltaMillis / 1000.0f;

        float wAnim = hudKeyAnimStep(0, Keyboard.isKeyDown(Keyboard.KEY_W), now, dt);
        float aAnim = hudKeyAnimStep(1, Keyboard.isKeyDown(Keyboard.KEY_A), now, dt);
        float sAnim = hudKeyAnimStep(2, Keyboard.isKeyDown(Keyboard.KEY_S), now, dt);
        float dAnim = hudKeyAnimStep(3, Keyboard.isKeyDown(Keyboard.KEY_D), now, dt);
        float spaceAnim = hudKeyAnimStep(4, Keyboard.isKeyDown(Keyboard.KEY_SPACE), now, dt);
        float lmbAnim = hudKeyAnimStep(5, hudMouseDown(0), now, dt);
        float rmbAnim = hudKeyAnimStep(6, hudMouseDown(1), now, dt);

        float full = box * 3 + gap * 2;
        float half = (full - gap) / 2.0f;
        hudKeyBox(fr, x + box + gap, y, box, box, "W", wAnim);
        hudKeyBox(fr, x, y + box + gap, box, box, "A", aAnim);
        hudKeyBox(fr, x + box + gap, y + box + gap, box, box, "S", sAnim);
        hudKeyBox(fr, x + (box + gap) * 2, y + box + gap, box, box, "D", dAnim);
        if ("COMPACT".equals(hudOptString(3, OPT_TYPE, "FULL"))) {
            return;
        }
        hudKeyBox(fr, x, y + (box + gap) * 2, full, box, "SPACE", spaceAnim);
        hudKeyBox(fr, x, y + (box + gap) * 3, half, box, "LMB", lmbAnim);
        hudKeyBox(fr, x + half + gap, y + (box + gap) * 3, half, box, "RMB", rmbAnim);
    }

    /**
     * Direction HUD: the yaw marker above the strip, then the compass tape.
     * NORMAL style is the Directionhud3 strip from {@code compass-modern.png}: a solid
     * tape (v=92, the only fully opaque strip) under the marks layer (v=0), scrolled by
     * yaw and split into 23 px caps plus the middle tape (1186x122 texture).
     * LEGACY style is {@code compass.png}: a 65x12 tape strip plus its colour overlay,
     * u = yaw*256/360 folded at 128 (v=0/12 tape, v=24/36 overlay).
     */
    private static void hudDrawDirection(avn fr, ave mc, float x, float y, int w, int h) {
        bew player = mc == null ? null : mc.h;
        float yaw = player == null ? 0.0f : player.y;
        float degrees = hudYawDegrees(yaw);
        String value = String.format(java.util.Locale.US, "%s", Integer.valueOf((int) degrees));
        int valueW = hudWidth(fr, value);
        hudDrawText(fr, value, x + w / 2.0f - valueW / 2.0f, y - fr.a - 7.0f,
                hudElementTextColor[5], hudElementShadow[5], hudElementChroma[5],
                hudElementChromaSpeed[5], hudElementChromaType[5], w, h);
        String style = hudOptString(5, OPT_TYPE, "NORMAL");
        if ("LEGACY".equals(style) || "SIMPLE".equals(style) || "COMPASS".equals(style)) {
            hudDrawLegacyCompass(x + w / 2.0f - 32.5f, y, degrees);
        } else {
            hudDrawModernCompass(x, y + 3.0f, w, degrees);
        }
    }

    /** NORMAL compass: three quads (left cap, tape, right cap) from compass-modern.png. */
    private static void hudDrawModernCompass(float x, float y, float width, float degrees) {
        float quarter = width * 0.25f;
        float rest = width - quarter;
        float middle = rest - quarter;
        float u = 218.0f + degrees / 360.0f * (966.0f - 218.0f) - middle / 2.0f - quarter + 1.0f;
        // Tape fill first, then the marks/labels layer on top of it.
        hudDrawSheet(HUD_TEX_COMPASS_MODERN, x, y, width, 23.0f, u, 92.0f, width, 23.0f, -1);
        hudDrawSheet(HUD_TEX_COMPASS_MODERN, x, y, quarter, 23.0f, u, 0.0f, quarter, 23.0f, -1);
        hudDrawSheet(HUD_TEX_COMPASS_MODERN, x + quarter, y, middle, 23.0f, u + quarter, 0.0f,
                middle, 23.0f, -1);
        hudDrawSheet(HUD_TEX_COMPASS_MODERN, x + rest, y, quarter, 23.0f, u + rest, 0.0f,
                quarter, 23.0f, -1);
    }

    /** LEGACY compass: 65x12 tape plus its colour overlay from compass.png. */
    private static void hudDrawLegacyCompass(float x, float y, float degrees) {
        int u = ((int) Math.floor(degrees * 256.0 / 360.0 + 0.5)) & 0xFF;
        int tint = hudElementTextColor[5] & 0xFFFFFF | 0xFF000000;
        if (u < 128) {
            hudDrawSheet(HUD_TEX_COMPASS, x, y, 65.0f, 12.0f, u, 0.0f, 65.0f, 12.0f, -1);
            hudDrawSheet(HUD_TEX_COMPASS, x, y, 65.0f, 12.0f, u, 24.0f, 65.0f, 12.0f, tint);
        } else {
            hudDrawSheet(HUD_TEX_COMPASS, x, y, 65.0f, 12.0f, u - 128, 12.0f, 65.0f, 12.0f, -1);
            hudDrawSheet(HUD_TEX_COMPASS, x, y, 65.0f, 12.0f, u - 128, 36.0f, 65.0f, 12.0f, tint);
        }
    }

    /** Lunar {@code MathHelper.wrapDegrees}-equivalent into 0..360, 360 folded to 0. */
    private static float hudYawDegrees(float yaw) {
        float value = yaw - (float) Math.floor(yaw / 360.0f) * 360.0f;
        return value == 360.0f ? 0.0f : value;
    }

    /** Bearing in degrees, 0 = north, clockwise. Minecraft yaw 180 faces north. */
    private static float hudBearing(float yaw) {
        float bearing = (yaw + 180.0f) % 360.0f;
        return bearing < 0.0f ? bearing + 360.0f : bearing;
    }

    /** Shortest signed distance from {@code angle} to {@code reference}, -180..180. */
    private static float hudAngleDelta(float angle, float reference) {
        float delta = (angle - reference) % 360.0f;
        if (delta > 180.0f) {
            delta -= 360.0f;
        } else if (delta < -180.0f) {
            delta += 360.0f;
        }
        return delta;
    }

    /** Compass label for a bearing, 0 = N, 90 = E, the four cardinals plus diagonals. */
    private static String hudCompassLabel(int bearing) {
        switch (((bearing % 360) + 360) % 360) {
            case 0: return "N";
            case 45: return "NE";
            case 90: return "E";
            case 135: return "SE";
            case 180: return "S";
            case 225: return "SW";
            case 270: return "W";
            case 315: return "NW";
            default: return Integer.toString(bearing);
        }
    }

    /** Advances one key's press float; returns the new 0..1 value. */
    private static float hudKeyAnimStep(int key, boolean pressed, long now, float dt) {
        float value = hudKeyAnim[key];
        if (pressed) {
            value += dt / 0.075f;
            hudKeyReleasedAt[key] = now;
        } else if (now - hudKeyReleasedAt[key] >= 75L) {
            value -= dt / 0.5f;
        }
        if (value < 0.0f) {
            value = 0.0f;
        } else if (value > 1.0f) {
            value = 1.0f;
        }
        hudKeyAnim[key] = value;
        return value;
    }

    private static void hudKeyBox(avn fr, float x, float y, float w, float h, String label,
            float anim) {
        float radius = hudElementRounded[3] ? HUD_CORNER_RADIUS : 0.0f;
        hudRoundedRect(x, y, w, h, radius, hudLerpArgb(0x6F000000, 0x6FFFFFFF, anim));
        if (hudOptBool(3, OPT_COMBINE, false)) {      // Keystrokes.border default false
            float thickness = hudOptFloat(3, OPT_INTERVAL, 1.0f);
            hudRoundedOutline(x, y, w, h, radius, thickness, -1);
        }
        int textW = hudWidth(fr, label);
        hudDrawText(fr, label, x + w / 2.0f - textW / 2.0f, y + h / 2.0f - 4.0f,
                hudLerpArgb(-1, 0xFF000000, anim), false, false, 40, HUD_CHROMA_WAVE,
                (int) w, (int) h);
    }

    /** Channel-wise ARGB interpolation, rounded to the nearest byte. */
    private static int hudLerpArgb(int from, int to, float t) {
        float v = t;
        if (!(v >= 0.0f)) {
            v = 0.0f;
        } else if (v > 1.0f) {
            v = 1.0f;
        }
        int a = hudLerpChannel((from >>> 24) & 0xFF, (to >>> 24) & 0xFF, v);
        int r = hudLerpChannel((from >> 16) & 0xFF, (to >> 16) & 0xFF, v);
        int g = hudLerpChannel((from >> 8) & 0xFF, (to >> 8) & 0xFF, v);
        int b = hudLerpChannel(from & 0xFF, to & 0xFF, v);
        return (a << 24) | (r << 16) | (g << 8) | b;
    }

    private static int hudLerpChannel(int from, int to, float t) {
        return (int) (from + (to - from) * t + 0.5f);
    }

    /** XP bar: 80 px track, level label right of it. */
    private static void hudDrawXpBar(avn fr, bew player, float x, float y, int w, int h) {
        int barW = 80;
        int barH = 5;
        float frac = player == null ? 0.0f : player.bD;
        if (!(frac >= 0.0f)) {
            frac = 0.0f;
        } else if (frac > 1.0f) {
            frac = 1.0f;
        }
        float barY = y + fr.a / 2.0f - barH / 2.0f;
        hudRoundedRect(x, barY, barW, barH, 0.0f, 0x6F000000);
        hudRoundedRect(x, barY, barW * frac, barH, 0.0f, 0xA040C040);
        String level = player == null ? "Lv --" : "Lv " + player.bB;
        hudDrawText(fr, level, x + barW + 3.0f, y, -1, hudElementShadow[21], false, 40,
                HUD_CHROMA_WAVE, w, h);
    }

    /** Food bar: 80 px track, food level fill plus the saturation line. */
    private static void hudDrawFoodBar(avn fr, bew player, float x, float y, int w, int h) {
        int barW = 80;
        int barH = 5;
        int food = 0;
        float saturation = 0.0f;
        if (player != null && player.cl() != null) {
            xg stats = player.cl();
            food = stats.a();
            saturation = stats.e();
        }
        if (food < 0) {
            food = 0;
        } else if (food > 20) {
            food = 20;
        }
        float barY = y + fr.a / 2.0f - barH / 2.0f;
        hudRoundedRect(x, barY, barW, barH, 0.0f, 0x6F000000);
        hudRoundedRect(x, barY, barW * (food / 20.0f), barH, 0.0f, 0xA0C06000);
        float sat = saturation / 20.0f;
        if (sat > 1.0f) {
            sat = 1.0f;
        }
        if (sat > 0.0f) {
            hudRoundedRect(x, barY + barH - 1.0f, barW * sat, 1.0f, 0.0f, 0xA0FFD24A);
        }
        String label = "Food " + food + "/20";
        hudDrawText(fr, label, x + barW + 3.0f, y, -1, hudElementShadow[22], false, 40,
                HUD_CHROMA_WAVE, w, h);
    }

    /** Lunar scoreboard: header and body rounded rects, rows from the bottom, 2 px inset. */
    private static void hudDrawScoreboard(avn fr, float x, float y, int w, int h) {
        int rows = hudScoreboardRowCount;
        int fh = fr.a;
        int bodyTop = h - rows * fh - 1;
        int headerTop = bodyTop - fh;
        int headerColor = hudOptColor(18, OPT_LINE_COLOR, HUD_SCOREBOARD_COLOR);
        int bodyColor = hudElementPanelColor[18];
        hudRoundedRect(x, y + headerTop, w, fh, HUD_CORNER_RADIUS, headerColor);
        hudRoundedRect(x, y + bodyTop, w, h - fh, HUD_CORNER_RADIUS, bodyColor);
        if (hudElementBorder[18]) {
            hudRoundedOutline(x, y, w, h, HUD_CORNER_RADIUS, hudBorderThickness[18],
                    hudElementBorderColor[18]);
        }
        boolean shadow = hudElementShadow[18];
        boolean numbers = hudOptBool(18, OPT_SHOW_TOTAL, false);
        for (int i = 0; i < rows; i++) {
            String name = hudScoreboardNames[i];
            if (name == null) {
                continue;
            }
            float rowY = y + h - (i + 1) * fh;
            // Lunar draws the row component at x+2 and the score component right-aligned
            // unless the "numbers" option folds it into the row itself.
            hudDrawText(fr, name, x + 2.0f, rowY, -1, shadow, hudElementChroma[18],
                    hudElementChromaSpeed[18], hudElementChromaType[18], w, h);
            if (!numbers) {
                String score = Integer.toString(hudScoreboardScores[i]);
                int scoreW = hudWidth(fr, score);
                hudDrawText(fr, score, x + w - scoreW, rowY, -1, shadow,
                        hudElementChroma[18], hudElementChromaSpeed[18],
                        hudElementChromaType[18], w, h);
            }
        }
        String title = hudScoreboardTitle;
        if (title != null && !title.isEmpty()) {
            int titleW = hudWidth(fr, title);
            float lastRowY = y + h - rows * fh;
            hudDrawText(fr, title, x + 2.0f + (w - 4.0f) / 2.0f - titleW / 2.0f,
                    lastRowY - fh, -1, shadow, hudElementChroma[18], hudElementChromaSpeed[18],
                    hudElementChromaType[18], w, h);
        }
    }

    // ---- Lunar HUD framework: per-element content ---------------------------------------

    private static void hudMeasureElement(avn fr, ave mc, int i) {
        hudElementLineCount = 0;
        hudElementContentWidth = 0;
        hudElementContentHeight = 0;
        hudElementVisible = true;
        bew player = mc.h;
        switch (i) {
            case 0:
                hudAddLine("ojbs", ACCENT);
                break;
            case 1:
                hudAddLine(hudClockText(), hudElementTextColor[1]);
                break;
            case 2: {
                long now = System.currentTimeMillis();
                int left = hudClicksPerSecond(hudLeftClicks, hudLeftClickHead, now);
                int right = hudClicksPerSecond(hudRightClicks, hudRightClickHead, now);
                boolean showText = hudOptBool(2, OPT_SHOW_NAME, true);
                boolean rightClick = hudOptBool(2, OPT_SHOW_ICON, false);
                boolean reverse = hudOptBool(2, OPT_NEWEST_FIRST, false);
                String numbers = left + (rightClick ? "  " + right : "");
                String suffix = showText ? "CPS" : "";
                String text;
                if (suffix.isEmpty()) {
                    text = numbers;
                } else if (reverse) {
                    text = suffix + " " + numbers;
                } else {
                    text = numbers + " " + suffix;
                }
                // Cps$Data#renderDecoration: the 1x9 separator sits at
                // w/2.04 - textWidth/2 + rightWidth (+ suffix width when reversed).
                hudCpsSeparatorVisible = rightClick;
                hudCpsTextWidth = 0.0f;
                hudCpsRightWidth = 0.0f;
                hudCpsSuffixWidth = 0.0f;
                if (rightClick) {
                    hudCpsTextWidth = hudWidth(fr, text);
                    hudCpsRightWidth = hudWidth(fr, left + " ");
                    hudCpsSuffixWidth = reverse && showText ? hudWidth(fr, "CPS ") : 0.0f;
                }
                if (hudOptBool(2, OPT_BRACKETS, true)) {
                    text = "[" + text + "]";
                }
                hudAddLine(text, hudElementTextColor[2]);
                break;
            }
            case 3:
                hudElementContentWidth = (int) hudOptFloat(3, OPT_SCALE, 18.0f) * 3 + 2;
                hudElementContentHeight = "COMPACT".equals(hudOptString(3, OPT_TYPE, "FULL"))
                        ? 2 * 18 + 1 : 4 * 18 + 3;
                hudMeasureFinish(fr, i);
                return;
            case 4: {
                // Lunar CoordinatesHud$Data#render: X/Y/Z children with per-segment
                // colours, optional labels, sign suffixes on X (W/E) and Z (N/S),
                // optional render count and biome children, HORIZONTAL or VERTICAL.
                boolean labels = hudOptBool(4, OPT_SHOW_LABEL, true);
                boolean decimal = hudOptBool(4, OPT_SHOW_TOTAL, false); // decimalCoordinates
                boolean directionAffect = hudOptBool(4, OPT_COMBINE, true);
                boolean showDirection = hudOptBool(4, OPT_SHOW_NAME, true);
                boolean horizontal = "HORIZONTAL".equals(hudOptString(4, OPT_FORMAT, "VERTICAL"));
                boolean showC = hudOptNamedBool(4, "cCoordinates", OPT_SHOW_TYPES, true);
                boolean showBiome = hudOptNamedBool(4, "biome", OPT_MAX_TYPES, true);
                hudCoordMarker = "";
                hudCoordMarkerY = 0.0f;
                if (player == null) {
                    hudAddLine(labels ? "X: --" : "--", hudElementTextColor[4]);
                    break;
                }
                // C child: active renderers from ViewFrustum.renderChunks (fallback: the
                // chunk provider's loaded chunk count). Biome child: World.getBiomeGenForCoords
                // (IBlockAccess.b) through the world object, named by BiomeGenBase.biomeName.
                int chunks = showC ? hudChunkCount(mc) : -1;
                String biome = showBiome ? hudBiomeName(mc, player) : "";
                String dir = hudCardinal(player.y);
                String xValue = hudCoordValue(player.s, decimal);
                String yValue = hudCoordValue(player.t, decimal);
                String zValue = hudCoordValue(player.u, decimal);
                String xSuffix = directionAffect && dir.contains("W") ? " (-)"
                        : (directionAffect && dir.contains("E") ? " (+)" : "");
                String zSuffix = directionAffect && dir.contains("N") ? " (-)"
                        : (directionAffect && dir.contains("S") ? " (+)" : "");
                if (horizontal) {
                    // x starts at 5; a "(" wraps the segment group when there is no panel.
                    StringBuilder sb = new StringBuilder(64);
                    if (!hudElementBackground[4]) {
                        sb.append('(');
                    }
                    sb.append(labels ? "X: " : "").append(xValue).append(xSuffix);
                    sb.append(", ").append(labels ? "Y: " : "").append(yValue);
                    sb.append(", ").append(labels ? "Z: " : "").append(zValue)
                            .append(zSuffix);
                    if (chunks >= 0) {
                        sb.append(", ").append(labels ? "C: " : "").append(chunks);
                    }
                    if (!biome.isEmpty()) {
                        sb.append(", ").append(labels ? "Biome: " : "").append(biome);
                    }
                    if (!hudElementBackground[4]) {
                        sb.append(')');
                    }
                    if (showDirection) {
                        sb.append(' ').append(dir);
                    }
                    hudAddLine(sb.toString(), hudElementTextColor[4]);
                } else {
                    hudAddLine((labels ? "X: " : "") + xValue + xSuffix,
                            hudElementTextColor[4]);
                    hudAddLine((labels ? "Y: " : "") + yValue, hudElementTextColor[4]);
                    hudAddLine((labels ? "Z: " : "") + zValue + zSuffix,
                            hudElementTextColor[4]);
                    if (chunks >= 0) {
                        hudAddLine((labels ? "C: " : "") + chunks, hudElementTextColor[4]);
                    }
                    if (!biome.isEmpty()) {
                        hudAddLine((labels ? "Biome: " : "") + biome,
                                hudElementTextColor[4]);
                    }
                    if (showDirection) {
                        // Drawn beside the block, centred between the X and Z rows.
                        int fontHeight = fr.a;
                        hudCoordMarker = dir;
                        hudCoordMarkerY = fontHeight + 2;
                    }
                }
                // Lunar row geometry: HORIZONTAL is one font row (+4 with a panel);
                // VERTICAL starts at y=5, advances fontHeight+2, ends +2/+8.
                if (horizontal) {
                    hudElementContentHeight = fr.a + (hudElementBackground[4] ? 4 : 0);
                } else {
                    hudElementContentHeight = 5 + hudElementLineCount * (fr.a + 2)
                            + (hudElementBackground[4] ? 2 : 8);
                }
                break;
            }
            case 5: {
                // Direction HUD: LEGACY is the 65x12 compass.png strip; NORMAL is the
                // 280x23 compass-modern strip (width option 280, 168..448), 29 tall.
                String style = hudOptString(5, OPT_TYPE, "NORMAL");
                if ("LEGACY".equals(style) || "SIMPLE".equals(style) || "COMPASS".equals(style)) {
                    hudElementContentWidth = 65;
                    hudElementContentHeight = 12;
                    hudMeasureFinish(fr, i);
                    return;
                }
                float width = hudOptFloat(5, OPT_SCALE, 280.0f);
                width = width < 168.0f ? 168.0f : (width > 448.0f ? 448.0f : width);
                hudElementContentWidth = (int) width;
                hudElementContentHeight = 29;
                hudMeasureFinish(fr, i);
                return;
            }
            case 6: {
                boolean showText = hudOptBool(6, OPT_SHOW_NAME, true);
                boolean reverse = hudOptBool(6, OPT_NEWEST_FIRST, false);
                String text = showText ? (reverse ? "FPS: " + fps : fps + " FPS")
                        : Integer.toString(fps);
                if (hudOptBool(6, OPT_BRACKETS, true)) {
                    text = "[" + text + "]";
                }
                hudAddLine(text, hudElementTextColor[6]);
                break;
            }
            case 7: {
                // Lunar PingHud.Data#method3: optional "Ping: " prefix, "<n> ms" value,
                // square brackets only when the panel background is off, 5-bar icon at 2x
                // (1 px bars on a 2 px pitch, 7 tall), height 10/18/28.
                int ping = hudPing(mc);
                boolean background = hudOptBool(7, OPT_SHOW_LABEL, true);
                boolean icon = hudOptBool(7, OPT_SHOW_ICON, false);
                boolean brackets = hudOptBool(7, OPT_NEWEST_FIRST, true);
                // The spike flag comes from hudUpdatePingSamples: current ping more than
                // twice the median of the last HUD_PING_SAMPLES samples.
                String value = (ping < 0 ? "..." : Integer.toString(ping)) + " ms"
                        + (hudPingSpike ? " !" : "");
                String prefix = hudOptString(7, OPT_PREFIX, "");
                String text = prefix + (brackets && !background ? "[" + value + "]" : value);
                int color = hudOptBool(7, OPT_COLOR_BY_VALUE, true)
                        ? hudPingNumberColor(ping) : hudElementTextColor[7];
                hudAddLine(text, color);
                hudElementContentWidth = 56;
                hudElementContentHeight = icon ? 28 : (background ? 18 : 10);
                hudMeasureFinish(fr, i);
                return;
            }
            case 8: {
                int pieces = hudArmorCount(player);
                if (pieces <= 0) {
                    hudArmorProtectionText = "";
                    hudElementVisible = false;
                    hudMeasureFinish(fr, i);
                    return;
                }
                // Protection child: EPF summed from the worn pieces' protection
                // enchantments. Off by default (Lunar's default), forced on in the editor.
                hudArmorProtectionText = hudProtectionEnabled() ? hudProtectionText(player) : "";
                hudElementContentWidth = 14;
                if (hudOptBool(8, OPT_SHOW_NAME, false)) {
                    hudElementContentWidth += hudWidth(fr, "Diamond Chestplate");
                }
                if (!hudArmorProtectionText.isEmpty()) {
                    int protectionWidth = hudWidth(fr, hudArmorProtectionText);
                    if (protectionWidth + 2 > hudElementContentWidth) {
                        hudElementContentWidth = protectionWidth + 2;
                    }
                }
                hudElementContentHeight = pieces * 18 + 2
                        + (hudArmorProtectionText.isEmpty() ? 0 : 12);
                hudMeasureFinish(fr, i);
                return;
            }
            case 9: {
                hudPotionLines(fr, player);
                if (hudElementLineCount == 0 && hudPotionRowCount == 0) {
                    hudElementVisible = false;
                }
                // Rows are Lunar's 24x24 icon cells on a 27 px pitch; text sits right of
                // the icon column, so the content width is the icon column plus the
                // widest produced line.
                int maxLine = 0;
                for (int l = 0; l < hudElementLineCount; l++) {
                    if (hudElementLines[l] != null) {
                        int lineW = hudWidth(fr, hudElementLines[l]);
                        if (lineW > maxLine) {
                            maxLine = lineW;
                        }
                    }
                }
                if (hudPotionRowCount > 0) {
                    hudElementContentWidth = 26 + maxLine;
                    hudElementContentHeight = hudPotionRowCount * 27 - 3;
                }
                break;
            }
            case 10: {
                // Lunar SaturationHud: the saturation level alone, rounded up.
                int food = 0;
                float saturation = 0.0f;
                if (player != null && player.cl() != null) {
                    food = player.cl().a();
                    saturation = player.cl().e();
                }
                String text = hudEditorOpen ? "0" : Integer.toString((int) Math.ceil(saturation));
                hudAddLine(text, hudElementTextColor[10]);
                hudElementContentWidth = Math.max(40, hudWidth(fr, text));
                hudElementContentHeight = 18;
                hudMeasureFinish(fr, i);
                return;
            }
            case 11: {
                // Lunar PotionCounter.Data: "N pot"/"N pots", or soup with the SOUP type.
                int count = hudPotionCount(player);
                String noun = "SOUP".equals(hudOptString(11, OPT_TYPE, "POTION")) ? "soup" : "pot";
                String text = count + " " + (count == 1 ? noun : noun + "s");
                hudAddLine(text, hudElementTextColor[11]);
                hudElementContentWidth = Math.max(56, hudWidth(fr, text));
                hudElementContentHeight = 18;
                hudMeasureFinish(fr, i);
                return;
            }
            case 12: {
                long day = 0L;
                if (mc.f != null) {
                    // useWorldType ("Use Day Cycle Time", Lunar default off): on = the
                    // world's day-cycle time (World.L, getWorldTime), off = total ticks
                    // played in this world (World.K, getTotalWorldTime).
                    boolean useWorldType = hudOptNamedBool(12, "useWorldType", OPT_SHOW_TOTAL, false);
                    long time = useWorldType ? mc.f.L() : mc.f.K();
                    if (time < 0L) {
                        time = 0L;
                    }
                    day = time / 24000L;
                }
                hudAddLine(day + (day == 1L ? " Day" : " Days"), hudElementTextColor[12]);
                hudElementContentWidth = Math.max(46, hudWidth(fr, "0000 Days"));
                hudElementContentHeight = 18;
                hudMeasureFinish(fr, i);
                return;
            }
            case 13: {
                String address = hudServerAddress(mc);
                hudAddLine(address, hudElementTextColor[13]);
                // serverIcon option (Lunar default on): reserve 12 px for the favicon when
                // the current ServerData actually carries one.
                boolean icon = hudOptBool(13, OPT_SHOW_ICON, true)
                        && !hudServerIconString(mc).isEmpty();
                hudElementContentWidth = Math.max(56,
                        hudWidth(fr, address) + (icon ? 12 : 0));
                hudElementContentHeight = 18;
                hudMeasureFinish(fr, i);
                return;
            }
            case 14: {
                // Lunar Memory.Data#getText: "Mem: " + one of percentage / MB / GB.
                Runtime runtime = Runtime.getRuntime();
                long usedBytes = runtime.totalMemory() - runtime.freeMemory();
                long maxBytes = runtime.maxMemory();
                int percent = maxBytes <= 0L ? 0 : (int) (usedBytes * 100L / maxBytes);
                String mode = hudOptString(14, OPT_TYPE, "PERCENTAGE");
                String value;
                if ("MEGABYTES".equals(mode)) {
                    value = (usedBytes >> 20) + "/" + (maxBytes >> 20) + " MB";
                } else if ("GIGABYTES".equals(mode)) {
                    value = String.format(java.util.Locale.US, "%.2f/%.2f GB",
                            Float.valueOf(usedBytes / 1.0737418E9F),
                            Float.valueOf(maxBytes / 1.0737418E9F));
                } else {
                    value = percent + "%";
                }
                hudAddLine("Mem: " + value, hudElementTextColor[14]);
                break;
            }
            case 15:
                hudAddLine(hudPlaytime(), hudElementTextColor[15]);
                break;
            case 16: {
                // Lunar Momentum#method4: "<rounding> m/s", no label. Rounding is
                // MomentumRounding (nearest / 1Decimal / 2Decimal / 3Decimal).
                boolean ground = hudOptBool(16, OPT_SHOW_TOTAL, false);
                boolean average = hudOptBool(16, OPT_SHOW_NAME, false);
                int period = hudOptInt(16, OPT_WINDOW, 8);
                period = period < 1 ? 1 : (period > 50 ? 50 : period);
                double speed = 0.0;
                if (player != null) {
                    // (pos - lastTickPos) / 0.05 is the per-tick motion times 20.
                    double dx = player.v;
                    double dy = player.w;
                    double dz = player.x;
                    speed = ground ? Math.sqrt(dx * dx + dz * dz)
                            : Math.sqrt(dx * dx + dy * dy + dz * dz);
                    speed *= 20.0;
                }
                if (average) {
                    long now = System.currentTimeMillis();
                    long interval = (long) (1000.0 / period);
                    if (now - hudVelAverageMillis >= interval) {
                        hudVelAverageValue = (hudVelAverageValue + speed) / 2.0;
                        hudVelAverageMillis = now;
                    }
                    speed = hudVelAverageValue;
                }
                hudAddLine(hudMomentumFormat(speed) + " m/s", hudElementTextColor[16]);
                break;
            }
            case 17: {
                String reach = hudReachText(mc, player);
                if (reach == null) {
                    hudElementVisible = false;
                    break;
                }
                // ReachDisplay.highlightAttackablePlayers: the last attack's hitbox
                // distance is inside the real interaction range of the controller.
                int reachColor = hudElementTextColor[17];
                if (hudOptNamedBool(17, "highlightAttackablePlayers", OPT_SHOW_ICON, false)
                        && hudHasAttack && hudLastAttackTargetPlayer
                        && hudLastAttackWithinRange) {
                    reachColor = hudOptNamedColor(17, "highlightColor", OPT_COLOR, 0xFF55FF55);
                }
                hudAddLine(reach, reachColor);
                break;
            }
            case 18:
                hudMeasureScoreboard(fr, mc);
                hudMeasureFinish(fr, i);
                return;
            case 19:
                hudStaffLines(mc);
                break;
            case 20: {
                // Lunar ItemCounterRenderer: total stack size of the matching item across
                // main, armor and offhand; a count overlay on the icon, and optional
                // "<count> <name>" text on the side chosen by textSide (default none).
                zx held = player == null ? null : player.bA();
                if (held == null || held.b() == null) {
                    hudAddLine("--", hudElementTextColor[20]);
                    break;
                }
                long total = hudCountItem(player, held);
                boolean icon = hudOptBool(20, OPT_SHOW_ICON, true);
                String side = hudOptString(20, OPT_TYPE, "NONE");
                String name = hudShort(held.q());
                if (!"NONE".equals(side)) {
                    hudAddLine(icon ? name : total + " " + name, hudElementTextColor[20]);
                }
                int textW = hudElementLineCount == 0 || hudElementLines[0] == null
                        ? 0 : hudWidth(fr, hudElementLines[0]);
                hudElementContentWidth = (icon ? 16 + 4 : 0) + textW + 4;
                hudElementContentHeight = 16 + 4;
                break;
            }
            case 21:
                hudElementContentWidth = 80 + 3 + hudWidth(fr, "Lv 30");
                hudElementContentHeight = fr.a;
                hudMeasureFinish(fr, i);
                return;
            case 22:
                hudElementContentWidth = 80 + 3 + hudWidth(fr, "Food 20/20");
                hudElementContentHeight = fr.a;
                hudMeasureFinish(fr, i);
                return;
            // ---- OneClient additions -------------------------------------------------
            case 23: {
                String format = hudOptString(23, OPT_FORMAT, "TPS: #tps");
                int color = hudOptBool(23, OPT_COLOR_BY_VALUE, false)
                        ? hudTpsColor() : hudElementTextColor[23];
                hudAddLine(hudTpsText(format, hudOptInt(23, OPT_DECIMALS, 1)), color);
                break;
            }
            case 24: {
                float box = hudOptFloat(24, OPT_SCALE, 60.0f);
                if (box < 20.0f) {
                    box = 20.0f;
                } else if (box > 120.0f) {
                    box = 120.0f;
                }
                hudElementContentWidth = (int) box;
                hudElementContentHeight = (int) box;
                break;
            }
            case 25: {
                int count = hudBlockPlaceCount(hudOptInt(25, OPT_INTERVAL, 1000));
                hudAddLine(hudOptBool(25, OPT_SHOW_LABEL, true)
                        ? "Blocks: " + count : Integer.toString(count),
                        hudElementTextColor[25]);
                break;
            }
            case 26:
                hudTrackerBuildLines();
                for (int k = 0; k < hudTrackerCount; k++) {
                    hudAddLine(hudTrackerLines[k], hudTrackerLineColors[k]);
                }
                break;
            case 27:
                hudItemLoreLines(player);
                break;
            case 28: {
                String time = hudInGameTime();
                if (hudOptBool(28, OPT_SHOW_LABEL, false)) {
                    time = "Time: " + time;
                }
                hudAddLine(time, hudElementTextColor[28]);
                break;
            }
            case 29:
                hudCustomTextLines(hudOptColor(29, OPT_COLOR, -1));
                break;
            case 30:
                hudAddLine(hudOptString(30, OPT_PREFIX, "C: ") + hudRenderedChunkCount(mc),
                        hudElementTextColor[30]);
                break;
            case 31: {
                if (hudOptBool(31, OPT_SHOW_TOTAL, true)) {
                    hudAddLine("Entities: " + hudEntityTotal, hudElementTextColor[31]);
                }
                if (hudOptBool(31, OPT_SHOW_TYPES, false)) {
                    hudEntityTypeLines(hudOptInt(31, OPT_MAX_TYPES, 5));
                }
                break;
            }
            case 32: {
                int rows = hudInventoryRows(mc);
                hudElementContentWidth = 9 * 18;
                hudElementContentHeight = rows * 18
                        + (hudOptBool(32, OPT_SHOW_TITLE, true) ? fr.a + 2 : 0);
                break;
            }
            case 33: {
                if (mc.h == null) {
                    hudElementVisible = false;
                    break;
                }
                hudElementContentWidth = hudOptInt(33, OPT_MODEL_W, 40);
                hudElementContentHeight = hudOptInt(33, OPT_MODEL_H, 60);
                break;
            }
            // ---- Lunar parity elements (research/82, indices 34..65) ------------------
            case 34: // bossbar: fixed 182 px Lunar bar
                hudMeasureBossbar();
                hudMeasureFinish(fr, i);
                return;
            case 35: { // action-bar
                String action = hudActionText();
                if (action == null || action.isEmpty()) {
                    hudElementVisible = false;
                    break;
                }
                hudAddLine(action, hudElementTextColor[35]);
                break;
            }
            case 36: // titles / subtitles
                hudTitleLines();
                break;
            case 37: // crosshair
                hudMeasureCrosshair();
                hudMeasureFinish(fr, i);
                return;
            case 38: // item physics / hand preview
                hudElementContentWidth = 16;
                hudElementContentHeight = 16;
                hudMeasureFinish(fr, i);
                return;
            case 39: // team view: bounded marker rows, list + edge arrows
                hudTeamPrepare(mc);
                hudMeasureTeamView(fr);
                hudMeasureFinish(fr, i);
                return;
            case 40: // weather changer
                hudAddLine(hudWeatherText(), hudElementTextColor[40]);
                break;
            case 41: // combo
                hudAddLine(hudComboText(), hudElementTextColor[41]);
                break;
            case 42: // fov
                hudAddLine("FOV: " + hudFovText(), hudElementTextColor[42]);
                break;
            case 43: // inventory mod (hotbar strip)
                hudElementContentWidth = 9 * 20;
                hudElementContentHeight = 20;
                hudMeasureFinish(fr, i);
                return;
            case 44: // tab list
                hudTabBuild(fr);
                hudMeasureFinish(fr, i);
                return;
            case 45: // nametag roster
                hudNametagLines();
                break;
            case 46: // tooltip preview
                hudTooltipMeasure(fr);
                hudMeasureFinish(fr, i);
                return;
            case 47: // pvp info
                hudPvpLines();
                break;
            case 48: // stopwatch
                hudAddLine(hudStopwatchText(), hudElementTextColor[48]);
                break;
            case 49: // markers
                hudMarkerLines();
                break;
            case 50: // locator bar
                hudElementContentWidth = 280;
                hudElementContentHeight = 12;
                hudMeasureFinish(fr, i);
                return;
            case 51: { // minimap
                float box = hudOptFloat(51, OPT_SCALE, 64.0f);
                box = box < 30.0f ? 30.0f : (box > 120.0f ? 120.0f : box);
                hudElementContentWidth = (int) box;
                hudElementContentHeight = (int) box;
                hudMeasureFinish(fr, i);
                return;
            }
            case 52: // waila
                hudWailaLines();
                break;
            case 53: { // knockback ground graph
                float box = hudOptFloat(53, OPT_SCALE, 70.0f);
                box = box < 40.0f ? 40.0f : (box > 110.0f ? 110.0f : box);
                hudElementContentWidth = (int) box;
                hudElementContentHeight = (int) box;
                hudMeasureFinish(fr, i);
                return;
            }
            case 54: // knockback jump timing
                hudElementContentWidth = 70;
                hudElementContentHeight = 14;
                hudMeasureFinish(fr, i);
                return;
            case 55: // cosmetics debug waila
                hudCosmeticsDebugLines();
                break;
            case 56: // hypixel bedwars family
                hudGameFamilyLines(fr, mc, true);
                break;
            case 57: // skyblock family
                hudGameFamilyLines(fr, mc, false);
                break;
            case 58: { // totem animation overlay
                long now = System.currentTimeMillis();
                if (now >= hudTotemUntilMillis || now < hudTotemStartMillis) {
                    hudElementVisible = false;
                    break;
                }
                hudElementContentWidth = 120;
                hudElementContentHeight = 32;
                hudMeasureFinish(fr, i);
                return;
            }
            case 59: // sticky notes
                hudStickyLines();
                break;
            case 60: // hotbar customizer
                hudElementContentWidth = 9 * 20;
                hudElementContentHeight = 22;
                hudMeasureFinish(fr, i);
                return;
            case 61: // inventory HUD: Lunar InventoryHud element is 320x107
                hudElementContentWidth = 320;
                hudElementContentHeight = 107;
                hudMeasureFinish(fr, i);
                return;
            case 62: // potion timers
                hudPotionTimerLines(fr, player);
                break;
            case 63: // arrow counter
                hudAddLine((hudOptBool(63, OPT_SHOW_LABEL, true) ? "Arrows: " : "")
                        + hudArrowCount(player), hudElementTextColor[63]);
                break;
            case 64: // chat element
                hudChatLines();
                break;
            case 65: // scoreboard compact variant
                hudMeasureScoreboard(fr, mc);
                hudMeasureFinish(fr, i);
                return;
            // ---- Second parity pass: Lunar ids that had no path ----------------------
            case 66: { // hurt-cam: camera effect readout, not a panel in Lunar
                boolean off = hudOptBool(66, OPT_SHOW_LABEL, false);
                float intensity = hudOptFloat(66, OPT_INTERVAL, 1.0f);
                String text = "HurtCam: " + (off ? "off" : "shake " + hudFixed1(intensity));
                if (player != null) {
                    text += " (" + player.aD + ")";
                }
                hudAddLine(text, hudElementTextColor[66]);
                break;
            }
            case 67: // cooldowns: the Apollo-pushed list, Lunar's colours
                hudCooldownLines();
                break;
            case 68: // audio subtitles: the playing-sound map, bounded
                hudSubtitleLines(hudOptInt(68, OPT_MAX_LINES, 4));
                break;
            case 69: { // replay recording indicator
                boolean recording = hudReplayRecording();
                hudAddLine(recording ? "REC" : "REC off",
                        recording ? 0xFFFF5555 : hudElementTextColor[69]);
                break;
            }
            case 70: // Lunar HTML UI host (WebOSR)
                hudMeasureWebUi(fr);
                hudMeasureFinish(fr, i);
                return;
            default:
                break;
        }
        hudMeasureFinish(fr, i);
    }

    /**
     * Per-element measure cache (research/73 §6.2): hash the produced lines, colours,
     * size and visibility; on a hit restore the cached widths instead of re-measuring.
     * The layout generation invalidates every element when an option or anchor changes,
     * and the content hash catches live-value changes (clock, coordinates, fps, ...).
     */
    private static void hudMeasureFinish(avn fr, int i) {
        int hash = 17;
        for (int l = 0; l < hudElementLineCount; l++) {
            hash = hash * 31 + (hudElementLines[l] == null ? 0 : hudElementLines[l].hashCode());
            hash = hash * 31 + hudElementLineColors[l];
        }
        hash = hash * 31 + hudElementLineCount;
        hash = hash * 31 + hudElementContentWidth;
        hash = hash * 31 + hudElementContentHeight;
        hash = hash * 31 + (hudElementVisible ? 1 : 0);
        hash = hash * 31 + fr.a;
        hash = hash * 31 + hudElementLiveSignature(i);
        boolean hit = hudMeasureGen[i] == hudLayoutGeneration && hudMeasureHash[i] == hash;
        hudElementChanged = !hit;
        if (hit) {
            hudElementContentWidth = hudMeasureW[i];
            hudElementContentHeight = hudMeasureH[i];
            hudElementVisible = hudMeasureVisible[i];
            for (int l = 0; l < hudElementLineCount; l++) {
                hudElementLineWidths[l] = hudMeasureLineWidths[i * HUD_MAX_ELEMENT_LINES + l];
            }
            hudStoreLines(i);
            return;
        }
        if (hudElementLineCount <= 0 && hudElementContentWidth <= 0) {
            hudElementVisible = false;
        }
        int maxWidth = 0;
        for (int l = 0; l < hudElementLineCount; l++) {
            if (hudElementLines[l] == null) {
                hudElementLineWidths[l] = 0;
                continue;
            }
            int lineWidth = hudWidth(fr, hudElementLines[l]);
            hudElementLineWidths[l] = lineWidth;
            hudMeasureLineWidths[i * HUD_MAX_ELEMENT_LINES + l] = lineWidth;
            if (lineWidth > maxWidth) {
                maxWidth = lineWidth;
            }
        }
        if (maxWidth > hudElementContentWidth) {
            hudElementContentWidth = maxWidth;
        }
        if (hudElementContentHeight <= 0 && hudElementLineCount > 0) {
            hudElementContentHeight = hudElementLineCount == 1
                    ? fr.a : hudElementLineCount * fr.a + hudElementLineCount;
        }
        // Lunar text elements use fixed HudSize defaults (56x18, playtime 80x18,
        // reach 65x18) rather than shrinking to the glyph height.
        if (hudUsesFixedPanel(i) && hudElementLineCount == 1) {
            hudElementContentWidth = Math.max(hudElementContentWidth, hudDefaultPanelWidth(i));
            hudElementContentHeight = 18;
        }
        hudMeasureGen[i] = hudLayoutGeneration;
        hudMeasureHash[i] = hash;
        hudMeasureW[i] = hudElementContentWidth;
        hudMeasureH[i] = hudElementContentHeight;
        hudMeasureVisible[i] = hudElementVisible;
        hudStoreLines(i);
    }

    /** Elements whose Lunar HudSize gives them a fixed default panel. */
    private static boolean hudUsesFixedPanel(int i) {
        switch (i) {
            case 1: case 2: case 6: case 10: case 11: case 12:
            case 13: case 14: case 15: case 17: case 41: case 48:
                return true;
            default:
                return false;
        }
    }

    /** Default panel width from each element's HudSize (56, playtime 80, reach 65). */
    private static int hudDefaultPanelWidth(int i) {
        switch (i) {
            case 15: return 80;   // Playtime HudSize(...,60,80,120)
            case 17: return 65;   // ReachDisplay HudSize(...,40,65,72)
            default: return 56;   // the shared HudSize(...,40/46/50,56,62)
        }
    }

    /** Saves one element's produced lines so its draw pass (many elements later) sees them. */
    private static void hudStoreLines(int i) {
        if (i < 0 || i >= HUD_ELEMENT_COUNT) {
            return;
        }
        hudStoredLineCounts[i] = hudElementLineCount;
        int base = i * HUD_MAX_ELEMENT_LINES;
        for (int l = 0; l < hudElementLineCount && l < HUD_MAX_ELEMENT_LINES; l++) {
            hudStoredLines[base + l] = hudElementLines[l];
            hudStoredLineColors[base + l] = hudElementLineColors[l];
        }
    }

    /** Restores one element's measured lines into the shared scratch before drawing it. */
    private static void hudLoadLines(int i) {
        if (i < 0 || i >= HUD_ELEMENT_COUNT) {
            hudElementLineCount = 0;
            return;
        }
        int n = hudStoredLineCounts[i];
        if (n < 0 || n > HUD_MAX_ELEMENT_LINES) {
            n = 0;
        }
        hudElementLineCount = n;
        int base = i * HUD_MAX_ELEMENT_LINES;
        for (int l = 0; l < n; l++) {
            hudElementLines[l] = hudStoredLines[base + l];
            hudElementLineColors[l] = hudStoredLineColors[base + l];
        }
    }

    /**
     * Extra hash inputs for elements whose visible output is not fully captured by their
     * line text: animated key boxes, armour durability, scoreboard rows, bar fractions,
     * and the always-moving direct draws (mouse trail, inventory, player preview).
     */
    private static int hudElementLiveSignature(int i) {
        int hash = 1;
        switch (i) {
            case 3:
                for (int k = 0; k < HUD_KEY_COUNT; k++) {
                    hash = hash * 31 + (int) (hudKeyAnim[k] * 32.0f);
                }
                break;
            case 8: {
                ave mc = ave.A();
                zx[] armor = mc == null || mc.h == null || mc.h.bi == null
                        ? null : mc.h.bi.b;
                if (armor != null) {
                    for (int k = 0; k < armor.length && k < 4; k++) {
                        hash = hash * 31 + (armor[k] == null ? 0 : armor[k].c + 1);
                    }
                }
                hash = hash * 31 + hudArmorProtectionText.hashCode();
                break;
            }
            case 13:
                hash = hash * 31 + hudServerIconString(ave.A()).hashCode();
                break;
            case 18:
                hash = hudScoreboardTitle == null ? 0 : hudScoreboardTitle.hashCode();
                for (int r = 0; r < hudScoreboardRowCount; r++) {
                    hash = hash * 31 + (hudScoreboardNames[r] == null
                            ? 0 : hudScoreboardNames[r].hashCode());
                    hash = hash * 31 + hudScoreboardScores[r];
                }
                break;
            case 21:
            case 22: {
                ave mc = ave.A();
                bew player = mc == null ? null : mc.h;
                if (player != null) {
                    hash = hash * 31 + (int) (player.bD * 100.0f);
                    hash = hash * 31 + player.bB;
                    xg stats = player.cl();
                    hash = hash * 31 + (stats == null ? 0 : stats.a());
                    hash = hash * 31 + (int) (stats == null ? 0.0f : stats.e() * 100.0f);
                }
                break;
            }
            case 24: // mouse trail
            case 32: // inventory contents
            case 33: // player pose
                hash = hash * 31 + frameCount;
                break;
            case 34: { // bossbar name and fill
                String name = hudBossName();
                hash = hash * 31 + (name == null ? 0 : name.hashCode());
                hash = hash * 31 + (int) (hudBossFraction(name) * 100.0f);
                break;
            }
            case 37: // crosshair health shift
                if (hudOptBool(37, OPT_COLOR_BY_VALUE, false)) {
                    ave mc = ave.A();
                    hash = hash * 31 + (mc == null || mc.h == null ? 0
                            : (int) (hudHealth(mc.h) * 10.0f));
                }
                break;
            case 38: // item physics rotation
            case 51: // minimap entities
                hash = hash * 31 + frameCount;
                break;
            case 43: // inventory mod hotbar
            case 46: // tooltip grid variants
            case 60: // hotbar customizer
            case 61: // inventory HUD
                hash = hash * 31 + hudPlayerInventoryHash();
                break;
            case 44: // tab list
                hash = hash * 31 + hudTabCount;
                for (int t = 0; t < hudTabCount && t < 8; t++) {
                    hash = hash * 31 + (hudTabNames[t] == null ? 0 : hudTabNames[t].hashCode());
                    hash = hash * 31 + hudTabPings[t];
                }
                break;
            case 50: // locator bar follows yaw and markers
                hash = hash * 31 + getBeamCount() + getBorderCount();
                {
                    ave mc = ave.A();
                    hash = hash * 31 + (mc == null || mc.h == null ? 0 : (int) mc.h.y);
                }
                if (getBeamCount() + getBorderCount() > 0) {
                    hash = hash * 31 + frameCount;
                }
                break;
            case 53: // knockback graph samples
                hash = hash * 31 + hudKbCount;
                if (hudKbCount > 0) {
                    int slot = (hudKbHead - 1 + HUD_KB_SAMPLES * 2) % HUD_KB_SAMPLES;
                    hash = hash * 31 + (int) (hudKbSpeed[slot] * 100.0f);
                }
                break;
            case 54: { // knockback jump timing
                ave mc = ave.A();
                hash = hash * 31 + (mc == null || mc.h == null ? 0 : mc.h.aD);
                break;
            }
            case 58: // totem animation clock
                hash = hash * 31 + (int) (hudTotemStartMillis & 0xFFFFL);
                break;
            case 62: // potion timer bars
                for (int t = 0; t < hudPotionTimerCount; t++) {
                    hash = hash * 31 + hudPotionTimerLeft[t];
                    hash = hash * 31 + hudPotionTimerTop[t];
                }
                break;
            default:
                break;
        }
        return hash;
    }

    /** Bounded hash of the player's inventory contents (icons and counts). */
    private static int hudPlayerInventoryHash() {
        ave mc = ave.A();
        bew player = mc == null ? null : mc.h;
        if (player == null || player.bi == null) {
            return 0;
        }
        int hash = 1;
        zx[] main = player.bi.a;
        if (main != null) {
            for (int i = 0; i < main.length && i < 36; i++) {
                hash = hash * 31 + hudStackHash(main[i]);
            }
        }
        zx[] armor = player.bi.b;
        if (armor != null) {
            for (int i = 0; i < armor.length && i < 4; i++) {
                hash = hash * 31 + hudStackHash(armor[i]);
            }
        }
        hash = hash * 31 + player.bi.c;
        hash = hash * 31 + hudStackHash(player.bA());
        return hash;
    }

    private static int hudStackHash(zx stack) {
        if (stack == null || stack.b() == null) {
            return 0;
        }
        return System.identityHashCode(stack.b()) * 31 + stack.c * 17 + stack.b;
    }

    private static int hudArmorCount(bew player) {
        int count = 0;
        if (player != null && player.bi != null && player.bi.b != null) {
            for (int slot = 0; slot < player.bi.b.length && slot < 4; slot++) {
                if (player.bi.b[slot] != null) {
                    count++;
                }
            }
        }
        return count;
    }

    /** Total stack size of the held item's type across the 1.8.9 inventory and armor. */
    private static long hudCountItem(bew player, zx held) {
        if (player == null || player.bi == null || held == null || held.b() == null) {
            return 0L;
        }
        long total = 0L;
        zx[] main = player.bi.a;
        if (main != null) {
            for (int i = 0; i < main.length; i++) {
                if (main[i] != null && main[i].b() == held.b()) {
                    total += main[i].b;
                }
            }
        }
        zx[] armor = player.bi.b;
        if (armor != null) {
            for (int i = 0; i < armor.length; i++) {
                if (armor[i] != null && armor[i].b() == held.b()) {
                    total += armor[i].b;
                }
            }
        }
        // 1.8.9 has no offhand inventory slot; nothing to add there.
        return total;
    }

    /**
     * Armor status: one 9x9 vanilla armor sprite per worn piece in a column, 2 px gap,
     * panel pad 2/3, each with a durability bar underneath (green to red) and an optional
     * item name. Sprite uv is Lunar's 1.8.9 Armorstatus pair: u=16 (empty) / 34 (full),
     * v=9, from textures/gui/icons.png.
     */
    private static void hudDrawArmorStatus(avn fr, ave mc, float x, float y, int w, int h) {
        boolean showName = hudOptBool(8, OPT_SHOW_NAME, false);
        if (mc.h == null || mc.h.bi == null || mc.h.bi.b == null) {
            return;
        }
        int row = 0;
        for (int slot = 0; slot < mc.h.bi.b.length && slot < 4; slot++) {
            zx stack = mc.h.bi.b[slot];
            if (stack == null) {
                continue;
            }
            float ix = x + 2.0f;
            float iy = y + 3.0f + row * 18.0f;
            int max = stack.j();
            int damage = stack.i();
            boolean broken = max > 0 && damage >= max;
            // Rebinding per row: the text draw between rows rebinds the font sheet.
            if (hudBindGameTexture("textures/gui/icons.png")) {
                int prev = hudTextureBinding();
                try {
                    hudTexQuad(ix, iy + 4.0f, 9.0f, 9.0f, broken ? 16.0f : 34.0f, 9.0f,
                            9.0f, 9.0f, -1);
                } finally {
                    GL11.glBindTexture(GL11.GL_TEXTURE_2D, prev);
                }
            }
            if (max > 0) {
                float left = 1.0f - damage / (float) max;
                left = left < 0.0f ? 0.0f : (left > 1.0f ? 1.0f : left);
                hudRoundedRect(ix, iy + 14.0f, 9.0f, 2.0f, 0.0f, 0xFF101010);
                hudRoundedRect(ix, iy + 14.0f, 9.0f * left, 2.0f, 0.0f,
                        hsbToRgb(0.33f * left, 1.0f, 1.0f));
            }
            if (showName) {
                hudDrawText(fr, hudShort(stack.q()), x + 14.0f, iy + 4.0f,
                        hudElementTextColor[8], hudElementShadow[8], false, 40,
                        HUD_CHROMA_WAVE, w, h);
            }
            row++;
        }
        // Protection child: one line under the armour rows (EPF, measured in case 8).
        if (!hudArmorProtectionText.isEmpty()) {
            hudDrawText(fr, hudArmorProtectionText, x + 2.0f, y + 3.0f + row * 18.0f,
                    hudElementTextColor[8], hudElementShadow[8], false, 40,
                    HUD_CHROMA_WAVE, w, h);
        }
    }

    /**
     * Saturation HUD element: Lunar's SaturationHud draws the rounded-up saturation
     * level as text. The food-bar overlay is a separate vanilla-overlay renderer, not
     * this element.
     */
    private static void hudDrawSaturation(avn fr, ave mc, float x, float y, int w, int h) {
        float saturation = 0.0f;
        if (mc != null && mc.h != null && mc.h.cl() != null) {
            saturation = mc.h.cl().e();
        }
        String text = hudEditorOpen ? "0" : Integer.toString((int) Math.ceil(saturation));
        hudDrawText(fr, text, x, y + h / 1.88f - fr.a / 2.0f + 0.5f,
                hudElementTextColor[10], hudElementShadow[10], hudElementChroma[10],
                hudElementChromaSpeed[10], hudElementChromaType[10], w, h);
    }

    /**
     * Item counter: the held item icon (Lunar {@code renderItemIcon}, default true) then
     * the name and count. Icon drawing mirrors the armour pass: GUI item paths only, GL
     * texture/depth/lighting saved and restored.
     */
    private static void hudDrawItemCounter(avn fr, ave mc, float x, float y, int w, int h) {
        boolean icon = hudOptBool(20, OPT_SHOW_ICON, true);
        float textX = x;
        if (icon && mc != null && mc.h != null) {
            zx stack = mc.h.bA();
            bjh renderer = mc.ag();
            if (stack != null && renderer != null) {
                boolean prevTexture = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);
                boolean prevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
                boolean prevLighting = GL11.glIsEnabled(GL11.GL_LIGHTING);
                hudFlushSolid();
                GL11.glEnable(GL11.GL_TEXTURE_2D);
                GL11.glEnable(GL11.GL_BLEND);
                GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
                GL11.glEnable(GL11.GL_DEPTH_TEST);
                GL11.glDisable(GL11.GL_LIGHTING);
                try {
                    GL11.glPushMatrix();
                    try {
                        renderer.a(stack, (int) (x + 2.0f), (int) (y + 1.0f));
                        renderer.a(fr, stack, (int) (x + 2.0f), (int) (y + 1.0f));
                    } finally {
                        GL11.glPopMatrix();
                    }
                } finally {
                    restoreEnabled(GL11.GL_TEXTURE_2D, prevTexture);
                    restoreEnabled(GL11.GL_DEPTH_TEST, prevDepth);
                    restoreEnabled(GL11.GL_LIGHTING, prevLighting);
                }
                textX = x + 20.0f;
                // ItemCounterRenderer#method4: count overlay, red when zero, white else.
                long total = hudCountItem(mc.h, stack);
                String count = Long.toString(total);
                int countW = hudWidth(fr, count);
                hudDrawText(fr, count, x + 18.0f - countW, y + 10.0f,
                        total == 0L ? 0xFFFF0000 : -1, true, false, 40,
                        HUD_CHROMA_WAVE, w, h);
            }
        }
        hudLoadLines(20);
        for (int l = 0; l < hudElementLineCount; l++) {
            if (hudElementLines[l] == null) {
                continue;
            }
            hudDrawText(fr, hudElementLines[l], textX + 4.0f, y + h / 1.88f - fr.a / 2.0f + 0.5f,
                    hudElementLineColors[l], hudElementShadow[20], hudElementChroma[20],
                    hudElementChromaSpeed[20], hudElementChromaType[20], w, h);
        }
    }

    /** Ping: 5-bar icon at 2x plus the bracketed millisecond text, Lunar's exact geometry. */
    private static void hudDrawPing(avn fr, ave mc, float x, float y, int w, int h) {
        int ping = hudPing(mc);
        int tier = hudPingTier(ping);
        boolean background = hudOptBool(7, OPT_SHOW_LABEL, true);
        boolean icon = hudOptBool(7, OPT_SHOW_ICON, false);
        // PingHud$Data#method3: the bars are 1 px wide on a 2 px pitch, heights
        // 2..6 px by index, bottom-aligned at y+7, the whole group scaled 2x and
        // centred on the element (translate(w/2) then translate(-5)).
        float barLeft = x + w / 2.0f - 10.0f;
        for (int b = 0; b < 5; b++) {
            float barH = (b + 2) * 2.0f;
            setColor(b < tier ? hudOptColor(7, OPT_DOT_COLOR, 0xFF00FF1B) : 0xFF606060);
            hudQuad(barLeft + b * 4.0f, y + 14.0f - barH, 2.0f, barH);
        }
        hudLoadLines(7);
        int lineW = 0;
        for (int l = 0; l < hudElementLineCount; l++) {
            if (hudElementLines[l] != null) {
                lineW += hudWidth(fr, hudElementLines[l]);
            }
        }
        float content = (icon ? 8.0f : 4.0f) + lineW;
        float tx = !background && !icon ? x : x + w / 2.0f - content / 2.0f + 4.0f;
        float ty = y + (icon ? 18.0f : (background ? 5.0f : 1.0f));
        for (int l = 0; l < hudElementLineCount; l++) {
            if (hudElementLines[l] == null) {
                continue;
            }
            hudDrawText(fr, hudElementLines[l], tx, ty, hudElementLineColors[l],
                    hudElementShadow[7], hudElementChroma[7], hudElementChromaSpeed[7],
                    hudElementChromaType[7], w, h);
            tx += hudWidth(fr, hudElementLines[l]);
        }
    }

    /** Lunar's ping tiers: 150 / 300 / 600 / 1000. */
    private static int hudPingTier(int ping) {
        if (ping < 0) {
            return 0;
        }
        if (ping < 150) {
            return 5;
        }
        if (ping < 300) {
            return 4;
        }
        if (ping < 600) {
            return 3;
        }
        if (ping < 1000) {
            return 2;
        }
        return 1;
    }

    /** Dynamic ping number colour: <65 green, <120 yellow, <250 red, else dark red. */
    private static int hudPingNumberColor(int ping) {
        if (ping < 0) {
            return 0xFFFFFF55;      // pingNumberColor default -171
        }
        if (ping < 65) {
            return 0xFF55FF55;      // lowPingNumberColor -11141291
        }
        if (ping < 120) {
            return 0xFFFFFF55;     // mediumPingNumberColor -171
        }
        if (ping < 250) {
            return 0xFFFF5555;     // highPingNumberColor -43691
        }
        return 0xFFAA0000;         // extremePingNumberColor -5636096
    }

    /** Dynamic ping colour: green at 0 ms through red at 1000 ms. */
    private static int hudPingColor(int ping) {
        int p = ping < 0 ? 0 : (ping > 1000 ? 1000 : ping);
        float hue = (1.0f - p / 1000.0f) * 0.33f;
        return hsbToRgb(hue, 1.0f, 1.0f);
    }

    private static void hudPotionLines(avn fr, bew player) {
        hudPotionRowCount = 0;
        if (player == null) {
            return;
        }
        int mode = hudPotionModeOf(9);          // 0 NORMAL, 1 MINIMAL, 2 VANILLA
        // Lunar PotionEffects option names; the legacy slots stay the fallback.
        boolean blink = hudOptNamedBool(9, "potionBlink", OPT_SHOW_NAME, true);
        int blinkDuration = hudOptNamedInt(9, "blinkDuration", OPT_INTERVAL, 10);
        boolean formatted = hudOptNamedBool(9, "formattedDurations", OPT_NEWEST_FIRST, false);
        boolean uppercase = hudOptNamedBool(9, "uppercasePotionNames", OPT_COMBINE, false);
        boolean hideAmbient = hudOptNamedBool(9, "hideAmbientDuration", OPT_MAX_LINES, false);
        boolean showName = hudOptBool(9, OPT_SHOW_TITLE, true);
        boolean showDuration = hudOptBool(9, OPT_SHOW_LABEL, true);
        boolean showAmplifier = hudOptBool(9, OPT_SHOW_ICON, true);
        java.util.Collection<?> effects;
        try {
            effects = player.bl();
        } catch (Throwable t) {
            return;
        }
        if ((effects == null || effects.isEmpty())
                && hudEditorOpen) {
            // Lunar injects two dummy effects (speed 1200 s, strength 30 s) so the
            // element stays draggable in the editor. Never in the game HUD.
            hudPotionAddRow(0, 2, hudPotionIconIndex(1), false, 255);
            hudAddLine("Speed", hudElementTextColor[9]);
            hudAddLine("  " + hudDuration(1200), hudElementTextColor[9]);
            hudPotionAddRow(hudElementLineCount, 2, hudPotionIconIndex(5), false, 255);
            hudAddLine("Strength", hudElementTextColor[9]);
            hudAddLine("  " + hudDuration(30), hudElementTextColor[9]);
            return;
        }
        if (effects == null || effects.isEmpty()) {
            return;
        }
        // Potioneffects3#method8: the blink cycle is 20 ticks, 10 visible.
        int blinkPhase = (int) ((System.currentTimeMillis() / 50L) % 20L);
        java.util.Iterator<?> it = effects.iterator();
        int shown = 0;
        while (it.hasNext() && shown < HUD_MAX_POTION_LINES) {
            Object next = it.next();
            if (!(next instanceof pf)) {
                continue;
            }
            pf effect = (pf) next;
            String name = effect.g();
            if (name == null || name.isEmpty()) {
                name = "Effect";
            }
            if (uppercase) {
                name = name.toUpperCase(java.util.Locale.ROOT);
            }
            int amplifier = effect.c();
            int ticks = effect.b();
            boolean ambient = effect.e();
            if (hideAmbient && ambient && mode != 2) {
                continue;
            }
            boolean permanent = ticks < 0 || ticks > 72000;
            int seconds = permanent ? 0 : ticks / 20;
            boolean blinking = blink && !ambient && !permanent && blinkDuration > 0
                    && ticks <= blinkDuration * 20;
            String duration = hudPotionDuration(mode, permanent, seconds, formatted);
            String amp = showAmplifier ? hudPotionAmplifier(amplifier) : "";
            int lineStart = hudElementLineCount;
            if (mode == 1) {
                // Minimal: the icon grid with the duration under it. No icon path
                // exists in the helper, so the cell's text is the duration.
                hudAddLine(duration, hudElementTextColor[9]);
            } else if (mode == 2) {
                hudAddLine((showName ? name : "") + (showName && amp.length() > 0 ? " " : "")
                        + amp + (showDuration ? " " + duration : ""), hudElementTextColor[9]);
            } else {
                if (showName) {
                    hudAddLine(name + amp, hudElementTextColor[9]);
                }
                // Only the duration line blinks, and only while the icon alpha would.
                if (showDuration && !(blinking && blinkPhase > 10)) {
                    hudAddLine("  " + duration, hudElementTextColor[9]);
                }
            }
            // Potioneffects3#method4: the 24x24 row is the potion sheet, the status icon
            // is the vanilla inventory grid, and the icon fades with the blink cycle.
            hudPotionAddRow(lineStart, hudElementLineCount - lineStart,
                    hudPotionIconIndex(effect.a()), ambient,
                    blinking && blinkPhase > 10 ? 0 : 255);
            shown++;
        }
    }

    /** Records one drawn potion row (line span, status icon, ambient flag, icon alpha). */
    private static void hudPotionAddRow(int line, int lines, int icon, boolean ambient, int alpha) {
        if (hudPotionRowCount >= HUD_MAX_POTION_LINES) {
            return;
        }
        int row = hudPotionRowCount++;
        hudPotionRowLineStart[row] = line;
        hudPotionRowLineCount[row] = lines;
        hudPotionRowIcon[row] = icon;
        hudPotionRowAmbient[row] = ambient;
        hudPotionRowAlpha[row] = alpha;
    }

    /**
     * Vanilla status icon index for a potion id: {@code Potion.potionTypes[id].statusIconIndex}
     * ({@code pe.a} is the registry array, {@code pe#f()} the index getter).
     */
    private static int hudPotionIconIndex(int id) {
        try {
            pe[] types = pe.a;
            if (types != null && id >= 0 && id < types.length && types[id] != null) {
                return types[id].f();
            }
        } catch (Throwable ignored) {
            // No potion registry reachable: the icon falls back to the first cell.
        }
        return 0;
    }

    /**
     * Potion-effects rows, Lunar geometry: a 24x24 row background from the potion sheet
     * ((141,166) normal, (165,166) ambient), the 18x18 status icon from the vanilla
     * inventory sheet, and the text lines to the right.
     */
    private static void hudDrawPotionEffects(avn fr, ave mc, float x, float y, int w, int h) {
        hudElementLineCount = 0;
        hudPotionLines(fr, mc == null ? null : mc.h);
        if (hudPotionRowCount == 0) {
            return;
        }
        float iconScale = hudOptFloat(9, OPT_SCALE, 1.0f);
        iconScale = iconScale < 0.5f ? 0.5f : (iconScale > 1.5f ? 1.5f : iconScale);
        int lineH = fr.a;
        for (int row = 0; row < hudPotionRowCount; row++) {
            float ry = y + row * 27.0f;
            boolean ambient = hudPotionRowAmbient[row];
            if (!hudDrawSheet(HUD_TEX_POTIONS, x, ry, 24.0f, 24.0f,
                    ambient ? 165.0f : 141.0f, 166.0f, 24.0f, 24.0f, -1)) {
                hudRoundedRect(x, ry, 24.0f, 24.0f, HUD_CORNER_RADIUS,
                        ambient ? 0x8F2A1630 : 0x8F101018);
            }
            int alpha = hudPotionRowAlpha[row];
            if (alpha > 0 && hudBindGameTexture("textures/gui/container/inventory.png")) {
                hudFlushSolid();
                int index = hudPotionRowIcon[row];
                float size = 18.0f * iconScale;
                float inset = 12.0f - 9.0f * iconScale;
                int prev = hudTextureBinding();
                try {
                    hudTexQuad(x + inset, ry + inset, size, size,
                            index % 8 * 18, 198 + index / 8 * 18, 18.0f, 18.0f,
                            (alpha << 24) | 0xFFFFFF);
                } finally {
                    GL11.glBindTexture(GL11.GL_TEXTURE_2D, prev);
                }
            }
            int lines = hudPotionRowLineCount[row];
            float textY = ry + 12.0f - lines * (lineH + 1) / 2.0f + 1.0f;
            for (int l = 0; l < lines; l++) {
                int index = hudPotionRowLineStart[row] + l;
                String text = hudElementLines[index];
                if (text == null) {
                    continue;
                }
                hudDrawText(fr, text, x + 26.0f, textY + l * (lineH + 1),
                        hudElementLineColors[index], hudElementShadow[9], hudElementChroma[9],
                        hudElementChromaSpeed[9], hudElementChromaType[9], w, h);
            }
        }
    }

    /**
     * Potioneffects3#method6: VANILLA prints h / m / m:ss / s with the infinity sign for a
     * permanent effect; the other modes use Lunar's Xd Xh Xm Xs format or the short m:ss.
     */
    private static String hudPotionDuration(int mode, boolean permanent, int seconds, boolean formatted) {
        if (mode == 2) {
            if (permanent) {
                return "∞";
            }
            if (seconds >= 3600) {
                return seconds / 3600 + "h";
            }
            if (seconds >= 600) {
                return seconds / 60 + "m";
            }
            if (seconds >= 60) {
                return seconds / 60 + ":" + (seconds % 60 < 10 ? "0" : "") + seconds % 60;
            }
            return Integer.toString(seconds);
        }
        if (formatted) {
            return permanent ? "**:**" : hudLunarDuration(seconds * 1000L);
        }
        return hudDuration(seconds);
    }

    /** Potioneffects3#method7: amplifier numerals, II for amplifier 1, capped at X. */
    private static String hudPotionAmplifier(int amplifier) {
        switch (amplifier) {
            case 1: return " II";
            case 2: return " III";
            case 3: return " IV";
            case 4: return " V";
            case 5: return " VI";
            case 6: return " VII";
            case 7: return " VIII";
            case 8: return " IX";
            case 9: return " X";
            default: return amplifier > 9 ? " " + (amplifier + 1) : "";
        }
    }

    /**
     * Lunar {@code ThreadModuleDump11#formatDuration}: "Xd Xh Xm Xs", leading zero units
     * dropped, empty becomes "0s".
     */
    private static String hudLunarDuration(long millis) {
        if (millis < 0L) {
            return "now";
        }
        long days = millis / 86400000L;
        long hours = millis / 3600000L % 24L;
        long minutes = millis / 60000L % 60L;
        long seconds = millis / 1000L % 60L;
        StringBuilder sb = new StringBuilder(24);
        if (days > 0L) {
            sb.append(days).append("d ");
        }
        if (hours > 0L || sb.length() > 0) {
            sb.append(hours).append("h ");
        }
        if (minutes > 0L || sb.length() > 0) {
            sb.append(minutes).append("m ");
        }
        sb.append(seconds).append('s');
        return sb.toString().trim();
    }

    /** Lunar MomentumRounding#format: DecimalFormat patterns #, #.#, #.##, #.###. */
    private static String hudMomentumFormat(double value) {
        String id = hudOptString(16, OPT_FORMAT, "1Decimal");
        String pattern;
        if ("nearest".equalsIgnoreCase(id)) {
            pattern = "#";
        } else if ("2Decimal".equalsIgnoreCase(id)) {
            pattern = "#.##";
        } else if ("3Decimal".equalsIgnoreCase(id)) {
            pattern = "#.###";
        } else {
            pattern = "#.#";
        }
        java.text.DecimalFormat format = new java.text.DecimalFormat(pattern,
                java.text.DecimalFormatSymbols.getInstance(java.util.Locale.US));
        return format.format(value);
    }

    /** Pushes one momentum sample into the bounded averaging ring. */
    private static void hudVelocitySample(float speed) {
        hudVelSamples[hudVelHead] = speed;
        hudVelHead = (hudVelHead + 1) % HUD_VEL_SAMPLES;
        if (hudVelCount < HUD_VEL_SAMPLES) {
            hudVelCount++;
        }
    }

    /** Mean of the newest {@code window} momentum samples (clamped to the ring). */
    private static float hudVelocityAverage(int window) {
        if (hudVelCount <= 0) {
            return 0.0f;
        }
        int n = window < 1 ? 1 : (window > hudVelCount ? hudVelCount : window);
        float sum = 0.0f;
        for (int k = 0; k < n; k++) {
            int slot = (hudVelHead - 1 - k + HUD_VEL_SAMPLES * 2) % HUD_VEL_SAMPLES;
            sum += hudVelSamples[slot];
        }
        return sum / n;
    }

    /** Per-element potion renderer: NORMAL/MINIMAL/VANILLA, global mode as fallback. */
    private static int hudPotionModeOf(int i) {
        String type = hudOptString(i, OPT_TYPE, "NORMAL");
        if ("MINIMAL".equals(type)) {
            return 1;
        }
        if ("VANILLA".equals(type)) {
            return 2;
        }
        return hudPotionMode;
    }

    /** Roman numerals for potion amplifiers, capped at X. */
    private static String hudRoman(int value) {
        switch (value) {
            case 1: return "I";
            case 2: return "II";
            case 3: return "III";
            case 4: return "IV";
            case 5: return "V";
            case 6: return "VI";
            case 7: return "VII";
            case 8: return "VIII";
            case 9: return "IX";
            case 10: return "X";
            default: return Integer.toString(value);
        }
    }

    private static int hudPotionCount(bew player) {
        if (player == null) {
            return 0;
        }
        try {
            java.util.Collection<?> effects = player.bl();
            if (effects == null) {
                return 0;
            }
            int count = effects.size();
            return count < 0 ? 0 : Math.min(count, 32);
        } catch (Throwable t) {
            return 0;
        }
    }

    private static int hudPing(ave mc) {
        try {
            if (mc.u() == null || mc.h == null) {
                return -1;
            }
            bdc info = mc.u().a(mc.h.aK());
            return info == null ? -1 : info.c();
        } catch (Throwable t) {
            return -1;
        }
    }

    private static String hudServerAddress(ave mc) {
        try {
            bde data = mc.D();
            if (data == null || data.b == null || data.b.isEmpty()) {
                return "";
            }
            return hudShort(data.b);
        } catch (Throwable t) {
            return "";
        }
    }

    // ---- Game data reached by reflection (cached once, fail-soft) -----------------------

    /**
     * Resolves the private handles used for live game data. Every target was checked
     * against the real 1.8.9 jar with javap:
     *   bfr.o  private bga   RenderGlobal.viewFrustum
     *   bfk.n  private pk    EntityRenderer.pointedEntity
     * A miss leaves the documented fallback in place (chunk provider count, ave.i).
     */
    private static void hudResolveGameFields() {
        if (hudGameFieldsResolved) {
            return;
        }
        hudGameFieldsResolved = true;
        hudViewFrustumField = hudPrivateField(bfr.class, "o");
        hudPointedEntityField = hudPrivateField(bfk.class, "n");
    }

    /** EntityRenderer's pointed entity; ave.i carries the same value and is the fallback. */
    private static pk hudPointedEntity(ave mc) {
        if (mc == null) {
            return null;
        }
        hudResolveGameFields();
        Object value = hudFieldValue(hudPointedEntityField, mc.o);
        if (value instanceof pk) {
            return (pk) value;
        }
        return mc.i;
    }

    /**
     * Real client interaction reach in blocks from PlayerControllerMP: block reach
     * (4.5 survival, 5.0 creative) or 6.0 with extended reach. 3.0 is the vanilla melee
     * default only when the controller is unreachable.
     */
    private static double hudAttackRange(ave mc) {
        try {
            bda controller = mc == null ? null : mc.c;
            if (controller != null) {
                if (controller.i()) {
                    return 6.0;
                }
                float block = controller.d();
                if (block > 0.0f) {
                    return Math.min(block, 6.0);
                }
            }
        } catch (Throwable ignored) {
        }
        return 3.0;
    }

    /** Biome name from World.getBiomeGenForCoords (IBlockAccess.b) at the player. */
    private static String hudBiomeName(ave mc, bew player) {
        try {
            if (mc == null || mc.f == null || player == null) {
                return "";
            }
            cj pos = new cj((int) Math.floor(player.s), (int) Math.floor(player.t),
                    (int) Math.floor(player.u));
            ady biome = mc.f.b(pos);
            if (biome == null || biome.ah == null) {
                return "";
            }
            return hudShort(biome.ah);
        } catch (Throwable t) {
            return "";
        }
    }

    /**
     * One ping sample per second into a fixed ring; the median is an insertion sort over
     * at most HUD_PING_SAMPLES entries. A spike is the current ping more than twice the
     * median once HUD_PING_SPIKE_MIN_SAMPLES exist.
     */
    private static void hudUpdatePingSamples(ave mc, long now) {
        int ping = hudPing(mc);
        hudPingCurrent = ping;
        if (ping < 0) {
            hudPingSpike = false;
            return;
        }
        if (hudPingSampleCount > 0 && now >= hudPingSampleMillis
                && now - hudPingSampleMillis < 1000L) {
            // Keep evaluating against the existing window so a spike shows immediately.
            hudPingSpike = hudPingIsSpike(ping);
            return;
        }
        hudPingSamples[hudPingSampleHead % HUD_PING_SAMPLES] = ping;
        hudPingSampleHead++;
        if (hudPingSampleCount < HUD_PING_SAMPLES) {
            hudPingSampleCount++;
        }
        hudPingSampleMillis = now;
        hudPingMedian = hudPingComputeMedian();
        hudPingSpike = hudPingIsSpike(ping);
    }

    private static int hudPingComputeMedian() {
        int n = hudPingSampleCount;
        if (n <= 0) {
            return -1;
        }
        for (int k = 0; k < n; k++) {
            hudPingScratch[k] = hudPingSamples[
                    (hudPingSampleHead - 1 - k + HUD_PING_SAMPLES * 2) % HUD_PING_SAMPLES];
        }
        for (int a = 1; a < n; a++) {
            int value = hudPingScratch[a];
            int b = a - 1;
            while (b >= 0 && hudPingScratch[b] > value) {
                hudPingScratch[b + 1] = hudPingScratch[b];
                b--;
            }
            hudPingScratch[b + 1] = value;
        }
        return hudPingScratch[n / 2];
    }

    private static boolean hudPingIsSpike(int ping) {
        return hudPingSampleCount >= HUD_PING_SPIKE_MIN_SAMPLES
                && hudPingMedian > 0 && ping > hudPingMedian * 2;
    }

    /** True while the newest ping is more than twice the median of the sample window. */
    public static boolean isPingSpike() {
        return hudPingSpike;
    }

    /** Median ping of the sample window, or -1 before any sample exists. */
    public static int getPingMedian() {
        return hudPingMedian;
    }

    /** Latest sampled ping in ms, or -1 when unknown. */
    public static int getPingValue() {
        return hudPingCurrent;
    }

    /** ServerData's favicon string (field k through func_147409_e), or "" when none. */
    private static String hudServerIconString(ave mc) {
        try {
            bde data = mc == null ? null : mc.D();
            if (data == null) {
                return "";
            }
            String icon = data.c();
            return icon == null ? "" : icon;
        } catch (Throwable t) {
            return "";
        }
    }

    /** Server-address body: optional favicon, then the address text. */
    private static void hudDrawServerAddress(avn fr, ave mc, float x, float y, int w, int h) {
        hudLoadLines(13);
        float textX = x + 4.0f;
        if (hudOptBool(13, OPT_SHOW_ICON, true)) {
            String icon = hudServerIconString(mc);
            if (!icon.isEmpty() && hudDrawServerIcon(icon, x + 2.0f,
                    y + (h - 10.0f) / 2.0f, 10.0f)) {
                textX += 12.0f;
            }
        }
        float textY = y + h / 1.88f - fr.a / 2.0f + 0.5f;
        int textW = hudElementLineCount > 0 && hudElementLines[0] != null
                ? hudWidth(fr, hudElementLines[0]) : 0;
        if (hudElementAlign[13] == HUD_ALIGN_CENTER) {
            textX = x + w / 2.0f - textW / 2.0f;
        } else if (hudElementAlign[13] == HUD_ALIGN_RIGHT) {
            textX = x + w - 4.0f - textW;
        }
        for (int l = 0; l < hudElementLineCount; l++) {
            if (hudElementLines[l] == null) {
                continue;
            }
            hudDrawText(fr, hudElementLines[l], textX, textY, hudElementLineColors[l],
                    hudElementShadow[13], hudElementChroma[13], hudElementChromaSpeed[13],
                    hudElementChromaType[13], w, h);
        }
    }

    private static boolean hudDrawServerIcon(String icon, float x, float y, float size) {
        int texture = hudServerIconTexture(icon);
        if (texture == 0 || hudServerIconW <= 0 || hudServerIconH <= 0) {
            return false;
        }
        hudFlushSolid();
        int prev = hudTextureBinding();
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, texture);
        try {
            hudTexQuad(x, y, size, size, 0.0f, 0.0f, hudServerIconW, hudServerIconH,
                    hudServerIconW, hudServerIconH, -1);
        } finally {
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, prev);
        }
        return true;
    }

    /**
     * Uploads the favicon once per distinct icon string. Dimensions are checked with an
     * ImageReader before the raster is allocated (a small PNG can claim a huge bitmap),
     * and anything over HUD_SERVER_ICON_MAX is refused. 0 means no texture.
     */
    private static int hudServerIconTexture(String icon) {
        if (icon == null || icon.isEmpty() || icon.length() > HUD_SERVER_ICON_MAX_CHARS) {
            return 0;
        }
        if (icon.equals(hudServerIconSource)) {
            return hudServerIconGlId;
        }
        hudServerIconSource = icon;
        if (hudServerIconGlId != 0) {
            try {
                GL11.glDeleteTextures(hudServerIconGlId);
            } catch (Throwable ignored) {
            }
            hudServerIconGlId = 0;
        }
        hudServerIconW = 0;
        hudServerIconH = 0;
        try {
            int comma = icon.indexOf(',');
            String payload = comma >= 0 ? icon.substring(comma + 1) : icon;
            byte[] png = java.util.Base64.getMimeDecoder().decode(payload);
            javax.imageio.stream.ImageInputStream stream =
                    javax.imageio.ImageIO.createImageInputStream(
                            new java.io.ByteArrayInputStream(png));
            if (stream == null) {
                return 0;
            }
            java.awt.image.BufferedImage image;
            javax.imageio.ImageReader reader = null;
            try {
                java.util.Iterator<javax.imageio.ImageReader> readers =
                        javax.imageio.ImageIO.getImageReaders(stream);
                if (!readers.hasNext()) {
                    return 0;
                }
                reader = readers.next();
                reader.setInput(stream, true, true);
                int width = reader.getWidth(0);
                int height = reader.getHeight(0);
                if (width <= 0 || height <= 0
                        || width > HUD_SERVER_ICON_MAX || height > HUD_SERVER_ICON_MAX) {
                    return 0;
                }
                image = reader.read(0);
            } finally {
                if (reader != null) {
                    reader.dispose();
                }
                stream.close();
            }
            if (image == null) {
                return 0;
            }
            int texW = image.getWidth();
            int texH = image.getHeight();
            if (texW <= 0 || texH <= 0
                    || texW > HUD_SERVER_ICON_MAX || texH > HUD_SERVER_ICON_MAX) {
                return 0;
            }
            int[] pixels = new int[texW * texH];
            image.getRGB(0, 0, texW, texH, pixels, 0, texW);
            // GL wants RGBA bytes; ARGB ints little-endian would land as BGRA.
            java.nio.ByteBuffer data = java.nio.ByteBuffer.allocateDirect(pixels.length * 4);
            for (int p = 0; p < pixels.length; p++) {
                int argb = pixels[p];
                data.put((byte) ((argb >> 16) & 0xFF));
                data.put((byte) ((argb >> 8) & 0xFF));
                data.put((byte) (argb & 0xFF));
                data.put((byte) ((argb >>> 24) & 0xFF));
            }
            data.flip();
            int prev = hudTextureBinding();
            int id = GL11.glGenTextures();
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
            try {
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER,
                        GL11.GL_NEAREST);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER,
                        GL11.GL_NEAREST);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S,
                        GL11.GL_CLAMP);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T,
                        GL11.GL_CLAMP);
                GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, texW, texH, 0,
                        GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, data);
            } finally {
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, prev);
            }
            hudServerIconGlId = id;
            hudServerIconW = texW;
            hudServerIconH = texH;
            return id;
        } catch (Throwable t) {
            return 0;
        }
    }

    /** Protection child: named option, Lunar default off, forced on in the HUD editor. */
    private static boolean hudProtectionEnabled() {
        return hudEditorOpen || hudOptNamedBool(8, "protection", OPT_MAX_LINES, false);
    }

    /** "Prot: &lt;epf&gt;"; showArmorToughness has no 1.8.9 attribute source (added in 1.9). */
    private static String hudProtectionText(bew player) {
        int epf = hudProtectionEpf(player);
        return epf <= 0 ? "" : "Prot: " + epf;
    }

    /**
     * Vanilla 1.8.9 protection EPF: per piece, floor((6 + level*level) / 3 * factor),
     * factor 0.75 protection / 1.25 fire / 2.5 feather falling / 1.5 blast or projectile
     * (EnchantmentProtection.calcModifierDamage), capped at 25 like the damage pipeline.
     */
    private static int hudProtectionEpf(bew player) {
        if (player == null || player.bi == null || player.bi.b == null) {
            return 0;
        }
        int epf = 0;
        for (int slot = 0; slot < player.bi.b.length && slot < 4; slot++) {
            zx stack = player.bi.b[slot];
            if (stack == null) {
                continue;
            }
            java.util.Map<Integer, Integer> enchantments;
            try {
                enchantments = ack.a(stack);
            } catch (Throwable t) {
                continue;
            }
            if (enchantments == null) {
                continue;
            }
            epf += hudProtectionEnchant(enchantments, 0, 0.75f);
            epf += hudProtectionEnchant(enchantments, 1, 1.25f);
            epf += hudProtectionEnchant(enchantments, 2, 2.5f);
            epf += hudProtectionEnchant(enchantments, 3, 1.5f);
            epf += hudProtectionEnchant(enchantments, 4, 1.5f);
        }
        return epf > 25 ? 25 : epf;
    }

    private static int hudProtectionEnchant(java.util.Map<Integer, Integer> enchantments,
            int id, float factor) {
        Integer level = enchantments.get(Integer.valueOf(id));
        if (level == null || level.intValue() <= 0) {
            return 0;
        }
        int l = level.intValue();
        return (int) ((6.0f + l * l) / 3.0f * factor);
    }

    /**
     * Mirrors OjbsScreen's private HUD-editor session flag into hudEditorOpen. The screen
     * class ships in the same helper set, so only the field is reflected; a miss leaves
     * the flag exactly where the agent set it.
     */
    private static void hudSyncEditorFlag(ave mc) {
        boolean open = false;
        try {
            if (mc != null && mc.m instanceof OjbsScreen) {
                if (!hudEditorFieldResolved) {
                    hudEditorFieldResolved = true;
                    hudEditorModeField = hudPrivateField(OjbsScreen.class, "hudEditMode");
                }
                if (hudEditorModeField != null) {
                    open = hudEditorModeField.getBoolean(mc.m);
                }
            }
        } catch (Throwable ignored) {
            hudEditorModeField = null;
        }
        if (open != hudEditorOpen) {
            setHudEditorOpen(open);
        }
    }

    /**
     * Reach display: the distance of the last landed attack, DecimalFormat("#.##") plus
     * " blocks" (SharedTranslations.field3). The value expires 80 ticks (4 s) after the
     * hit. Returns null when hideZero is on and there is nothing to show.
     */
    private static String hudReachText(ave mc, bew player) {
        boolean hideZero = hudOptBool(17, OPT_SHOW_NAME, false);
        boolean reverse = hudOptBool(17, OPT_NEWEST_FIRST, false);
        long discard = hudOptInt(17, OPT_INTERVAL, 4000);
        double distance = 0.0;
        if (player != null && hudHasAttack) {
            long age = System.currentTimeMillis() - hudLastAttackMillis;
            if (age >= 0L && age <= discard) {
                distance = hudLastAttackDistance;
            }
        }
        if (distance <= 0.0 && hideZero) {
            return null;
        }
        String value = hudReachFormat(distance) + " blocks";
        return reverse ? "Reach: " + value : value;
    }

    /** DecimalFormat("#.##") for the reach value: at most two places, no trailing zeros. */
    private static String hudReachFormat(double value) {
        String text = hudFixed(value);
        if (text.indexOf('.') >= 0) {
            while (text.endsWith("0")) {
                text = text.substring(0, text.length() - 1);
            }
            if (text.endsWith(".")) {
                text = text.substring(0, text.length() - 1);
            }
        }
        return text;
    }

    private static void hudStaffLines(ave mc) {
        hudAddLine("Staff List", 0xFFFFD24A);
        int shown = 0;
        int team = getTeamMemberCount();
        for (int i = 0; i < team && shown < HUD_MAX_STAFF_LINES; i++) {
            String name = getTeamMember(i);
            if (name == null) {
                continue;
            }
            hudAddLine(" " + name, hudElementTextColor[19]);
            shown++;
        }
        if (shown == 0 && mc.f != null && mc.f.f != null) {
            java.util.List<pk> players = mc.f.f;
            for (int i = 0; i < players.size() && shown < HUD_MAX_STAFF_LINES; i++) {
                pk other = players.get(i);
                if (other == null) {
                    continue;
                }
                String name = hudShort(other.e_());
                if (name.isEmpty()) {
                    continue;
                }
                hudAddLine(" " + name, hudElementTextColor[19]);
                shown++;
            }
        }
        if (shown == 0) {
            hudAddLine(" --", hudElementTextColor[19]);
        }
    }

    private static void hudMeasureScoreboard(avn fr, ave mc) {
        hudScoreboardTitle = null;
        hudScoreboardRowCount = 0;
        if (mc.f != null) {
            auo board = mc.f.Z();
            if (board != null) {
                auk objective = board.a(1);
                if (objective != null) {
                    String title = objective.d();
                    if (title == null || title.isEmpty()) {
                        title = objective.b();
                    }
                    hudScoreboardTitle = title != null && title.length() > 64
                            ? title.substring(0, 64) : title;
                    java.util.Collection<?> scores = board.i(objective);
                    if (scores != null) {
                        java.util.Iterator<?> it = scores.iterator();
                        while (it.hasNext() && hudScoreboardRowCount < HUD_MAX_SCOREBOARD_ROWS) {
                            Object next = it.next();
                            if (!(next instanceof aum)) {
                                continue;
                            }
                            aum score = (aum) next;
                            String name = score.e();
                            if (name == null || name.startsWith("#")) {
                                continue;
                            }
                            if (name.length() > 64) {
                                name = name.substring(0, 64);
                            }
                            hudScoreboardNames[hudScoreboardRowCount] = name;
                            hudScoreboardScores[hudScoreboardRowCount] = score.c();
                            hudScoreboardRowCount++;
                        }
                    }
                }
            }
        }
        int rows = hudScoreboardRowCount;
        if (!hudOptBool(18, OPT_SHOW_LABEL, true)) {
            hudElementVisible = false;
            return;
        }
        if (hudScoreboardTitle == null && rows == 0) {
            if (hudOptBool(18, OPT_SHOW_NAME, false)) {
                // Lunar's synthetic objective keeps the element visible when the server
                // has no sidebar; off by default so the game HUD stays honest.
                hudScoreboardTitle = "Lunar Client";
            } else {
                hudElementVisible = false;
                return;
            }
        }
        int widest = hudScoreboardTitle == null ? 0 : hudWidth(fr, hudScoreboardTitle);
        for (int i = 0; i < rows; i++) {
            int lineWidth = hudWidth(fr, hudScoreboardNames[i]) + hudWidth(fr, ": ")
                    + hudWidth(fr, Integer.toString(hudScoreboardScores[i]));
            if (lineWidth > widest) {
                widest = lineWidth;
            }
        }
        hudElementContentWidth = widest + 4;
        hudElementContentHeight = rows * fr.a + 10;
    }

    // ---- Lunar parity elements: shared reads (research/82) ------------------------------
    // Every read is bounded and guarded. A missing field or a broken game object hides one
    // element; it never takes the HUD down.

    private static String hudSafe(String text) {
        return text == null ? "" : text;
    }

    /** Current health via EntityLivingBase's health field, or -1 when it cannot be read. */
    private static float hudHealth(pr living) {
        if (living == null) {
            return -1.0f;
        }
        if (!hudHealthFieldResolved) {
            hudHealthFieldResolved = true;
            hudHealthField = hudPrivateField(pr.class, "aX");
        }
        Object value = hudFieldValue(hudHealthField, living);
        return value instanceof Float ? ((Float) value).floatValue() : -1.0f;
    }

    private static float hudMaxHealth(pr living) {
        if (living == null) {
            return 20.0f;
        }
        try {
            // EntityLivingBase#getMaxHealth: the MAX_HEALTH attribute value.
            float max = living.bn();
            return max > 0.0f ? max : 20.0f;
        } catch (Throwable t) {
            return 20.0f;
        }
    }

    private static java.lang.reflect.Field hudPrivateField(Class<?> owner, String name) {
        try {
            java.lang.reflect.Field field = owner.getDeclaredField(name);
            field.setAccessible(true);
            return field;
        } catch (Throwable t) {
            return null;
        }
    }

    private static Object hudFieldValue(java.lang.reflect.Field field, Object target) {
        if (field == null || target == null) {
            return null;
        }
        try {
            return field.get(target);
        } catch (Throwable t) {
            return null;
        }
    }

    /** Resolves the private GuiIngame / boss overlay / tab overlay handles once. */
    private static void hudResolveOverlayFields() {
        if (hudOverlayFieldsResolved) {
            return;
        }
        hudOverlayFieldsResolved = true;
        hudActionField = hudPrivateField(avo.class, "o");
        hudActionTimeField = hudPrivateField(avo.class, "p");
        hudActionVisibleField = hudPrivateField(avo.class, "q");
        hudTitleField = hudPrivateField(avo.class, "x");
        hudSubtitleField = hudPrivateField(avo.class, "y");
        hudTitleTimeField = hudPrivateField(avo.class, "w");
        hudTitleColorField = hudPrivateField(avo.class, "C");
        hudSubtitleColorField = hudPrivateField(avo.class, "D");
        hudBossField = hudPrivateField(awm.class, "i");
        hudTabHeaderField = hudPrivateField(awh.class, "h");
        hudTabFooterField = hudPrivateField(awh.class, "i");
    }

    private static String hudActionText() {
        hudResolveOverlayFields();
        ave mc = ave.A();
        avo hud = mc == null ? null : mc.q;
        if (hud == null) {
            return null;
        }
        Object text = hudFieldValue(hudActionField, hud);
        Object left = hudFieldValue(hudActionTimeField, hud);
        Object visible = hudFieldValue(hudActionVisibleField, hud);
        if (!(text instanceof String)) {
            return null;
        }
        if (left instanceof Integer && ((Integer) left).intValue() <= 0) {
            return null;
        }
        if (visible instanceof Boolean && !((Boolean) visible).booleanValue()) {
            return null;
        }
        String value = ((String) text).trim();
        return value.isEmpty() ? null : truncate(value, 64);
    }

    private static void hudTitleLines() {
        hudResolveOverlayFields();
        ave mc = ave.A();
        avo hud = mc == null ? null : mc.q;
        String title = null;
        String subtitle = null;
        int titleColor = -1;
        int subtitleColor = -1;
        int remaining = 0;
        if (hud != null) {
            Object t = hudFieldValue(hudTitleField, hud);
            Object st = hudFieldValue(hudSubtitleField, hud);
            Object left = hudFieldValue(hudTitleTimeField, hud);
            Object tc = hudFieldValue(hudTitleColorField, hud);
            Object sc = hudFieldValue(hudSubtitleColorField, hud);
            if (t instanceof String) {
                title = (String) t;
            }
            if (st instanceof String) {
                subtitle = (String) st;
            }
            if (tc instanceof Integer) {
                titleColor = ((Integer) tc).intValue();
            }
            if (sc instanceof Integer) {
                subtitleColor = ((Integer) sc).intValue();
            }
            if (left instanceof Integer) {
                remaining = ((Integer) left).intValue();
            }
        }
        if (remaining <= 0 && (title == null || title.isEmpty())
                && (subtitle == null || subtitle.isEmpty())) {
            // Apollo fallback: the server-pushed title is independent of the vanilla path.
            String apollo = titleText;
            long end = titleEndMillis;
            if (apollo != null && !apollo.isEmpty() && end - System.currentTimeMillis() > 0L) {
                int nl = apollo.indexOf('\n');
                title = nl < 0 ? apollo : apollo.substring(0, nl);
                subtitle = nl < 0 ? null : apollo.substring(nl + 1);
                titleColor = -1;
                subtitleColor = 0xFFD0D6E0;
            }
        }
        boolean showTitle = hudOptBool(36, OPT_SHOW_TITLE, true);
        boolean showSubtitle = hudOptBool(36, OPT_SHOW_NAME, true);
        // Titles is the one element that opts out of the editor's show-everything rule.
        if (hudEditorOpen && !hudOptBool(36, OPT_COMBINE, true)) {
            return;
        }
        if (showTitle && title != null && !title.isEmpty()) {
            hudAddLine(hudShort(title), titleColor);
        }
        if (showSubtitle && subtitle != null && !subtitle.isEmpty()) {
            hudAddLine(hudShort(subtitle), subtitleColor);
        }
    }

    private static String hudBossName() {
        hudResolveOverlayFields();
        ave mc = ave.A();
        avo hud = mc == null ? null : mc.q;
        if (hud == null) {
            return null;
        }
        try {
            Object overlay = hud.g();
            Object info = hudFieldValue(hudBossField, overlay);
            if (info instanceof baf) {
                bag entry = ((baf) info).c();
                if (entry != null) {
                    eu name = entry.b();
                    if (name != null) {
                        String text = name.c();
                        if (text != null && !text.trim().isEmpty()) {
                            return truncate(text.trim(), 64);
                        }
                    }
                }
            }
        } catch (Throwable ignored) {
            // No boss bar in this frame.
        }
        return null;
    }

    /** Boss bar fill: the named living entity's health, else a full bar. */
    private static float hudBossFraction(String name) {
        if (name == null) {
            return 1.0f;
        }
        ave mc = ave.A();
        if (mc == null || mc.f == null || mc.f.f == null) {
            return 1.0f;
        }
        java.util.List<pk> entities = mc.f.f;
        int limit = Math.min(entities.size(), 256);
        for (int i = 0; i < limit; i++) {
            pk entity = entities.get(i);
            if (!(entity instanceof pr)) {
                continue;
            }
            pr living = (pr) entity;
            String entityName = hudStripFormatting(living.e_());
            if (entityName == null || !entityName.equalsIgnoreCase(name)) {
                continue;
            }
            float hp = hudHealth(living);
            float max = hudMaxHealth(living);
            if (hp >= 0.0f && max > 0.0f) {
                float fraction = hp / max;
                return fraction < 0.0f ? 0.0f : (fraction > 1.0f ? 1.0f : fraction);
            }
        }
        return 1.0f;
    }

    private static void hudMeasureBossbar() {
        // Lunar Bossbar.Data: 182 wide, one 16 px row per entry.
        hudElementContentWidth = 182;
        hudElementContentHeight = 16;
    }

    // ---- Team view ---------------------------------------------------------------------

    /** Team marker count from OjbsWorld; 0 when the world renderer is not loaded. */
    private static int hudTeamMarkerCount() {
        try {
            int count = OjbsWorld.getTeamMarkerCount();
            return count < 0 ? 0 : (count > TEAM_VIEW_MAX ? TEAM_VIEW_MAX : count);
        } catch (Throwable ignored) {
            return 0;
        }
    }

    /** One marker row from OjbsWorld, or null. */
    private static String[] hudTeamMarker(int index) {
        try {
            return OjbsWorld.getTeamMarker(index);
        } catch (Throwable ignored) {
            return null;
        }
    }

    /**
     * Reads the marker store into the bounded row arrays. Runs once per layout pass; the
     * draw pass only reads what this produced. Never throws: a broken marker row is
     * skipped, a missing world renderer leaves the element empty.
     */
    private static void hudTeamPrepare(ave mc) {
        teamViewCount = 0;
        teamViewLocalKnown = false;
        teamViewPlayerDimension = TEAM_VIEW_DIM_UNKNOWN;
        teamViewYaw = 0.0f;
        teamViewShowHealth = hudOptBool(39, OPT_TEAM_SHOW_HEALTH, true);
        bew self = mc == null ? null : mc.h;
        if (self != null) {
            teamViewLocalX = self.s;
            teamViewLocalY = self.t;
            teamViewLocalZ = self.u;
            teamViewYaw = self.y;
            teamViewLocalKnown = true;
        }
        if (mc != null && mc.f != null && mc.f.t != null) {
            // Same read as OjbsWorld.currentDimension: World -> WorldProvider#q().
            try {
                teamViewPlayerDimension = mc.f.t.q();
            } catch (Throwable ignored) {
                teamViewPlayerDimension = TEAM_VIEW_DIM_UNKNOWN;
            }
        }
        int markers = hudTeamMarkerCount();
        boolean showDistance = hudOptBool(39, OPT_TEAM_SHOW_DISTANCE, true);
        boolean showDimension = hudOptBool(39, OPT_TEAM_SHOW_DIMENSION, true);
        for (int m = 0; m < markers && teamViewCount < TEAM_VIEW_MAX; m++) {
            String[] row = hudTeamMarker(m);
            if (row == null || row.length < 9) {
                continue;
            }
            float x = hudParseFloat(row[2], Float.NaN);
            float y = hudParseFloat(row[3], Float.NaN);
            float z = hudParseFloat(row[4], Float.NaN);
            if (Float.isNaN(x) || Float.isNaN(y) || Float.isNaN(z)) {
                continue;
            }
            int dimension = hudParseInt(row[8], TEAM_VIEW_DIM_ANY);
            boolean mismatch = dimension != TEAM_VIEW_DIM_ANY
                    && dimension != TEAM_VIEW_DIM_UNKNOWN
                    && teamViewPlayerDimension != TEAM_VIEW_DIM_UNKNOWN
                    && dimension != teamViewPlayerDimension;
            float distance = -1.0f;
            float bearing = 0.0f;
            boolean hasBearing = false;
            if (!mismatch && teamViewLocalKnown) {
                double dx = x - teamViewLocalX;
                double dy = y - teamViewLocalY;
                double dz = z - teamViewLocalZ;
                distance = (float) Math.sqrt(dx * dx + dy * dy + dz * dz);
                if (Float.isNaN(distance) || Float.isInfinite(distance)) {
                    distance = -1.0f;
                }
                double horizontal = Math.sqrt(dx * dx + dz * dz);
                if (horizontal > 1.0E-4) {
                    bearing = hudTeamWrapDegrees(
                            hudTeamAbsoluteBearing(dx, dz) - teamViewYaw);
                    hasBearing = true;
                }
            }
            float maxHealth = hudParseFloat(row[6], 20.0f);
            if (!(maxHealth > 0.0f) || maxHealth > 100000.0f) {
                maxHealth = 20.0f;
            }
            float healthValue = hudParseFloat(row[5], maxHealth);
            if (!(healthValue >= 0.0f)) {
                healthValue = 0.0f;
            } else if (healthValue > maxHealth) {
                healthValue = maxHealth;
            }
            float fraction = healthValue / maxHealth;
            if (fraction < 0.0f) {
                fraction = 0.0f;
            } else if (fraction > 1.0f) {
                fraction = 1.0f;
            }
            int color = hudParseColor(row[7], 0xFFFFFFFF);
            if (color == 0) {
                color = hudTeamHealthColor(fraction);
            } else if ((color >>> 24) == 0) {
                color |= 0xFF000000;
            }
            String name = hudTeamName(row);
            TEAM_VIEW_SCRATCH.setLength(0);
            TEAM_VIEW_SCRATCH.append(name);
            if (showDistance && distance >= 0.0f) {
                TEAM_VIEW_SCRATCH.append(' ').append(Math.round(distance)).append('m');
            }
            if (showDimension && mismatch) {
                TEAM_VIEW_SCRATCH.append(" [").append(hudTeamDimensionTag(dimension))
                        .append(']');
            }
            teamViewNames[teamViewCount] = name;
            teamViewLabels[teamViewCount] = TEAM_VIEW_SCRATCH.toString();
            teamViewColors[teamViewCount] = color;
            teamViewDistances[teamViewCount] = distance;
            teamViewHealth[teamViewCount] = fraction;
            teamViewBearings[teamViewCount] = bearing;
            teamViewHasBearing[teamViewCount] = hasBearing;
            teamViewCount++;
        }
        hudTeamSort();
    }

    /** Display name: marker name, then uuid, then a literal; stripped and capped. */
    private static String hudTeamName(String[] row) {
        String name = hudStripFormatting(row[1]).trim();
        if (name.isEmpty()) {
            name = hudStripFormatting(row[0]).trim();
        }
        if (name.isEmpty()) {
            name = "teammate";
        }
        return name.length() > 24 ? name.substring(0, 21) + "..." : name;
    }

    /** Same names as OjbsWorld's in-world tag, so HUD and world read alike. */
    private static String hudTeamDimensionTag(int dimension) {
        if (dimension == -1) {
            return "NETHER";
        }
        if (dimension == 0) {
            return "OVERWORLD";
        }
        if (dimension == 1) {
            return "END";
        }
        return "DIM " + dimension;
    }

    /** Green above 50%, yellow above 25%, red below (the health bar thresholds). */
    private static int hudTeamHealthColor(float fraction) {
        if (fraction > 0.5f) {
            return 0xFF55FF55;
        }
        if (fraction > 0.25f) {
            return 0xFFFFFF55;
        }
        return 0xFFFF5555;
    }

    /** Compass bearing of a direction in degrees, 0 = +Z, Minecraft convention. */
    private static float hudTeamAbsoluteBearing(double dx, double dz) {
        return hudTeamNormalize360((float) Math.toDegrees(Math.atan2(-dx, dz)));
    }

    /** Wraps to (-180, 180]; non-finite input wraps to 0 (matches ojbs-core). */
    private static float hudTeamWrapDegrees(float degrees) {
        if (Float.isNaN(degrees) || Float.isInfinite(degrees)) {
            return 0.0f;
        }
        float wrapped = degrees % 360.0f;
        if (wrapped > 180.0f) {
            wrapped -= 360.0f;
        } else if (wrapped <= -180.0f) {
            wrapped += 360.0f;
        }
        return wrapped;
    }

    /** Wraps to [0, 360); non-finite input wraps to 0. */
    private static float hudTeamNormalize360(float degrees) {
        if (Float.isNaN(degrees) || Float.isInfinite(degrees)) {
            return 0.0f;
        }
        float wrapped = degrees % 360.0f;
        return wrapped < 0.0f ? wrapped + 360.0f : wrapped;
    }

    private static int hudTeamSortMode() {
        String value = hudOptString(39, OPT_TEAM_SORT, "distance").trim();
        if ("name".equalsIgnoreCase(value)) {
            return TEAM_VIEW_SORT_NAME;
        }
        if ("health".equalsIgnoreCase(value)) {
            return TEAM_VIEW_SORT_HEALTH;
        }
        return TEAM_VIEW_SORT_DISTANCE;
    }

    /** Insertion sort over the index order; bounded by TEAM_VIEW_MAX, no allocation. */
    private static void hudTeamSort() {
        int sort = hudTeamSortMode();
        for (int i = 0; i < teamViewCount; i++) {
            teamViewOrder[i] = i;
        }
        for (int i = 1; i < teamViewCount; i++) {
            int key = teamViewOrder[i];
            int j = i - 1;
            while (j >= 0 && hudTeamCompare(teamViewOrder[j], key, sort) > 0) {
                teamViewOrder[j + 1] = teamViewOrder[j];
                j--;
            }
            teamViewOrder[j + 1] = key;
        }
    }

    /** Distance ties break by name; a row without a distance sorts after one with. */
    private static int hudTeamCompare(int a, int b, int sort) {
        if (sort == TEAM_VIEW_SORT_NAME) {
            int byName = teamViewNames[a].compareToIgnoreCase(teamViewNames[b]);
            if (byName != 0) {
                return byName;
            }
        } else if (sort == TEAM_VIEW_SORT_HEALTH) {
            float healthA = teamViewHealth[a] < 0.0f ? 2.0f : teamViewHealth[a];
            float healthB = teamViewHealth[b] < 0.0f ? 2.0f : teamViewHealth[b];
            int byHealth = Float.compare(healthA, healthB);
            if (byHealth != 0) {
                return byHealth;
            }
        }
        boolean hasDistanceA = teamViewDistances[a] >= 0.0f;
        boolean hasDistanceB = teamViewDistances[b] >= 0.0f;
        if (hasDistanceA != hasDistanceB) {
            return hasDistanceA ? -1 : 1;
        }
        if (hasDistanceA) {
            int byDistance = Float.compare(teamViewDistances[a], teamViewDistances[b]);
            if (byDistance != 0) {
                return byDistance;
            }
        }
        return teamViewNames[a].compareToIgnoreCase(teamViewNames[b]);
    }

    private static int hudTeamMaxEntries() {
        int max = hudOptInt(39, OPT_MAX_ENTRIES, 12);
        return max < 1 ? 1 : (max > TEAM_VIEW_MAX ? TEAM_VIEW_MAX : max);
    }

    private static boolean hudTeamRowHasBar(int row) {
        return teamViewShowHealth && teamViewHealth[row] >= 0.0f;
    }

    private static int hudTeamRowHeight(avn fr, int row) {
        int fontHeight = fr == null ? 9 : fr.a;
        return fontHeight + (hudTeamRowHasBar(row) ? 3 : 1);
    }

    /** Content size for the sorted list: widest label, one row plus optional bar per entry. */
    private static void hudMeasureTeamView(avn fr) {
        int rows = Math.min(teamViewCount, hudTeamMaxEntries());
        if (rows <= 0) {
            hudElementContentWidth = 0;
            hudElementContentHeight = 0;
            hudElementVisible = false;
            return;
        }
        int width = 0;
        int height = 0;
        for (int r = 0; r < rows; r++) {
            int i = teamViewOrder[r];
            int labelWidth = hudWidth(fr, teamViewLabels[i]);
            if (labelWidth > width) {
                width = labelWidth;
            }
            height += hudTeamRowHeight(fr, i);
        }
        hudElementContentWidth = Math.max(width, 60);
        hudElementContentHeight = height;
    }

    /** One row per teammate: coloured name (distance, dimension), health bar under it. */
    private static void hudDrawTeamView(avn fr, ave mc, float x, float y, int w, int h) {
        if (fr == null) {
            return;
        }
        int fontHeight = fr.a;
        int inset = hudElementBackground[39] ? 4 : 0;
        int rows = Math.min(teamViewCount, hudTeamMaxEntries());
        float rowY = y + inset;
        boolean shadow = hudElementShadow[39];
        for (int r = 0; r < rows; r++) {
            int i = teamViewOrder[r];
            String label = teamViewLabels[i];
            if (label != null) {
                float textX = x + inset;
                int labelW = hudWidth(fr, label);
                if (hudElementAlign[39] == HUD_ALIGN_CENTER) {
                    textX = x + (w - labelW) / 2.0f;
                } else if (hudElementAlign[39] == HUD_ALIGN_RIGHT) {
                    textX = x + w - inset - labelW;
                }
                hudDrawText(fr, label, textX, rowY, teamViewColors[i], shadow, false, 40,
                        HUD_CHROMA_WAVE, w, h);
            }
            if (hudTeamRowHasBar(i)) {
                float fraction = teamViewHealth[i];
                if (fraction < 0.0f) {
                    fraction = 0.0f;
                } else if (fraction > 1.0f) {
                    fraction = 1.0f;
                }
                float barW = w - inset * 2.0f;
                if (barW > 0.0f) {
                    hudRoundedRect(x + inset, rowY + fontHeight, barW, 2.0f, 0.0f, 0xA0000000);
                    if (fraction > 0.0f) {
                        hudRoundedRect(x + inset, rowY + fontHeight, barW * fraction, 2.0f,
                                0.0f, hudTeamHealthColor(fraction));
                    }
                }
            }
            rowY += hudTeamRowHeight(fr, i);
        }
    }

    /** True when the edge pass has something to draw (also forces a full HUD repaint). */
    private static boolean hudTeamEdgesVisible() {
        return hudElementEnabled[39] && hudOptBool(39, OPT_TEAM_SHOW_EDGES, true)
                && hudTeamMarkerCount() > 0;
    }

    /**
     * Screen-border arrows for teammates outside the forward view. Without the camera FOV
     * the honest test is the forward half-plane: |relative bearing| >= 90 degrees (the
     * same approximation ojbs-core teamview uses). Draws in display pixels after the
     * element pass, so it is independent of the element's anchor and scale.
     */
    private static void hudDrawTeamEdges(avn fr, ave mc, int sw, int sh) {
        if (mc == null || sw <= 0 || sh <= 0 || teamViewCount == 0
                || !hudElementEnabled[39] || !hudOptBool(39, OPT_TEAM_SHOW_EDGES, true)) {
            return;
        }
        for (int side = 0; side < TEAM_VIEW_SIDES; side++) {
            teamViewSideCount[side] = 0;
        }
        float centerX = sw / 2.0f;
        float centerY = sh / 2.0f;
        float halfW = Math.max(1.0f, centerX - TEAM_VIEW_EDGE_MARGIN);
        float halfH = Math.max(1.0f, centerY - TEAM_VIEW_EDGE_MARGIN);
        for (int r = 0; r < teamViewCount; r++) {
            int i = teamViewOrder[r];
            if (!teamViewHasBearing[i] || Math.abs(teamViewBearings[i]) < 90.0f) {
                continue;
            }
            float angle = hudTeamNormalize360(teamViewBearings[i]);
            float ux = (float) Math.sin(Math.toRadians(angle));
            float uy = -(float) Math.cos(Math.toRadians(angle));
            int side = (angle >= 45.0f && angle < 135.0f) ? 1
                    : (angle >= 135.0f && angle < 225.0f) ? 2
                    : (angle >= 225.0f && angle < 315.0f) ? 3 : 0;
            int slot = teamViewSideCount[side]++;
            // Stack several arrows on one side instead of drawing them exactly on top.
            float along = ((slot % 5) - 2) * 12.0f;
            float reachX = Math.abs(ux) < 1.0E-4f ? Float.MAX_VALUE : halfW / Math.abs(ux);
            float reachY = Math.abs(uy) < 1.0E-4f ? Float.MAX_VALUE : halfH / Math.abs(uy);
            float reach = Math.min(reachX, reachY);
            float px = centerX + ux * reach;
            float py = centerY + uy * reach;
            if (side == 0 || side == 2) {
                px += along;
            } else {
                py += along;
            }
            px = px < TEAM_VIEW_EDGE_MARGIN ? TEAM_VIEW_EDGE_MARGIN
                    : (px > sw - TEAM_VIEW_EDGE_MARGIN ? sw - TEAM_VIEW_EDGE_MARGIN : px);
            py = py < TEAM_VIEW_EDGE_MARGIN ? TEAM_VIEW_EDGE_MARGIN
                    : (py > sh - TEAM_VIEW_EDGE_MARGIN ? sh - TEAM_VIEW_EDGE_MARGIN : py);
            int rgb = teamViewColors[i] & 0xFFFFFF;
            hudDrawTeamArrow(px, py, ux, uy, 0xFF000000 | (rgb == 0 ? 0xFFFFFF : rgb));
        }
        setColor(0xFFFFFFFF);
    }

    /** Small filled triangle pointing along (ux, uy), with a dark backing for contrast. */
    private static void hudDrawTeamArrow(float x, float y, float ux, float uy, int color) {
        float perpX = -uy;
        float perpY = ux;
        float tipX = x + ux * TEAM_VIEW_ARROW;
        float tipY = y + uy * TEAM_VIEW_ARROW;
        float baseX = x - ux * TEAM_VIEW_ARROW * 0.5f;
        float baseY = y - uy * TEAM_VIEW_ARROW * 0.5f;
        hudTriangle(tipX + ux, tipY + uy, baseX + perpX * 5.0f, baseY + perpY * 5.0f,
                baseX - perpX * 5.0f, baseY - perpY * 5.0f, 0xC0000000);
        hudTriangle(tipX, tipY, baseX + perpX * 4.0f, baseY + perpY * 4.0f,
                baseX - perpX * 4.0f, baseY - perpY * 4.0f, color);
    }

    /** One flat triangle; glEnd always runs so a throw cannot leave glBegin open. */
    private static void hudTriangle(float x1, float y1, float x2, float y2, float x3, float y3,
            int argb) {
        hudFlushSolid();
        setColor(argb);
        GL11.glBegin(GL11.GL_TRIANGLES);
        try {
            GL11.glVertex2f(x1, y1);
            GL11.glVertex2f(x2, y2);
            GL11.glVertex2f(x3, y3);
        } finally {
            GL11.glEnd();
        }
    }

    private static void hudTabBuild(avn fr) {
        hudTabCount = 0;
        hudTabHeader = null;
        hudTabFooter = null;
        ave mc = ave.A();
        if (mc == null) {
            hudElementVisible = false;
            return;
        }
        if (mc.u() != null) {
            java.util.Collection<bdc> players = mc.u().d();
            if (players != null) {
                for (bdc info : players) {
                    if (info == null || hudTabCount >= hudTabNames.length) {
                        continue;
                    }
                    String name = info.f();
                    hudTabNames[hudTabCount] = name == null ? "?" : name;
                    hudTabPings[hudTabCount] = info.c();
                    aul team = info.i();
                    hudTabColors[hudTabCount] = team == null || team.i() == null
                            ? -1 : team.i().f;
                    hudTabCount++;
                }
            }
        }
        hudResolveOverlayFields();
        if (mc.q != null) {
            Object header = hudFieldValue(hudTabHeaderField, mc.q.h());
            Object footer = hudFieldValue(hudTabFooterField, mc.q.h());
            if (header instanceof eu) {
                hudTabHeader = ((eu) header).c();
            }
            if (footer instanceof eu) {
                hudTabFooter = ((eu) footer).c();
            }
        }
        hudTabRows = hudTabCount > 20 ? 20 : Math.max(hudTabCount, 1);
        hudTabColumns = (hudTabCount + 19) / 20;
        hudTabColumns = hudTabColumns < 1 ? 1 : (hudTabColumns > 4 ? 4 : hudTabColumns);
        int colW = 0;
        for (int i = 0; i < hudTabCount; i++) {
            // Head placeholder (8) + 2 px gap on top of the old 14 px padding.
            int width = hudWidth(fr, hudTabNames[i]) + 24;
            if (width > colW) {
                colW = width;
            }
        }
        hudTabColW = colW < 40 ? 40 : colW;
        int width = hudTabColW * hudTabColumns;
        if (hudTabHeader != null) {
            width = Math.max(width, hudWidth(fr, hudTabHeader) + 8);
        }
        if (hudTabFooter != null) {
            width = Math.max(width, hudWidth(fr, hudTabFooter) + 8);
        }
        hudElementContentWidth = width;
        hudElementContentHeight = hudTabRows * 9
                + (hudTabHeader != null ? 10 : 0) + (hudTabFooter != null ? 10 : 0);
        if (hudTabCount == 0 && hudTabHeader == null && hudTabFooter == null) {
            hudElementVisible = false;
        }
    }

    private static void hudNametagLines() {
        ave mc = ave.A();
        if (mc == null || mc.f == null || mc.f.j == null || mc.h == null) {
            hudElementVisible = false;
            return;
        }
        int max = hudOptInt(45, OPT_MAX_ENTRIES, 8);
        max = max < 1 ? 1 : (max > 16 ? 16 : max);
        bew self = mc.h;
        int shown = 0;
        for (int i = 0; i < mc.f.j.size() && shown < max; i++) {
            wn other = mc.f.j.get(i);
            if (other == null || other == self) {
                continue;
            }
            double dx = other.s - self.s;
            double dy = other.t - self.t;
            double dz = other.u - self.u;
            double distance = Math.sqrt(dx * dx + dy * dy + dz * dz);
            if (distance > 256.0) {
                continue;
            }
            auq team = null;
            try {
                team = other.bO();
            } catch (Throwable ignored) {
            }
            int color = team == null || team.i() == null ? -1 : team.i().f;
            hudAddLine(hudShort(other.e_()) + " " + (int) distance + "m", color);
            shown++;
        }
        if (shown == 0) {
            hudElementVisible = false;
        }
    }

    private static String hudWeatherText() {
        ave mc = ave.A();
        if (mc == null || mc.f == null) {
            return "Weather: --";
        }
        try {
            float rain = mc.f.j(1.0f);
            float thunder = mc.f.h(1.0f);
            if (rain < 0.01f && thunder < 0.01f) {
                return "Weather: Clear";
            }
            return "Weather: Rain " + Math.round(rain * 100.0f) + "% Thunder "
                    + Math.round(thunder * 100.0f) + "%";
        } catch (Throwable t) {
            return "Weather: --";
        }
    }

    private static String hudComboText() {
        long now = System.currentTimeMillis();
        // Lunar resets the combo when the last attacker is older than 80 ticks (4 s).
        int timeout = hudOptInt(41, OPT_INTERVAL, 4000);
        timeout = timeout < 250 ? 250 : (timeout > 10000 ? 10000 : timeout);
        if (hudCombo > 0 && now - hudComboLastMillis > timeout) {
            hudCombo = 0;
        }
        return hudCombo == 0 ? "No Combo" : hudCombo + " Combo";
    }

    private static String hudFovText() {
        ave mc = ave.A();
        if (mc == null || mc.o == null) {
            return "--";
        }
        if (!hudFovResolved) {
            hudFovResolved = true;
            try {
                java.lang.reflect.Method method =
                        bfk.class.getDeclaredMethod("a", float.class, boolean.class);
                method.setAccessible(true);
                hudFovMethod = method;
            } catch (Throwable ignored) {
                hudFovMethod = null;
            }
        }
        if (hudFovMethod == null) {
            return "--";
        }
        try {
            Object value = hudFovMethod.invoke(mc.o, Float.valueOf(0.0f), Boolean.FALSE);
            if (value instanceof Float) {
                return hudFormatDecimal(((Float) value).floatValue(),
                        hudOptInt(42, OPT_DECIMALS, 0));
            }
        } catch (Throwable ignored) {
            // Camera not ready: keep the element quiet.
        }
        return "--";
    }

    private static void hudMarkerLines() {
        int max = hudOptInt(49, OPT_MAX_ENTRIES, 8);
        max = max < 1 ? 1 : (max > 16 ? 16 : max);
        int shown = 0;
        int beams = getBeamCount();
        for (int i = 0; i < beams && shown < max; i++) {
            hudAddLine("B " + hudShort(getBeamId(i)) + " " + getBeamX(i) + " " + getBeamY(i)
                    + " " + getBeamZ(i), getBeamColor(i));
            shown++;
        }
        int borders = getBorderCount();
        for (int i = 0; i < borders && shown < max; i++) {
            hudAddLine("W " + hudShort(getBorderId(i)) + " " + getBorderX(i) + " "
                    + getBorderY(i) + " " + getBorderZ(i), getBorderColor(i));
            shown++;
        }
        if (shown == 0) {
            hudElementVisible = false;
        }
    }

    private static void hudWailaLines() {
        ave mc = ave.A();
        bew player = mc == null ? null : mc.h;
        if (player == null || mc.f == null) {
            hudElementVisible = false;
            return;
        }
        double yaw = Math.toRadians(player.y);
        double pitch = Math.toRadians(player.z);
        double dx = -Math.sin(yaw) * Math.cos(pitch);
        double dy = -Math.sin(pitch);
        double dz = Math.cos(yaw) * Math.cos(pitch);
        double reach = 5.0;
        String blockName = "Air";
        cj pos = null;
        try {
            pos = new cj((int) Math.floor(player.s + dx * reach),
                    (int) Math.floor(player.t + 1.62 + dy * reach),
                    (int) Math.floor(player.u + dz * reach));
            alz state = mc.f.p(pos);
            if (state != null && state.c() != null) {
                blockName = hudShort(new zx(state.c()).q());
            }
        } catch (Throwable ignored) {
            // Unloaded chunk: keep Air.
        }
        hudAddLine(blockName, -1);
        // WailaHud: showBlockCoords (default true) prints "(x, y, z)" under the name.
        if (pos != null && hudOptBool(52, OPT_SHOW_LABEL, true)) {
            hudAddLine("(" + pos.n() + ", " + pos.o() + ", " + pos.p() + ")", -1);
        }
        String entityName = hudEntityAlongLook(mc, player, dx, dy, dz, reach + 1.0);
        if (entityName != null) {
            hudAddLine(entityName, 0xFFFFD24A);
        }
    }

    private static String hudEntityAlongLook(ave mc, bew player, double dx, double dy, double dz,
            double reach) {
        if (mc.f == null || mc.f.f == null) {
            return null;
        }
        java.util.List<pk> entities = mc.f.f;
        int limit = Math.min(entities.size(), 256);
        double best = reach * reach;
        String found = null;
        double ex = player.s;
        double ey = player.t + 1.62;
        double ez = player.u;
        for (int i = 0; i < limit; i++) {
            pk entity = entities.get(i);
            if (entity == null || entity == player) {
                continue;
            }
            double vx = entity.s - ex;
            double vy = entity.t + entity.aS() * 0.5 - ey;
            double vz = entity.u - ez;
            double along = vx * dx + vy * dy + vz * dz;
            if (along < 0.0 || along > reach) {
                continue;
            }
            double sideX = vx - dx * along;
            double sideY = vy - dy * along;
            double sideZ = vz - dz * along;
            double side = sideX * sideX + sideY * sideY + sideZ * sideZ;
            if (side < 0.36 && along < best) {
                best = along;
                found = hudShort(entity.e_());
            }
        }
        return found;
    }

    private static void hudCosmeticsDebugLines() {
        hudAddLine("Cosmetics: " + (hudCosmetics == null || hudCosmetics.isEmpty()
                ? "none" : hudCosmetics), -1);
        String apollo = apolloDebugLineOrNull();
        if (apollo != null) {
            hudAddLine(apollo, 0xFF9AA3B2);
        }
        hudAddLine("Team: " + getTeamMemberCount() + "  Beams: " + getBeamCount()
                + "  Borders: " + getBorderCount(), 0xFF9AA3B2);
    }

    private static void hudGameFamilyLines(avn fr, ave mc, boolean bedwars) {
        hudMeasureScoreboard(fr, mc);
        int max = hudOptInt(bedwars ? 56 : 57, OPT_MAX_LINES, 8);
        max = max < 1 ? 1 : (max > 12 ? 12 : max);
        String[] keys = bedwars ? HUD_BEDWARS_KEYS : HUD_SKYBLOCK_KEYS;
        String title = hudScoreboardTitle == null ? "" : hudScoreboardTitle;
        int shown = 0;
        for (int k = 0; k < keys.length && shown < max; k++) {
            if (hudContainsIgnoreCase(title, keys[k])) {
                hudAddLine(hudShort(title), 0xFFFFD24A);
                shown++;
                break;
            }
        }
        for (int row = 0; row < hudScoreboardRowCount && shown < max; row++) {
            String name = hudScoreboardNames[row];
            if (name == null) {
                continue;
            }
            for (int k = 0; k < keys.length; k++) {
                if (hudContainsIgnoreCase(name, keys[k])) {
                    hudAddLine(hudShort(name) + ": " + hudScoreboardScores[row], -1);
                    shown++;
                    break;
                }
            }
        }
        if (shown == 0) {
            hudElementVisible = false;
        }
    }

    private static boolean hudContainsIgnoreCase(String text, String needle) {
        if (text == null || needle == null) {
            return false;
        }
        return text.toLowerCase(java.util.Locale.ROOT)
                .contains(needle.toLowerCase(java.util.Locale.ROOT));
    }

    private static void hudStickyLines() {
        String text = hudOptString(59, OPT_TEXT, "note");
        int max = hudOptInt(59, OPT_MAX_LINES, 4);
        max = max < 1 ? 1 : (max > 6 ? 6 : max);
        int shown = 0;
        int start = 0;
        while (shown < max && start <= text.length()) {
            int cut = text.length();
            int nl = text.indexOf('\n', start);
            int semi = text.indexOf(';', start);
            if (nl >= 0 && nl < cut) {
                cut = nl;
            }
            if (semi >= 0 && semi < cut) {
                cut = semi;
            }
            hudAddLine(truncate(text.substring(start, cut).trim(), 48), -1);
            shown++;
            start = cut + 1;
        }
    }

    private static void hudPotionTimerLines(avn fr, bew player) {
        hudPotionTimerCount = 0;
        if (player == null) {
            hudElementVisible = false;
            return;
        }
        java.util.Collection<pf> effects;
        try {
            effects = player.bl();
        } catch (Throwable t) {
            effects = null;
        }
        if (effects == null || effects.isEmpty()) {
            hudElementVisible = false;
            return;
        }
        int max = hudOptInt(62, OPT_MAX_ENTRIES, 8);
        max = max < 1 ? 1 : (max > HUD_POTION_TIMER_MAX ? HUD_POTION_TIMER_MAX : max);
        boolean showName = hudOptBool(62, OPT_SHOW_NAME, true);
        boolean showTime = hudOptBool(62, OPT_SHOW_LABEL, true);
        for (int i = 0; i < hudPotionActive.length; i++) {
            hudPotionActive[i] = false;
        }
        for (pf effect : effects) {
            if (effect == null || hudPotionTimerCount >= max) {
                continue;
            }
            int id = effect.a();
            int bucket = id & (HUD_POTION_IDS - 1);
            hudPotionActive[bucket] = true;
            int left = effect.b();
            if (left < 0) {
                left = 0;
            }
            if (left > hudPotionMaxTicks[bucket]) {
                hudPotionMaxTicks[bucket] = left;
            }
            int slot = hudPotionTimerCount;
            hudPotionTimerIds[slot] = id;
            hudPotionTimerLeft[slot] = left;
            hudPotionTimerTop[slot] = hudPotionMaxTicks[bucket] <= 0
                    ? left : hudPotionMaxTicks[bucket];
            String name = effect.g();
            if (name == null || name.isEmpty()) {
                name = "Effect";
            }
            String line = (showName ? name : "")
                    + (showTime ? (showName ? " " : "") + hudDuration(left / 20) : "");
            hudAddLine(line.trim(), hudPotionColor(id));
            hudPotionTimerCount++;
        }
        // A cleared effect forgets its high-water mark so the next one starts full.
        for (int i = 0; i < hudPotionActive.length; i++) {
            if (!hudPotionActive[i]) {
                hudPotionMaxTicks[i] = 0;
            }
        }
        hudElementContentHeight = hudPotionTimerCount * 12;
    }

    private static int hudPotionColor(int id) {
        switch (id & 7) {
            case 0: return 0xFFFF5555;
            case 1: return 0xFF5555FF;
            case 2: return 0xFF55FF55;
            case 3: return 0xFF55FFFF;
            case 4: return 0xFFFF55FF;
            case 5: return 0xFFFFFF55;
            case 6: return 0xFFFFAA00;
            default: return 0xFFAAAAAA;
        }
    }

    private static int hudArrowCount(bew player) {
        if (player == null || player.bi == null) {
            return 0;
        }
        int count = 0;
        count += hudCountArrows(player.bi.a);
        count += hudCountArrows(player.bi.b);
        return count;
    }

    private static int hudCountArrows(zx[] stacks) {
        if (stacks == null) {
            return 0;
        }
        int count = 0;
        for (int i = 0; i < stacks.length; i++) {
            zx stack = stacks[i];
            if (stack == null || stack.b() == null) {
                continue;
            }
            try {
                if ("item.arrow".equals(stack.b().c())) {
                    count += stack.b;
                }
            } catch (Throwable ignored) {
                // One unreadable stack does not stop the count.
            }
            if (count > 999999) {
                return 999999;
            }
        }
        return count;
    }

    private static void hudChatLines() {
        int max = hudOptInt(64, OPT_MAX_LINES, 8);
        max = max < 1 ? 1 : (max > 16 ? 16 : max);
        int shown = 0;
        long now = System.currentTimeMillis();
        synchronized (CHAT_LOCK) {
            int available = chatCount;
            for (int n = max - 1; n >= 0 && shown < max; n--) {
                if (n >= available) {
                    continue;
                }
                int slot = (chatHead - 1 - n + chatTexts.length * 2) % chatTexts.length;
                String text = chatTexts[slot];
                if (text == null) {
                    continue;
                }
                long age = now - chatTimes[slot];
                if (age < 0L) {
                    age = 0L;
                }
                float fade = 1.0f - age / 10000.0f;
                fade = fade < 0.15f ? 0.15f : (fade > 1.0f ? 1.0f : fade);
                int alpha = (int) (fade * 255.0f);
                hudAddLine(truncate(text, 64), (alpha << 24) | 0xFFFFFF);
                shown++;
            }
        }
        if (shown == 0) {
            hudElementVisible = false;
        }
    }

    private static void hudTooltipMeasure(avn fr) {
        String type = hudOptString(46, OPT_TYPE, "HELD");
        if (!"HELD".equalsIgnoreCase(type)) {
            hudElementContentWidth = 9 * 18;
            hudElementContentHeight = 3 * 18;
            return;
        }
        ave mc = ave.A();
        bew player = mc == null ? null : mc.h;
        zx held = player == null ? null : player.bA();
        int shown = 0;
        if (held != null) {
            try {
                java.util.List<String> lines = held.a((wn) player, false);
                if (lines != null) {
                    for (int i = 0; i < lines.size() && shown < HUD_MAX_ELEMENT_LINES; i++) {
                        String line = lines.get(i);
                        if (line == null) {
                            continue;
                        }
                        hudAddLine(truncate(line, 64), -1);
                        shown++;
                    }
                }
            } catch (Throwable ignored) {
                // Malformed item data: show what was collected.
            }
        }
        if (shown == 0) {
            hudElementVisible = false;
            return;
        }
        int widest = 0;
        for (int i = 0; i < shown; i++) {
            int width = hudWidth(fr, hudElementLines[i]);
            if (width > widest) {
                widest = width;
            }
        }
        hudElementContentWidth = widest + 8;
        hudElementContentHeight = shown * 9 + 8;
    }

    private static void hudPvpLines() {
        ave mc = ave.A();
        bew player = mc == null ? null : mc.h;
        if (player == null) {
            hudAddLine("HP --", -1);
            return;
        }
        float hp = hudHealth(player);
        float max = hudMaxHealth(player);
        int color = hp >= 0.0f && max > 0.0f && hp <= max * 0.34f ? 0xFFFF5555 : -1;
        hudAddLine("HP " + (hp < 0.0f ? "--" : hudFixed1(hp)) + "/" + hudFixed1(max), color);
        try {
            // EntityPlayer#getAttributeValue(ATTACK_DAMAGE): base plus held-item modifiers.
            hudAddLine("DMG " + hudFixed1(player.bN()), -1);
        } catch (Throwable ignored) {
            hudAddLine("DMG --", -1);
        }
        try {
            hudAddLine("ARM " + hudFixed1(player.bY()), -1);
        } catch (Throwable ignored) {
            hudAddLine("ARM --", -1);
        }
    }

    private static String hudStopwatchText() {
        long elapsed = hudStopwatchElapsed();
        long seconds = elapsed / 1000L;
        // StopwatchTimer#format with TimeFormat.DEFAULT: "%d:%02d:%02d" (H:MM:SS).
        return (seconds / 3600L % 24L) + ":" + hudPad2((int) (seconds / 60L % 60L))
                + ":" + hudPad2((int) (seconds % 60L));
    }

    private static long hudStopwatchElapsed() {
        long value = hudStopwatchAccumMillis;
        if (hudStopwatchRunning) {
            value += System.currentTimeMillis() - hudStopwatchStartMillis;
        }
        return value < 0L ? 0L : value;
    }

    // ---- Lunar parity elements: drawing -------------------------------------------------

    /**
     * Bossbar: 182 px Lunar bar, name above, fill from the matching boss entity.
     * The bar is the vanilla icons.png strip at uv (0,74,182,5) for the track and
     * (0,79,183,5) for the fill (Bossbar$Data#method5, research/129 §A), drawn with the
     * real texture when the game's TextureManager resolves it; flat rects otherwise.
     */
    private static void hudDrawBossbar(avn fr, ave mc, float x, float y, int w, int h) {
        String name = hudBossName();
        if (name == null) {
            name = "Boss";
        }
        boolean renderText = hudOptBool(34, OPT_SHOW_NAME, true);
        boolean renderBar = hudOptBool(34, OPT_SHOW_LABEL, true);
        if (renderBar) {
            float fraction = hudBossFraction(name);
            fraction = fraction < 0.0f ? 0.0f : (fraction > 1.0f ? 1.0f : fraction);
            int barColor = hudOptColor(34, OPT_COLOR, -1);
            hudFlushSolid();
            int prevTexture = hudTextureBinding();
            boolean textured = hudBindGameTexture("textures/gui/icons.png");
            if (textured) {
                try {
                    // Track is drawn twice by Lunar; one pass is visually identical.
                    hudTexQuad(x, y + 9.0f, 182.0f, 5.0f, 0.0f, 74.0f, 182.0f, 5.0f,
                            barColor);
                    hudTexQuad(x, y + 9.0f, 182.0f * fraction, 5.0f, 0.0f, 79.0f,
                            183.0f * fraction, 5.0f, barColor);
                } finally {
                    GL11.glBindTexture(GL11.GL_TEXTURE_2D, prevTexture);
                }
            } else {
                hudRoundedRect(x, y + 9.0f, 182.0f, 5.0f, 0.0f, 0x6F000000);
                hudRoundedRect(x, y + 9.0f, 182.0f * fraction, 5.0f, 0.0f, barColor);
                hudRoundedOutline(x, y + 9.0f, 182.0f, 5.0f, 0.0f, 1.0f, 0x9F000000);
            }
        }
        if (renderText) {
            String shown = fitText(fr, name, 182);
            int textW = hudWidth(fr, shown);
            hudDrawText(fr, shown, x + 91.0f - textW / 2.0f, y, -1, true, false, 40,
                    HUD_CHROMA_WAVE, 182, 18);
        }
    }

    /**
     * Binds one game texture through Minecraft's TextureManager (ave#P() returns bmj,
     * bmj.a(jy) binds a resource). False when the manager is unreachable, so every
     * caller can fall back to its procedural shape.
     */
    private static boolean hudBindGameTexture(String path) {
        ave mc = ave.A();
        if (mc == null) {
            return false;
        }
        try {
            bmj manager = mc.P();
            if (manager == null) {
                return false;
            }
            manager.a(new jy(path));
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * One textured quad in GUI pixels. UVs are texture pixels normalised by 256, the
     * same space Lunar's draw helper uses (research/129). Leaves GL_TEXTURE_2D off so
     * the bitmap-font path that follows sees the state it expects.
     */
    private static void hudTexQuad(float x, float y, float w, float h,
            float u, float v, float uw, float vh, int argb) {
        hudTexQuad(x, y, w, h, u, v, uw, vh, 256.0f, 256.0f, argb);
    }

    /** As {@link #hudTexQuad(float, float, float, float, float, float, float, float, int)}
     *  with the sheet's real pixel dimensions for sheets that are not 256x256. */
    private static void hudTexQuad(float x, float y, float w, float h,
            float u, float v, float uw, float vh, float texW, float texH, int argb) {
        setColor(argb);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glBegin(GL11.GL_QUADS);
        try {
            float u0 = u / texW;
            float v0 = v / texH;
            float u1 = (u + uw) / texW;
            float v1 = (v + vh) / texH;
            GL11.glTexCoord2f(u0, v0);
            GL11.glVertex2f(x, y);
            GL11.glTexCoord2f(u0, v1);
            GL11.glVertex2f(x, y + h);
            GL11.glTexCoord2f(u1, v1);
            GL11.glVertex2f(x + w, y + h);
            GL11.glTexCoord2f(u1, v0);
            GL11.glVertex2f(x + w, y);
        } finally {
            GL11.glEnd();
            GL11.glDisable(GL11.GL_TEXTURE_2D);
        }
    }

    /** Current GL_TEXTURE_2D binding, read through the shared 16-int scratch buffer. */
    private static int hudTextureBinding() {
        if (intBuf == null) {
            intBuf = BufferUtils.createIntBuffer(16);
        }
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_TEXTURE_BINDING_2D, intBuf);
        return intBuf.get(0);
    }

    /**
     * Draws one quad from a local HUD sheet (see {@link #hudLoadTexture(String)}).
     * Returns false when the sheet is missing, so the caller draws its fallback.
     */
    private static boolean hudDrawSheet(String path, float x, float y, float w, float h,
            float u, float v, float uw, float vh, int argb) {
        int slot = hudTexSlot(path);
        if (slot < 0) {
            return false;
        }
        // Anything queued in the solid batch must land first: the textured quad below is
        // drawn immediately and would otherwise end up underneath a later solid.
        hudFlushSolid();
        int prev = hudTextureBinding();
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, hudTexGlId[slot]);
        try {
            hudTexQuad(x, y, w, h, u, v, uw, vh,
                    hudTexWidth[slot], hudTexHeight[slot], argb);
        } finally {
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, prev);
        }
        return true;
    }

    /** Cache slot for a local HUD sheet, loading it on first use; -1 when unavailable. */
    private static int hudTexSlot(String path) {
        for (int i = 0; i < hudTexCount; i++) {
            if (path.equals(hudTexPath[i])) {
                return hudTexMissing[i] ? -1 : i;
            }
        }
        return hudLoadTexture(path);
    }

    /**
     * Loads one PNG from {@code hud/} into a cached GL texture. Roots, in order: the
     * {@code ojbs.hudAssets} system property, the working directory variants in
     * HUD_TEX_ROOTS, then the classpath at {@code /lunar-gui/hud/}. A miss is logged
     * once and remembered; the id is 0 and the element keeps its procedural shape.
     */
    private static int hudLoadTexture(String path) {
        if (hudTexCount >= HUD_TEX_CACHE) {
            return -1;
        }
        int slot = hudTexCount++;
        hudTexPath[slot] = path;
        try {
            java.io.InputStream in = hudOpenAsset(path);
            if (in == null) {
                hudTexMissing[slot] = true;
                System.err.println("[ojbs] HUD texture missing: " + path
                        + " - procedural fallback");
                return -1;
            }
            java.awt.image.BufferedImage image;
            try {
                image = javax.imageio.ImageIO.read(in);
            } finally {
                in.close();
            }
            int texW = image == null ? 0 : image.getWidth();
            int texH = image == null ? 0 : image.getHeight();
            if (texW <= 0 || texH <= 0 || texW > 2048 || texH > 2048) {
                hudTexMissing[slot] = true;
                System.err.println("[ojbs] HUD texture unreadable: " + path
                        + " - procedural fallback");
                return -1;
            }
            int[] pixels = new int[texW * texH];
            image.getRGB(0, 0, texW, texH, pixels, 0, texW);
            // GL wants RGBA bytes; ARGB ints little-endian would land as BGRA.
            java.nio.ByteBuffer data = java.nio.ByteBuffer.allocateDirect(pixels.length * 4);
            for (int i = 0; i < pixels.length; i++) {
                int argb = pixels[i];
                data.put((byte) ((argb >> 16) & 0xFF));
                data.put((byte) ((argb >> 8) & 0xFF));
                data.put((byte) (argb & 0xFF));
                data.put((byte) ((argb >>> 24) & 0xFF));
            }
            data.flip();
            int prev = hudTextureBinding();
            int id = GL11.glGenTextures();
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
            try {
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER,
                        GL11.GL_NEAREST);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER,
                        GL11.GL_NEAREST);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL11.GL_CLAMP);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL11.GL_CLAMP);
                GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, texW, texH, 0,
                        GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, data);
            } finally {
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, prev);
            }
            hudTexGlId[slot] = id;
            hudTexWidth[slot] = texW;
            hudTexHeight[slot] = texH;
            return slot;
        } catch (Throwable t) {
            hudTexMissing[slot] = true;
            System.err.println("[ojbs] HUD texture failed: " + path + " (" + t + ")"
                    + " - procedural fallback");
            return -1;
        }
    }

    /** Opens one hud/ asset from the property root, the working directory or the classpath. */
    private static java.io.InputStream hudOpenAsset(String path) throws java.io.IOException {
        String override = System.getProperty("ojbs.hudAssets");
        if (override != null && override.length() > 0) {
            java.io.File file = new java.io.File(override, path);
            if (file.isFile()) {
                return new java.io.FileInputStream(file);
            }
        }
        for (int i = 0; i < HUD_TEX_ROOTS.length; i++) {
            java.io.File file = new java.io.File(HUD_TEX_ROOTS[i] + path);
            if (file.isFile()) {
                return new java.io.FileInputStream(file);
            }
        }
        return OjbsHelper.class.getResourceAsStream("/lunar-gui/hud/" + path);
    }

    /** Title at full size, subtitle at 0.7, centred per keepTitleCentered. */
    private static void hudDrawTitles(avn fr, float x, float y, int w, int h) {
        hudLoadLines(36);
        int n = hudElementLineCount;
        if (n <= 0) {
            return;
        }
        boolean keepCentered = hudOptBool(36, OPT_SHOW_LABEL, true);
        int widest = 0;
        for (int l = 0; l < n; l++) {
            if (hudElementLines[l] == null) {
                continue;
            }
            int lineW = hudWidth(fr, hudElementLines[l]);
            if (l > 0) {
                lineW = (int) (lineW * 0.7f);
            }
            if (lineW > widest) {
                widest = lineW;
            }
        }
        float cy = y;
        for (int l = 0; l < n; l++) {
            String line = hudElementLines[l];
            if (line == null) {
                continue;
            }
            float scale = l == 0 ? 1.0f : 0.7f;
            int lineW = hudWidth(fr, line);
            float left = keepCentered || l > 0
                    ? x + w / 2.0f - lineW * scale / 2.0f
                    : x + w / 2.0f - widest / 2.0f;
            GL11.glPushMatrix();
            try {
                GL11.glTranslatef(left, cy, 0.0f);
                GL11.glScalef(scale, scale, 1.0f);
                hudDrawText(fr, line, 0.0f, 0.0f, hudElementLineColors[l],
                        hudElementShadow[36], hudElementChroma[36],
                        hudElementChromaSpeed[36], hudElementChromaType[36], w, h);
            } finally {
                GL11.glPopMatrix();
            }
            cy += fr.a * scale + 2.0f;
        }
    }

    private static void hudMeasureCrosshair() {
        if (!"CUSTOM".equals(hudOptString(37, OPT_TYPE, "VANILLA"))) {
            // The sheet sprite is 16x16 (icons.png 0,0).
            hudElementContentWidth = 16;
            hudElementContentHeight = 16;
            return;
        }
        float thickness = hudOptFloat(37, OPT_SCALE, 1.0f);
        float barW = hudOptFloat(37, OPT_MODEL_W, 4.0f);
        float barH = hudOptFloat(37, OPT_MODEL_H, 4.0f);
        float gap = hudOptFloat(37, OPT_INTERVAL, 0.0f);
        float dot = hudOptFloat(37, OPT_DOT_RADIUS, 3.0f);
        int width = (int) Math.max((gap + barW) * 2.0f, dot);
        int height = (int) Math.max((gap + barH) * 2.0f, dot);
        hudElementContentWidth = Math.max(width, 1);
        hudElementContentHeight = Math.max(height, 1);
    }

    private static void hudDrawCrosshair(avn fr, ave mc, float x, float y, int w, int h) {
        float thickness = hudOptFloat(37, OPT_SCALE, 1.0f);
        thickness = thickness < 1.0f ? 1.0f : (thickness > 4.0f ? 4.0f : thickness);
        float barW = hudOptFloat(37, OPT_MODEL_W, 4.0f);
        barW = barW < 1.0f ? 1.0f : (barW > 20.0f ? 20.0f : barW);
        float barH = hudOptFloat(37, OPT_MODEL_H, 4.0f);
        barH = barH < 1.0f ? 1.0f : (barH > 20.0f ? 20.0f : barH);
        float gap = hudOptFloat(37, OPT_INTERVAL, 0.0f);
        gap = gap < 0.0f ? 0.0f : (gap > 10.0f ? 10.0f : gap);
        float dot = hudOptFloat(37, OPT_DOT_RADIUS, 3.0f);
        dot = dot < 0.0f ? 0.0f : (dot > 10.0f ? 10.0f : dot);
        int color = hudOptColor(37, OPT_COLOR, -1);
        boolean snap = hudOptBool(37, OPT_COMBINE, true);
        float cx = x + w / 2.0f;
        float cy = y + h / 2.0f;
        if (snap) {
            cx = (int) cx;
            cy = (int) cy;
        }
        if (hudOptBool(37, OPT_COLOR_BY_VALUE, false) && mc != null && mc.h != null) {
            float hp = hudHealth(mc.h);
            float max = hudMaxHealth(mc.h);
            if (hp >= 0.0f && max > 0.0f && hp <= max * 0.25f) {
                color = hudOptColor(37, OPT_LOST_COLOR, 0xFFFF0000);
            }
        }
        if (!"CUSTOM".equals(hudOptString(37, OPT_TYPE, "VANILLA"))
                && hudBindGameTexture("textures/gui/icons.png")) {
            // The real 1.8.9 crosshair sprite: 16x16 at (0,0) in icons.png.
            int prev = hudTextureBinding();
            try {
                hudTexQuad(cx - 8.0f, cy - 8.0f, 16.0f, 16.0f,
                        0.0f, 0.0f, 16.0f, 16.0f, color);
            } finally {
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, prev);
            }
            return;
        }
        if (hudOptBool(37, OPT_SHOW_ICON, false)) {
            int outline = hudOptColor(37, OPT_SLOT_COLOR, 0x88000000);
            hudCrosshairBars(cx, cy, thickness + 1.0f, barW + 1.0f, barH + 1.0f, gap,
                    dot + 1.0f, outline);
        }
        hudCrosshairBars(cx, cy, thickness, barW, barH, gap, dot, color);
    }

    private static void hudCrosshairBars(float cx, float cy, float t, float barW, float barH,
            float gap, float dot, int color) {
        hudRoundedRect(cx - gap - barW, cy - t / 2.0f, barW, t, 0.0f, color);
        hudRoundedRect(cx + gap, cy - t / 2.0f, barW, t, 0.0f, color);
        hudRoundedRect(cx - t / 2.0f, cy - gap - barH, t, barH, 0.0f, color);
        hudRoundedRect(cx - t / 2.0f, cy + gap, t, barH, 0.0f, color);
        if (dot > 0.0f) {
            hudRoundedRect(cx - dot / 2.0f, cy - dot / 2.0f, dot, dot, 0.0f, color);
        }
    }

    /** Held item spinning around Y at rotationSpeed (Lunar's item-physics preview). */
    private static void hudDrawItemPhysics(avn fr, ave mc, float x, float y) {
        if (mc == null || mc.h == null) {
            return;
        }
        zx held = mc.h.bA();
        bjh renderer = mc.ag();
        if (held == null || renderer == null) {
            return;
        }
        float speed = hudOptFloat(38, OPT_ROTATION, 0.5f);
        speed = speed < 0.0f ? 0.0f : (speed > 5.0f ? 5.0f : speed);
        float angle = (System.currentTimeMillis() % 360000L) / 1000.0f * speed * 360.0f;
        hudItemBegin();
        try {
            GL11.glPushMatrix();
            try {
                GL11.glTranslatef(x + 8.0f, y + 8.0f, 0.0f);
                GL11.glRotatef(angle, 0.0f, 1.0f, 0.0f);
                renderer.a(held, -8, -8);
                renderer.a(fr, held, -8, -8);
            } finally {
                GL11.glPopMatrix();
            }
        } catch (Throwable ignored) {
            // One bad stack hides its preview, not the HUD.
        } finally {
            hudItemEnd();
        }
    }

    /**
     * 8x8 player-head placeholder for one tab row. Real heads need each player's skin
     * texture (dynamic); the placeholder is Lunar's man-user glyph from the icon set -
     * the HUD atlas (icons/icons.png) carries no head sprite. Flat face square when the
     * glyph is unavailable.
     */
    private static void hudDrawTabHead(float x, float y) {
        hudRoundedRect(x, y, 8.0f, 8.0f, 0.0f, 0xFF2B2B2B);
        if (!hudDrawSheet(HUD_TEX_TAB_HEAD, x, y, 8.0f, 8.0f, 0.0f, 0.0f, 16.0f, 16.0f, -1)) {
            hudRoundedRect(x + 1.0f, y + 1.0f, 6.0f, 6.0f, 0.0f, 0xFF808080);
        }
    }

    private static void hudDrawTabList(avn fr, float x, float y, int w, int h) {
        // Lunar's tab background default: 0x80000000.
        hudRoundedRect(x, y, w, h, 0.0f, hudOptColor(44, OPT_COLOR, 0x80000000));
        float cy = y;
        if (hudTabHeader != null) {
            int width = hudWidth(fr, hudTabHeader);
            hudDrawText(fr, hudTabHeader, x + w / 2.0f - width / 2.0f, cy, -1,
                    hudElementShadow[44], false, 40, HUD_CHROMA_WAVE, w, h);
            cy += 10.0f;
        }
        int rows = hudTabRows;
        for (int index = 0; index < hudTabCount; index++) {
            int column = index / 20;
            int row = index % 20;
            if (row >= rows || column >= hudTabColumns) {
                continue;
            }
            float px = x + column * hudTabColW + 2.0f;
            float py = cy + row * 9.0f;
            hudDrawTabHead(px, py);
            hudDrawText(fr, hudTabNames[index], px + 10.0f, py, hudTabColors[index],
                    hudElementShadow[44], false, 40, HUD_CHROMA_WAVE, w, h);
            String ping = hudTabPings[index] < 0 ? "--ms" : hudTabPings[index] + "ms";
            int pingW = hudWidth(fr, ping);
            hudDrawText(fr, ping, x + (column + 1) * hudTabColW - pingW - 2.0f, py,
                    hudPingColor(hudTabPings[index]), hudElementShadow[44], false, 40,
                    HUD_CHROMA_WAVE, w, h);
        }
        if (hudTabFooter != null) {
            int width = hudWidth(fr, hudTabFooter);
            hudDrawText(fr, hudTabFooter, x + w / 2.0f - width / 2.0f, y + h - 9.0f, -1,
                    hudElementShadow[44], false, 40, HUD_CHROMA_WAVE, w, h);
        }
    }

    private static void hudDrawTooltipPreview(avn fr, ave mc, float x, float y, int w, int h) {
        String type = hudOptString(46, OPT_TYPE, "HELD");
        if ("HELD".equalsIgnoreCase(type)) {
            hudRoundedRect(x, y, w, h, 0.0f, 0xF0100010);
            hudRoundedOutline(x, y, w, h, 0.0f, 1.0f, 0x505000FF);
            hudLoadLines(46);
            for (int l = 0; l < hudElementLineCount; l++) {
                String line = hudElementLines[l];
                if (line == null) {
                    continue;
                }
                hudDrawText(fr, line, x + 4.0f, y + 4.0f + l * 9.0f, -1, true, false, 40,
                        HUD_CHROMA_WAVE, w, h);
            }
            return;
        }
        if (mc == null || mc.h == null) {
            return;
        }
        bjh renderer = mc.ag();
        if (renderer == null) {
            return;
        }
        int mode = "ENDER_CHEST".equalsIgnoreCase(type) ? 1 : 2;
        bew player = mc.h;
        hudItemBegin();
        try {
            for (int slot = 0; slot < 27; slot++) {
                zx stack = hudInventoryStack(player, mode, slot);
                int col = slot % 9;
                int row = slot / 9;
                hudRoundedRect(x + col * 18.0f, y + row * 18.0f, 18.0f, 18.0f, 0.0f,
                        0x40000000);
                if (stack == null) {
                    continue;
                }
                hudFlushSolid();
                try {
                    renderer.a(stack, (int) x + col * 18 + 1, (int) y + row * 18 + 1);
                    renderer.a(fr, stack, (int) x + col * 18 + 1, (int) y + row * 18 + 1);
                } catch (Throwable ignored) {
                    // One bad stack hides its icon.
                }
            }
        } finally {
            hudItemEnd();
        }
        hudFlushSolid();
    }

    private static void hudDrawLocatorBar(avn fr, ave mc, float x, float y, int w, int h) {
        float yaw = mc == null || mc.h == null ? 0.0f : mc.h.y;
        float cx = x + w / 2.0f;
        float half = w / 2.0f - 2.0f;
        for (int k = 0; k < 16; k++) {
            float bearing = k * 22.5f;
            float rel = hudWrapDegrees(bearing - yaw);
            if (Math.abs(rel) > 90.0f) {
                continue;
            }
            float px = cx + (float) Math.sin(Math.toRadians(rel)) * half;
            hudRoundedRect(px, y + h - 4.0f, 1.0f, 2.0f, 0.0f, 0x80FFFFFF);
        }
        hudLocatorLetter(fr, "S", 0.0f, yaw, cx, half, y, h);
        hudLocatorLetter(fr, "W", 90.0f, yaw, cx, half, y, h);
        hudLocatorLetter(fr, "N", 180.0f, yaw, cx, half, y, h);
        hudLocatorLetter(fr, "E", 270.0f, yaw, cx, half, y, h);
        int max = hudOptInt(50, OPT_MAX_ENTRIES, 16);
        max = max < 1 ? 1 : (max > 32 ? 32 : max);
        int shown = 0;
        bew player = mc == null ? null : mc.h;
        if (player != null) {
            int beams = getBeamCount();
            for (int i = 0; i < beams && shown < max; i++) {
                hudLocatorMarker(cx, half, y, h, player, getBeamX(i), getBeamZ(i),
                        getBeamColor(i));
                shown++;
            }
            int borders = getBorderCount();
            for (int i = 0; i < borders && shown < max; i++) {
                hudLocatorMarker(cx, half, y, h, player, getBorderX(i), getBorderZ(i),
                        getBorderColor(i));
                shown++;
            }
        }
        hudRoundedRect(cx - 1.0f, y + 1.0f, 2.0f, h - 5.0f, 0.0f, -1);
    }

    private static void hudLocatorLetter(avn fr, String letter, float bearing, float yaw,
            float cx, float half, float y, float h) {
        float rel = hudWrapDegrees(bearing - yaw);
        if (Math.abs(rel) > 90.0f) {
            return;
        }
        float px = cx + (float) Math.sin(Math.toRadians(rel)) * half;
        int width = hudWidth(fr, letter);
        hudDrawText(fr, letter, px - width / 2.0f, y + 1.0f, 0xFFFFD24A, true, false, 40,
                HUD_CHROMA_WAVE, (int) (half * 2.0f), (int) h);
    }

    private static void hudLocatorMarker(float cx, float half, float y, float h,
            bew player, int markerX, int markerZ, int color) {
        double dx = markerX - player.s;
        double dz = markerZ - player.u;
        if (dx * dx + dz * dz < 0.01) {
            return;
        }
        float bearing = (float) Math.toDegrees(Math.atan2(-dx, dz));
        float rel = hudWrapDegrees(bearing - player.y);
        if (Math.abs(rel) > 90.0f) {
            return;
        }
        float px = cx + (float) Math.sin(Math.toRadians(rel)) * half;
        hudRoundedRect(px - 1.5f, y + h - 7.0f, 3.0f, 4.0f, 1.0f, color);
    }

    private static void hudDrawMinimap(avn fr, ave mc, float x, float y, int w, int h) {
        hudRoundedRect(x, y, w, h, 2.0f, 0x80101014);
        hudRoundedOutline(x, y, w, h, 2.0f, 1.0f, 0x60000000);
        for (float gx = x + 10.0f; gx < x + w; gx += 10.0f) {
            hudRoundedRect(gx, y + 1.0f, 1.0f, h - 2.0f, 0.0f, 0x20FFFFFF);
        }
        for (float gy = y + 10.0f; gy < y + h; gy += 10.0f) {
            hudRoundedRect(x + 1.0f, gy, w - 2.0f, 1.0f, 0.0f, 0x20FFFFFF);
        }
        if (mc == null || mc.h == null || mc.f == null) {
            return;
        }
        bew player = mc.h;
        float radiusBlocks = hudOptFloat(51, OPT_DOT_RADIUS, 32.0f);
        radiusBlocks = radiusBlocks < 8.0f ? 8.0f : (radiusBlocks > 128.0f ? 128.0f : radiusBlocks);
        float scale = (w / 2.0f) / radiusBlocks;
        double rad = Math.toRadians(player.y);
        float cos = (float) Math.cos(rad);
        float sin = (float) Math.sin(rad);
        java.util.List<pk> entities = mc.f.f;
        int limit = entities == null ? 0 : Math.min(entities.size(), 96);
        for (int i = 0; i < limit; i++) {
            pk entity = entities.get(i);
            if (entity == null || entity == player) {
                continue;
            }
            float dx = (float) (entity.s - player.s);
            float dz = (float) (entity.u - player.u);
            if (Math.abs(dx) > radiusBlocks || Math.abs(dz) > radiusBlocks) {
                continue;
            }
            float sx = -dx * cos - dz * sin;
            float sy = dx * sin - dz * cos;
            float px = x + w / 2.0f + sx * scale;
            float py = y + h / 2.0f + sy * scale;
            hudDrawMinimapMarker(entity, px, py);
        }
        int selfColor = hudOptColor(51, OPT_DOT_COLOR, -1);
        if (!hudDrawSheet(HUD_TEX_MARKER_INTEREST, x + w / 2.0f - 4.0f, y + h / 2.0f - 4.0f,
                8.0f, 8.0f, 0.0f, 0.0f, 64.0f, 64.0f, selfColor)) {
            hudRoundedRect(x + w / 2.0f - 2.0f, y + h / 2.0f - 2.0f, 4.0f, 4.0f, 2.0f,
                    selfColor);
        }
        hudMinimapCardinal(fr, "N", 180.0f, player.y, x, y, w, h);
        hudMinimapCardinal(fr, "E", 270.0f, player.y, x, y, w, h);
        hudMinimapCardinal(fr, "S", 0.0f, player.y, x, y, w, h);
        hudMinimapCardinal(fr, "W", 90.0f, player.y, x, y, w, h);
    }

    /**
     * One entity blip on the minimap, drawn with Lunar's waypoint marker art:
     * normal for players, info for mounts, danger for everything else; tinted by the
     * entity colour and shrunk to a blip.
     */
    private static void hudDrawMinimapMarker(pk entity, float px, float py) {
        String sheet;
        if (entity instanceof bew) {
            sheet = HUD_TEX_MARKER_NORMAL;
        } else if (entity instanceof pr) {
            sheet = HUD_TEX_MARKER_INFO;
        } else {
            sheet = HUD_TEX_MARKER_DANGER;
        }
        int color = hudEntityColor(entity);
        if (!hudDrawSheet(sheet, px - 3.0f, py - 3.0f, 6.0f, 6.0f,
                0.0f, 0.0f, 64.0f, 64.0f, color)) {
            hudRoundedRect(px - 1.5f, py - 1.5f, 3.0f, 3.0f, 1.5f, color);
        }
    }

    private static void hudMinimapCardinal(avn fr, String letter, float bearing, float yaw,
            float x, float y, int w, int h) {
        float rel = hudWrapDegrees(bearing - yaw);
        float px = x + w / 2.0f + (float) Math.sin(Math.toRadians(rel)) * (w / 2.0f - 6.0f);
        float py = y + h / 2.0f - (float) Math.cos(Math.toRadians(rel)) * (h / 2.0f - 6.0f);
        int width = hudWidth(fr, letter);
        hudDrawText(fr, letter, px - width / 2.0f, py - 3.0f, 0xFFFFD24A, true, false, 40,
                HUD_CHROMA_WAVE, w, h);
    }

    private static int hudEntityColor(pk entity) {
        String name = entity == null ? "" : entity.getClass().getSimpleName();
        int hash = name == null ? 0 : name.hashCode();
        int index = (hash & 0x7FFFFFFF) % 8;
        switch (index) {
            case 0: return 0xFFFF5555;
            case 1: return 0xFF55FF55;
            case 2: return 0xFF5555FF;
            case 3: return 0xFFFFFF55;
            case 4: return 0xFFFF55FF;
            case 5: return 0xFF55FFFF;
            case 6: return 0xFFFFAA00;
            default: return 0xFFAAAAAA;
        }
    }

    private static void hudDrawKnockbackGraph(avn fr, float x, float y, int w, int h) {
        hudRoundedRect(x, y, w, h, 2.0f, 0x60000000);
        hudRoundedRect(x, y + h - 1.0f, w, 1.0f, 0.0f, 0x60FFFFFF);
        hudRoundedRect(x, y, 1.0f, h, 0.0f, 0x60FFFFFF);
        int count = hudKbCount;
        if (count <= 1) {
            return;
        }
        float max = 0.05f;
        for (int n = 0; n < count; n++) {
            int slot = (hudKbHead - count + n + HUD_KB_SAMPLES * 2) % HUD_KB_SAMPLES;
            if (hudKbSpeed[slot] > max) {
                max = hudKbSpeed[slot];
            }
        }
        hudFlushSolid();
        GL11.glLineWidth(1.5f);
        GL11.glBegin(GL11.GL_LINES);
        try {
            float prevX = 0.0f;
            float prevY = 0.0f;
            for (int n = 0; n < count; n++) {
                int slot = (hudKbHead - count + n + HUD_KB_SAMPLES * 2) % HUD_KB_SAMPLES;
                float px = x + 1.0f + (w - 2.0f) * n / (float) (count - 1);
                float py = y + h - 2.0f - (h - 4.0f) * (hudKbSpeed[slot] / max);
                if (n > 0) {
                    setColor(hsbToRgb(0.33f * (1.0f - n / (float) count), 1.0f, 1.0f));
                    GL11.glVertex2f(prevX, prevY);
                    GL11.glVertex2f(px, py);
                }
                prevX = px;
                prevY = py;
            }
        } finally {
            GL11.glEnd();
            GL11.glLineWidth(1.0f);
        }
    }

    private static void hudDrawKnockbackTiming(avn fr, float x, float y, int w, int h) {
        ave mc = ave.A();
        bew player = mc == null ? null : mc.h;
        int hurt = player == null ? 0 : player.aD;
        hurt = hurt < 0 ? 0 : (hurt > 10 ? 10 : hurt);
        int ticks = 10 - hurt;
        hudRoundedRect(x, y + 10.0f, w, 3.0f, 1.0f, 0x60000000);
        hudRoundedRect(x + w * 0.2f, y + 10.0f, w * 0.2f, 3.0f, 1.0f, 0x8000FF00);
        if (hurt > 0) {
            hudRoundedRect(x + w * ticks / 10.0f - 1.0f, y + 8.0f, 2.0f, 6.0f, 0.0f,
                    0xFFFFD24A);
        }
        hudDrawText(fr, hurt > 0 ? "KB " + ticks + "t" : "KB --", x, y, -1, true, false, 40,
                HUD_CHROMA_WAVE, w, h);
    }

    private static void hudDrawTotemAnimation(avn fr, float x, float y, int w, int h) {
        long now = System.currentTimeMillis();
        long elapsed = now - hudTotemStartMillis;
        if (elapsed < 0L || elapsed > 1000L) {
            return;
        }
        float phase = elapsed / 1000.0f;
        for (int k = 0; k < 3; k++) {
            float local = phase - k * 0.18f;
            if (local <= 0.0f || local >= 1.0f) {
                continue;
            }
            float radius = local * 46.0f;
            int alpha = (int) ((1.0f - local) * 180.0f);
            int color = (alpha << 24) | (k == 1 ? 0x00FF88 : 0xFFD24A);
            hudRoundedRect(x + w / 2.0f - radius, y + h / 2.0f - radius,
                    radius * 2.0f, radius * 2.0f, radius, color);
        }
        String text = "TOTEM";
        int width = hudWidth(fr, text);
        hudDrawText(fr, text, x + w / 2.0f - width / 2.0f, y + h / 2.0f - 4.0f,
                0xFFFFD24A, true, false, 40, HUD_CHROMA_WAVE, w, h);
    }

    private static void hudDrawStickyNotes(avn fr, float x, float y, int w, int h) {
        hudRoundedRect(x, y, w, h, 1.0f, 0xFFFFF2A8);
        hudRoundedOutline(x, y, w, h, 1.0f, 1.0f, 0xFFD9C56A);
        hudLoadLines(59);
        int color = hudOptColor(59, OPT_COLOR, 0xFF3A2E00);
        for (int l = 0; l < hudElementLineCount; l++) {
            if (hudElementLines[l] == null) {
                continue;
            }
            hudDrawText(fr, hudElementLines[l], x + 4.0f, y + 3.0f + l * 9.0f, color,
                    false, false, 40, HUD_CHROMA_WAVE, w, h);
        }
    }

    private static void hudDrawHotbar(avn fr, ave mc, float x, float y) {
        bew player = mc == null ? null : mc.h;
        bjh renderer = mc == null ? null : mc.ag();
        if (player == null || renderer == null || player.bi == null || player.bi.a == null) {
            return;
        }
        boolean bounds = hudOptBool(60, OPT_SLOT_BOUNDS, true);
        int slotColor = hudOptColor(60, OPT_SLOT_COLOR, 0x60000000);
        boolean keyLabels = hudOptBool(60, OPT_SHOW_NAME, true);
        hudItemBegin();
        try {
            for (int slot = 0; slot < 9; slot++) {
                float sx = x + slot * 20.0f;
                if (bounds) {
                    hudRoundedRect(sx, y, 18.0f, 18.0f, 2.0f, slotColor);
                }
                if (slot == player.bi.c) {
                    hudRoundedOutline(sx, y, 18.0f, 18.0f, 2.0f, 1.0f, ACCENT);
                }
                zx stack = slot < player.bi.a.length ? player.bi.a[slot] : null;
                if (stack != null) {
                    hudFlushSolid();
                    try {
                        renderer.a(stack, (int) sx + 1, (int) y + 1);
                        renderer.a(fr, stack, (int) sx + 1, (int) y + 1);
                    } catch (Throwable ignored) {
                        // One bad stack hides its icon.
                    }
                }
            }
        } finally {
            hudItemEnd();
        }
        if (!keyLabels) {
            hudFlushSolid();
        }
        if (keyLabels) {
            // After the item pass: hudDrawText leaves GL_TEXTURE_2D disabled.
            for (int slot = 0; slot < 9; slot++) {
                hudDrawText(fr, Integer.toString(slot + 1), x + slot * 20.0f + 1.0f, y + 11.0f,
                        0xFFFFFFFF, true, false, 40, HUD_CHROMA_WAVE, 18, 18);
            }
        }
    }

    /**
     * Inventory HUD, Lunar InventoryHud geometry: the 27 main-inventory slots as a
     * 9x3 grid of 2x item icons at (1 + col*17.75, 0.5 + row*18) inside a 320x107 box.
     * The vanilla container background is a texture Lunar draws from
     * {@code textures/gui/container/inventory.png} (region 7,83,162,54); this helper has
     * no texture path, so the grid branch's exact line positions are drawn instead.
     */
    private static void hudDrawInventoryHud(avn fr, ave mc, float x, float y) {
        bew player = mc == null ? null : mc.h;
        bjh renderer = mc == null ? null : mc.ag();
        if (player == null || renderer == null || player.bi == null) {
            return;
        }
        zx[] main = player.bi.a;
        boolean empty = true;
        for (int slot = 9; slot < 36 && main != null && slot < main.length; slot++) {
            zx stack = main[slot];
            if (stack != null && stack.b > 0) {
                empty = false;
                break;
            }
        }
        if (empty && !hudOptBool(61, OPT_SHOW_LABEL, true) && !hudEditorOpen) {
            return;
        }
        if (hudOptBool(61, OPT_SHOW_TITLE, true)) {          // background
            int gridColor = hudOptColor(61, OPT_DOT_COLOR, 0x80000000);
            hudRoundedRect(x, y, 320.0f, 107.0f, 0.0f,
                    hudOptColor(61, OPT_COLOR, 0xC0000000));
            if (hudOptBool(61, OPT_SHOW_ICON, true)) {       // grid
                hudRoundedRect(x + 2.0f, y + 36.0f, 1.0f, 107.0f - 36.0f, 0.0f, gridColor);
                hudRoundedRect(x + 317.5f, y + 36.0f, 1.0f, 107.0f - 36.0f, 0.0f, gridColor);
                for (int i = 1; i < 9; i++) {
                    hudRoundedRect(x + i * 35.5f, y + 2.0f, 1.0f, 107.0f - 4.0f, 0.0f,
                            gridColor);
                }
            }
        }
        hudItemBegin();
        try {
            for (int index = 0; index < 27; index++) {
                int slot = 9 + index;
                zx stack = main == null || slot >= main.length ? null : main[slot];
                if (stack == null || stack.b <= 0) {
                    continue;
                }
                int col = index % 9;
                int row = index / 9;
                hudFlushSolid();
                GL11.glPushMatrix();
                try {
                    GL11.glTranslatef(x + 1.0f + col * 17.75f, y + 0.5f + row * 18.0f, 0.0f);
                    GL11.glScalef(2.0f, 2.0f, 1.0f);
                    renderer.a(stack, 0, 0);
                    renderer.a(fr, stack, 0, 0);
                } finally {
                    GL11.glPopMatrix();
                }
            }
        } catch (Throwable ignored) {
            // One bad stack hides its icon, not the HUD.
        } finally {
            hudItemEnd();
        }
        hudFlushSolid();
    }

    private static void hudInventorySlot(avn fr, bjh renderer, zx stack, float x, float y) {
        hudRoundedRect(x, y, 18.0f, 18.0f, 0.0f, 0x40000000);
        if (stack == null) {
            return;
        }
        hudFlushSolid();
        try {
            renderer.a(stack, (int) x + 1, (int) y + 1);
            renderer.a(fr, stack, (int) x + 1, (int) y + 1);
        } catch (Throwable ignored) {
            // One bad stack hides its icon.
        }
    }

    private static void hudDrawPotionTimers(avn fr, float x, float y, int w, int h) {
        hudLoadLines(62);
        for (int n = 0; n < hudPotionTimerCount; n++) {
            String line = hudElementLines[n];
            float rowY = y + n * 12.0f;
            if (line != null) {
                hudDrawText(fr, line, x + 4.0f, rowY, hudElementLineColors[n],
                        hudElementShadow[62], hudElementChroma[62],
                        hudElementChromaSpeed[62], hudElementChromaType[62], w, h);
            }
            hudRoundedRect(x + 4.0f, rowY + 9.0f, w - 8.0f, 2.0f, 0.0f, 0x40000000);
            int top = hudPotionTimerTop[n];
            float fraction = top <= 0 ? 1.0f : hudPotionTimerLeft[n] / (float) top;
            fraction = fraction < 0.0f ? 0.0f : (fraction > 1.0f ? 1.0f : fraction);
            hudRoundedRect(x + 4.0f, rowY + 9.0f, (w - 8.0f) * fraction, 2.0f, 0.0f,
                    hudPotionColor(hudPotionTimerIds[n]));
        }
    }

    private static void hudDrawScoreboardCompact(avn fr, float x, float y, int w, int h) {
        int rows = hudScoreboardRowCount;
        int headerColor = hudOptColor(65, OPT_COLOR, HUD_SCOREBOARD_COLOR);
        boolean scores = hudOptBool(65, OPT_SHOW_LABEL, false);
        hudRoundedRect(x, y, w, h, HUD_CORNER_RADIUS, headerColor);
        if (hudElementBorder[65]) {
            hudRoundedOutline(x, y, w, h, HUD_CORNER_RADIUS, hudBorderThickness[65],
                    hudElementBorderColor[65]);
        }
        String title = hudScoreboardTitle;
        float rowY = y + 1.0f;
        if (title != null && !title.isEmpty()) {
            int titleW = hudWidth(fr, title);
            hudDrawText(fr, title, x + w / 2.0f - titleW / 2.0f, rowY, -1,
                    hudElementShadow[65], false, 40, HUD_CHROMA_WAVE, w, h);
            rowY += 9.0f;
        }
        for (int i = 0; i < rows; i++) {
            String name = hudScoreboardNames[i];
            if (name == null) {
                continue;
            }
            String text = scores ? name + ": " + hudScoreboardScores[i] : name;
            int textW = hudWidth(fr, text);
            hudDrawText(fr, text, x + w - 2.0f - textW, rowY + i * 9.0f, -1,
                    hudElementShadow[65], false, 40, HUD_CHROMA_WAVE, w, h);
        }
    }

    private static float hudWrapDegrees(float angle) {
        float value = angle % 360.0f;
        if (value > 180.0f) {
            value -= 360.0f;
        } else if (value < -180.0f) {
            value += 360.0f;
        }
        return value;
    }

    private static void hudItemBegin() {
        hudFlushSolid();
        hudItemPrevTexture = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);
        hudItemPrevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
        hudItemPrevLighting = GL11.glIsEnabled(GL11.GL_LIGHTING);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glEnable(GL11.GL_DEPTH_TEST);
        GL11.glDisable(GL11.GL_LIGHTING);
    }

    private static void hudItemEnd() {
        restoreEnabled(GL11.GL_TEXTURE_2D, hudItemPrevTexture);
        restoreEnabled(GL11.GL_DEPTH_TEST, hudItemPrevDepth);
        restoreEnabled(GL11.GL_LIGHTING, hudItemPrevLighting);
    }

    // ---- OneClient HUD elements: data sources and drawing --------------------------------
    // Indices 23..33 of the element table, per research/71 §6. Every source is read behind
    // a try/catch or an explicit bound: a missing API or a hostile NBT blob hides the
    // element, it never takes the HUD down.

    /** Per-redraw live sampling: TPS ring, mouse trail, item diff, entity census. */
    private static void hudUpdateLiveData(ave mc, long now) {
        try {
            hudUpdateTps(mc, now);
            hudUpdatePingSamples(mc, now);
            hudUpdateMouseTrail(now);
            hudUpdateItemTracker(mc, now);
            hudUpdateEntityCount(mc, now);
            hudUpdateKnockback(mc, now);
            hudUpdateTotem(mc, now);
            hudUpdateStopwatch(mc, now);
        } catch (Throwable ignored) {
            // Live data is decorative: never trip the helper fail-safe.
        }
    }

    /** Samples horizontal knockback speed while the player is hurt, into a bounded ring. */
    private static void hudUpdateKnockback(ave mc, long now) {
        if (!hudElementEnabled[53] && !hudElementEnabled[54]) {
            return;
        }
        bew player = mc == null ? null : mc.h;
        if (player == null || player.aD <= 0) {
            return;
        }
        if (now - hudKbLastMillis < 10L && hudKbCount > 0) {
            return;
        }
        hudKbLastMillis = now;
        float speed = (float) Math.sqrt(player.v * player.v + player.x * player.x);
        int slot = hudKbHead % HUD_KB_SAMPLES;
        hudKbSpeed[slot] = speed;
        hudKbHead++;
        if (hudKbCount < HUD_KB_SAMPLES) {
            hudKbCount++;
        }
    }

    /** Detects a totem pop by the inventory count dropping while the player is hurt. */
    private static void hudUpdateTotem(ave mc, long now) {
        if (!hudElementEnabled[58]) {
            // Fresh snapshot when re-enabled: no phantom pop from a stale count.
            hudTotemLastCount = -1;
            return;
        }
        bew player = mc == null ? null : mc.h;
        if (player == null || player.bi == null) {
            hudTotemLastCount = -1;
            return;
        }
        int count = hudCountTotems(player.bi.a) + hudCountTotems(player.bi.b);
        float health = hudHealth(player);
        boolean revived = health >= 0.0f && hudTotemLastHealth >= 0.0f
                && health > hudTotemLastHealth + 0.5f;
        if (hudTotemLastCount >= 0 && count < hudTotemLastCount
                && (player.aD > 0 || revived)) {
            hudTotemStartMillis = now;
            hudTotemUntilMillis = now + 1000L;
        }
        hudTotemLastCount = count;
        hudTotemLastHealth = health;
    }

    private static int hudCountTotems(zx[] stacks) {
        if (stacks == null) {
            return 0;
        }
        int count = 0;
        for (int i = 0; i < stacks.length; i++) {
            zx stack = stacks[i];
            if (stack == null || stack.b() == null) {
                continue;
            }
            try {
                if ("item.totem".equals(stack.b().c())) {
                    count += stack.b;
                }
            } catch (Throwable ignored) {
                // One unreadable stack does not stop the count.
            }
        }
        return count;
    }

    private static void hudUpdateStopwatch(ave mc, long now) {
        if (!hudElementEnabled[48]) {
            if (hudStopwatchRunning) {
                hudStopwatchAccumMillis = hudStopwatchElapsed();
                hudStopwatchRunning = false;
            }
            return;
        }
        if (!hudStopwatchRunning) {
            hudStopwatchRunning = true;
            hudStopwatchStartMillis = now;
        }
        int auto = hudOptInt(48, OPT_INTERVAL, 0);
        if (auto != hudStopwatchLastAuto) {
            hudStopwatchLastAuto = auto;
            hudStopwatchAccumMillis = 0L;
            hudStopwatchStartMillis = now;
        }
        if (auto > 0 && hudStopwatchElapsed() >= auto * 1000L) {
            hudStopwatchAccumMillis = 0L;
            hudStopwatchStartMillis = now;
        }
    }

    private static void hudUpdateTps(ave mc, long now) {
        if (mc == null || mc.f == null) {
            return;
        }
        long ticks = mc.f.K();
        if (hudTpsLastMillis == 0L) {
            hudTpsLastMillis = now;
            hudTpsLastTicks = ticks;
            return;
        }
        long elapsed = now - hudTpsLastMillis;
        if (elapsed < 1000L || elapsed < 0L) {
            return;
        }
        long deltaTicks = ticks - hudTpsLastTicks;
        hudTpsLastMillis = now;
        hudTpsLastTicks = ticks;
        float tps = (float) (deltaTicks * 1000.0 / elapsed);
        if (tps < 0.0f) {
            tps = 0.0f;
        } else if (tps > 20.0f) {
            tps = 20.0f;
        }
        hudTpsRing[hudTpsRingHead % hudTpsRing.length] = tps;
        hudTpsRingHead++;
        if (hudTpsRingCount < hudTpsRing.length) {
            hudTpsRingCount++;
        }
        int window = hudOptInt(23, OPT_WINDOW, 1);
        if (window < 1) {
            window = 1;
        } else if (window > hudTpsRing.length) {
            window = hudTpsRing.length;
        }
        int samples = Math.min(hudTpsRingCount, window);
        float sum = 0.0f;
        float low = 20.0f;
        for (int n = 0; n < samples; n++) {
            float sample = hudTpsRing[(hudTpsRingHead - 1 - n + hudTpsRing.length * 2)
                    % hudTpsRing.length];
            sum += sample;
            if (sample < low) {
                low = sample;
            }
        }
        hudTpsValue = tps;
        hudTpsAverage = samples == 0 ? tps : sum / samples;
        hudTpsLow = samples == 0 ? tps : low;
    }

    /** Green at 20 TPS through red at 15, only inside the value when colour-by-value is on. */
    private static int hudTpsColor() {
        float t = (hudTpsValue - 15.0f) / 5.0f;
        if (!(t >= 0.0f)) {
            t = 0.0f;
        } else if (t > 1.0f) {
            t = 1.0f;
        }
        return hsbToRgb(0.33f * t, 1.0f, 1.0f);
    }

    private static String hudTpsText(String format, int decimals) {
        int places = decimals < 0 ? 0 : (decimals > 2 ? 2 : decimals);
        String template = format == null || format.isEmpty() ? "TPS: #tps" : format;
        String out = hudReplaceToken(template, "#tps", hudFormatDecimal(hudTpsValue, places));
        out = hudReplaceToken(out, "#avg", hudFormatDecimal(hudTpsAverage, places));
        return hudReplaceToken(out, "#low", hudFormatDecimal(hudTpsLow, places));
    }

    /** Replaces up to 8 occurrences of a token, no regex, no unbounded loop. */
    private static String hudReplaceToken(String text, String token, String value) {
        if (text == null || token == null || token.isEmpty()) {
            return text;
        }
        String out = text;
        int guard = 0;
        int at;
        while (guard < 8 && (at = out.indexOf(token)) >= 0) {
            out = out.substring(0, at) + value + out.substring(at + token.length());
            guard++;
        }
        return out;
    }

    private static String hudFormatDecimal(float value, int decimals) {
        int factor = decimals <= 0 ? 1 : (decimals == 1 ? 10 : 100);
        int scaled = Math.round(value * factor);
        if (decimals <= 0) {
            return Integer.toString(scaled);
        }
        StringBuilder sb = new StringBuilder(8);
        if (scaled < 0) {
            sb.append('-');
            scaled = -scaled;
        }
        sb.append(scaled / factor).append('.');
        int frac = scaled % factor;
        if (decimals == 2 && frac < 10) {
            sb.append('0');
        }
        sb.append(frac);
        return sb.toString();
    }

    /** Number of block placements in the sliding window (right-click edges on a block). */
    private static int hudBlockPlaceCount(int intervalMs) {
        int interval = intervalMs < 250 ? 250 : (intervalMs > 5000 ? 5000 : intervalMs);
        long now = System.currentTimeMillis();
        int count = 0;
        int cap = hudRightClicks.length;
        for (int i = 0; i < cap; i++) {
            int slot = (hudRightClickHead - 1 - i + cap * 2) % cap;
            long stamp = hudRightClicks[slot];
            if (stamp <= 0L || now - stamp > interval) {
                break;
            }
            if (hudRightClickBlock[slot]) {
                count++;
            }
        }
        return count;
    }

    private static boolean hudHeldIsBlock(ave mc) {
        try {
            zx held = mc == null || mc.h == null ? null : mc.h.bA();
            return held != null && held.b() != null && afh.a(held.b()) != null;
        } catch (Throwable t) {
            return false;
        }
    }

    private static void hudUpdateMouseTrail(long now) {
        if (!hudElementEnabled[24]) {
            return;
        }
        int dx;
        int dy;
        try {
            boolean raw = hudOptBool(24, OPT_RAW_INPUT, false);
            dx = raw ? Mouse.getEventDX() : Mouse.getDX();
            dy = raw ? Mouse.getEventDY() : Mouse.getDY();
        } catch (Throwable t) {
            return;
        }
        float scale = hudOptFloat(24, OPT_SCALE, 60.0f);
        float box = scale < 20.0f ? 20.0f : (scale > 120.0f ? 120.0f : scale);
        float radius = box / 2.0f - 2.0f;
        if (radius < 2.0f) {
            radius = 2.0f;
        }
        float hx = hudMouseLastX + dx * scale / 60.0f;
        float hy = hudMouseLastY + dy * scale / 60.0f;
        if (hx < -radius) {
            hx = -radius;
        } else if (hx > radius) {
            hx = radius;
        }
        if (hy < -radius) {
            hy = -radius;
        } else if (hy > radius) {
            hy = radius;
        }
        hudMouseLastX = hx;
        hudMouseLastY = hy;
        int slot = hudMouseHead % HUD_MOUSE_POINTS;
        hudMouseX[slot] = hx;
        hudMouseY[slot] = hy;
        hudMouseTime[slot] = now;
        hudMouseHead++;
        if (hudMouseCount < HUD_MOUSE_POINTS) {
            hudMouseCount++;
        }
    }

    private static void hudDrawMouseStrokes(avn fr, float x, float y, int w, int h) {
        long now = System.currentTimeMillis();
        float snakeMs = hudOptFloat(24, OPT_SNAKE_MS, 750.0f);
        if (snakeMs < 100.0f) {
            snakeMs = 100.0f;
        } else if (snakeMs > 3000.0f) {
            snakeMs = 3000.0f;
        }
        float dotRadius = hudOptFloat(24, OPT_DOT_RADIUS, 9.0f);
        if (dotRadius < 1.0f) {
            dotRadius = 1.0f;
        } else if (dotRadius > 30.0f) {
            dotRadius = 30.0f;
        }
        float thickness = hudOptFloat(24, OPT_SNAKE_THICKNESS, 5.0f);
        if (thickness < 1.0f) {
            thickness = 1.0f;
        } else if (thickness > 15.0f) {
            thickness = 15.0f;
        }
        boolean snake = "SNAKE".equalsIgnoreCase(hudOptString(24, OPT_DOT_TYPE, "DOT"));
        boolean drawHead = hudOptBool(24, OPT_DRAW_HEAD, true);
        int dotColor = hudOptColor(24, OPT_DOT_COLOR, 0xFFFF5555);
        int headColor = hudOptColor(24, OPT_HEAD_COLOR, 0xFF55FFFF);
        float cx = x + w / 2.0f;
        float cy = y + h / 2.0f;
        hudRoundedRect(cx - dotRadius / 2.0f, cy - dotRadius / 2.0f, dotRadius, dotRadius,
                dotRadius / 2.0f, dotColor);
        if (snake && hudMouseCount > 1) {
            hudFlushSolid();
            GL11.glLineWidth(thickness);
            GL11.glBegin(GL11.GL_LINES);
            try {
                for (int n = 0; n + 1 < hudMouseCount; n++) {
                    int newest = (hudMouseHead - 1 - n + HUD_MOUSE_POINTS * 2) % HUD_MOUSE_POINTS;
                    int older = (hudMouseHead - 2 - n + HUD_MOUSE_POINTS * 2) % HUD_MOUSE_POINTS;
                    long age = now - hudMouseTime[newest];
                    if (age < 0L || age > snakeMs) {
                        continue;
                    }
                    float fade = 1.0f - age / snakeMs;
                    setColor(withAlpha(dotColor, fade));
                    GL11.glVertex2f(cx + hudMouseX[older], cy + hudMouseY[older]);
                    GL11.glVertex2f(cx + hudMouseX[newest], cy + hudMouseY[newest]);
                }
            } finally {
                GL11.glEnd();
                GL11.glLineWidth(1.0f);
            }
        }
        if (drawHead && hudMouseCount > 0) {
            int newest = (hudMouseHead - 1 + HUD_MOUSE_POINTS * 2) % HUD_MOUSE_POINTS;
            hudRoundedRect(cx + hudMouseX[newest] - 2.0f, cy + hudMouseY[newest] - 2.0f,
                    4.0f, 4.0f, 2.0f, headColor);
        }
    }

    private static void hudUpdateItemTracker(ave mc, long now) {
        if (!hudElementEnabled[26]) {
            // Fresh snapshot next time it is enabled: no phantom deltas.
            hudTrackerLastTick = -1L;
            return;
        }
        if (mc == null || mc.f == null || mc.h == null
                || mc.h.bi == null || mc.h.bi.a == null) {
            return;
        }
        long tick = mc.f.K();
        if (tick == hudTrackerLastTick) {
            return;
        }
        boolean first = hudTrackerLastTick < 0L;
        hudTrackerLastTick = tick;
        zx[] slots = mc.h.bi.a;
        for (int slot = 0; slot < HUD_TRACKER_SLOTS && slot < slots.length; slot++) {
            zx stack = slots[slot];
            String name = stack == null ? null : hudShort(stack.q());
            int count = stack == null ? 0 : stack.b;
            String prev = hudTrackerPrevNames[slot];
            int prevCount = hudTrackerPrevCounts[slot];
            if (!first) {
                if (name == null) {
                    if (prev != null && prevCount > 0) {
                        hudTrackerAdd(prev, -prevCount, null, now);
                    }
                } else if (!name.equals(prev)) {
                    if (prev != null && prevCount > 0) {
                        hudTrackerAdd(prev, -prevCount, null, now);
                    }
                    if (count > 0) {
                        hudTrackerAdd(name, count, stack, now);
                    }
                } else if (count != prevCount) {
                    hudTrackerAdd(name, count - prevCount, stack, now);
                }
            }
            hudTrackerPrevNames[slot] = name;
            hudTrackerPrevCounts[slot] = count;
        }
        hudTrackerExpire(now);
    }

    private static void hudTrackerAdd(String label, int delta, zx stack, long now) {
        if (label == null || delta == 0) {
            return;
        }
        if (hudOptBool(26, OPT_COMBINE, true)) {
            for (int i = 0; i < hudTrackerCount; i++) {
                if (label.equals(hudTrackerLabels[i])
                        && (hudTrackerDeltas[i] > 0) == (delta > 0)) {
                    hudTrackerDeltas[i] += delta;
                    hudTrackerBorn[i] = now;
                    if (stack != null) {
                        hudTrackerStacks[i] = stack;
                    }
                    if (hudTrackerDeltas[i] == 0) {
                        hudTrackerRemove(i);
                    }
                    return;
                }
            }
        }
        if (hudTrackerCount >= HUD_TRACKER_MAX) {
            hudTrackerRemove(0);
        }
        int maxEntries = hudOptInt(26, OPT_MAX_ENTRIES, 5);
        if (maxEntries < 1) {
            maxEntries = 1;
        } else if (maxEntries > HUD_TRACKER_MAX) {
            maxEntries = HUD_TRACKER_MAX;
        }
        while (hudTrackerCount >= maxEntries) {
            hudTrackerRemove(0);
        }
        int slot = hudTrackerCount++;
        hudTrackerLabels[slot] = label;
        hudTrackerDeltas[slot] = delta;
        hudTrackerStacks[slot] = stack;
        hudTrackerBorn[slot] = now;
    }

    private static void hudTrackerRemove(int index) {
        for (int i = index; i < hudTrackerCount - 1; i++) {
            hudTrackerLabels[i] = hudTrackerLabels[i + 1];
            hudTrackerDeltas[i] = hudTrackerDeltas[i + 1];
            hudTrackerStacks[i] = hudTrackerStacks[i + 1];
            hudTrackerBorn[i] = hudTrackerBorn[i + 1];
        }
        int last = hudTrackerCount - 1;
        hudTrackerLabels[last] = null;
        hudTrackerDeltas[last] = 0;
        hudTrackerStacks[last] = null;
        hudTrackerBorn[last] = 0L;
        hudTrackerCount = last;
    }

    private static void hudTrackerExpire(long now) {
        float seconds = hudOptFloat(26, OPT_DISPLAY_TIME, 5.0f);
        if (seconds < 1.0f) {
            seconds = 1.0f;
        } else if (seconds > 30.0f) {
            seconds = 30.0f;
        }
        long ttl = (long) (seconds * 1000.0f);
        int i = 0;
        while (i < hudTrackerCount) {
            if (now - hudTrackerBorn[i] > ttl || now < hudTrackerBorn[i]) {
                hudTrackerRemove(i);
            } else {
                i++;
            }
        }
    }

    /** Fills the tracker line table in display order; called from the measure pass. */
    private static void hudTrackerBuildLines() {
        boolean newestFirst = hudOptBool(26, OPT_NEWEST_FIRST, true);
        boolean showName = hudOptBool(26, OPT_SHOW_NAME, true);
        boolean showIcon = hudOptBool(26, OPT_SHOW_ICON, true);
        int gained = hudOptColor(26, OPT_GAINED_COLOR, 0xFF55FF55);
        int lost = hudOptColor(26, OPT_LOST_COLOR, 0xFFFF5555);
        for (int n = 0; n < hudTrackerCount; n++) {
            int i = newestFirst ? hudTrackerCount - 1 - n : n;
            hudTrackerOrder[n] = i;
            int delta = hudTrackerDeltas[i];
            String text = (delta > 0 ? "+" + delta : Integer.toString(delta))
                    + (showName ? " " + hudTrackerLabels[i] : "");
            hudTrackerLines[n] = showIcon ? "  " + text : text;
            hudTrackerLineColors[n] = delta >= 0 ? gained : lost;
        }
    }

    private static void hudDrawItemTracker(avn fr, ave mc, float x, float y, int w, int h) {
        hudDrawLines(fr, 26, x, y, w, h);
        if (!hudOptBool(26, OPT_SHOW_ICON, true)) {
            return;
        }
        bjh renderer = mc.ag();
        int n = hudTrackerCount;
        if (renderer == null || n <= 0) {
            return;
        }
        int lineH = fr.a;
        int total = n * lineH;
        for (int k = 0; k < n; k++) {
            zx stack = hudTrackerStacks[hudTrackerOrder[k]];
            if (stack == null) {
                continue;
            }
            float ty = n == 1 ? y + h / 1.88f - lineH / 2.0f + 0.5f
                    : y + (h / 2.0f - (total + n) / 2.0f + 1.0f) + k * (lineH + 1);
            hudFlushSolid();
            GL11.glPushMatrix();
            try {
                renderer.a(stack, (int) x + 4, (int) ty);
            } catch (Throwable ignored) {
                // One bad stack hides its icon, not the HUD.
            } finally {
                GL11.glPopMatrix();
            }
        }
    }

    private static void hudItemLoreLines(bew player) {
        if (player == null) {
            return;
        }
        zx held = player.bA();
        if (held == null) {
            return;
        }
        boolean showName = hudOptBool(27, OPT_SHOW_NAME, true);
        boolean removeEmpty = hudOptBool(27, OPT_REMOVE_EMPTY, true);
        int maxLines = hudOptInt(27, OPT_MAX_LINES, 0);
        int color = hudOptColor(27, OPT_LINE_COLOR, -1);
        int limit = maxLines <= 0 ? HUD_MAX_ELEMENT_LINES
                : Math.min(maxLines, HUD_MAX_ELEMENT_LINES);
        if (showName && hudElementLineCount < limit) {
            hudAddLine(hudShort(held.q()), color);
        }
        try {
            dn tag = held.o();
            dn display = tag == null ? null : tag.m("display");
            du lore = display == null ? null : display.c("Lore", 8);
            if (lore == null) {
                return;
            }
            int count = lore.c();
            for (int i = 0; i < count && hudElementLineCount < limit; i++) {
                String line = hudStripFormatting(lore.f(i));
                if (removeEmpty && line.trim().isEmpty()) {
                    continue;
                }
                hudAddLine(line, color);
            }
        } catch (Throwable ignored) {
            // Malformed NBT: show what was already collected.
        }
    }

    private static String hudInGameTime() {
        ave mc = ave.A();
        long time = mc == null || mc.f == null ? 0L : mc.f.L();
        long dayTicks = ((time % 24000L) + 24000L) % 24000L;
        // 24000 ticks per day = 1440 in-game minutes; tick 0 is 06:00.
        int minutes = (int) (((dayTicks + 6000L) % 24000L) * 1440L / 24000L);
        int hour = minutes / 60;
        int minute = minutes % 60;
        if (hudOptBool(28, OPT_TWELVE_HOUR, false)) {
            int h12 = hour % 12;
            if (h12 == 0) {
                h12 = 12;
            }
            return h12 + ":" + hudPad2(minute) + (hour < 12 ? " AM" : " PM");
        }
        return hudPad2(hour) + ":" + hudPad2(minute);
    }

    /** Sets the arbitrary label; {@code \n} splits lines, capped at 4 lines of 64 chars. */
    public static void setHudCustomText(String text) {
        String value = text == null ? "" : text.replace("\r\n", "\n").replace('\r', '\n');
        StringBuilder sb = new StringBuilder(Math.min(value.length(), 4 * 64));
        int lines = 0;
        int start = 0;
        while (lines < 4 && start <= value.length()) {
            int nl = value.indexOf('\n', start);
            String line = nl < 0 ? value.substring(start) : value.substring(start, nl);
            if (lines > 0) {
                sb.append('\n');
            }
            sb.append(truncate(line, 64));
            lines++;
            if (nl < 0) {
                break;
            }
            start = nl + 1;
        }
        hudCustomText = sb.toString();
        hudMarkDirty();
    }

    public static String getHudCustomText() {
        return hudCustomText;
    }

    private static void hudCustomTextLines(int color) {
        String text = hudCustomText;
        if (text == null || text.isEmpty()) {
            text = hudOptString(29, OPT_TEXT, "ojbs");
        }
        String mode = hudOptString(29, OPT_CASE, "NONE");
        int start = 0;
        int lines = 0;
        while (lines < 4 && start <= text.length()) {
            int nl = text.indexOf('\n', start);
            String line = nl < 0 ? text.substring(start) : text.substring(start, nl);
            if ("UPPER".equalsIgnoreCase(mode)) {
                line = line.toUpperCase(java.util.Locale.ROOT);
            } else if ("LOWER".equalsIgnoreCase(mode)) {
                line = line.toLowerCase(java.util.Locale.ROOT);
            }
            hudAddLine(line, color);
            lines++;
            if (nl < 0) {
                break;
            }
            start = nl + 1;
        }
    }

    /**
     * Coordinates C: loaded renderer chunks from ViewFrustum.renderChunks through
     * RenderGlobal's private viewFrustum, else the chunk provider's loaded count.
     * -1 when neither is reachable.
     */
    private static int hudChunkCount(ave mc) {
        if (mc == null) {
            return -1;
        }
        try {
            hudResolveGameFields();
            Object frustum = hudFieldValue(hudViewFrustumField, mc.g);
            if (frustum instanceof bga && ((bga) frustum).f != null) {
                return ((bga) frustum).f.length;
            }
        } catch (Throwable ignored) {
        }
        try {
            return mc.f == null || mc.f.N() == null ? -1 : mc.f.N().g();
        } catch (Throwable t) {
            return -1;
        }
    }

    /** Rendered chunk count for the C counter: the F3 "C: n/m" field, else the provider. */
    private static int hudRenderedChunkCount(ave mc) {
        try {
            String debug = mc == null ? null : mc.C;
            if (debug != null) {
                int at = debug.indexOf("C: ");
                if (at >= 0) {
                    int start = at + 3;
                    int end = start;
                    while (end < debug.length() && end - start < 9
                            && Character.isDigit(debug.charAt(end))) {
                        end++;
                    }
                    if (end > start) {
                        return Integer.parseInt(debug.substring(start, end));
                    }
                }
            }
            return mc == null || mc.f == null ? 0 : mc.f.N().g();
        } catch (Throwable t) {
            return 0;
        }
    }

    private static void hudUpdateEntityCount(ave mc, long now) {
        if (mc == null || mc.f == null) {
            return;
        }
        if (hudEntityLastMillis != 0L && now >= hudEntityLastMillis
                && now - hudEntityLastMillis < 500L) {
            return;
        }
        hudEntityLastMillis = now;
        java.util.List<pk> entities = mc.f.f;
        hudEntityTotal = entities == null ? 0 : entities.size();
        for (int i = 0; i < hudEntityTypeCount; i++) {
            hudEntityNames[i] = null;
            hudEntityCounts[i] = 0;
        }
        hudEntityTypeCount = 0;
        if (entities == null) {
            return;
        }
        int limit = Math.min(entities.size(), HUD_ENTITY_SCAN_CAP);
        for (int i = 0; i < limit; i++) {
            pk entity = entities.get(i);
            if (entity == null) {
                continue;
            }
            String name = entity.getClass().getSimpleName();
            if (name == null || name.isEmpty()) {
                name = "Entity";
            }
            int slot = -1;
            for (int k = 0; k < hudEntityTypeCount; k++) {
                if (name.equals(hudEntityNames[k])) {
                    slot = k;
                    break;
                }
            }
            if (slot < 0) {
                if (hudEntityTypeCount >= HUD_ENTITY_TYPES) {
                    continue;
                }
                slot = hudEntityTypeCount++;
                hudEntityNames[slot] = name;
            }
            hudEntityCounts[slot]++;
        }
    }

    private static void hudEntityTypeLines(int max) {
        int limit = max < 1 ? 1 : (max > 10 ? 10 : max);
        for (int n = 0; n < limit; n++) {
            int best = -1;
            for (int k = 0; k < hudEntityTypeCount; k++) {
                if (hudEntityCounts[k] <= 0) {
                    continue;
                }
                boolean used = false;
                for (int m = 0; m < n; m++) {
                    if (hudEntitySorted[m] == k) {
                        used = true;
                        break;
                    }
                }
                if (!used && (best < 0 || hudEntityCounts[k] > hudEntityCounts[best])) {
                    best = k;
                }
            }
            if (best < 0) {
                break;
            }
            hudEntitySorted[n] = best;
            hudAddLine(" " + hudEntityNames[best] + " " + hudEntityCounts[best],
                    hudElementTextColor[31]);
        }
    }

    private static int hudInventoryMode() {
        String type = hudOptString(32, OPT_TYPE, "PLAYER");
        if ("ENDER_CHEST".equalsIgnoreCase(type)) {
            return 1;
        }
        if ("SHULKER".equalsIgnoreCase(type)) {
            return 2;
        }
        return 0;
    }

    private static int hudInventoryRows(ave mc) {
        return hudInventoryMode() == 0 ? 4 : 3;
    }

    /** The ender-chest inventory: a private EntityPlayer field, resolved by type once. */
    private static yd hudEnderChest(bew player) {
        if (!hudEnderFieldResolved) {
            hudEnderFieldResolved = true;
            Class<?> cursor = player.getClass();
            while (cursor != null && cursor != Object.class) {
                java.lang.reflect.Field[] fields = cursor.getDeclaredFields();
                for (int i = 0; i < fields.length; i++) {
                    if (fields[i].getType() == yd.class) {
                        try {
                            fields[i].setAccessible(true);
                            hudEnderField = fields[i];
                        } catch (Throwable ignored) {
                            // Try the next field/superclass.
                        }
                        break;
                    }
                }
                if (hudEnderField != null) {
                    break;
                }
                cursor = cursor.getSuperclass();
            }
        }
        if (hudEnderField == null) {
            return null;
        }
        try {
            return (yd) hudEnderField.get(player);
        } catch (Throwable t) {
            return null;
        }
    }

    private static du hudShulkerItems(bew player) {
        zx held = player.bA();
        if (held == null) {
            return null;
        }
        dn tag = held.o();
        if (tag == null) {
            return null;
        }
        dn blockEntity = tag.m("BlockEntityTag");
        return blockEntity == null ? null : blockEntity.c("Items", 10);
    }

    private static zx hudInventoryStack(bew player, int mode, int slot) {
        try {
            if (mode == 0) {
                return player.bi == null || player.bi.a == null || slot >= player.bi.a.length
                        ? null : player.bi.a[slot];
            }
            if (mode == 1) {
                yd ender = hudEnderChest(player);
                return ender == null || slot >= ender.g() ? null : ender.a(slot);
            }
            du items = hudShulkerItems(player);
            if (items == null) {
                return null;
            }
            for (int i = 0; i < items.c(); i++) {
                dn entry = items.b(i);
                if (entry != null && (entry.d("Slot") & 0xFF) == slot) {
                    return zx.a(entry);
                }
            }
        } catch (Throwable ignored) {
            // A malformed stack hides one slot.
        }
        return null;
    }

    private static void hudDrawInventoryGrid(avn fr, ave mc, float x, float y, int w, int h) {
        bew player = mc.h;
        if (player == null) {
            return;
        }
        boolean showTitle = hudOptBool(32, OPT_SHOW_TITLE, true);
        boolean slotBounds = hudOptBool(32, OPT_SLOT_BOUNDS, false);
        int slotColor = hudOptColor(32, OPT_SLOT_COLOR, 0x60000000);
        float slotRadius = hudOptFloat(32, OPT_SLOT_RADIUS, 0.0f);
        if (slotRadius < 0.0f) {
            slotRadius = 0.0f;
        } else if (slotRadius > 8.0f) {
            slotRadius = 8.0f;
        }
        int mode = hudInventoryMode();
        String title = mode == 0 ? "Inventory" : (mode == 1 ? "Ender Chest" : "Shulker");
        float inset = hudElementBackground[32] ? 4.0f : 0.0f;
        float gx = x + inset;
        float gy = y + inset;
        if (showTitle) {
            hudText(fr, title, gx, gy, hudElementTextColor[32]);
            gy += fr.a + 2;
        }
        bjh renderer = mc.ag();
        int slots = mode == 0 ? 36 : 27;
        for (int slot = 0; slot < slots; slot++) {
            int col = slot % 9;
            int row = slot / 9;
            float sx = gx + col * 18;
            float sy = gy + row * 18;
            if (slotBounds) {
                hudRoundedRect(sx, sy, 18.0f, 18.0f, slotRadius, slotColor);
            }
            zx stack = hudInventoryStack(player, mode, slot);
            if (stack == null || renderer == null) {
                continue;
            }
            hudFlushSolid();
            GL11.glPushMatrix();
            try {
                int ix = (int) sx + 1;
                int iy = (int) sy + 1;
                renderer.a(stack, ix, iy);
                renderer.a(fr, stack, ix, iy);
            } catch (Throwable ignored) {
                // One bad stack hides one icon.
            } finally {
                GL11.glPopMatrix();
            }
        }
    }

    private static void hudDrawPlayerPreview(avn fr, ave mc, float x, float y, int w, int h) {
        bew player = mc.h;
        if (player == null) {
            return;
        }
        float modelScale = hudOptFloat(33, OPT_MODEL_SCALE, 30.0f);
        if (modelScale < 10.0f) {
            modelScale = 10.0f;
        } else if (modelScale > 80.0f) {
            modelScale = 80.0f;
        }
        float rotation = hudOptFloat(33, OPT_ROTATION, 180.0f);
        float pitch = hudOptFloat(33, OPT_PITCH, 0.0f);
        if (pitch < -90.0f) {
            pitch = -90.0f;
        } else if (pitch > 90.0f) {
            pitch = 90.0f;
        }
        hudFlushSolid();
        biv renderer = null;
        try {
            biu manager = mc.af();
            if (manager != null) {
                renderer = manager.a(player);
            }
        } catch (Throwable ignored) {
            renderer = null;
        }
        boolean paperDoll = hudOptBool(33, OPT_PAPER_DOLL, false);
        if (renderer != null && !paperDoll) {
            GL11.glPushMatrix();
            try {
                GL11.glTranslatef(x + w / 2.0f, y + h, 0.0f);
                // HUD y points down; the model space y points up.
                GL11.glScalef(modelScale, -modelScale, modelScale);
                GL11.glEnable(GL11.GL_TEXTURE_2D);
                GL11.glEnable(GL11.GL_BLEND);
                GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
                avc.a();
                float oldPitch = player.z;
                player.z = pitch;
                try {
                    renderer.b(player, 0.0, 0.0, 0.0, rotation, 1.0f);
                } finally {
                    player.z = oldPitch;
                    avc.b();
                }
            } catch (Throwable ignored) {
                // A renderer that cannot draw in HUD space leaves the panel empty.
            } finally {
                GL11.glPopMatrix();
                GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
                GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
                GL11.glDisable(GL11.GL_LIGHTING);
            }
        } else {
            int face = chatHeadColor(player.e_());
            hudRoundedRect(x + w / 2.0f - 8.0f, y + h / 2.0f - 8.0f, 16.0f, 16.0f,
                    2.0f, face);
        }
        if (hudOptBool(33, OPT_NAMETAG, false)) {
            String name = hudShort(player.e_());
            int textW = hudWidth(fr, name);
            hudDrawText(fr, name, x + w / 2.0f - textW / 2.0f, y + h - fr.a,
                    hudElementTextColor[33], hudElementShadow[33], false, 40,
                    HUD_CHROMA_WAVE, w, h);
        }
    }

    // ---- Lunar HUD framework: live values ------------------------------------------------

    private static String hudClockText() {
        java.util.Calendar cal = java.util.Calendar.getInstance();
        int hour = cal.get(java.util.Calendar.HOUR_OF_DAY);
        int minute = cal.get(java.util.Calendar.MINUTE);
        // militaryTime=false is Lunar's default: 12-hour, and showAmPm appends the suffix.
        boolean twelveHour = hudOptBool(1, OPT_TWELVE_HOUR, true);
        boolean showAmPm = hudOptBool(1, OPT_SHOW_LABEL, true);
        if (!twelveHour) {
            return hudPad2(hour) + ":" + hudPad2(minute);
        }
        int h12 = hour % 12;
        if (h12 == 0) {
            h12 = 12;
        }
        return h12 + ":" + hudPad2(minute) + (showAmPm ? " " + (hour < 12 ? "AM" : "PM") : "");
    }

    private static String hudDuration(int seconds) {
        int s = seconds < 0 ? 0 : seconds;
        return (s / 60) + ":" + hudPad2(s % 60);
    }

    private static String hudPlaytime() {
        long now = System.currentTimeMillis();
        // Session timer starts at world join, not at the first draw (research/82 §2 row 29).
        ave mc = ave.A();
        Object world = mc == null ? null : mc.f;
        if (world != hudSessionWorld) {
            hudSessionWorld = world;
            hudSessionStartMillis = now;
        }
        if (hudSessionStartMillis == 0L) {
            hudSessionStartMillis = now;
        }
        long elapsed = now - hudSessionStartMillis;
        if (elapsed < 0L) {
            elapsed = 0L;
        }
        long seconds = elapsed / 1000L;
        return (seconds / 3600L) + ":" + hudPad2((int) ((seconds / 60L) % 60L)) + ":"
                + hudPad2((int) (seconds % 60L));
    }

    private static String hudPad2(int value) {
        return value < 10 ? "0" + value : Integer.toString(value);
    }

    /** Cooldown rows for the Lunar COOLDOWNS element: name plus remaining seconds. */
    private static void hudCooldownLines() {
        long now = System.currentTimeMillis();
        int count;
        synchronized (APOLLO_LOCK) {
            pruneCooldownsLocked(now);
            count = cooldownCount;
            for (int i = 0; i < count; i++) {
                snapCooldownNames[i] = cooldownNames[i];
                snapCooldownEnds[i] = cooldownEnds[i];
                snapCooldownStarts[i] = cooldownStarts[i];
                snapCooldownColors[i] = cooldownColors[i];
            }
        }
        int shown = 0;
        int max = hudOptInt(67, OPT_MAX_ENTRIES, 8);
        for (int i = 0; i < count && shown < max; i++) {
            long left = snapCooldownEnds[i] - now;
            if (left <= 0L) {
                continue;
            }
            hudAddLine(snapCooldownNames[i] + " " + formatCooldownSeconds(left),
                    hudElementTextColor[67]);
            shown++;
        }
    }

    /**
     * Audio subtitles: the vanilla sound manager's playing-sound map, found once by type
     * (the field names are obfuscated), bounded, and rendered as the newest few names.
     * A jar that does not match hides the element instead of throwing.
     */
    private static void hudSubtitleLines(int maxLines) {
        java.util.Map<?, ?> playing = hudPlayingSounds();
        if (playing == null || playing.isEmpty()) {
            return;
        }
        int shown = 0;
        java.util.Iterator<?> it = playing.keySet().iterator();
        while (it.hasNext() && shown < maxLines) {
            Object key = it.next();
            if (!(key instanceof String)) {
                continue;
            }
            String name = hudShort((String) key);
            if (name.isEmpty()) {
                continue;
            }
            hudAddLine(name, hudElementTextColor[68]);
            shown++;
        }
    }

    private static boolean hudSoundProbeDone;
    private static java.util.Map<?, ?> hudSoundMap;

    /** The SoundManager's playing-sounds map, resolved once by field type, never by name. */
    private static java.util.Map<?, ?> hudPlayingSounds() {
        if (!hudSoundProbeDone) {
            hudSoundProbeDone = true;
            ave mc = ave.A();
            hudSoundMap = null;
            if (mc != null) {
                for (java.lang.reflect.Field f : ave.class.getDeclaredFields()) {
                    if (java.lang.reflect.Modifier.isStatic(f.getModifiers())) {
                        continue;
                    }
                    if (!f.getType().getName().equals("avd")) {
                        continue;
                    }
                    Object manager;
                    try {
                        f.setAccessible(true);
                        manager = f.get(mc);
                    } catch (Throwable t) {
                        manager = null;
                    }
                    if (manager == null) {
                        continue;
                    }
                    for (java.lang.reflect.Field inner : manager.getClass().getDeclaredFields()) {
                        if (!java.util.Map.class.isAssignableFrom(inner.getType())) {
                            continue;
                        }
                        try {
                            inner.setAccessible(true);
                            Object value = inner.get(manager);
                            if (value instanceof java.util.Map) {
                                hudSoundMap = (java.util.Map<?, ?>) value;
                                break;
                            }
                        } catch (Throwable t) {
                            // Next field.
                        }
                    }
                    break;
                }
            }
        }
        return hudSoundMap;
    }

    private static boolean hudReplayProbeDone;
    private static java.lang.reflect.Field hudReplayField;

    /** ReplayMod recording flag when the mod is installed; false without it. */
    private static boolean hudReplayRecording() {
        if (!hudReplayProbeDone) {
            hudReplayProbeDone = true;
            hudReplayField = null;
            try {
                Class<?> mod = Class.forName("com.replaymod.recording.ReplayModRecording");
                for (java.lang.reflect.Field f : mod.getDeclaredFields()) {
                    if (f.getType() != boolean.class
                            || !f.getName().toLowerCase(java.util.Locale.ROOT).contains("record")) {
                        continue;
                    }
                    f.setAccessible(true);
                    hudReplayField = f;
                    break;
                }
            } catch (Throwable t) {
                hudReplayField = null;
            }
        }
        if (hudReplayField == null) {
            return false;
        }
        try {
            return hudReplayField.getBoolean(null);
        } catch (Throwable t) {
            return false;
        }
    }

    /** Locale-fixed decimal string with 0..4 places (Lunar {@code decimalPlaces}). */
    private static String hudDecimals(double value, int places) {
        int p = places < 0 ? 0 : (places > 4 ? 4 : places);
        return String.format(java.util.Locale.US, "%." + p + "f", Double.valueOf(value));
    }

    /**
     * Lunar {@code Coordinates#formatCoordinate}: with decimalCoordinates on the value is
     * truncated to two places, otherwise it is floored to a whole block.
     */
    private static String hudCoordValue(double value, boolean decimal) {
        if (decimal) {
            int hundredths = (int) (value * 100.0);
            return String.valueOf(hundredths / 100.0);
        }
        return Integer.toString((int) Math.floor(value));
    }

    private static String hudFixed(double value) {
        return String.format(java.util.Locale.US, "%.2f", Double.valueOf(value));
    }

    private static String hudFixed1(double value) {
        return String.format(java.util.Locale.US, "%.1f", Double.valueOf(value));
    }

    /**
     * Lunar {@code Coordinates#getCardinalDirection}: 8-way from the yaw, the same
     * wrap/offset formula as the source (N, NE, E, SE, S, SW, W, NW).
     */
    private static String hudCardinal(float yaw) {
        float y = yaw % 360.0f;
        if (y < 0.0f) {
            y += 360.0f;
        }
        double index = y + 180.0 + 22.5;
        index %= 360.0;
        index /= 45.0;
        String[] directions = {"N", "NE", "E", "SE", "S", "SW", "W", "NW"};
        int i = (int) Math.floor(index);
        return directions[i & 7];
    }

    /** Strips section codes and caps a label so an outside string cannot grow the HUD. */
    private static String hudShort(String text) {
        String plain = hudStripFormatting(text).trim();
        if (plain.length() > 24) {
            plain = plain.substring(0, 23) + "...";
        }
        return plain;
    }

    private static boolean hudMouseDown(int button) {
        try {
            return Mouse.isButtonDown(button);
        } catch (Throwable t) {
            return false;
        }
    }

    private static void hudPollClicks(ave mc) {
        try {
            long now = System.currentTimeMillis();
            boolean left = Mouse.isButtonDown(0);
            boolean right = Mouse.isButtonDown(1);
            if (left && !hudLastLeftDown) {
                hudLeftClicks[hudLeftClickHead % HUD_CLICK_RING] = now;
                hudLeftClickHead++;
                hudRecordAttack(mc, now);
            }
            if (right && !hudLastRightDown) {
                int slot = hudRightClickHead % HUD_CLICK_RING;
                hudRightClicks[slot] = now;
                hudRightClickBlock[slot] = hudHeldIsBlock(mc);
                hudRightClickHead++;
            }
            hudLastLeftDown = left;
            hudLastRightDown = right;
        } catch (Throwable ignored) {
            // No mouse on this thread: CPS stays at zero.
        }
    }

    /**
     * Lunar's REACH_DISPLAY keeps the last landed attack, not the current pointed entity.
     * The click edge is the only attack signal this file can see, so the hit is sampled
     * there and shown for four ticks. The target is EntityRenderer's pointed entity
     * (bfk.n, falling back to ave.i) and the distance is eyes -> nearest point of its
     * hitbox, so the value is the real hit separation rather than a centre-to-centre
     * approximation.
     */
    private static void hudRecordAttack(ave mc, long now) {
        if (mc == null || mc.h == null) {
            return;
        }
        pk target = hudPointedEntity(mc);
        if (target == null) {
            return;
        }
        bew player = mc.h;
        double eyeX = player.s;
        double eyeY = player.t + player.aS();
        double eyeZ = player.u;
        double nearestX = eyeX;
        double nearestY = eyeY;
        double nearestZ = eyeZ;
        try {
            aug box = target.aR();
            if (box != null) {
                nearestX = Math.max(box.a, Math.min(eyeX, box.d));
                nearestY = Math.max(box.b, Math.min(eyeY, box.e));
                nearestZ = Math.max(box.c, Math.min(eyeZ, box.f));
            } else {
                nearestX = target.s;
                nearestY = target.t + target.aS();
                nearestZ = target.u;
            }
        } catch (Throwable ignored) {
            nearestX = target.s;
            nearestY = target.t + target.aS();
            nearestZ = target.u;
        }
        double dx = nearestX - eyeX;
        double dy = nearestY - eyeY;
        double dz = nearestZ - eyeZ;
        hudLastAttackDistance = Math.sqrt(dx * dx + dy * dy + dz * dz);
        hudLastAttackRange = hudAttackRange(mc);
        hudLastAttackWithinRange = hudLastAttackDistance <= hudLastAttackRange + 1.0E-4;
        hudLastAttackTargetPlayer = target instanceof wn;
        hudLastAttackMillis = now;
        hudHasAttack = true;
        int timeout = hudOptInt(41, OPT_INTERVAL, 2000);
        timeout = timeout < 250 ? 250 : (timeout > 10000 ? 10000 : timeout);
        if (now - hudComboLastMillis <= timeout) {
            hudCombo++;
        } else {
            hudCombo = 1;
        }
        hudComboLastMillis = now;
        if (hudCombo > hudComboBest) {
            hudComboBest = hudCombo;
        }
        if (hudCombo > 9999) {
            hudCombo = 9999;
        }
    }

    private static int hudClicksPerSecond(long[] ring, int head, long now) {
        int count = 0;
        int cap = ring.length;
        for (int i = 0; i < cap; i++) {
            long stamp = ring[(head - 1 - i + cap * 2) % cap];
            if (stamp <= 0L || now - stamp > 1000L) {
                break;
            }
            count++;
        }
        return count;
    }

    // ---- Lunar HUD framebuffer cache ----------------------------------------------------
    // research/36 §2: one framebuffer at display resolution, 50 ms redraw floor, dirty
    // flag, one fullscreen blit per frame. Falls back to direct drawing when the EXT
    // framebuffer object is unavailable or incomplete.

    private static boolean hudCacheReady(int width, int height) {
        if (hudFboFailed) {
            return false;
        }
        if (hudFboSupported && hudFboWidth == width && hudFboHeight == height) {
            return true;
        }
        hudCacheDelete();
        try {
            hudFbo = EXTFramebufferObject.glGenFramebuffersEXT();
            hudFboTexture = GL11.glGenTextures();
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, hudFboTexture);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER,
                    GL11.GL_NEAREST);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER,
                    GL11.GL_NEAREST);
            GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, width, height, 0,
                    GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, (java.nio.ByteBuffer) null);
            EXTFramebufferObject.glBindFramebufferEXT(
                    EXTFramebufferObject.GL_FRAMEBUFFER_EXT, hudFbo);
            EXTFramebufferObject.glFramebufferTexture2DEXT(
                    EXTFramebufferObject.GL_FRAMEBUFFER_EXT,
                    EXTFramebufferObject.GL_COLOR_ATTACHMENT0_EXT,
                    GL11.GL_TEXTURE_2D, hudFboTexture, 0);
            int status = EXTFramebufferObject.glCheckFramebufferStatusEXT(
                    EXTFramebufferObject.GL_FRAMEBUFFER_EXT);
            hudFboSupported = status == EXTFramebufferObject.GL_FRAMEBUFFER_COMPLETE_EXT;
        } catch (Throwable t) {
            hudFboSupported = false;
        } finally {
            try {
                EXTFramebufferObject.glBindFramebufferEXT(
                        EXTFramebufferObject.GL_FRAMEBUFFER_EXT, 0);
            } catch (Throwable ignored) {
                // Context without EXT_framebuffer_object: the direct path stays.
            }
        }
        if (!hudFboSupported) {
            hudCacheDelete();
            hudFboFailed = true;
            return false;
        }
        hudFboWidth = width;
        hudFboHeight = height;
        hudCacheDirty = true;
        hudFullRedraw = true;
        return true;
    }

    private static void hudCacheDelete() {
        try {
            if (hudFbo != 0) {
                EXTFramebufferObject.glDeleteFramebuffersEXT(hudFbo);
            }
        } catch (Throwable ignored) {
            // Already gone or unsupported.
        }
        if (hudFboTexture != 0) {
            GL11.glDeleteTextures(hudFboTexture);
        }
        hudFbo = 0;
        hudFboTexture = 0;
        hudFboWidth = 0;
        hudFboHeight = 0;
        hudFboSupported = false;
    }


    /** Filled quad; the caller has already set the colour. Batched during a HUD pass. */
    private static void hudQuad(float x, float y, float w, float h) {
        if (w <= 0.0f || h <= 0.0f) {
            return;
        }
        if (!hudBatchActive) {
            GL11.glBegin(GL11.GL_QUADS);
            try {
                GL11.glVertex2f(x, y);
                GL11.glVertex2f(x + w, y);
                GL11.glVertex2f(x + w, y + h);
                GL11.glVertex2f(x, y + h);
            } finally {
                GL11.glEnd();
            }
            return;
        }
        int color = hudColor;
        hudSolidVertex(x, y, color);
        hudSolidVertex(x + w, y, color);
        hudSolidVertex(x + w, y + h, color);
        hudSolidVertex(x, y, color);
        hudSolidVertex(x + w, y + h, color);
        hudSolidVertex(x, y + h, color);
    }

    /** Appends one vertex (x, y, colour) to the solid batch, flushing on overflow. */
    private static void hudSolidVertex(float x, float y, int argb) {
        if (hudSolidCount >= HUD_SOLID_CAP) {
            hudFlushSolid();
        }
        int slot = hudSolidCount * 2;
        hudSolidXy[slot] = x;
        hudSolidXy[slot + 1] = y;
        hudSolidColor[hudSolidCount] = argb;
        hudSolidCount++;
    }

    /** Submits the batch as one triangle stream, preserving append order. */
    private static void hudFlushSolid() {
        int count = hudSolidCount;
        if (count == 0) {
            return;
        }
        hudSolidCount = 0;
        int saved = hudColor;
        GL11.glBegin(GL11.GL_TRIANGLES);
        try {
            int last = 0;
            for (int i = 0; i < count; i++) {
                int color = hudSolidColor[i];
                if (i == 0 || color != last) {
                    setColor(color);
                    last = color;
                }
                GL11.glVertex2f(hudSolidXy[i * 2], hudSolidXy[i * 2 + 1]);
            }
        } finally {
            GL11.glEnd();
            hudColor = saved;
        }
    }

    /**
     * Lunar {@code guqxwzteavxnzn#ltyvxytqqtzvaz}: three flat rects plus four quarter
     * discs, each a 4-segment cos/sin arc. Radius 0 draws a plain quad.
     */
    private static void hudRoundedRect(float x, float y, float w, float h, float radius, int argb) {
        hudRoundedRectClipped(x, y, w, h, radius, argb, false, false, false, false);
    }

    /**
     * Rounded rect with Lunar's occlusion clip flags: a clipped side loses its corner
     * rounding (the corner is hidden behind another element), and clipped corners emit no
     * quarter disc. Shape is exactly the three rects + four discs from research/56 §1.5.
     */
    private static void hudRoundedRectClipped(float x, float y, float w, float h, float radius,
            int argb, boolean clipTop, boolean clipBottom, boolean clipLeft, boolean clipRight) {
        if (w <= 0.0f || h <= 0.0f) {
            return;
        }
        setColor(argb);
        float r = radius;
        if (r > w / 2.0f) {
            r = w / 2.0f;
        }
        if (r > h / 2.0f) {
            r = h / 2.0f;
        }
        if (r <= 0.0f) {
            hudQuad(x, y, w, h);
            return;
        }
        float top = clipTop ? r : 0.0f;
        float bottom = clipBottom ? r : 0.0f;
        float left = clipLeft ? r : 0.0f;
        float right = clipRight ? r : 0.0f;
        hudQuad(x + left, y, w - left - right, top);
        hudQuad(x, y + top, w, h - top - bottom);
        hudQuad(x + left, y + h - bottom, w - left - right, bottom);
        if (!clipTop && !clipLeft) {
            hudQuarterDisc(x + r, y + r, r, -1, -1);
        }
        if (!clipTop && !clipRight) {
            hudQuarterDisc(x + w - r, y + r, r, 1, -1);
        }
        if (!clipBottom && !clipRight) {
            hudQuarterDisc(x + w - r, y + h - r, r, 1, 1);
        }
        if (!clipBottom && !clipLeft) {
            hudQuarterDisc(x + r, y + h - r, r, -1, 1);
        }
    }

    /** Four triangles sweeping {@code k * PI/8}, k = 0..4, from the precomputed table. */
    private static void hudQuarterDisc(float cx, float cy, float r, int sx, int sy) {
        if (!hudBatchActive) {
            GL11.glBegin(GL11.GL_TRIANGLE_FAN);
            try {
                GL11.glVertex2f(cx, cy);
                for (int k = 0; k <= 4; k++) {
                    GL11.glVertex2f(cx + sx * r * HUD_ARC_X[k], cy + sy * r * HUD_ARC_Y[k]);
                }
            } finally {
                GL11.glEnd();
            }
            return;
        }
        int color = hudColor;
        for (int k = 0; k < 4; k++) {
            hudSolidVertex(cx, cy, color);
            hudSolidVertex(cx + sx * r * HUD_ARC_X[k], cy + sy * r * HUD_ARC_Y[k], color);
            hudSolidVertex(cx + sx * r * HUD_ARC_X[k + 1], cy + sy * r * HUD_ARC_Y[k + 1], color);
        }
    }

    /** Rounded outline: edge quads plus four corner annulus sectors (exact stroke fill). */
    private static void hudRoundedOutline(float x, float y, float w, float h, float radius,
            float thickness, int argb) {
        hudRoundedOutlineClipped(x, y, w, h, radius, thickness, argb,
                false, false, false, false);
    }

    /**
     * Lunar {@code guqxwzteavxnzn#xnktffnoeosaid}: the border is the same rounded path
     * filled at {@code thickness} - four edge strips plus a 4-segment annulus sector per
     * unclipped corner. Clipped sides and corners are skipped.
     */
    private static void hudRoundedOutlineClipped(float x, float y, float w, float h,
            float radius, float thickness, int argb,
            boolean clipTop, boolean clipBottom, boolean clipLeft, boolean clipRight) {
        if (w <= 0.0f || h <= 0.0f) {
            return;
        }
        float r = radius;
        if (r > w / 2.0f) {
            r = w / 2.0f;
        }
        if (r > h / 2.0f) {
            r = h / 2.0f;
        }
        if (r < 0.0f) {
            r = 0.0f;
        }
        float t = thickness > 0.0f ? thickness : HUD_BORDER_THICKNESS;
        if (t > r && r > 0.0f) {
            t = r;
        }
        setColor(argb);
        if (!clipTop) {
            hudQuad(x + r, y, w - r * 2.0f, t);
        }
        if (!clipBottom) {
            hudQuad(x + r, y + h - t, w - r * 2.0f, t);
        }
        if (!clipLeft) {
            hudQuad(x, y + r, t, h - r * 2.0f);
        }
        if (!clipRight) {
            hudQuad(x + w - t, y + r, t, h - r * 2.0f);
        }
        if (r <= 0.0f) {
            return;
        }
        if (!clipTop && !clipLeft) {
            hudCornerStroke(x + r, y + r, r, t, -1, -1);
        }
        if (!clipTop && !clipRight) {
            hudCornerStroke(x + w - r, y + r, r, t, 1, -1);
        }
        if (!clipBottom && !clipRight) {
            hudCornerStroke(x + w - r, y + h - r, r, t, 1, 1);
        }
        if (!clipBottom && !clipLeft) {
            hudCornerStroke(x + r, y + h - r, r, t, -1, 1);
        }
    }

    /** One corner of the stroke: two triangles per arc segment between outer and inner. */
    private static void hudCornerStroke(float cx, float cy, float r, float thickness,
            int sx, int sy) {
        float inner = r - thickness;
        if (inner < 0.0f) {
            inner = 0.0f;
        }
        if (!hudBatchActive) {
            GL11.glBegin(GL11.GL_TRIANGLE_STRIP);
            try {
                for (int k = 0; k <= 4; k++) {
                    GL11.glVertex2f(cx + sx * r * HUD_ARC_X[k], cy + sy * r * HUD_ARC_Y[k]);
                    GL11.glVertex2f(cx + sx * inner * HUD_ARC_X[k],
                            cy + sy * inner * HUD_ARC_Y[k]);
                }
            } finally {
                GL11.glEnd();
            }
            return;
        }
        int color = hudColor;
        for (int k = 0; k < 4; k++) {
            float ox0 = cx + sx * r * HUD_ARC_X[k];
            float oy0 = cy + sy * r * HUD_ARC_Y[k];
            float ix0 = cx + sx * inner * HUD_ARC_X[k];
            float iy0 = cy + sy * inner * HUD_ARC_Y[k];
            float ox1 = cx + sx * r * HUD_ARC_X[k + 1];
            float oy1 = cy + sy * r * HUD_ARC_Y[k + 1];
            float ix1 = cx + sx * inner * HUD_ARC_X[k + 1];
            float iy1 = cy + sy * inner * HUD_ARC_Y[k + 1];
            hudSolidVertex(ox0, oy0, color);
            hudSolidVertex(ix0, iy0, color);
            hudSolidVertex(ix1, iy1, color);
            hudSolidVertex(ox0, oy0, color);
            hudSolidVertex(ix1, iy1, color);
            hudSolidVertex(ox1, oy1, color);
        }
    }

    // ---- Low-latency mode ---------------------------------------------------------------
    // Game-side half of the launcher contract in crates/ojbs-launch/src/launch.rs (design:
    // research/80-input-latency-frame-gen.md section 4). One -Dojbs.* property per knob,
    // read once, then applied on the render thread with the GL context current:
    //
    //   timerResolution      1 ms winmm timer (through the agent bridge)
    //   vsync                swap interval 0/1 (Display.setVSyncEnabled)
    //   exclusiveFullscreen  Display.setFullscreen(true), restored on shutdown
    //   rawInput             RegisterRawInputDevices (through the agent bridge)
    //   prerenderedFrames    <= 1 arms a one-frame-in-flight ARB_sync fence
    //   fpsCap               sleep-then-yield limiter with a nanos deadline
    //
    // Every feature is independent and fail-safe: a Throwable counts against that feature
    // only, and after MAX_CONSECUTIVE_ERRORS it stays off for the session. Nothing here
    // throws into the game, and nothing here touches the HUD FBO cache or its 20 Hz redraw
    // floor - the limiter paces frame starts, the HUD throttle stays on its own clock.
    //
    // Java 8 cannot call winmm/user32 on its own, so the two Win32 calls go through the
    // agent's JNI bridge on ojbs.ingame.Boot, resolved reflectively: this class still
    // builds and runs when the bridge is absent, and a missing method is one logged line.

    /** `-Dojbs.lowLatency=on|off`: master switch for everything below. */
    public static final String PROP_LOW_LATENCY = "ojbs.lowLatency";
    /** `-Dojbs.fpsCap=<n>`: frame cap; 0 disables the limiter. */
    public static final String PROP_FPS_CAP = "ojbs.fpsCap";
    /** `-Dojbs.vsync=on|off`: swap interval 1/0. */
    public static final String PROP_VSYNC = "ojbs.vsync";
    /** `-Dojbs.prerenderedFrames=<n>`: at most 1 arms the GL fence. */
    public static final String PROP_PRERENDERED_FRAMES = "ojbs.prerenderedFrames";
    /** `-Dojbs.exclusiveFullscreen=on|off`: true fullscreen instead of a window. */
    public static final String PROP_EXCLUSIVE_FULLSCREEN = "ojbs.exclusiveFullscreen";
    /** `-Dojbs.timerResolution=on|off`: 1 ms scheduler timer. */
    public static final String PROP_TIMER_RESOLUTION = "ojbs.timerResolution";
    /** `-Dojbs.rawInput=on|off`: raw mouse input registration. */
    public static final String PROP_RAW_INPUT = "ojbs.rawInput";

    /** Same ceiling as the launcher's FPS_CAP_MAX. */
    private static final int LL_FPS_CAP_MAX = 1000;
    /** Requested scheduler timer period, milliseconds. */
    private static final int LL_TIMER_MILLIS = 1;
    /** Longest busy-yield budget after the sleep, nanoseconds. */
    private static final long LL_SPIN_NANOS = 1000000L;
    /** Fence wait bounds: never hang the render thread on a slow GPU. */
    private static final long LL_FENCE_TIMEOUT_MIN = 1000000L;
    private static final long LL_FENCE_TIMEOUT_MAX = 8000000L;
    private static final long LL_NANOS_PER_MILLI = 1000000L;
    private static final long LL_NANOS_PER_SECOND = 1000000000L;
    /** Classes the agent may register its JNI bridge on, in priority order. */
    private static final String[] LL_NATIVE_CLASSES = {"ojbs.ingame.Boot", "ojbs.Hooks"};

    // Property-derived settings (read once, then immutable).
    private static boolean llPropertiesRead;
    private static boolean llEnabled;
    private static int llFpsCap;
    private static boolean llVsync;
    private static int llPreRenderedFrames = 1;
    private static boolean llExclusiveFullscreen;
    private static boolean llTimerResolution;
    private static boolean llRawInput;

    // Per-feature fail-safe state: one broken knob never disables another.
    private static final int LL_F_TIMER = 0;
    private static final int LL_F_VSYNC = 1;
    private static final int LL_F_FULLSCREEN = 2;
    private static final int LL_F_RAW = 3;
    private static final int LL_F_FENCE = 4;
    private static final int LL_F_LIMITER = 5;
    private static final int LL_FEATURE_COUNT = 6;
    private static final String[] LL_FEATURE_NAMES = {
        "timer", "vsync", "fullscreen", "raw-input", "fence", "limiter"
    };
    private static final int[] llFeatureFailures = new int[LL_FEATURE_COUNT];
    private static final boolean[] llFeatureOff = new boolean[LL_FEATURE_COUNT];
    private static final boolean[] llFeatureLogged = new boolean[LL_FEATURE_COUNT];
    private static Throwable llLastError;

    private static boolean llInitialized;
    private static boolean llShutdown;

    // Timer: timeBeginPeriod(1)/timeEndPeriod(1) through the bridge.
    private static java.lang.reflect.Method llTimerToggle;
    private static java.lang.reflect.Method llTimerBegin;
    private static java.lang.reflect.Method llTimerEnd;
    private static boolean llTimerResolved;
    private static boolean llTimerActive;

    // Swap interval / fullscreen through LWJGL 2.9.4's Display.
    private static boolean llVsyncApplied;
    private static boolean llFullscreenApplied;
    private static boolean llFullscreenChanged;

    // Raw input: hwnd comes from LWJGL's WindowsDisplay, the calls from the bridge.
    private static java.lang.reflect.Method llRawRegister;
    private static java.lang.reflect.Method llRawDx;
    private static java.lang.reflect.Method llRawDy;
    private static boolean llRawResolved;
    private static boolean llRawRegistered;

    // Frame limiter: one nanos deadline, advanced by the frame period.
    private static long llLimiterDeadline;
    private static boolean llLimiterPrimed;

    // Queue depth 1: at most one fence in flight, waited before the next swap.
    private static GLSync llPendingFence;
    private static boolean llFenceCapabilityChecked;
    private static boolean llFenceSupported;
    private static int llFenceTimeouts;
    private static boolean llFrameOpen;

    private static void llFail(int feature, Throwable t) {
        if (t != null) {
            llLastError = t;
        }
        int failures = ++llFeatureFailures[feature];
        if (failures >= MAX_CONSECUTIVE_ERRORS) {
            llFeatureOff[feature] = true;
        }
        if (!llFeatureLogged[feature]) {
            llFeatureLogged[feature] = true;
            System.err.println("[ojbs-latency] " + LL_FEATURE_NAMES[feature]
                    + " unavailable (off after " + MAX_CONSECUTIVE_ERRORS + " failures): "
                    + llLastError);
        }
    }

    private static boolean llBoolProperty(String key, boolean fallback) {
        try {
            String value = System.getProperty(key);
            if (value == null) {
                return fallback;
            }
            value = value.trim().toLowerCase(java.util.Locale.ROOT);
            if ("on".equals(value) || "true".equals(value) || "1".equals(value)) {
                return true;
            }
            if ("off".equals(value) || "false".equals(value) || "0".equals(value)) {
                return false;
            }
            return fallback;
        } catch (Throwable t) {
            return fallback;
        }
    }

    private static int llIntProperty(String key, int fallback, int min, int max) {
        try {
            String value = System.getProperty(key);
            if (value == null) {
                return fallback;
            }
            int parsed = Integer.parseInt(value.trim());
            return Math.max(min, Math.min(max, parsed));
        } catch (Throwable t) {
            return fallback;
        }
    }

    /**
     * Reads the seven properties exactly once. Defaults mirror the launcher profile
     * (LowLatencySettings::default): vsync off, one pre-rendered frame, timer and raw
     * input on, exclusive fullscreen off, no cap. Pure property reads, safe off the
     * render thread and before the game window exists.
     */
    private static void llReadProperties() {
        if (llPropertiesRead) {
            return;
        }
        llPropertiesRead = true;
        llEnabled = llBoolProperty(PROP_LOW_LATENCY, false);
        llFpsCap = llIntProperty(PROP_FPS_CAP, 0, 0, LL_FPS_CAP_MAX);
        llVsync = llBoolProperty(PROP_VSYNC, false);
        llPreRenderedFrames = llIntProperty(PROP_PRERENDERED_FRAMES, 1, 1, 8);
        llExclusiveFullscreen = llBoolProperty(PROP_EXCLUSIVE_FULLSCREEN, false);
        llTimerResolution = llBoolProperty(PROP_TIMER_RESOLUTION, true);
        llRawInput = llBoolProperty(PROP_RAW_INPUT, true);
    }

    /** First matching static method on the bridge classes, or null. Never throws. */
    private static java.lang.reflect.Method llFindNative(String name, Class<?>... signature) {
        for (int i = 0; i < LL_NATIVE_CLASSES.length; i++) {
            try {
                Class<?> owner = Class.forName(LL_NATIVE_CLASSES[i], false,
                        OjbsHelper.class.getClassLoader());
                return owner.getMethod(name, signature);
            } catch (Throwable ignored) {
                // Try the next candidate: the bridge may live on either class.
            }
        }
        return null;
    }

    private static boolean llInvoke(java.lang.reflect.Method method, Object... args) {
        if (method == null) {
            llLastError = new NoSuchMethodException("agent JNI bridge method missing");
            return false;
        }
        try {
            method.invoke(null, args);
            return true;
        } catch (Throwable t) {
            llLastError = t;
            return false;
        }
    }

    /**
     * Timer resolution. Tries `timerResolution(boolean)` first, then
     * `timeBeginPeriod(int)` + `timeEndPeriod(int)` on the bridge; with no bridge the
     * limiter keeps its sleep-then-yield shape on the default tick.
     */
    private static void llApplyTimer() {
        if (!llTimerResolution || llFeatureOff[LL_F_TIMER] || llTimerActive) {
            return;
        }
        if (!llTimerResolved) {
            llTimerResolved = true;
            llTimerToggle = llFindNative("timerResolution", boolean.class);
            if (llTimerToggle == null) {
                llTimerBegin = llFindNative("timeBeginPeriod", int.class);
                llTimerEnd = llFindNative("timeEndPeriod", int.class);
            }
        }
        boolean ok = llTimerToggle != null
                ? llInvoke(llTimerToggle, Boolean.TRUE)
                : llInvoke(llTimerBegin, Integer.valueOf(LL_TIMER_MILLIS));
        if (ok) {
            llTimerActive = true;
            llFeatureFailures[LL_F_TIMER] = 0;
        } else {
            llFail(LL_F_TIMER, llLastError);
        }
    }

    private static void llReleaseTimer() {
        if (!llTimerActive) {
            return;
        }
        llTimerActive = false;
        if (llTimerToggle != null) {
            llInvoke(llTimerToggle, Boolean.FALSE);
        } else {
            llInvoke(llTimerEnd, Integer.valueOf(LL_TIMER_MILLIS));
        }
    }

    /** Swap interval 0/1; LWJGL routes this to wglSwapIntervalEXT on Windows. */
    private static void llApplyVsync() {
        if (llFeatureOff[LL_F_VSYNC] || llVsyncApplied) {
            return;
        }
        try {
            Display.setVSyncEnabled(llVsync);
            llVsyncApplied = true;
        } catch (Throwable t) {
            llFail(LL_F_VSYNC, t);
        }
    }

    /** Exclusive fullscreen, only when the property asks and the window is not full already. */
    private static void llApplyFullscreen() {
        if (!llExclusiveFullscreen || llFeatureOff[LL_F_FULLSCREEN] || llFullscreenApplied) {
            return;
        }
        try {
            if (!Display.isFullscreen()) {
                Display.setFullscreen(true);
                llFullscreenChanged = true;
            }
            llFullscreenApplied = true;
        } catch (Throwable t) {
            llFail(LL_F_FULLSCREEN, t);
        }
    }

    /** Raw input registration for the game window (the bridge owns the message window). */
    private static void llApplyRawInput() {
        if (!llRawInput || llFeatureOff[LL_F_RAW] || llRawRegistered) {
            return;
        }
        if (!llRawResolved) {
            llRawResolved = true;
            llRawRegister = llFindNative("registerRawInput", long.class, boolean.class);
            llRawDx = llFindNative("rawDX");
            llRawDy = llFindNative("rawDY");
        }
        if (llInvoke(llRawRegister, Long.valueOf(llGameWindowHandle()), Boolean.TRUE)) {
            llRawRegistered = true;
        } else {
            llFail(LL_F_RAW, llLastError);
        }
    }

    /** HWND of the LWJGL window via WindowsDisplay.hwnd, or 0 when it cannot be read. */
    private static long llGameWindowHandle() {
        try {
            Class<?> windowsDisplay = Class.forName("org.lwjgl.opengl.WindowsDisplay", false,
                    OjbsHelper.class.getClassLoader());
            java.lang.reflect.Field current = windowsDisplay.getDeclaredField("current_display");
            current.setAccessible(true);
            Object display = current.get(null);
            if (display == null) {
                return 0L;
            }
            java.lang.reflect.Field hwnd = windowsDisplay.getDeclaredField("hwnd");
            hwnd.setAccessible(true);
            return hwnd.getLong(display);
        } catch (Throwable ignored) {
            return 0L;
        }
    }

    /**
     * Raw mouse delta for the agent's `Mouse.getDX()I` redirect; falls back to the legacy
     * LWJGL delta when the bridge is absent so the redirect stays behaviour-preserving.
     */
    public static int getRawDX() {
        int dx = llRawDelta(llRawDx);
        if (dx != Integer.MIN_VALUE) {
            return dx;
        }
        try {
            return Mouse.getDX();
        } catch (Throwable t) {
            return 0;
        }
    }

    /** Raw mouse delta for the agent's `Mouse.getDY()I` redirect. See {@link #getRawDX()}. */
    public static int getRawDY() {
        int dy = llRawDelta(llRawDy);
        if (dy != Integer.MIN_VALUE) {
            return dy;
        }
        try {
            return Mouse.getDY();
        } catch (Throwable t) {
            return 0;
        }
    }

    private static int llRawDelta(java.lang.reflect.Method method) {
        if (method == null || llFeatureOff[LL_F_RAW]) {
            return Integer.MIN_VALUE;
        }
        try {
            Object value = method.invoke(null);
            return ((Number) value).intValue();
        } catch (Throwable t) {
            llFail(LL_F_RAW, t);
            return Integer.MIN_VALUE;
        }
    }

    private static boolean llFenceWanted() {
        return llEnabled && llPreRenderedFrames <= 1;
    }

    private static long llFenceTimeoutNanos() {
        if (llFpsCap > 0) {
            long period = LL_NANOS_PER_SECOND / llFpsCap;
            return Math.max(LL_FENCE_TIMEOUT_MIN, Math.min(LL_FENCE_TIMEOUT_MAX, period));
        }
        return LL_FENCE_TIMEOUT_MAX;
    }

    private static boolean llFenceSupported() {
        if (!llFenceCapabilityChecked) {
            llFenceCapabilityChecked = true;
            try {
                llFenceSupported = GLContext.getCapabilities() != null
                        && GLContext.getCapabilities().GL_ARB_sync;
            } catch (Throwable t) {
                llFenceSupported = false;
                llFail(LL_F_FENCE, t);
            }
        }
        return llFenceSupported;
    }

    private static void llDropFence() {
        GLSync fence = llPendingFence;
        llPendingFence = null;
        if (fence == null) {
            return;
        }
        try {
            ARBSync.glDeleteSync(fence);
        } catch (Throwable ignored) {
        }
    }

    /** Wait for the previous frame's fence: the CPU is never more than one frame ahead. */
    private static void llFenceBegin() {
        if (!llFenceWanted() || llFeatureOff[LL_F_FENCE]) {
            llDropFence();
            return;
        }
        GLSync fence = llPendingFence;
        llPendingFence = null;
        if (fence == null) {
            return;
        }
        int result = ARBSync.GL_WAIT_FAILED;
        try {
            result = ARBSync.glClientWaitSync(fence, ARBSync.GL_SYNC_FLUSH_COMMANDS_BIT,
                    llFenceTimeoutNanos());
        } catch (Throwable t) {
            llFail(LL_F_FENCE, t);
        } finally {
            try {
                ARBSync.glDeleteSync(fence);
            } catch (Throwable ignored) {
            }
        }
        if (result == ARBSync.GL_TIMEOUT_EXPIRED || result == ARBSync.GL_WAIT_FAILED) {
            if (++llFenceTimeouts >= MAX_CONSECUTIVE_ERRORS) {
                llFeatureOff[LL_F_FENCE] = true;
                if (!llFeatureLogged[LL_F_FENCE]) {
                    llFeatureLogged[LL_F_FENCE] = true;
                    System.err.println("[ojbs-latency] fence timed out "
                            + llFenceTimeouts + " times; disabled for the session");
                }
            }
        } else {
            llFenceTimeouts = 0;
        }
    }

    /** Insert this frame's fence just before the swap. */
    private static void llFenceEnd() {
        if (!llFenceWanted() || llFeatureOff[LL_F_FENCE] || !llFenceSupported()) {
            return;
        }
        try {
            if (llPendingFence != null) {
                ARBSync.glDeleteSync(llPendingFence);
                llPendingFence = null;
            }
            llPendingFence = ARBSync.glFenceSync(ARBSync.GL_SYNC_GPU_COMMANDS_COMPLETE, 0);
        } catch (Throwable t) {
            llFail(LL_F_FENCE, t);
        }
    }

    /**
     * Frame limiter: deadline from System.nanoTime, sleep until the spin budget, then
     * yield until the deadline. A stall resets the deadline instead of building a debt of
     * fast frames afterwards.
     */
    private static void llLimitFrame() {
        int cap = llFpsCap;
        if (cap <= 0 || llFeatureOff[LL_F_LIMITER]) {
            return;
        }
        long now = System.nanoTime();
        long period = LL_NANOS_PER_SECOND / cap;
        if (!llLimiterPrimed) {
            llLimiterPrimed = true;
            llLimiterDeadline = now;
            return;
        }
        llLimiterDeadline += period;
        if (llLimiterDeadline < now) {
            llLimiterDeadline = now;
        }
        long remaining = llLimiterDeadline - now;
        if (remaining <= 0L) {
            return;
        }
        long spin = Math.min(LL_SPIN_NANOS, remaining / 2L);
        long sleep = remaining - spin;
        if (sleep > 0L) {
            try {
                Thread.sleep(sleep / LL_NANOS_PER_MILLI, (int) (sleep % LL_NANOS_PER_MILLI));
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                llFail(LL_F_LIMITER, e);
                return;
            } catch (Throwable t) {
                llFail(LL_F_LIMITER, t);
                return;
            }
        }
        while (System.nanoTime() < llLimiterDeadline) {
            Thread.yield();
        }
    }

    private static void llEnsureInit() {
        llReadProperties();
        if (llInitialized) {
            return;
        }
        llInitialized = true;
        if (!llEnabled) {
            System.err.println(getLowLatencyDebug());
            return;
        }
        try {
            Runtime.getRuntime().addShutdownHook(new Thread(() -> lowLatencyShutdown(),
                    "ojbs-latency-shutdown"));
        } catch (Throwable ignored) {
        }
        llApplyTimer();
        llApplyVsync();
        llApplyFullscreen();
        llApplyRawInput();
        System.err.println(getLowLatencyDebug());
    }

    /** Frame-path prologue: one-time setup, then fence wait and frame pacing. */
    private static void lowLatencyFrameBegin() {
        llEnsureInit();
        if (llShutdown || !llEnabled) {
            return;
        }
        llFrameOpen = true;
        try {
            llApplyTimer();
            llApplyVsync();
            llApplyFullscreen();
            llApplyRawInput();
            llFenceBegin();
            llLimitFrame();
        } catch (Throwable t) {
            // Last-resort guard: a latency feature must never trip the HUD fail-safe.
            llFail(LL_F_LIMITER, t);
        }
    }

    /** Frame-path epilogue: arm this frame's fence. Idempotent per frame. */
    private static void lowLatencyFrameEnd() {
        if (!llFrameOpen) {
            return;
        }
        llFrameOpen = false;
        try {
            llFenceEnd();
        } catch (Throwable t) {
            llFail(LL_F_FENCE, t);
        }
    }

    /** Releases the timer period, the fullscreen switch and the fence. Idempotent. */
    public static void lowLatencyShutdown() {
        llShutdown = true;
        try {
            if (llRawRegistered) {
                llInvoke(llRawRegister, Long.valueOf(llGameWindowHandle()), Boolean.FALSE);
                llRawRegistered = false;
            }
        } catch (Throwable ignored) {
        }
        try {
            llReleaseTimer();
        } catch (Throwable ignored) {
        }
        if (llFullscreenChanged) {
            llFullscreenChanged = false;
            try {
                if (Display.isCreated()) {
                    Display.setFullscreen(false);
                }
            } catch (Throwable ignored) {
            }
        }
        try {
            llDropFence();
        } catch (Throwable ignored) {
        }
    }

    /** True when `-Dojbs.lowLatency=on` was read. */
    public static boolean isLowLatencyEnabled() {
        llReadProperties();
        return llEnabled;
    }

    /** Configured frame cap; 0 means the limiter is off. */
    public static int getFpsCap() {
        llReadProperties();
        return llFpsCap;
    }

    /** Configured swap interval state: true = interval 1, false = interval 0. */
    public static boolean isVsyncOn() {
        llReadProperties();
        return llVsync;
    }

    /** Configured pre-render guidance; 1 arms the one-frame-in-flight fence. */
    public static int getPrerenderedFrames() {
        llReadProperties();
        return llPreRenderedFrames;
    }

    /** True when the profile asked for exclusive fullscreen. */
    public static boolean isExclusiveFullscreenOn() {
        llReadProperties();
        return llExclusiveFullscreen;
    }

    /** True when the profile asked for 1 ms timer resolution. */
    public static boolean isTimerResolutionOn() {
        llReadProperties();
        return llTimerResolution;
    }

    /** True when the profile asked for raw mouse input. */
    public static boolean isRawInputOn() {
        llReadProperties();
        return llRawInput;
    }

    /** True once timeBeginPeriod(1) actually went through. */
    public static boolean isTimerResolutionActive() {
        return llTimerActive;
    }

    /** True once raw input was actually registered. */
    public static boolean isRawInputRegistered() {
        return llRawRegistered;
    }

    /** True once the ARB_sync fence was found usable. */
    public static boolean isFenceActive() {
        return llFenceSupported && !llFeatureOff[LL_F_FENCE];
    }

    /** One-line state for logs and the agent's debug overlay. Never throws. */
    public static String getLowLatencyDebug() {
        llReadProperties();
        StringBuilder out = new StringBuilder(160);
        out.append("[ojbs-latency] ");
        out.append(llEnabled ? "on" : "off");
        out.append(" cap=").append(llFpsCap > 0 ? Integer.toString(llFpsCap) : "off");
        out.append(" vsync=").append(llVsync ? "on" : "off");
        out.append(" preRender=").append(llPreRenderedFrames);
        out.append(" exclusive=").append(llExclusiveFullscreen ? "on" : "off");
        out.append(" timer=").append(!llTimerResolution ? "off"
                : (llTimerActive ? "on" : (llEnabled ? "pending" : "off")));
        out.append(" raw=").append(!llRawInput ? "off"
                : (llRawRegistered ? "on" : (llEnabled ? "pending" : "off")));
        out.append(" fence=").append(!llFenceWanted() ? "off"
                : (llFenceCapabilityChecked ? (llFenceSupported ? "on" : "off") : "auto"));
        out.append(" limiter=").append(llEnabled && llFpsCap > 0 ? "on" : "off");
        return out.toString();
    }

    /**
     * Per-frame entry point. Must be invoked on the Minecraft render thread with the GL
     * context current (ave.h()V entry). Safe to call with null or a non-ave object.
     */
    public static void onFrame(Object minecraftObj) {
        if (disabled) {
            return;
        }
        try {
            if (!(minecraftObj instanceof ave)) {
                if (!instanceofLogged) {
                    instanceofLogged = true;
                    System.err.println("[ojbs] onFrame arg is not ave: "
                            + (minecraftObj == null ? "null"
                                    : minecraftObj.getClass().getName() + " loader="
                                            + minecraftObj.getClass().getClassLoader()));
                }
                return;
            }
            ave mc = (ave) minecraftObj;

            lowLatencyFrameBegin();
            frameCount++;
            updateFps();
            hudPollClicks(mc);
            // The HUD layout editor lives inside OjbsScreen; mirror its session flag into
            // hudEditorOpen so elements can force themselves visible while editing.
            hudSyncEditorFlag(mc);
            // Sound requests queued by off-thread callers are played here, on the render
            // thread. A failing sound never counts towards the helper fail-safe.
            try {
                soundDrainQueue();
            } catch (Throwable ignored) {
            }

            // Lunar HTML UI host (WebOSR). Pumps the browser and forwards input while the
            // element is open; every failure is contained to webui, never the helper.
            try {
                webUiFrame(mc);
            } catch (Throwable ignored) {
            }

            // RSHIFT rising edge opens the menu when no screen is open. The held flag stays
            // true until the key is released, so closing the menu with the key still down
            // does not immediately reopen it.
            if (Keyboard.isKeyDown(Keyboard.KEY_RSHIFT)) {
                if (!hotkeyHeld) {
                    hotkeyHeld = true;
                    if (mc.m == null) {
                        openMenu(mc);
                    }
                }
            } else {
                hotkeyHeld = false;
            }

            // HUD stays hidden under any open GuiScreen (including our own menu); vanilla
            // screens draw a dark backdrop and we render after them at ave.h() entry.
            if (hudEnabled && mc.m == null) {
                drawHud(mc);
            }
            // Chat overlay: its own GUI-unit pass, independent of the HUD toggle, only while
            // no screen is open (vanilla draws the chat inside GuiChat otherwise).
            if (chatOverlayEnabled && mc.m == null) {
                try {
                    renderChatOverlay(mc);
                    chatInputTick(mc);
                } catch (Throwable ignored) {
                    // Chat is decorative: never let it trip the helper fail-safe.
                }
            }
            // In-world cosmetics pass runs after the vanilla HUD, outside the HUD toggle, and
            // only while no screen is open. OjbsWorld.render never throws; the guard is
            // belt-and-braces so a missing/broken world class cannot kill the HUD helper.
            if (mc.m == null) {
                try {
                    OjbsWorld.render(mc);
                } catch (Throwable ignored) {
                }
            }
            lowLatencyFrameEnd();
            consecutiveErrors = 0;
        } catch (Throwable t) {
            lowLatencyFrameEnd();
            consecutiveErrors++;
            if (!errorLogged) {
                errorLogged = true;
                System.err.println("[ojbs] onFrame failed (disables after " + MAX_CONSECUTIVE_ERRORS
                        + " consecutive errors): " + t);
                t.printStackTrace();
            }
            if (consecutiveErrors >= MAX_CONSECUTIVE_ERRORS) {
                disabled = true;
                lowLatencyShutdown();
                if (!disabledLogged) {
                    disabledLogged = true;
                    System.err.println("[ojbs] onFrame disabled after " + consecutiveErrors
                            + " consecutive failures");
                }
            }
        }
    }

    /**
     * Opens the ojbs mod-menu screen (OjbsScreen extends axu) through ave.a(axu). No-op if a
     * screen is already open or the argument is not a Minecraft instance. Never throws.
     */
    public static void openMenu(Object minecraftObj) {
        try {
            if (!(minecraftObj instanceof ave)) {
                return;
            }
            ave mc = (ave) minecraftObj;
            if (mc.m != null) {
                return;
            }
            mc.a((axu) new OjbsScreen());
        } catch (Throwable t) {
            System.err.println("[ojbs] openMenu failed: " + t);
        }
    }

    private static void updateFps() {
        long now = System.nanoTime();
        if (lastFrameNanos != 0L) {
            long delta = now - lastFrameNanos;
            // Ignore paused/loading hitches over a second so the average recovers quickly.
            if (delta > 0L && delta < 1000000000L) {
                if (smoothedFrameNanos <= 0.0) {
                    smoothedFrameNanos = delta;
                } else {
                    smoothedFrameNanos += ((double) delta - smoothedFrameNanos) * 0.05;
                }
                int f = (int) (1.0e9 / smoothedFrameNanos + 0.5);
                if (f > 0 && f < 10000) {
                    fps = f;
                }
            }
        }
        lastFrameNanos = now;
    }

    /**
     * Draws the compact top-left watermark. All GL state touched here is saved before and
     * restored in a finally block so a throw never leaves the matrix stack unbalanced.
     */
    private static void drawHud(ave mc) {
        avn fr = mc.k;
        if (fr == null) {
            return;
        }
        // F1 hides the HUD (Lunar gates on hideGUI before doing any work).
        if (mc.t != null && mc.t.aA) {
            return;
        }
        if (!hudHasAnyContent()) {
            return;
        }
        // Lunar's HUD space is display pixels: its cache ortho runs at framebuffer size.
        int sw = mc.d;
        int sh = mc.e;
        if (sw <= 0 || sh <= 0) {
            avr sr = new avr(mc);
            sw = sr.a();
            sh = sr.b();
        }
        if (sw <= 0 || sh <= 0) {
            return;
        }

        // Age/trim/invalidate the font display-list cache once per rendered frame, before
        // any hudDrawText call can consume it.
        hudTextCacheBeginFrame(sw, sh);

        if (colorBuf == null) {
            colorBuf = BufferUtils.createFloatBuffer(16);
            // GL_LINE_WIDTH is a single float, but LWJGL's glGetFloat requires a buffer sized
            // for the maximum parameter count of the queried state (16), not the actual count.
            lineBuf = BufferUtils.createFloatBuffer(16);
            // LWJGL 2 checks glGetInteger buffers against 16 elements regardless of the queried
            // state, so the save/restore scratch buffer must be 16 ints even for single values.
            intBuf = BufferUtils.createIntBuffer(16);
        }

        long now = System.currentTimeMillis();
        boolean cacheActive = hudCacheEnabled && hudCacheReady(sw, sh);
        boolean redraw = !cacheActive || hudCacheDirty || hudCacheLastMillis == 0L
                || now < hudCacheLastMillis
                || (hudAnyAnimated() && now - hudCacheLastMillis >= HUD_CACHE_THROTTLE_MILLIS)
                || now - hudCacheLastMillis >= HUD_REDRAW_BACKSTOP_MILLIS;
        if (!redraw && hudFullRedraw) {
            redraw = true;
        }
        // A full repaint at least once a second bounds any stale pixel a partial repaint
        // could leave behind.
        if (now - hudLastFullRedrawMillis >= HUD_REDRAW_BACKSTOP_MILLIS) {
            hudFullRedraw = true;
        }
        // Vanilla footprints are measured on the frames the HUD actually redraws: they feed
        // the merge inside drawHudContent and the per-frame snapshot, and a cached blit has
        // no layout to merge. Keeps the sidebar/font work off the 500 fps path.
        if (redraw) {
            hudMeasureVanillaFootprints(mc, fr, sw, sh);
        }

        // --- Minecraft GUI ortho, same shape as bfk.j() (setupOverlayRendering) ----------
        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glOrtho(0.0, sw, sh, 0.0, 1000.0, 3000.0);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glTranslatef(0.0f, 0.0f, -2000.0f);

        try {
            GL11.glDisable(GL11.GL_DEPTH_TEST);
            GL11.glDisable(GL11.GL_LIGHTING);
            GL11.glDisable(GL11.GL_FOG);
            GL11.glDisable(GL11.GL_ALPHA_TEST);
            GL11.glDisable(GL11.GL_CULL_FACE);
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);

            if (cacheActive) {
                if (redraw) {
                    hudRenderCached(fr, sw, sh, now);
                } else {
                    hudBlit(sw, sh);
                }
            } else {
                drawHudContent(fr, sw, sh, false);
                hudFlushSolid();
            }
        } finally {
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPopMatrix();
            GL11.glMatrixMode(GL11.GL_PROJECTION);
            GL11.glPopMatrix();
            // Restore the known HUD contract instead of querying 12 GL states per frame.
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        }
    }

    /** True when any element or extra HUD panel would draw something. */
    private static boolean hudHasAnyContent() {
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            if (hudElementEnabled[i]) {
                return true;
            }
        }
        if (hudCosmetics != null && !hudCosmetics.isEmpty()) {
            return true;
        }
        if (titleText != null && !titleText.isEmpty()) {
            return true;
        }
        synchronized (APOLLO_LOCK) {
            return cooldownCount > 0 || notifCount > 0
                    || beamCount > 0 || borderCount > 0 || teamCount > 0;
        }
    }

    /** True when an enabled element changes every frame (so the 50 ms floor applies). */
    private static boolean hudAnyAnimated() {
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            if (!hudElementEnabled[i]) {
                continue;
            }
            if (hudElementChroma[i] || hudElementAnimates(i)) {
                return true;
            }
        }
        if (titleText != null && !titleText.isEmpty()) {
            return true;
        }
        synchronized (APOLLO_LOCK) {
            return notifCount > 0 || cooldownCount > 0;
        }
    }

    private static boolean hudElementAnimates(int i) {
        switch (i) {
            case 1:  // clock
            case 2:  // cps
            case 3:  // keystrokes
            case 6:  // fps
            case 9:  // potion effects (durations)
            case 12: // day counter
            case 14: // memory
            case 15: // playtime
            case 16: // velocity
            case 17: // reach (hit expiry)
            case 23: // tps
            case 24: // mouse strokes
            case 25: // block place count
            case 26: // item tracker
            case 31: // entity counter
            case 34: // bossbar (health)
            case 35: // action bar (ticks)
            case 36: // titles (timers)
            case 38: // item physics (rotation)
            case 40: // weather
            case 41: // combo (decay)
            case 42: // fov
            case 47: // pvp info (health)
            case 48: // stopwatch
            case 51: // minimap
            case 52: // waila (look target)
            case 53: // knockback graph
            case 54: // knockback jump timing
            case 58: // totem animation
            case 62: // potion timers
            case 64: // chat fade
                return true;
            case 70: // webui: the browser repaints while it is open
                return webUiOpen;
            case 39: // team view: only while teammates are actually pushed
                return hudTeamMarkerCount() > 0;
            default:
                return false;
        }
    }

    /** Redraws the cached HUD: state is queried here and only here, at most 20x/s. */
    private static void hudRenderCached(avn fr, int sw, int sh, long now) {
        intBuf.clear();
        GL11.glGetInteger(EXTFramebufferObject.GL_FRAMEBUFFER_BINDING_EXT, intBuf);
        int previousFbo = intBuf.get(0);
        hudCacheDirty = false;
        hudCacheLastMillis = now;
        EXTFramebufferObject.glBindFramebufferEXT(
                EXTFramebufferObject.GL_FRAMEBUFFER_EXT, hudFbo);
        try {
            drawHudContent(fr, sw, sh, true);
            hudFlushSolid();
        } finally {
            // Restore the real binding, not 0: shader/OptiFine stacks render into their own.
            EXTFramebufferObject.glBindFramebufferEXT(
                    EXTFramebufferObject.GL_FRAMEBUFFER_EXT, previousFbo);
            hudBlit(sw, sh);
        }
    }

    /**
     * One fullscreen textured quad. The FBO content is already alpha-multiplied, so the
     * composite uses {@code ONE, ONE_MINUS_SRC_ALPHA} (PolyPatcher's correct blend) instead
     * of applying alpha twice.
     */
    private static void hudBlit(int width, int height) {
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, hudFboTexture);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        GL11.glBlendFunc(GL11.GL_ONE, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glBegin(GL11.GL_QUADS);
        try {
            // The FBO texture's v axis points up, the HUD ortho's y axis points down.
            GL11.glTexCoord2f(0.0f, 1.0f);
            GL11.glVertex2f(0.0f, 0.0f);
            GL11.glTexCoord2f(1.0f, 1.0f);
            GL11.glVertex2f(width, 0.0f);
            GL11.glTexCoord2f(1.0f, 0.0f);
            GL11.glVertex2f(width, height);
            GL11.glTexCoord2f(0.0f, 0.0f);
            GL11.glVertex2f(0.0f, height);
        } finally {
            GL11.glEnd();
        }
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, 0);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
    }

    private static void drawHudContent(avn fr, int sw, int sh, boolean intoCache) {
        long now = System.currentTimeMillis();
        ave mc = ave.A();
        if (mc != null) {
            hudUpdateLiveData(mc, now);
        }
        // Chroma and the fading Apollo panels change pixels without changing content, and
        // the cosmetics/debug tail draws outside the tracked element rects, so all of them
        // take the full repaint.
        String tailCosmetics = hudCosmetics;
        boolean tailVisible = (tailCosmetics != null && !tailCosmetics.isEmpty())
                || apolloDebugLineOrNull() != null;
        if (hudChromaVisible() || hudFadingPanelsVisible() || tailVisible
                || hudTeamEdgesVisible()) {
            hudFullRedraw = true;
        }
        if (mc != null) {
            // Pass 1: measure + anchor resolve for every element, so the clip pass and the
            // dirty-rect pass both see the complete rect table.
            for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
                hudLayoutElement(fr, mc, i, sw, sh);
            }
            // Merge around the vanilla footprints measured in drawHud, then clip the result.
            hudApplyVanillaMerge(sw, sh);
            hudUpdateClips(sw, sh, now);
        }
        if (intoCache) {
            if (!hudFullRedraw && hudDirtyMinX > hudDirtyMaxX) {
                // Nothing moved: the previous texture is still correct.
                return;
            }
            hudPrepareRepaint(sw, sh);
        }
        hudBatchActive = true;
        try {
            if (mc != null) {
                // Pass 2: draw the elements the repaint region covers.
                for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
                    hudDrawElementNow(fr, mc, i);
                }
            }
        } finally {
            hudFlushSolid();
            hudBatchActive = false;
            GL11.glDisable(GL11.GL_SCISSOR_TEST);
            hudPartialRedrawActive = false;
        }
        // Team-view edge arrows sit on the screen border, outside the element rect: drawn
        // here in display pixels, with a full repaint forced above while they are visible.
        hudDrawTeamEdges(fr, mc, sw, sh);
        int nextY = 34;

        // Second compact panel under the watermark: Route A cosmetics summary (single line;
        // multi-line input is reduced to its first line defensively).
        String cosmetics = hudCosmetics;
        if (cosmetics != null && cosmetics.length() > 0) {
            int nl = cosmetics.indexOf('\n');
            if (nl >= 0) {
                cosmetics = cosmetics.substring(0, nl).trim();
            }
            if (cosmetics.length() > 96) {
                cosmetics = cosmetics.substring(0, 93) + "...";
            }
            if (cosmetics.length() > 0) {
                int pad = 4;
                int bar = 2;
                int cx = 6;
                int cy = nextY + 3;
                int cw = bar + pad + hudWidth(fr, cosmetics) + pad;
                int ch = pad + fr.a + pad;

                hudRoundedRect(cx, cy, cw, ch, HUD_CORNER_RADIUS, HUD_PANEL_COLOR);
                hudRoundedRect(cx, cy, bar, ch, HUD_CORNER_RADIUS, ACCENT);
                hudText(fr, cosmetics, (float) (cx + bar + pad), (float) (cy + pad), TEXT);
                nextY = cy + ch;
            }
        }

        // Debug line for the store-only Apollo data (beams/borders/team). Rendered only when
        // something is stored so the normal HUD stays quiet.
        String debug = apolloDebugLineOrNull();
        if (debug != null) {
            hudText(fr, debug, 6.0f, (float) (nextY + 3), 0xFF9AA3B2);
        }

        // Server-pushed Apollo panels: cooldowns bottom-right, notifications upper-right,
        // title/subtitle centered near the top.
        drawCooldowns(fr, sw, sh, now);
        drawNotifications(fr, sw, sh, now);
        drawTitle(fr, sw, now);
    }

    /** True when an enabled element animates its text colour. */
    private static boolean hudChromaVisible() {
        for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
            if (hudElementEnabled[i] && hudElementChroma[i]) {
                return true;
            }
        }
        return false;
    }

    /** True when a fading Apollo panel is on screen. */
    private static boolean hudFadingPanelsVisible() {
        if (titleText != null && !titleText.isEmpty()) {
            return true;
        }
        synchronized (APOLLO_LOCK) {
            return notifCount > 0 || cooldownCount > 0;
        }
    }

    /**
     * Draws text with GL_TEXTURE_2D enabled: the HUD pass keeps texturing disabled for its
     * flat fills, but the font renderer draws textured glyph quads and would otherwise
     * paint solid colored blocks.
     */
    private static void hudText(avn fr, String text, float x, float y, int color) {
        hudFlushSolid();
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        fr.a(text, x, y, color);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
    }

    /** Stacked bottom-right cooldown bars: name, 20 TPS countdown, progress fill. */
    private static void drawCooldowns(avn fr, int sw, int sh, long now) {
        int count;
        synchronized (APOLLO_LOCK) {
            pruneCooldownsLocked(now);
            count = cooldownCount;
            for (int i = 0; i < count; i++) {
                snapCooldownNames[i] = cooldownNames[i];
                snapCooldownEnds[i] = cooldownEnds[i];
                snapCooldownStarts[i] = cooldownStarts[i];
                snapCooldownColors[i] = cooldownColors[i];
            }
        }
        if (count <= 0) {
            return;
        }
        final int inset = 6;
        final int pad = 4;
        final int bar = 2;
        final int gap = 6;
        final int maxWidth = 180;
        int width = 0;
        for (int i = 0; i < count; i++) {
            int w = bar + pad + fr.a(snapCooldownNames[i]) + gap
                    + fr.a(formatCooldownSeconds(snapCooldownEnds[i] - now)) + pad;
            if (w > width) {
                width = w;
            }
        }
        if (width > maxWidth) {
            width = maxWidth;
        }
        if (width < bar + pad * 2 + gap) {
            width = bar + pad * 2 + gap;
        }
        int rowH = fr.a + 5;
        int x = sw - inset - width;
        int y = sh - inset;
        for (int i = 0; i < count; i++) {
            y -= rowH + 1;
            if (y < inset) {
                break;
            }
            long left = snapCooldownEnds[i] - now;
            if (left <= 0L) {
                continue;
            }
            String seconds = formatCooldownSeconds(left);
            int textRoom = width - bar - pad * 2 - gap - fr.a(seconds);
            String label = fitText(fr, snapCooldownNames[i], textRoom);
            int color = snapCooldownColors[i];
            fillRect(x, y, width, rowH, 0xC010141A);
            fillRect(x, y, bar, rowH, color);
            int textY = y + pad - 1;
            hudText(fr, label, (float) (x + bar + pad), (float) textY, TEXT);
            hudText(fr, seconds, (float) (x + width - pad - fr.a(seconds)), (float) textY, TEXT);
            long total = snapCooldownEnds[i] - snapCooldownStarts[i];
            float frac = total > 0L ? (float) left / (float) total : 1.0f;
            if (frac < 0.0f) {
                frac = 0.0f;
            } else if (frac > 1.0f) {
                frac = 1.0f;
            }
            fillRect(x + bar + pad, y + rowH - 3, (width - bar - pad * 2) * frac, 2,
                    withAlpha(color, 0.85f));
        }
    }

    /** Upper-right notification cards, newest first, fading out before they expire. */
    private static void drawNotifications(avn fr, int sw, int sh, long now) {
        int count;
        synchronized (APOLLO_LOCK) {
            count = notifCount;
            for (int i = 0; i < count; i++) {
                int slot = (notifHead - i + MAX_NOTIFICATIONS * 2) % MAX_NOTIFICATIONS;
                snapNotifTitles[i] = notifTitles[slot];
                snapNotifDescs[i] = notifDescs[slot];
                snapNotifEnds[i] = notifEnds[slot];
            }
        }
        if (count <= 0) {
            return;
        }
        final int inset = 6;
        final int pad = 4;
        final int gap = 3;
        final int width = 150;
        int y = inset;
        for (int i = 0; i < count; i++) {
            long left = snapNotifEnds[i] - now;
            if (left <= 0L) {
                continue;
            }
            float alpha = left >= FADE_OUT_MILLIS ? 1.0f : (float) left / (float) FADE_OUT_MILLIS;
            String title = snapNotifTitles[i] == null ? "" : snapNotifTitles[i];
            String desc = snapNotifDescs[i] == null ? "" : snapNotifDescs[i];
            int lines = wrapInto(fr, desc, width - pad * 2, wrapLines, wrapLines.length);
            int cardH = pad + fr.a + (lines > 0 ? 1 + lines * (fr.a + 1) : 0) + pad;
            if (y + cardH > sh - inset) {
                break;
            }
            int x = sw - inset - width;
            fillRect(x, y, width, cardH, withAlpha(0xC010141A, alpha));
            fillRect(x, y, 2, cardH, withAlpha(ACCENT, alpha));
            hudText(fr, fitText(fr, title, width - pad * 2), (float) (x + pad), (float) (y + pad),
                    withAlpha(0xFFFFFFFF, alpha));
            int textY = y + pad + fr.a + 1;
            for (int l = 0; l < lines; l++) {
                hudText(fr, wrapLines[l], (float) (x + pad), (float) textY,
                        withAlpha(TEXT, alpha * 0.85f));
                textY += fr.a + 1;
            }
            y += cardH + gap;
        }
    }

    /** Centered title (first line) and subtitle (remaining lines) near the top, fading out. */
    private static void drawTitle(avn fr, int sw, long now) {
        String text = titleText;
        long end = titleEndMillis;
        float scale = titleScale;
        if (text == null || text.isEmpty()) {
            return;
        }
        long left = end - now;
        if (left <= 0L) {
            return;
        }
        float alpha = left >= FADE_OUT_MILLIS ? 1.0f : (float) left / (float) FADE_OUT_MILLIS;
        int y = 24;
        int lineIndex = 0;
        int start = 0;
        int length = text.length();
        while (start <= length) {
            int nl = text.indexOf('\n', start);
            String line = nl < 0 ? text.substring(start) : text.substring(start, nl);
            if (line.length() > 0) {
                float s = lineIndex == 0 ? scale : scale * 0.7f;
                if (s < MIN_TITLE_SCALE) {
                    s = MIN_TITLE_SCALE;
                }
                GL11.glPushMatrix();
                try {
                    GL11.glTranslatef(sw / 2.0f, (float) y, 0.0f);
                    GL11.glScalef(s, s, 1.0f);
                    int lineWidth = fr.a(line);
                    hudText(fr, line, -lineWidth / 2.0f, 0.0f,
                            withAlpha(lineIndex == 0 ? 0xFFFFFFFF : 0xFFD0D6E0, alpha));
                } finally {
                    GL11.glPopMatrix();
                }
                y += lineIndex == 0 ? (int) (fr.a * scale) + 4 : (int) (fr.a * s) + 2;
                lineIndex++;
            }
            if (nl < 0) {
                break;
            }
            start = nl + 1;
        }
    }

    /** Filled axis-aligned quad; glEnd always runs so a throw cannot leave glBegin open. */
    private static void fillRect(float x, float y, float w, float h, int argb) {
        if (w <= 0.0f || h <= 0.0f) {
            return;
        }
        hudFlushSolid();
        setColor(argb);
        GL11.glBegin(GL11.GL_QUADS);
        try {
            GL11.glVertex2f(x, y);
            GL11.glVertex2f(x + w, y);
            GL11.glVertex2f(x + w, y + h);
            GL11.glVertex2f(x, y + h);
        } finally {
            GL11.glEnd();
        }
    }

    private static void setColor(int argb) {
        hudColor = argb;
        GL11.glColor4f(((argb >> 16) & 0xFF) / 255.0f,
                ((argb >> 8) & 0xFF) / 255.0f,
                (argb & 0xFF) / 255.0f,
                ((argb >>> 24) & 0xFF) / 255.0f);
    }

    private static int withAlpha(int argb, float alpha) {
        float a = alpha;
        if (!(a >= 0.0f)) {
            a = 0.0f;
        } else if (a > 1.0f) {
            a = 1.0f;
        }
        int scaled = (int) (((argb >>> 24) & 0xFF) * a + 0.5f);
        return (scaled << 24) | (argb & 0x00FFFFFF);
    }

    /** Shortens {@code text} with a trailing "..." until it fits {@code maxWidth} pixels. */
    private static String fitText(avn fr, String text, int maxWidth) {
        if (text == null) {
            return "";
        }
        if (maxWidth <= 0) {
            return "";
        }
        if (fr.a(text) <= maxWidth) {
            return text;
        }
        String ellipsis = "...";
        int ellipsisW = fr.a(ellipsis);
        if (ellipsisW >= maxWidth) {
            return ellipsis;
        }
        int lo = 0;
        int hi = text.length();
        while (lo < hi) {
            int mid = (lo + hi + 1) >>> 1;
            if (fr.a(text.substring(0, mid)) + ellipsisW <= maxWidth) {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        return text.substring(0, lo) + ellipsis;
    }

    /**
     * Word-wraps {@code text} into at most {@code maxLines} lines no wider than
     * {@code maxWidth}; the final line is ellipsized when text remains. Returns the line count.
     */
    private static int wrapInto(avn fr, String text, int maxWidth, String[] out, int maxLines) {
        if (text == null || text.isEmpty() || maxLines <= 0 || maxWidth <= 0) {
            return 0;
        }
        int count = 0;
        int pos = 0;
        int length = text.length();
        while (pos < length && count < maxLines) {
            while (pos < length && text.charAt(pos) == ' ') {
                pos++;
            }
            if (pos >= length) {
                break;
            }
            int fit = pos;
            int lastSpace = -1;
            while (fit < length) {
                char c = text.charAt(fit);
                if (c == ' ') {
                    lastSpace = fit;
                }
                if (fr.a(text.substring(pos, fit + 1)) > maxWidth) {
                    break;
                }
                fit++;
            }
            int end;
            if (fit >= length) {
                end = length;
            } else if (fit == pos) {
                end = pos + 1;
            } else if (lastSpace > pos) {
                end = lastSpace;
            } else {
                end = fit;
            }
            String line = text.substring(pos, end).trim();
            pos = end;
            boolean more = pos < length;
            if (more && count == maxLines - 1) {
                line = fitText(fr, line + "...", maxWidth);
            }
            out[count++] = line;
        }
        return count;
    }

    private static void restoreEnabled(int cap, boolean enabled) {
        if (enabled) {
            GL11.glEnable(cap);
        } else {
            GL11.glDisable(cap);
        }
    }

    // ---- Lunar chat: model ---------------------------------------------------------------
    // Port of Lunar's chat overlay (research/65 §1): a bounded ring of stored lines, the
    // inbound pipeline (filters -> ping -> emoji -> timestamp -> stacking -> heads), the
    // render model (per-line 200-tick fade, chatOpacity*0.9+0.1, 12 px lift, scrollbar,
    // ease-out-quart smooth offset), the option table with Lunar's defaults, the input
    // field model and the tab strip. Parallel arrays only: the helper has a fixed class
    // list and no per-line object exists.

    /** Stored chat history cap with unlimitedChat on (research/29 §2.5). */
    public static final int CHAT_MAX_HISTORY = 8192;
    /** Stored history cap with unlimitedChat off. */
    public static final int CHAT_MAX_HISTORY_LIMITED = 100;
    /** Hard cap of lines drawn in one frame (research/29 §2.5). */
    public static final int CHAT_MAX_DRAWN = 500;
    /** Maximum characters kept from one stored chat line. */
    public static final int CHAT_MAX_LINE_LENGTH = 512;
    /** Vanilla line height: {@code fontRenderer.FONT_HEIGHT}. */
    public static final int CHAT_LINE_HEIGHT = 9;
    /** Per-line fade length in ticks. */
    public static final int CHAT_FADE_TICKS = 200;
    /** Chat lift in GUI pixels when the chatHeight option is on. */
    public static final int CHAT_LIFT = 12;
    /** Maximum chat tabs kept. */
    public static final int CHAT_MAX_TABS = 16;
    /** Maximum stored chat popups. */
    public static final int CHAT_MAX_POPUPS = 20;
    /** Maximum options carried by one popup. */
    public static final int CHAT_MAX_POPUP_OPTIONS = 3;
    /** Number of built-in popup rules (friend/party/guild/duel request, tpaccept). */
    public static final int CHAT_POPUP_RULES = 5;
    /** Maximum live Apollo chat buttons. */
    public static final int CHAT_MAX_BUTTONS = 25;
    /** Maximum Apollo buttons processed per message. */
    public static final int CHAT_MAX_BUTTONS_PER_MESSAGE = 100;
    /** Maximum custom profanity entries. */
    public static final int CHAT_MAX_FILTER_WORDS = 64;
    /** Maximum emoji shortcodes registered. */
    public static final int CHAT_MAX_EMOJI = 64;
    /** Maximum sent-message history entries. */
    public static final int CHAT_MAX_SENT_HISTORY = 100;
    /** Maximum player-head texture entries. */
    public static final int CHAT_MAX_HEADS = 64;
    /** Maximum wrapped segments kept for one message. */
    public static final int CHAT_WRAP_MAX = 16;
    /** Vanilla input cap. */
    public static final int CHAT_INPUT_MAX = 100;
    /** Input cap in singleplayer with longChatSingleplayer. */
    public static final int CHAT_INPUT_MAX_MESSAGE = 10000;
    /** Input cap on Hypixel with modernChatLengthHypixel. */
    public static final int CHAT_INPUT_MAX_COMMAND = 256;

    /** Tab kinds: the ALL tab, private messages, one player, one custom rule set. */
    public static final int CHAT_TAB_ALL = 0;
    public static final int CHAT_TAB_PM = 1;
    public static final int CHAT_TAB_PLAYER = 2;
    public static final int CHAT_TAB_CUSTOM = 3;

    /** {@link #chatInputKey(int)} results. */
    public static final int CHAT_INPUT_IGNORED = 0;
    public static final int CHAT_INPUT_CONSUMED = 1;
    public static final int CHAT_INPUT_SUBMIT = 2;
    public static final int CHAT_INPUT_CLOSE = 3;
    public static final int CHAT_INPUT_COMPLETE = 4;

    /** Popup anchor ids, Lunar's enum order. */
    public static final int CHAT_POPUP_TOP_CENTER = 0;
    public static final int CHAT_POPUP_TOP_LEFT = 1;
    public static final int CHAT_POPUP_TOP_RIGHT = 2;
    public static final int CHAT_POPUP_BOTTOM_LEFT = 3;
    public static final int CHAT_POPUP_BOTTOM_RIGHT = 4;

    /** {@link #chatPopupHit} results: no card, card body, close box, or an option slot 0..2. */
    public static final int CHAT_POPUP_HIT_NONE = -1;
    public static final int CHAT_POPUP_HIT_CLOSE = -2;
    public static final int CHAT_POPUP_HIT_CARD = -3;

    /** Emoji picker side ids: the picker button sits on the right by default. */
    public static final int CHAT_PICKER_RIGHT = 0;
    public static final int CHAT_PICKER_LEFT = 1;

    /** Lunar chat settings section keys (research/95 §5.1), persisted 1:1. */
    public static final String CHAT_SECTION_GENERAL = "GENERAL";
    public static final String CHAT_SECTION_VISIBILITY = "visibilityOptions";
    public static final String CHAT_SECTION_NAME = "nameHighlightingOptions";
    public static final String CHAT_SECTION_FILTER = "filterOptions";

    private static final int CHAT_MAX_VISIBLE_LINES = 64;
    private static final long CHAT_TICK_MILLIS = 50L;

    private static final Object CHAT_LOCK = new Object();
    // Ring of stored lines; chatHead is the newest slot, age a lives at chatSlot(a).
    private static final String[] chatTexts = new String[CHAT_MAX_HISTORY];
    private static final long[] chatTimes = new long[CHAT_MAX_HISTORY];
    private static final int[] chatIds = new int[CHAT_MAX_HISTORY];
    private static final int[] chatStacks = new int[CHAT_MAX_HISTORY];
    private static final int[] chatTabMasks = new int[CHAT_MAX_HISTORY];
    private static final int[] chatStampLengths = new int[CHAT_MAX_HISTORY];
    private static final boolean[] chatPings = new boolean[CHAT_MAX_HISTORY];
    private static final String[] chatSenders = new String[CHAT_MAX_HISTORY];
    private static int chatHead;
    private static int chatCount;
    private static int chatIdCounter = 1;

    // Options, Lunar defaults from research/65 §1.7.
    private static boolean chatOverlayEnabled = true;
    private static boolean chatUnlimited = true;
    private static boolean chatModernLengthHypixel;
    private static boolean chatLongSingleplayer;
    private static boolean chatStackMessages;
    private static boolean chatStackTimeBased = true;
    private static int chatStackWindowSeconds = 10;
    private static boolean chatStackIgnoreBlank;
    private static boolean chatStackIgnoreBreak;
    private static boolean chatLift;
    private static boolean chatShadow = true;
    private static boolean chatDisable;
    private static boolean chatNoClose = true;
    private static boolean chatPingEnabled = true;
    private static boolean chatPingExact;
    private static boolean chatPingSound = true;
    private static boolean chatHeads;
    private static boolean chatHeadsFetchUnknown;
    private static boolean chatEmojiEnabled = true;
    private static boolean chatEmojiUnicodeOnly;
    private static boolean chatEmojiConvertShortcodes = true;
    private static boolean chatSmooth = true;
    private static int chatSmoothSpeed = 3;
    private static boolean chatHidden;
    private static boolean chatPeekHeld;
    private static float chatOpacity = 1.0f;
    private static float chatBackgroundOpacity = 1.0f;
    private static int chatInputOpacity = 5;
    private static float chatScale = 1.0f;
    private static float chatWidthSetting = 1.0f;
    private static float chatHeightFocused = 1.0f;
    private static float chatHeightUnfocused = 0.5f;
    private static int chatMaxLines;
    private static boolean chatTimestamps;
    private static boolean chatTimestamp12h = true;
    private static boolean chatTimestampAmPm;
    private static boolean chatTimestampSeconds;
    private static boolean chatTimestampBrackets = true;
    private static boolean chatTimestampItalic = true;
    private static boolean chatTimestampBold;
    private static int chatTimestampColor = 0xFFAAAAAA;
    private static int chatBracketsColor = 0xFFAAAAAA;
    private static boolean chatNameBold;
    private static boolean chatNameItalic;
    private static boolean chatNameUnderline;
    private static boolean chatNameStrikethrough;
    private static boolean chatNameObfuscated;
    private static int chatNameColor;
    private static boolean chatCopyEnabled;
    private static boolean chatCopyRightClick = true;
    private static boolean chatHoverImagePreview;
    private static boolean chatPersistOptions = true;

    // Scroll and smooth-chat state.
    private static int chatScrollPos;
    private static boolean chatScrolled;
    private static float chatSmoothPercent = 1.0f;
    private static long chatSmoothLastMillis;

    // Mention state.
    private static String chatLocalPlayerName = "";
    private static String chatNickname = "";
    private static String chatLastPingText = "";
    private static int chatPingSequence;
    private static int chatPingPlayedSequence;
    private static long chatLastPingMillis;

    // Channel and profanity filters.
    private static final String[] chatFilterWords = new String[CHAT_MAX_FILTER_WORDS];
    private static int chatFilterCount;
    private static int chatProfanityLevel;
    private static boolean chatStopProfane;
    private static boolean chatShortChannelNames;
    private static boolean chatRemoveLobbyStatuses;
    private static boolean chatHideTeamChat;
    private static boolean chatHideGuildChat;
    private static boolean chatHidePartyChat;
    private static boolean chatHideShout;
    private static boolean chatHideSpectatorChat;
    private static boolean chatHideJoinMessages;
    private static boolean chatHideLeaveMessages;
    private static boolean chatHidePrivateMessages;

    // Emoji shortcode table.
    private static final String[] chatEmojiNames = new String[CHAT_MAX_EMOJI];
    private static final String[] chatEmojiGlyphs = new String[CHAT_MAX_EMOJI];
    private static int chatEmojiCount;
    private static boolean chatEmojiDefaults;

    // Tab strip.
    private static final String[] chatTabNames = new String[CHAT_MAX_TABS];
    private static final String[] chatTabPrefixes = new String[CHAT_MAX_TABS];
    private static final String[] chatTabPatterns = new String[CHAT_MAX_TABS];
    private static final int[] chatTabKinds = new int[CHAT_MAX_TABS];
    private static final int[] chatTabUnread = new int[CHAT_MAX_TABS];
    private static int chatTabCount;
    private static int chatActiveTab;
    private static int chatTabScrollOffset;
    private static boolean chatTabsActive = true;
    private static boolean chatShowTabOutsideChat = true;
    private static boolean chatTabsRemember = true;
    private static boolean chatTabCloseOnSwitch;
    private static boolean chatTabLockRecipient = true;
    private static final int[] chatTabLayX = new int[CHAT_MAX_TABS];
    private static final int[] chatTabLayW = new int[CHAT_MAX_TABS];
    private static final int[] chatTabLayIndex = new int[CHAT_MAX_TABS];
    private static int chatTabLayCount;
    private static boolean chatTabOverflow;
    private static int chatTabArrowLeftX;
    private static int chatTabArrowRightX;
    private static int chatTabRightBound;
    private static boolean chatTabsShowTabWithoutMessages;
    private static int chatTabsSwitchKeybind = Keyboard.KEY_TAB;
    private static int chatVisibilityKeybind;
    private static boolean chatPeekScrolling;
    private static boolean chatSearchActive;
    private static int chatSearchCounterX;
    private static final boolean[] chatTabEnabled = new boolean[CHAT_MAX_TABS];
    private static final boolean[] chatTabHideFromAll = new boolean[CHAT_MAX_TABS];
    private static final String[] chatTabSounds = new String[CHAT_MAX_TABS];
    private static final boolean[] chatTabOverrideBg = new boolean[CHAT_MAX_TABS];
    private static final int[] chatTabBgColors = new int[CHAT_MAX_TABS];
    private static final boolean[] chatTabUnreadBadge = new boolean[CHAT_MAX_TABS];
    private static final boolean[] chatTabCloseInactive = new boolean[CHAT_MAX_TABS];
    private static final int[] chatTabInactiveMinutes = new int[CHAT_MAX_TABS];
    private static long chatOpenMillis;
    private static long chatLastTabOpenMillis;
    private static long chatLastLineAddedMillis;
    private static float chatTabWheelAccum;

    // Input field.
    private static final StringBuilder chatInput = new StringBuilder(256);
    private static int chatInputCursor;
    private static boolean chatInputOpen;
    private static boolean chatEmojiPickerButton = true;
    private static int chatEmojiPickerSide = CHAT_PICKER_RIGHT;
    private static final String[] chatSent = new String[CHAT_MAX_SENT_HISTORY];
    private static int chatSentCount;
    private static int chatSentHead;
    private static int chatHistoryIndex = -1;
    private static String chatDraft = "";
    private static int chatCompleteIndex;
    private static String chatCompleteToken = "";
    private static String chatServerBrand = "";
    private static boolean chatSingleplayer;
    private static int chatServerMaxLength;

    // Live input routing: onFrame polls LWJGL state instead of draining its event queues,
    // so the game keeps every key and click. One bounded edge table, one repeat slot, one
    // outgoing-line slot and one popup/button result slot.
    private static final int CHAT_KEY_COUNT = 256; // Keyboard.KEYBOARD_SIZE in LWJGL 2.9.4
    private static final long CHAT_KEY_REPEAT_DELAY_MILLIS = 400L;
    private static final long CHAT_KEY_REPEAT_INTERVAL_MILLIS = 40L;
    private static final int CHAT_PENDING_MAX = 256;
    private static final boolean[] chatKeyDown = new boolean[CHAT_KEY_COUNT];
    private static final char[] chatKeyChar = new char[CHAT_KEY_COUNT];
    private static final char[] chatKeyCharShift = new char[CHAT_KEY_COUNT];
    private static boolean chatKeyMapBuilt;
    private static boolean chatInputWasOpen;
    private static boolean chatEdgesStale = true;
    private static boolean chatLastLeftDown;
    private static boolean chatLastRightDown;
    private static boolean chatLastMiddleDown;
    private static int chatRepeatKey = -1;
    private static long chatRepeatNextMillis;
    private static String chatOutgoing;
    private static String chatPendingAction;

    // Popups.
    private static final String[] chatPopupIds = new String[CHAT_MAX_POPUPS];
    private static final String[] chatPopupTitles = new String[CHAT_MAX_POPUPS];
    private static final String[] chatPopupDescriptions = new String[CHAT_MAX_POPUPS];
    private static final String[][] chatPopupOptions =
            new String[CHAT_MAX_POPUPS][CHAT_MAX_POPUP_OPTIONS];
    private static final long[] chatPopupEnds = new long[CHAT_MAX_POPUPS];
    private static final long[] chatPopupCreated = new long[CHAT_MAX_POPUPS];
    private static final float[] chatPopupEase = new float[CHAT_MAX_POPUPS];
    private static final float[] chatPopupSmoothY = new float[CHAT_MAX_POPUPS];
    private static final boolean[] chatPopupHiddenFlag = new boolean[CHAT_MAX_POPUPS];
    private static final boolean[] chatPopupSmoothInit = new boolean[CHAT_MAX_POPUPS];
    private static int chatPopupCount;
    private static int chatPopupsMaxShown = 5;
    private static int chatPopupsDurationSeconds = 15;
    private static boolean chatPopupsOverrideDuration;
    private static int chatPopupsPosition = CHAT_POPUP_TOP_CENTER;
    private static final String[] chatPopupRulePatterns = new String[CHAT_POPUP_RULES];
    private static final long[] chatPopupRuleSeconds = new long[CHAT_POPUP_RULES];
    private static int chatPopupsFirstKeybind = Keyboard.KEY_Y;
    private static int chatPopupsSecondKeybind = Keyboard.KEY_N;
    private static int chatPopupsThirdKeybind = Keyboard.KEY_NONE;
    private static int chatPopupsDismissKeybind = Keyboard.KEY_X;
    private static long chatPopupKeyDebounceUntil;
    private static boolean chatPopupsHideMessage;
    private static boolean chatPopupsSound = true;
    private static boolean chatPopupsFriendRequests = true;
    private static boolean chatPopupsPartyInvites = true;
    private static boolean chatPopupsDuelRequests = true;
    private static boolean chatPopupsGuildInvites = true;
    private static boolean chatPopupsTeleportRequests = true;

    // Popup frame scratch, filled by chatPopupFrame once per draw so the hit test sees
    // exactly the rects that were painted.
    private static final int[] chatPopupOrder = new int[CHAT_MAX_POPUPS];
    private static final int[] chatPopupTracked = new int[CHAT_MAX_POPUPS];
    private static final int[] chatPopupTrackedH = new int[CHAT_MAX_POPUPS];
    private static final float[] chatPopupTargetY = new float[CHAT_MAX_POPUPS];
    private static final boolean[] chatPopupTrackedHidden = new boolean[CHAT_MAX_POPUPS];
    private static final float[] chatPopupDrawX = new float[CHAT_MAX_POPUPS];
    private static final float[] chatPopupDrawY = new float[CHAT_MAX_POPUPS];
    private static final float[] chatPopupDrawAlpha = new float[CHAT_MAX_POPUPS];
    private static final int[] chatPopupDrawOptionY = new int[CHAT_MAX_POPUPS];
    private static final float[] chatPopupDrawButtonW = new float[CHAT_MAX_POPUPS];
    private static final int[] chatPopupDrawOptionCount = new int[CHAT_MAX_POPUPS];
    private static int chatPopupTrackedCount;
    private static int chatPopupVisibleCount;
    private static int chatPopupMoreCount;
    private static int chatPopupHitIndex;
    private static long chatPopupLastFrameMillis;
    private static float chatPopupPillY;
    private static int chatPopupPillLastCount;

    // Apollo chat buttons.
    private static final String[] chatButtonLabels = new String[CHAT_MAX_BUTTONS];
    private static final String[] chatButtonActions = new String[CHAT_MAX_BUTTONS];
    private static final int[] chatButtonX = new int[CHAT_MAX_BUTTONS];
    private static final int[] chatButtonY = new int[CHAT_MAX_BUTTONS];
    private static final int[] chatButtonW = new int[CHAT_MAX_BUTTONS];
    private static final int[] chatButtonH = new int[CHAT_MAX_BUTTONS];
    private static final float[] chatButtonScale = new float[CHAT_MAX_BUTTONS];
    private static final boolean[] chatButtonCircle = new boolean[CHAT_MAX_BUTTONS];
    private static int chatButtonCount;
    private static boolean chatBedScreen;
    private static boolean chatSuggestionOverlay;

    // Player heads.
    private static final String[] chatHeadNames = new String[CHAT_MAX_HEADS];
    private static final String[] chatHeadPaths = new String[CHAT_MAX_HEADS];
    private static final int[] chatHeadTextureIds = new int[CHAT_MAX_HEADS];
    private static int chatHeadCount;

    // Wrapped-segment scratch for one message (render thread only).
    private static final int[] chatWrapStart = new int[CHAT_WRAP_MAX];
    private static final int[] chatWrapEnd = new int[CHAT_WRAP_MAX];
    private static int chatWrapCount;

    static {
        chatTabNames[0] = "ALL";
        chatTabKinds[0] = CHAT_TAB_ALL;
        chatTabCount = 1;
        chatTabEnabled[0] = true;
        chatTabUnreadBadge[0] = true;
        chatTabInactiveMinutes[0] = 10;
        chatTabSounds[0] = "none";
        chatPopupRulePatterns[0] = "friend request";
        chatPopupRuleSeconds[0] = 300L;
        chatPopupRulePatterns[1] = "party";
        chatPopupRuleSeconds[1] = 60L;
        chatPopupRulePatterns[2] = "guild";
        chatPopupRuleSeconds[2] = 300L;
        chatPopupRulePatterns[3] = "duel";
        chatPopupRuleSeconds[3] = 60L;
        chatPopupRulePatterns[4] = "tpaccept";
        chatPopupRuleSeconds[4] = 120L;
    }

    private static int chatClampInt(int value, int min, int max) {
        return value < min ? min : (value > max ? max : value);
    }

    private static float chatClampFloat(float value, float min, float max) {
        if (!(value >= min)) {
            return min;
        }
        return value > max ? max : value;
    }

    private static void chatPersist(String key, String value) {
        if (chatPersistOptions) {
            addModEdit("chat", key, value);
        }
    }

    /**
     * Turns option persistence off while the agent applies stored config, so pushing the
     * saved values back in does not queue them as fresh edits. Default on.
     */
    public static void setChatPersistOptions(boolean persist) {
        chatPersistOptions = persist;
    }

    public static boolean isChatPersistOptions() {
        return chatPersistOptions;
    }

    /** Master switch for the chat overlay; on by default. */
    public static void setChatOverlayEnabled(boolean enabled) {
        chatOverlayEnabled = enabled;
        chatPersist("enabled", Boolean.toString(enabled));
    }

    public static boolean isChatOverlayEnabled() {
        return chatOverlayEnabled;
    }

    /** unlimitedChat: history cap 8192 instead of 100 (default true). */
    public static void setChatUnlimited(boolean unlimited) {
        chatUnlimited = unlimited;
        chatPersist("unlimitedChat", Boolean.toString(unlimited));
    }

    public static boolean isChatUnlimited() {
        return chatUnlimited;
    }

    /** modernChatLengthHypixel: 256-char input cap on Hypixel (default false). */
    public static void setChatModernLengthHypixel(boolean modern) {
        chatModernLengthHypixel = modern;
        chatPersist("modernChatLengthHypixel", Boolean.toString(modern));
    }

    public static boolean isChatModernLengthHypixel() {
        return chatModernLengthHypixel;
    }

    /** longChatSingleplayer: 10000-char input cap in singleplayer (default false). */
    public static void setChatLongSingleplayer(boolean longChat) {
        chatLongSingleplayer = longChat;
        chatPersist("longChatSingleplayer", Boolean.toString(longChat));
    }

    public static boolean isChatLongSingleplayer() {
        return chatLongSingleplayer;
    }

    /** stackMessages: merge consecutive equal lines into {@code [xN]} (default false). */
    public static void setChatStackMessages(boolean stack) {
        chatStackMessages = stack;
        chatPersist("stackMessages", Boolean.toString(stack));
    }

    public static boolean isChatStackMessages() {
        return chatStackMessages;
    }

    /** stackMessagesTimeBased: stacking expires after the window (default true). */
    public static void setChatStackTimeBased(boolean timeBased) {
        chatStackTimeBased = timeBased;
        chatPersist("stackMessagesTimeBased", Boolean.toString(timeBased));
    }

    public static boolean isChatStackTimeBased() {
        return chatStackTimeBased;
    }

    /** timeBasedStackMessagesTimeframe in seconds, 1..60, default 10. */
    public static void setChatStackWindowSeconds(int seconds) {
        chatStackWindowSeconds = chatClampInt(seconds, 1, 60);
        chatPersist("timeBasedStackMessagesTimeframe", Integer.toString(chatStackWindowSeconds));
    }

    public static int getChatStackWindowSeconds() {
        return chatStackWindowSeconds;
    }

    public static void setChatStackIgnoreBlank(boolean ignore) {
        chatStackIgnoreBlank = ignore;
        chatPersist("chatStackIgnoreBlank", Boolean.toString(ignore));
    }

    public static boolean isChatStackIgnoreBlank() {
        return chatStackIgnoreBlank;
    }

    public static void setChatStackIgnoreBreak(boolean ignore) {
        chatStackIgnoreBreak = ignore;
        chatPersist("chatStackIgnoreBreak", Boolean.toString(ignore));
    }

    public static boolean isChatStackIgnoreBreak() {
        return chatStackIgnoreBreak;
    }

    /** chatHeight: lifts the chat 12 px (default false). */
    public static void setChatLift(boolean lift) {
        chatLift = lift;
        chatPersist("chatHeight", Boolean.toString(lift));
    }

    public static boolean isChatLift() {
        return chatLift;
    }

    /** chatShadow: text shadow on chat lines (default true). */
    public static void setChatShadow(boolean shadow) {
        chatShadow = shadow;
        chatPersist("chatShadow", Boolean.toString(shadow));
    }

    public static boolean isChatShadow() {
        return chatShadow;
    }

    /** disableChat: drop every inbound line (default false). */
    public static void setChatDisabled(boolean disable) {
        chatDisable = disable;
        chatPersist("disableChat", Boolean.toString(disable));
    }

    public static boolean isChatDisabled() {
        return chatDisable;
    }

    /** noCloseMyChat: the game cannot clear the chat (default true). */
    public static void setChatNoClose(boolean noClose) {
        chatNoClose = noClose;
        chatPersist("noCloseMyChat", Boolean.toString(noClose));
    }

    public static boolean isChatNoClose() {
        return chatNoClose;
    }

    /** chatPingSound: mention detection runs at all (default true). */
    public static void setChatPing(boolean ping) {
        chatPingEnabled = ping;
        chatPersist("chatPingSound", Boolean.toString(ping));
    }

    public static boolean isChatPing() {
        return chatPingEnabled;
    }

    /** chatPingExactMatch: word match instead of substring (default false). */
    public static void setChatPingExact(boolean exact) {
        chatPingExact = exact;
        chatPersist("chatPingExactMatch", Boolean.toString(exact));
    }

    public static boolean isChatPingExact() {
        return chatPingExact;
    }

    /** chatPingSound: ask the caller to play the mention sound (default true). */
    public static void setChatPingSound(boolean sound) {
        chatPingSound = sound;
        chatPersist("chatPingPlaySound", Boolean.toString(sound));
    }

    public static boolean isChatPingSound() {
        return chatPingSound;
    }

    /** chatHeads: player-head avatars in front of chat lines (default false). */
    public static void setChatHeads(boolean heads) {
        chatHeads = heads;
        chatPersist("chatHeads", Boolean.toString(heads));
    }

    public static boolean isChatHeads() {
        return chatHeads;
    }

    public static void setChatHeadsFetchUnknown(boolean fetch) {
        chatHeadsFetchUnknown = fetch;
        chatPersist("chatHeadsFetchUnknown", Boolean.toString(fetch));
    }

    public static boolean isChatHeadsFetchUnknown() {
        return chatHeadsFetchUnknown;
    }

    /** chatEmoji: emoji transform on inbound lines (default true). */
    public static void setChatEmoji(boolean emoji) {
        chatEmojiEnabled = emoji;
        chatPersist("chatEmoji", Boolean.toString(emoji));
    }

    public static boolean isChatEmoji() {
        return chatEmojiEnabled;
    }

    public static void setChatEmojiUnicodeOnly(boolean unicodeOnly) {
        chatEmojiUnicodeOnly = unicodeOnly;
        chatPersist("chatEmojiUnicodeOnly", Boolean.toString(unicodeOnly));
    }

    public static boolean isChatEmojiUnicodeOnly() {
        return chatEmojiUnicodeOnly;
    }

    public static void setChatEmojiConvertShortcodes(boolean convert) {
        chatEmojiConvertShortcodes = convert;
        chatPersist("chatEmojiConvertShortcodes", Boolean.toString(convert));
    }

    public static boolean isChatEmojiConvertShortcodes() {
        return chatEmojiConvertShortcodes;
    }

    /** smoothChat: rising-line animation (default true). */
    public static void setChatSmooth(boolean smooth) {
        chatSmooth = smooth;
        chatPersist("smoothChat", Boolean.toString(smooth));
    }

    public static boolean isChatSmooth() {
        return chatSmooth;
    }

    /** smoothChatSpeed 1..10 (default 3), maps to a 0.001..0.01 lerp. */
    public static void setChatSmoothSpeed(int speed) {
        chatSmoothSpeed = chatClampInt(speed, 1, 10);
        chatPersist("smoothChatSpeed", Integer.toString(chatSmoothSpeed));
    }

    public static int getChatSmoothSpeed() {
        return chatSmoothSpeed;
    }

    /** Hidden mode: cancels the whole chat draw, toggled by chatVisibilityKeybind. */
    public static void setChatHidden(boolean hidden) {
        chatHidden = hidden;
        chatPersist("chatHidden", Boolean.toString(hidden));
    }

    public static boolean isChatHidden() {
        return chatHidden;
    }

    public static boolean toggleChatVisibility() {
        chatHidden = !chatHidden;
        chatPersist("chatHidden", Boolean.toString(chatHidden));
        return chatHidden;
    }

    /** Dynamic chatVisibility label: green ON, red OFF. */
    public static String getChatVisibilityLabel() {
        return chatHidden ? "\u00a7cOFF" : "\u00a7aON";
    }

    /** Peek: draws the chat visually without opening the input (chatPeekKeybind held). */
    public static void setChatPeekHeld(boolean held) {
        if (held && !chatPeekHeld) {
            chatOpenMillis = System.currentTimeMillis();
        }
        chatPeekHeld = held;
    }

    public static boolean isChatPeekHeld() {
        return chatPeekHeld;
    }

    /** chatOpacity 0..1, Lunar default 1.0 (multiplied as opacity*0.9+0.1). */
    public static void setChatOpacity(float opacity) {
        chatOpacity = chatClampFloat(opacity, 0.0f, 1.0f);
        chatPersist("chatOpacity", Float.toString(chatOpacity));
    }

    public static float getChatOpacity() {
        return chatOpacity;
    }

    /** chatBackgroundOpacity 0..1, default 1.0; multiplies the per-line and big fills. */
    public static void setChatBackgroundOpacity(float opacity) {
        chatBackgroundOpacity = chatClampFloat(opacity, 0.0f, 1.0f);
        chatPersist("chatBackgroundOpacity", Float.toString(chatBackgroundOpacity));
    }

    public static float getChatBackgroundOpacity() {
        return chatBackgroundOpacity;
    }

    /** inputFieldOpacity 0..10, default 5; maps to a 0..2 backing alpha multiplier. */
    public static void setChatInputOpacity(int opacity) {
        chatInputOpacity = chatClampInt(opacity, 0, 10);
        chatPersist("inputFieldOpacity", Integer.toString(chatInputOpacity));
    }

    public static int getChatInputOpacity() {
        return chatInputOpacity;
    }

    /** chatScale 0.25..2, default 1.0. */
    public static void setChatScale(float scale) {
        chatScale = chatClampFloat(scale, 0.25f, 2.0f);
        chatPersist("chatScale", Float.toString(chatScale));
    }

    public static float getChatScale() {
        return chatScale;
    }

    /** chatWidth 0..1, default 1.0; width in GUI px is {@code s*(320-40)+40}. */
    public static void setChatWidth(float width) {
        chatWidthSetting = chatClampFloat(width, 0.0f, 1.0f);
        chatPersist("chatWidth", Float.toString(chatWidthSetting));
    }

    public static float getChatWidth() {
        return chatWidthSetting;
    }

    /** chatHeightFocused 0..1, default 1.0; height is {@code s*(180-20)+20}. */
    public static void setChatHeightFocused(float height) {
        chatHeightFocused = chatClampFloat(height, 0.0f, 1.0f);
        chatPersist("chatHeightFocused", Float.toString(chatHeightFocused));
    }

    public static float getChatHeightFocused() {
        return chatHeightFocused;
    }

    /** chatHeightUnfocused 0..1, default 0.5. */
    public static void setChatHeightUnfocused(float height) {
        chatHeightUnfocused = chatClampFloat(height, 0.0f, 1.0f);
        chatPersist("chatHeightUnfocused", Float.toString(chatHeightUnfocused));
    }

    public static float getChatHeightUnfocused() {
        return chatHeightUnfocused;
    }

    /** Explicit visible-line cap, 0 (default) derives it from the height. */
    public static void setChatMaxLines(int lines) {
        chatMaxLines = chatClampInt(lines, 0, 64);
        chatPersist("chatMaxLines", Integer.toString(chatMaxLines));
    }

    public static int getChatMaxLines() {
        return chatMaxLines;
    }

    /** chatTimestamps (default false). */
    public static void setChatTimestamps(boolean timestamps) {
        chatTimestamps = timestamps;
        chatPersist("chatTimestamps", Boolean.toString(timestamps));
    }

    public static boolean isChatTimestamps() {
        return chatTimestamps;
    }

    /** twelveHourClock (default true). */
    public static void setChatTimestamp12h(boolean twelveHour) {
        chatTimestamp12h = twelveHour;
        chatPersist("twelveHourClock", Boolean.toString(twelveHour));
    }

    public static boolean isChatTimestamp12h() {
        return chatTimestamp12h;
    }

    /** showAmPm (default false; only meaningful on the 12-hour clock). */
    public static void setChatTimestampAmPm(boolean amPm) {
        chatTimestampAmPm = amPm;
        chatPersist("showAmPm", Boolean.toString(amPm));
    }

    public static boolean isChatTimestampAmPm() {
        return chatTimestampAmPm;
    }

    /** showSeconds (default false). */
    public static void setChatTimestampSeconds(boolean seconds) {
        chatTimestampSeconds = seconds;
        chatPersist("showSeconds", Boolean.toString(seconds));
    }

    public static boolean isChatTimestampSeconds() {
        return chatTimestampSeconds;
    }

    /** showBrackets (default true). */
    public static void setChatTimestampBrackets(boolean brackets) {
        chatTimestampBrackets = brackets;
        chatPersist("showBrackets", Boolean.toString(brackets));
    }

    public static boolean isChatTimestampBrackets() {
        return chatTimestampBrackets;
    }

    /** timestampItalics (default true; kept for parity, plain lines carry one style). */
    public static void setChatTimestampItalic(boolean italic) {
        chatTimestampItalic = italic;
        chatPersist("timestampItalics", Boolean.toString(italic));
    }

    public static boolean isChatTimestampItalic() {
        return chatTimestampItalic;
    }

    /** timestampBold (default false; kept for parity). */
    public static void setChatTimestampBold(boolean bold) {
        chatTimestampBold = bold;
        chatPersist("timestampBold", Boolean.toString(bold));
    }

    public static boolean isChatTimestampBold() {
        return chatTimestampBold;
    }

    /** timestampColor ARGB (default NamedTextColor.GRAY). */
    public static void setChatTimestampColor(int argb) {
        chatTimestampColor = normalizeColor(argb);
        chatPersist("timestampColor", Integer.toHexString(chatTimestampColor));
    }

    public static int getChatTimestampColor() {
        return chatTimestampColor;
    }

    /** bracketsColor ARGB (default NamedTextColor.GRAY). */
    public static void setChatBracketsColor(int argb) {
        chatBracketsColor = normalizeColor(argb);
        chatPersist("bracketsColor", Integer.toHexString(chatBracketsColor));
    }

    public static int getChatBracketsColor() {
        return chatBracketsColor;
    }

    /** chatNameColor, 0 = OFF (default). */
    public static void setChatNameColor(int argb) {
        chatNameColor = argb;
        chatPersist("chatNameColor", Integer.toHexString(argb));
    }

    public static int getChatNameColor() {
        return chatNameColor;
    }

    public static void setChatNameBold(boolean bold) {
        chatNameBold = bold;
        chatPersist("chatNameBold", Boolean.toString(bold));
    }

    public static boolean isChatNameBold() {
        return chatNameBold;
    }

    public static void setChatNameItalic(boolean italic) {
        chatNameItalic = italic;
        chatPersist("chatNameItalic", Boolean.toString(italic));
    }

    public static boolean isChatNameItalic() {
        return chatNameItalic;
    }

    public static void setChatNameUnderline(boolean underline) {
        chatNameUnderline = underline;
        chatPersist("chatNameUnderline", Boolean.toString(underline));
    }

    public static boolean isChatNameUnderline() {
        return chatNameUnderline;
    }

    public static void setChatNameStrikethrough(boolean strike) {
        chatNameStrikethrough = strike;
        chatPersist("chatNameStrikethrough", Boolean.toString(strike));
    }

    public static boolean isChatNameStrikethrough() {
        return chatNameStrikethrough;
    }

    public static void setChatNameObfuscated(boolean obfuscated) {
        chatNameObfuscated = obfuscated;
        chatPersist("chatNameObfuscated", Boolean.toString(obfuscated));
    }

    public static boolean isChatNameObfuscated() {
        return chatNameObfuscated;
    }

    /** Tabs on by default; off hides the whole strip. */
    public static void setChatTabsActive(boolean active) {
        chatTabsActive = active;
        chatPersist("tabsActive", Boolean.toString(active));
    }

    public static boolean isChatTabsActive() {
        return chatTabsActive;
    }

    /** showTabOutsideChat: the strip stays visible while chat is closed. */
    public static void setChatShowTabOutsideChat(boolean show) {
        chatShowTabOutsideChat = show;
        chatPersist("showTabOutsideChat", Boolean.toString(show));
    }

    public static boolean isChatShowTabOutsideChat() {
        return chatShowTabOutsideChat;
    }

    /** chatTabsRememberTab: reopen on the last tab (default true). */
    public static void setChatTabsRemember(boolean remember) {
        chatTabsRemember = remember;
        chatPersist("chatTabsRememberTab", Boolean.toString(remember));
    }

    public static boolean isChatTabsRemember() {
        return chatTabsRemember;
    }

    /** chatTabCloseOnSwitch (default false). */
    public static void setChatTabCloseOnSwitch(boolean close) {
        chatTabCloseOnSwitch = close;
        chatPersist("chatTabCloseOnSwitch", Boolean.toString(close));
    }

    public static boolean isChatTabCloseOnSwitch() {
        return chatTabCloseOnSwitch;
    }

    /** chatTabLockRecipient: keep the last PM partner as the /r target (default true). */
    public static void setChatTabLockRecipient(boolean lock) {
        chatTabLockRecipient = lock;
        chatPersist("chatTabLockRecipient", Boolean.toString(lock));
    }

    public static boolean isChatTabLockRecipient() {
        return chatTabLockRecipient;
    }

    /** chatTabsShowTabWithoutMessages: keep the strip at full alpha with no lines. */
    public static void setChatTabsShowTabWithoutMessages(boolean show) {
        chatTabsShowTabWithoutMessages = show;
        chatPersist("chatTabsShowTabWithoutMessages", Boolean.toString(show));
    }

    public static boolean isChatTabsShowTabWithoutMessages() {
        return chatTabsShowTabWithoutMessages;
    }

    /** chatTabsSwitchKeybind (default TAB); 0 is unbound. */
    public static void setChatTabsSwitchKeybind(int key) {
        chatTabsSwitchKeybind = Math.max(0, key);
        chatPersist("chatTabsSwitchKeybind", Integer.toString(chatTabsSwitchKeybind));
    }

    public static int getChatTabsSwitchKeybind() {
        return chatTabsSwitchKeybind;
    }

    /** chatVisibilityKeybind: toggles hidden mode; 0 is unbound. */
    public static void setChatVisibilityKeybind(int key) {
        chatVisibilityKeybind = Math.max(0, key);
        chatPersist("chatVisibilityKeybind", Integer.toString(chatVisibilityKeybind));
    }

    public static int getChatVisibilityKeybind() {
        return chatVisibilityKeybind;
    }

    /** chatPeekScrolling: wheel scrolls while the peek key is held. */
    public static void setChatPeekScrolling(boolean scrolling) {
        chatPeekScrolling = scrolling;
        chatPersist("chatPeekScrolling", Boolean.toString(scrolling));
    }

    public static boolean isChatPeekScrolling() {
        return chatPeekScrolling;
    }

    /** Emoji picker button (default true) and its side: {@link #CHAT_PICKER_RIGHT}/{@link #CHAT_PICKER_LEFT}. */
    public static void setChatEmojiPickerButton(boolean on) {
        chatEmojiPickerButton = on;
        chatPersist("chatEmojiPickerButton", Boolean.toString(on));
    }

    public static boolean isChatEmojiPickerButton() {
        return chatEmojiPickerButton;
    }

    public static void setChatEmojiPickerSide(int side) {
        chatEmojiPickerSide = side == CHAT_PICKER_LEFT ? CHAT_PICKER_LEFT : CHAT_PICKER_RIGHT;
        chatPersist("chatEmojiPickerSide", Integer.toString(chatEmojiPickerSide));
    }

    public static int getChatEmojiPickerSide() {
        return chatEmojiPickerSide;
    }

    /** Search block state that bounds the tab strip: active flag and result counter X. */
    public static void setChatSearchActive(boolean active) {
        chatSearchActive = active;
    }

    public static boolean isChatSearchActive() {
        return chatSearchActive;
    }

    public static void setChatSearchCounterX(int x) {
        chatSearchCounterX = Math.max(0, x);
    }

    public static int getChatSearchCounterX() {
        return chatSearchCounterX;
    }

    // Per-tab option block (enabled / hideFromAll / sound / background / unread / inactive).

    private static boolean chatTabIndexValid(int index) {
        return index >= 0 && index < CHAT_MAX_TABS;
    }

    public static void setChatTabEnabled(int index, boolean enabled) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        chatTabEnabled[index] = enabled;
        chatPersist("enabled", Boolean.toString(enabled));
    }

    public static boolean isChatTabEnabled(int index) {
        return chatTabIndexValid(index) && chatTabEnabled[index];
    }

    public static void setChatTabHideFromAll(int index, boolean hide) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        chatTabHideFromAll[index] = hide;
        chatPersist("chatTabHideFromAll", Boolean.toString(hide));
    }

    public static boolean isChatTabHideFromAll(int index) {
        return chatTabIndexValid(index) && chatTabHideFromAll[index];
    }

    public static void setChatTabSound(int index, String sound) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        String clean = sound == null || sound.trim().isEmpty() ? "none" : truncate(sound.trim(), 64);
        chatTabSounds[index] = clean;
        chatPersist("chatTabSound", clean);
    }

    public static String getChatTabSound(int index) {
        return chatTabIndexValid(index) ? chatTabSounds[index] : null;
    }

    public static void setChatTabOverrideBackgroundColor(int index, boolean override) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        chatTabOverrideBg[index] = override;
        chatPersist("chatTabOverrideBackgroundColor", Boolean.toString(override));
    }

    public static boolean isChatTabOverrideBackgroundColor(int index) {
        return chatTabIndexValid(index) && chatTabOverrideBg[index];
    }

    public static void setChatTabBackgroundColor(int index, int argb) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        chatTabBgColors[index] = normalizeColor(argb);
        chatPersist("chatTabBackgroundColor", Integer.toHexString(chatTabBgColors[index]));
    }

    public static int getChatTabBackgroundColor(int index) {
        return chatTabIndexValid(index) ? chatTabBgColors[index] : 0x80000000;
    }

    public static void setChatTabUnreadBadge(int index, boolean badge) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        chatTabUnreadBadge[index] = badge;
        chatPersist("chatTabUnreadBadge", Boolean.toString(badge));
    }

    public static boolean isChatTabUnreadBadge(int index) {
        return chatTabIndexValid(index) && chatTabUnreadBadge[index];
    }

    public static void setChatTabCloseInactive(int index, boolean close) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        chatTabCloseInactive[index] = close;
        chatPersist("chatTabCloseInactive", Boolean.toString(close));
    }

    public static boolean isChatTabCloseInactive(int index) {
        return chatTabIndexValid(index) && chatTabCloseInactive[index];
    }

    public static void setChatTabInactiveMinutes(int index, int minutes) {
        if (!chatTabIndexValid(index)) {
            return;
        }
        chatTabInactiveMinutes[index] = chatClampInt(minutes, 1, 120);
        chatPersist("chatTabInactiveMinutes", Integer.toString(chatTabInactiveMinutes[index]));
    }

    public static int getChatTabInactiveMinutes(int index) {
        return chatTabIndexValid(index) ? chatTabInactiveMinutes[index] : 10;
    }

    // Popup rows: keybinds, hide-message, sound and parser gates.

    public static void setChatPopupsFirstOptionKeybind(int key) {
        chatPopupsFirstKeybind = Math.max(0, key);
        chatPersist("chatPopupsFirstOptionKeybind", Integer.toString(chatPopupsFirstKeybind));
    }

    public static int getChatPopupsFirstOptionKeybind() {
        return chatPopupsFirstKeybind;
    }

    public static void setChatPopupsSecondOptionKeybind(int key) {
        chatPopupsSecondKeybind = Math.max(0, key);
        chatPersist("chatPopupsSecondOptionKeybind", Integer.toString(chatPopupsSecondKeybind));
    }

    public static int getChatPopupsSecondOptionKeybind() {
        return chatPopupsSecondKeybind;
    }

    public static void setChatPopupsThirdOptionKeybind(int key) {
        chatPopupsThirdKeybind = Math.max(0, key);
        chatPersist("chatPopupsThirdOptionKeybind", Integer.toString(chatPopupsThirdKeybind));
    }

    public static int getChatPopupsThirdOptionKeybind() {
        return chatPopupsThirdKeybind;
    }

    public static void setChatPopupsDismissKeybind(int key) {
        chatPopupsDismissKeybind = Math.max(0, key);
        chatPersist("chatPopupsDismissKeybind", Integer.toString(chatPopupsDismissKeybind));
    }

    public static int getChatPopupsDismissKeybind() {
        return chatPopupsDismissKeybind;
    }

    public static void setChatPopupsHideMessage(boolean hide) {
        chatPopupsHideMessage = hide;
        chatPersist("chatPopupsHideMessage", Boolean.toString(hide));
    }

    public static boolean isChatPopupsHideMessage() {
        return chatPopupsHideMessage;
    }

    public static void setChatPopupsSound(boolean sound) {
        chatPopupsSound = sound;
        chatPersist("chatPopupsSound", Boolean.toString(sound));
    }

    public static boolean isChatPopupsSound() {
        return chatPopupsSound;
    }

    public static void setChatPopupsFriendRequests(boolean on) {
        chatPopupsFriendRequests = on;
        chatPersist("chatPopupsFriendRequests", Boolean.toString(on));
    }

    public static boolean isChatPopupsFriendRequests() {
        return chatPopupsFriendRequests;
    }

    public static void setChatPopupsPartyInvites(boolean on) {
        chatPopupsPartyInvites = on;
        chatPersist("chatPopupsPartyInvites", Boolean.toString(on));
    }

    public static boolean isChatPopupsPartyInvites() {
        return chatPopupsPartyInvites;
    }

    public static void setChatPopupsDuelRequests(boolean on) {
        chatPopupsDuelRequests = on;
        chatPersist("chatPopupsDuelRequests", Boolean.toString(on));
    }

    public static boolean isChatPopupsDuelRequests() {
        return chatPopupsDuelRequests;
    }

    public static void setChatPopupsGuildInvites(boolean on) {
        chatPopupsGuildInvites = on;
        chatPersist("chatPopupsGuildInvites", Boolean.toString(on));
    }

    public static boolean isChatPopupsGuildInvites() {
        return chatPopupsGuildInvites;
    }

    public static void setChatPopupsTeleportRequests(boolean on) {
        chatPopupsTeleportRequests = on;
        chatPersist("chatPopupsTeleportRequests", Boolean.toString(on));
    }

    public static boolean isChatPopupsTeleportRequests() {
        return chatPopupsTeleportRequests;
    }

    /** chatPopupsMaxShown 1..10, default 5. */
    public static void setChatPopupsMaxShown(int max) {
        chatPopupsMaxShown = chatClampInt(max, 1, 10);
        chatPersist("chatPopupsMaxShown", Integer.toString(chatPopupsMaxShown));
    }

    public static int getChatPopupsMaxShown() {
        return chatPopupsMaxShown;
    }

    /** chatPopupsDurationSeconds 5..60, default 15. */
    public static void setChatPopupsDurationSeconds(int seconds) {
        chatPopupsDurationSeconds = chatClampInt(seconds, 5, 60);
        chatPersist("chatPopupsDurationSeconds", Integer.toString(chatPopupsDurationSeconds));
    }

    public static int getChatPopupsDurationSeconds() {
        return chatPopupsDurationSeconds;
    }

    public static void setChatPopupsOverrideDuration(boolean override) {
        chatPopupsOverrideDuration = override;
        chatPersist("chatPopupsOverrideDuration", Boolean.toString(override));
    }

    public static boolean isChatPopupsOverrideDuration() {
        return chatPopupsOverrideDuration;
    }

    /** chatPopupsPosition: 0 topCenter, 1 topLeft, 2 topRight, 3 bottomLeft, 4 bottomRight. */
    public static void setChatPopupsPosition(int position) {
        chatPopupsPosition = chatClampInt(position, 0, 4);
        chatPersist("chatPopupsPosition", Integer.toString(chatPopupsPosition));
    }

    public static int getChatPopupsPosition() {
        return chatPopupsPosition;
    }

    public static void setChatCopy(boolean copy) {
        chatCopyEnabled = copy;
        chatPersist("copyChat", Boolean.toString(copy));
    }

    public static boolean isChatCopy() {
        return chatCopyEnabled;
    }

    public static void setChatCopyRightClick(boolean rightClick) {
        chatCopyRightClick = rightClick;
        chatPersist("copyChatRightClick", Boolean.toString(rightClick));
    }

    public static boolean isChatCopyRightClick() {
        return chatCopyRightClick;
    }

    public static void setChatHoverImagePreview(boolean preview) {
        chatHoverImagePreview = preview;
        chatPersist("hoverImagePreview", Boolean.toString(preview));
    }

    public static boolean isChatHoverImagePreview() {
        return chatHoverImagePreview;
    }

    /** profanity level: 0 OFF, 1 NORMAL, 2 HIGH, 3 CUSTOM. */
    public static void setChatProfanityLevel(int level) {
        chatProfanityLevel = chatClampInt(level, 0, 3);
        chatPersist("profanity", Integer.toString(chatProfanityLevel));
    }

    public static int getChatProfanityLevel() {
        return chatProfanityLevel;
    }

    /** stopProfaneMessages: cancel instead of masking (default false). */
    public static void setChatStopProfane(boolean stop) {
        chatStopProfane = stop;
        chatPersist("stopProfaneMessages", Boolean.toString(stop));
    }

    public static boolean isChatStopProfane() {
        return chatStopProfane;
    }

    // ---- Lunar chat: inbound pipeline ----------------------------------------------------

    /** Built-in profanity words, used by the NORMAL/HIGH levels (the custom list adds to them). */
    private static final String[] CHAT_PROFANITY_WORDS = {
        "fuck", "shit", "bitch", "asshole", "damn", "cunt", "dick", "pussy", "bastard", "whore"
    };

    /** Sets the local player name used by mention detection; null or blank disables it. */
    public static void setChatLocalPlayerName(String name) {
        chatLocalPlayerName = name == null ? "" : truncate(name.trim(), 16);
    }

    public static String getChatLocalPlayerName() {
        return chatLocalPlayerName;
    }

    /** Optional account nickname; matched the same way as the player name. */
    public static void setChatNickname(String nickname) {
        chatNickname = nickname == null ? "" : truncate(nickname.trim(), 16);
    }

    public static String getChatNickname() {
        return chatNickname;
    }

    /** Singleplayer flag, feeds the 10000-char input cap. */
    public static void setChatSingleplayer(boolean singleplayer) {
        chatSingleplayer = singleplayer;
    }

    public static boolean isChatSingleplayer() {
        return chatSingleplayer;
    }

    /** Server brand (lower case compares: {@code hypixel}), feeds the 256-char cap. */
    public static void setChatServerBrand(String brand) {
        chatServerBrand = brand == null ? "" : truncate(brand.trim(), 32);
    }

    public static String getChatServerBrand() {
        return chatServerBrand;
    }

    /** Server rule override of the input cap; 0 means no override. */
    public static void setChatServerMaxLength(int maxLength) {
        chatServerMaxLength = maxLength < 0 ? 0 : (maxLength > CHAT_INPUT_MAX_MESSAGE ? CHAT_INPUT_MAX_MESSAGE : maxLength);
    }

    public static int getChatServerMaxLength() {
        return chatServerMaxLength;
    }

    /** Adds one custom profanity/filter literal (CUSTOM level and all levels for masking). */
    public static boolean addChatFilterWord(String word) {
        String clean = cleanLine(word, 32);
        if (clean == null) {
            return false;
        }
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < chatFilterCount; i++) {
                if (clean.equalsIgnoreCase(chatFilterWords[i])) {
                    return false;
                }
            }
            if (chatFilterCount >= CHAT_MAX_FILTER_WORDS) {
                return false;
            }
            chatFilterWords[chatFilterCount++] = clean;
            return true;
        }
    }

    public static void clearChatFilterWords() {
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < CHAT_MAX_FILTER_WORDS; i++) {
                chatFilterWords[i] = null;
            }
            chatFilterCount = 0;
        }
    }

    public static int getChatFilterCount() {
        synchronized (CHAT_LOCK) {
            return chatFilterCount;
        }
    }

    /**
     * Channel filter toggle by index (research/29 §4 order): 0 short channel names,
     * 1 remove lobby statuses, 2 team, 3 guild, 4 party, 5 shout, 6 spectator,
     * 7 join messages, 8 leave messages, 9 private messages.
     */
    public static void setChatChannelFilter(int index, boolean enabled) {
        switch (index) {
            case 0: chatShortChannelNames = enabled; break;
            case 1: chatRemoveLobbyStatuses = enabled; break;
            case 2: chatHideTeamChat = enabled; break;
            case 3: chatHideGuildChat = enabled; break;
            case 4: chatHidePartyChat = enabled; break;
            case 5: chatHideShout = enabled; break;
            case 6: chatHideSpectatorChat = enabled; break;
            case 7: chatHideJoinMessages = enabled; break;
            case 8: chatHideLeaveMessages = enabled; break;
            case 9: chatHidePrivateMessages = enabled; break;
            default: break;
        }
    }

    public static boolean getChatChannelFilter(int index) {
        switch (index) {
            case 0: return chatShortChannelNames;
            case 1: return chatRemoveLobbyStatuses;
            case 2: return chatHideTeamChat;
            case 3: return chatHideGuildChat;
            case 4: return chatHidePartyChat;
            case 5: return chatHideShout;
            case 6: return chatHideSpectatorChat;
            case 7: return chatHideJoinMessages;
            case 8: return chatHideLeaveMessages;
            case 9: return chatHidePrivateMessages;
            default: return false;
        }
    }

    public static String getChatChannelFilterLabel(int index) {
        switch (index) {
            case 0: return "Short channel names";
            case 1: return "Remove lobby statuses";
            case 2: return "Hide team chat";
            case 3: return "Hide guild chat";
            case 4: return "Hide party chat";
            case 5: return "Hide shout";
            case 6: return "Hide spectator chat";
            case 7: return "Hide join messages";
            case 8: return "Hide leave messages";
            case 9: return "Hide private messages";
            default: return "";
        }
    }

    /** Number of channel filter toggles. */
    public static int getChatChannelFilterCount() {
        return 10;
    }

    /**
     * The inbound pipeline (research/65 §1.2): filters, ping detection, emoji expansion,
     * timestamp, stacking, head lookup and storage. Returns the line's Lunar id, or -1 when
     * the line was dropped. Null-safe, bounded, never throws.
     */
    public static int addChatMessage(String message) {
        return addChatMessage(message, null);
    }

    /** Same as {@link #addChatMessage(String)} with a sender name for player tabs and heads. */
    public static int addChatMessage(String message, String sender) {
        if (message == null) {
            return -1;
        }
        String text = message.replace('\r', ' ').replace('\n', ' ').trim();
        if (text.isEmpty()) {
            return -1;
        }
        text = truncate(text, CHAT_MAX_LINE_LENGTH);
        String name = sender == null ? "" : truncate(sender.trim(), 16);
        long now = System.currentTimeMillis();
        synchronized (CHAT_LOCK) {
            if (chatDisable) {
                return -1;
            }
            text = chatMaskProfanity(text);
            if (text == null) {
                return -1;
            }
            text = chatApplyChannelFilters(text);
            if (text == null) {
                return -1;
            }
            boolean ping = false;
            if (chatPingEnabled && chatIsMention(text) && !chatIsLobbyMessage(text)
                    && !text.equals(chatLastPingText)) {
                ping = true;
                chatLastPingText = text;
                chatLastPingMillis = now;
                if (chatPingSound) {
                    chatPingSequence++;
                }
            }
            if (chatEmojiEnabled) {
                text = chatExpandEmoji(text);
            }
            int stampLength = 0;
            if (chatTimestamps) {
                String stamp = chatBuildTimestamp(now);
                stampLength = stamp.length();
                text = stamp + text;
            }
            if (chatStackMessages && chatCount > 0) {
                int newest = chatSlot(0);
                long window = chatStackWindowSeconds * 1000L;
                boolean same = text.equals(chatTexts[newest]);
                boolean fresh = !chatStackTimeBased || now - chatTimes[newest] <= window;
                boolean stackable = !(chatStackIgnoreBlank && chatIsBlank(text))
                        && !(chatStackIgnoreBreak && chatIsBreak(text));
                if (same && fresh && stackable) {
                    if (chatStacks[newest] < 999) {
                        chatStacks[newest]++;
                    }
                    chatTimes[newest] = now;
                    return chatIds[newest];
                }
            }
            if (chatCount == 0) {
                chatHead = 0;
                chatCount = 1;
            } else {
                chatHead = (chatHead + 1) % CHAT_MAX_HISTORY;
                if (chatCount < CHAT_MAX_HISTORY) {
                    chatCount++;
                }
            }
            int slot = chatHead;
            chatTexts[slot] = text;
            chatTimes[slot] = now;
            chatLastLineAddedMillis = now;
            chatIds[slot] = chatIdCounter;
            chatIdCounter++;
            if (chatIdCounter < 1) {
                chatIdCounter = 1;
            }
            chatStacks[slot] = 1;
            chatStampLengths[slot] = stampLength;
            chatPings[slot] = ping;
            chatSenders[slot] = name.isEmpty() ? null : name;
            chatTabMasks[slot] = chatRouteTabsLocked(text, name);
            int cap = chatUnlimited ? CHAT_MAX_HISTORY : CHAT_MAX_HISTORY_LIMITED;
            if (chatCount > cap) {
                chatCount = cap;
            }
            if (chatScrollPos > chatCount) {
                chatScrollPos = chatCount;
            }
            chatSmoothPercent = 0.0f;
            return chatIds[slot];
        }
    }

    /** Ring index of an entry by age, 0 = newest. Caller holds CHAT_LOCK or accepts a race. */
    private static int chatSlot(int age) {
        return (chatHead - age + CHAT_MAX_HISTORY * 2) % CHAT_MAX_HISTORY;
    }

    private static String chatTextAt(int age) {
        synchronized (CHAT_LOCK) {
            if (age < 0 || age >= chatCount) {
                return null;
            }
            return chatTexts[chatSlot(age)];
        }
    }

    private static long chatTimeAt(int age) {
        synchronized (CHAT_LOCK) {
            if (age < 0 || age >= chatCount) {
                return 0L;
            }
            return chatTimes[chatSlot(age)];
        }
    }

    private static int chatStackAt(int age) {
        synchronized (CHAT_LOCK) {
            if (age < 0 || age >= chatCount) {
                return 1;
            }
            int n = chatStacks[chatSlot(age)];
            return n < 1 ? 1 : n;
        }
    }

    private static int chatStampAt(int age) {
        synchronized (CHAT_LOCK) {
            if (age < 0 || age >= chatCount) {
                return 0;
            }
            return chatStampLengths[chatSlot(age)];
        }
    }

    private static boolean chatPingAt(int age) {
        synchronized (CHAT_LOCK) {
            return age >= 0 && age < chatCount && chatPings[chatSlot(age)];
        }
    }

    private static String chatSenderAt(int age) {
        synchronized (CHAT_LOCK) {
            if (age < 0 || age >= chatCount) {
                return null;
            }
            return chatSenders[chatSlot(age)];
        }
    }

    private static int chatTabMaskAt(int age) {
        synchronized (CHAT_LOCK) {
            if (age < 0 || age >= chatCount) {
                return 1;
            }
            return chatTabMasks[chatSlot(age)];
        }
    }

    /** Number of stored lines (bounded by the history cap). */
    public static int getChatMessageCount() {
        synchronized (CHAT_LOCK) {
            return chatCount;
        }
    }

    /** Stored text at age (0 = newest), or null when out of range or deleted. */
    public static String getChatMessage(int age) {
        return chatTextAt(age);
    }

    public static long getChatMessageTime(int age) {
        return chatTimeAt(age);
    }

    public static int getChatMessageId(int age) {
        synchronized (CHAT_LOCK) {
            return age >= 0 && age < chatCount ? chatIds[chatSlot(age)] : 0;
        }
    }

    public static int getChatMessageStack(int age) {
        return chatStackAt(age);
    }

    public static boolean isChatMessagePing(int age) {
        return chatPingAt(age);
    }

    public static String getChatMessageSender(int age) {
        return chatSenderAt(age);
    }

    /** Bit mask of tabs carrying the line at age; bit 0 is ALL. */
    public static int getChatMessageTabMask(int age) {
        return chatTabMaskAt(age);
    }

    /** Lunar-style id delete (used by time-based stacking and Apollo); holes are skipped. */
    public static boolean deleteChatMessage(int id) {
        synchronized (CHAT_LOCK) {
            for (int age = 0; age < chatCount; age++) {
                int slot = chatSlot(age);
                if (chatIds[slot] == id && chatTexts[slot] != null) {
                    chatTexts[slot] = null;
                    chatSenders[slot] = null;
                    return true;
                }
            }
            return false;
        }
    }

    /**
     * Clears stored lines. Honours noCloseMyChat (default true) unless {@code forced}, which
     * is exactly Lunar's anti-clear behaviour.
     */
    public static void clearChatMessages(boolean forced) {
        synchronized (CHAT_LOCK) {
            if (!forced && chatNoClose) {
                return;
            }
            for (int i = 0; i < CHAT_MAX_HISTORY; i++) {
                chatTexts[i] = null;
                chatSenders[i] = null;
                chatStacks[i] = 0;
                chatPings[i] = false;
            }
            chatCount = 0;
            chatHead = 0;
            chatScrollPos = 0;
            chatScrolled = false;
            for (int t = 0; t < CHAT_MAX_TABS; t++) {
                chatTabUnread[t] = 0;
            }
        }
    }

    /** Ping sequence; increments once per detected mention when the ping sound is on. */
    public static int getChatPingSequence() {
        return chatPingSequence;
    }

    /** True once per ping, for the caller that plays the mention sound. */
    public static boolean consumeChatPing() {
        synchronized (CHAT_LOCK) {
            if (chatPingPlayedSequence == chatPingSequence) {
                return false;
            }
            chatPingPlayedSequence = chatPingSequence;
            return true;
        }
    }

    public static long getChatLastPingMillis() {
        return chatLastPingMillis;
    }

    /** Minecraft sound id for the mention ping on 1.8.9. */
    public static String getChatPingSoundName() {
        return "random.orb";
    }

    // ---- Lunar chat: filters and text helpers --------------------------------------------

    private static String chatMaskProfanity(String text) {
        if (chatProfanityLevel <= 0) {
            return text;
        }
        boolean matched = false;
        String out = text;
        if (chatProfanityLevel != 3) {
            for (int i = 0; i < CHAT_PROFANITY_WORDS.length; i++) {
                String masked = chatMaskWord(out, CHAT_PROFANITY_WORDS[i]);
                if (!masked.equals(out)) {
                    matched = true;
                    out = masked;
                }
            }
        }
        for (int i = 0; i < chatFilterCount; i++) {
            String masked = chatMaskWord(out, chatFilterWords[i]);
            if (!masked.equals(out)) {
                matched = true;
                out = masked;
            }
        }
        if (matched && chatStopProfane) {
            return null;
        }
        return out;
    }

    /** Masks whole-word occurrences with {@code *} of the same length. */
    private static String chatMaskWord(String text, String word) {
        if (text == null || word == null || word.isEmpty()) {
            return text;
        }
        StringBuilder sb = null;
        int from = 0;
        while (from < text.length()) {
            int at = chatIndexOfIgnoreCase(text, word, from);
            if (at < 0) {
                break;
            }
            int end = at + word.length();
            boolean leftOk = at == 0 || !chatIsWordChar(text.charAt(at - 1));
            boolean rightOk = end >= text.length() || !chatIsWordChar(text.charAt(end));
            if (leftOk && rightOk) {
                if (sb == null) {
                    sb = new StringBuilder(text);
                }
                for (int i = at; i < end; i++) {
                    sb.setCharAt(i, '*');
                }
            }
            from = end;
        }
        return sb == null ? text : sb.toString();
    }

    private static boolean chatIsWordChar(char c) {
        return Character.isLetterOrDigit(c) || c == '_';
    }

    /** Channel rewrites and hides (research/29 §4); null drops the line. */
    private static String chatApplyChannelFilters(String text) {
        String t = text;
        if (chatShortChannelNames) {
            t = chatShortenChannel(t);
        }
        if (chatRemoveLobbyStatuses && chatIsLobbyMessage(t)) {
            return null;
        }
        if (chatHideJoinMessages && chatIsJoinMessage(t)) {
            return null;
        }
        if (chatHideLeaveMessages && chatIsLeaveMessage(t)) {
            return null;
        }
        if (chatHidePrivateMessages && (t.startsWith("From ") || t.startsWith("To ")
                || t.startsWith("From:") || t.startsWith("To:"))) {
            return null;
        }
        if (chatHideTeamChat && (t.startsWith("[TEAM]") || t.contains("[TEAM] "))) {
            return null;
        }
        if (chatHideGuildChat && (t.startsWith("Guild >") || t.startsWith("G >"))) {
            return null;
        }
        if (chatHidePartyChat && (t.startsWith("Party >") || t.startsWith("P >"))) {
            return null;
        }
        if (chatHideShout && (t.startsWith("Shout") || t.contains("[SHOUT]"))) {
            return null;
        }
        if (chatHideSpectatorChat && t.startsWith("Spectator >")) {
            return null;
        }
        return t;
    }

    private static String chatShortenChannel(String text) {
        if (text.startsWith("Party >")) {
            return "P >" + text.substring(7);
        }
        if (text.startsWith("Guild >")) {
            return "G >" + text.substring(7);
        }
        if (text.startsWith("Friend >")) {
            return "F >" + text.substring(8);
        }
        if (text.startsWith("Officer >")) {
            return "O >" + text.substring(9);
        }
        return text;
    }

    private static boolean chatIsLobbyMessage(String text) {
        return text.contains("spooked into the lobby!")
                || text.contains("joined the lobby!")
                || text.contains("has joined");
    }

    private static boolean chatIsJoinMessage(String text) {
        return text.endsWith(" joined the game") || text.endsWith(" joined.");
    }

    private static boolean chatIsLeaveMessage(String text) {
        return text.endsWith(" left the game") || text.endsWith(" left.");
    }

    /** Mention detection: substring by default, whole word with chatPingExactMatch. */
    private static boolean chatIsMention(String text) {
        return chatMatchesName(text, chatLocalPlayerName) || chatMatchesName(text, chatNickname);
    }

    private static boolean chatMatchesName(String text, String name) {
        if (name == null || name.isEmpty()) {
            return false;
        }
        return chatPingExact ? chatContainsWord(text, name) : chatContainsIgnoreCase(text, name);
    }

    private static boolean chatContainsIgnoreCase(String text, String needle) {
        return chatIndexOfIgnoreCase(text, needle, 0) >= 0;
    }

    private static boolean chatContainsWord(String text, String word) {
        if (text == null || word == null || word.isEmpty()) {
            return false;
        }
        int from = 0;
        while (from < text.length()) {
            int at = chatIndexOfIgnoreCase(text, word, from);
            if (at < 0) {
                return false;
            }
            int end = at + word.length();
            boolean leftOk = at == 0 || !chatIsWordChar(text.charAt(at - 1));
            boolean rightOk = end >= text.length() || !chatIsWordChar(text.charAt(end));
            if (leftOk && rightOk) {
                return true;
            }
            from = end;
        }
        return false;
    }

    private static int chatIndexOfIgnoreCase(String text, String needle, int from) {
        if (text == null || needle == null || needle.isEmpty()) {
            return -1;
        }
        int last = text.length() - needle.length();
        for (int i = Math.max(0, from); i <= last; i++) {
            boolean match = true;
            for (int j = 0; j < needle.length(); j++) {
                if (!chatCharEqualsIgnoreCase(text.charAt(i + j), needle.charAt(j))) {
                    match = false;
                    break;
                }
            }
            if (match) {
                return i;
            }
        }
        return -1;
    }

    private static boolean chatCharEqualsIgnoreCase(char a, char b) {
        if (a == b) {
            return true;
        }
        return Character.toUpperCase(a) == Character.toUpperCase(b)
                || Character.toLowerCase(a) == Character.toLowerCase(b);
    }

    private static boolean chatStartsWithIgnoreCase(String text, String prefix) {
        if (text == null || prefix == null || text.length() < prefix.length()) {
            return false;
        }
        for (int i = 0; i < prefix.length(); i++) {
            if (!chatCharEqualsIgnoreCase(text.charAt(i), prefix.charAt(i))) {
                return false;
            }
        }
        return true;
    }

    private static boolean chatIsBlank(String text) {
        if (text == null) {
            return true;
        }
        for (int i = 0; i < text.length(); i++) {
            if (text.charAt(i) != ' ') {
                return false;
            }
        }
        return true;
    }

    /** True for separator lines: only spaces, {@code -} or {@code ▬}. */
    private static boolean chatIsBreak(String text) {
        if (text == null || text.isEmpty()) {
            return false;
        }
        boolean sawBreak = false;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c == ' ') {
                continue;
            }
            if (c == '-' || c == '\u25AC') {
                sawBreak = true;
                continue;
            }
            return false;
        }
        return sawBreak;
    }

    // ---- Lunar chat: emoji ---------------------------------------------------------------

    /** Registers one shortcode, e.g. {@code heart} -> {@code ♥}; replaces an existing name. */
    public static boolean registerChatEmoji(String name, String glyph) {
        String clean = cleanLine(name, 32);
        if (clean == null || glyph == null || glyph.isEmpty()) {
            return false;
        }
        String value = truncate(glyph, 8);
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < chatEmojiCount; i++) {
                if (clean.equalsIgnoreCase(chatEmojiNames[i])) {
                    chatEmojiGlyphs[i] = value;
                    return true;
                }
            }
            if (chatEmojiCount >= CHAT_MAX_EMOJI) {
                return false;
            }
            chatEmojiNames[chatEmojiCount] = clean;
            chatEmojiGlyphs[chatEmojiCount] = value;
            chatEmojiCount++;
            return true;
        }
    }

    public static void clearChatEmoji() {
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < CHAT_MAX_EMOJI; i++) {
                chatEmojiNames[i] = null;
                chatEmojiGlyphs[i] = null;
            }
            chatEmojiCount = 0;
            chatEmojiDefaults = false;
        }
    }

    public static int getChatEmojiCount() {
        synchronized (CHAT_LOCK) {
            chatEnsureEmojiDefaultsLocked();
            return chatEmojiCount;
        }
    }

    public static String getChatEmojiName(int index) {
        synchronized (CHAT_LOCK) {
            chatEnsureEmojiDefaultsLocked();
            return index >= 0 && index < chatEmojiCount ? chatEmojiNames[index] : null;
        }
    }

    public static String getChatEmojiGlyph(int index) {
        synchronized (CHAT_LOCK) {
            chatEnsureEmojiDefaultsLocked();
            return index >= 0 && index < chatEmojiCount ? chatEmojiGlyphs[index] : null;
        }
    }

    /** The emoji font is a Lunar asset; when absent shortcodes fall back to plain glyphs. */
    public static boolean isChatEmojiFontAvailable() {
        return false;
    }

    private static void chatEnsureEmojiDefaults() {
        synchronized (CHAT_LOCK) {
            chatEnsureEmojiDefaultsLocked();
        }
    }

    /** Fills the plain-text fallback table once; Lunar's 1912 shortcodes are agent-loaded. */
    private static void chatEnsureEmojiDefaultsLocked() {
        if (chatEmojiDefaults) {
            return;
        }
        chatEmojiDefaults = true;
        chatPutEmojiLocked("heart", "\u2665");
        chatPutEmojiLocked("star", "\u2605");
        chatPutEmojiLocked("skull", "\u2620");
        chatPutEmojiLocked("sun", "\u2600");
        chatPutEmojiLocked("snow", "\u2744");
        chatPutEmojiLocked("note", "\u266a");
        chatPutEmojiLocked("arrow", "\u2192");
        chatPutEmojiLocked("check", "\u2714");
        chatPutEmojiLocked("x", "\u2716");
        chatPutEmojiLocked("smile", "\u263a");
        chatPutEmojiLocked("sad", "\u2639");
        chatPutEmojiLocked("diamond", "\u2666");
        chatPutEmojiLocked("club", "\u2663");
        chatPutEmojiLocked("spade", "\u2660");
        chatPutEmojiLocked("dot", "\u2022");
        chatPutEmojiLocked("ellipsis", "\u2026");
    }

    private static void chatPutEmojiLocked(String name, String glyph) {
        if (chatEmojiCount >= CHAT_MAX_EMOJI) {
            return;
        }
        chatEmojiNames[chatEmojiCount] = name;
        chatEmojiGlyphs[chatEmojiCount] = glyph;
        chatEmojiCount++;
    }

    private static String chatEmojiGlyph(String name) {
        if (name == null || name.isEmpty()) {
            return null;
        }
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < chatEmojiCount; i++) {
                if (name.equalsIgnoreCase(chatEmojiNames[i])) {
                    return chatEmojiGlyphs[i];
                }
            }
        }
        return null;
    }

    private static boolean chatIsShortcodeChar(char c) {
        return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9')
                || c == '_' || c == '+' || c == '-';
    }

    /** Expands {@code :name:} shortcodes, one pass, bounded by the registered table. */
    private static String chatExpandEmoji(String text) {
        chatEnsureEmojiDefaults();
        if (chatEmojiUnicodeOnly || !chatEmojiConvertShortcodes) {
            return text;
        }
        StringBuilder out = new StringBuilder(text.length());
        int i = 0;
        boolean changed = false;
        while (i < text.length()) {
            char c = text.charAt(i);
            if (c == ':') {
                int limit = Math.min(text.length(), i + 34);
                int end = -1;
                for (int j = i + 1; j < limit; j++) {
                    char d = text.charAt(j);
                    if (d == ':') {
                        end = j;
                        break;
                    }
                    if (!chatIsShortcodeChar(d)) {
                        break;
                    }
                }
                if (end > i + 1) {
                    String glyph = chatEmojiGlyph(text.substring(i + 1, end));
                    if (glyph != null) {
                        out.append(glyph);
                        i = end + 1;
                        changed = true;
                        continue;
                    }
                }
            }
            out.append(c);
            i++;
        }
        return changed ? out.toString() : text;
    }

    /** Converts registered glyphs back to {@code :name:} for sending; bounded one pass. */
    public static String chatEmojiToShortcodes(String text) {
        if (text == null || text.isEmpty()) {
            return text == null ? "" : text;
        }
        synchronized (CHAT_LOCK) {
            chatEnsureEmojiDefaultsLocked();
            String out = text;
            for (int i = 0; i < chatEmojiCount; i++) {
                String glyph = chatEmojiGlyphs[i];
                if (glyph != null && !glyph.isEmpty()) {
                    out = out.replace(glyph, ":" + chatEmojiNames[i] + ":");
                }
            }
            return out;
        }
    }

    // ---- Lunar chat: timestamps ----------------------------------------------------------

    /**
     * Timestamp prefix (research/65 §1.2.3): {@code [h:mm]} on the 12-hour clock,
     * {@code [HH:mm]} on the 24-hour one, optional {@code :ss} and {@code a} suffix.
     */
    private static String chatBuildTimestamp(long now) {
        java.util.Calendar cal = java.util.Calendar.getInstance();
        cal.setTimeInMillis(now);
        int hour = cal.get(java.util.Calendar.HOUR_OF_DAY);
        int minute = cal.get(java.util.Calendar.MINUTE);
        int second = cal.get(java.util.Calendar.SECOND);
        StringBuilder sb = new StringBuilder(12);
        if (chatTimestampBrackets) {
            sb.append('[');
        }
        if (chatTimestamp12h) {
            int h12 = hour % 12;
            if (h12 == 0) {
                h12 = 12;
            }
            sb.append(h12);
        } else {
            if (hour < 10) {
                sb.append('0');
            }
            sb.append(hour);
        }
        sb.append(':');
        if (minute < 10) {
            sb.append('0');
        }
        sb.append(minute);
        if (chatTimestampSeconds) {
            sb.append(':');
            if (second < 10) {
                sb.append('0');
            }
            sb.append(second);
        }
        if (chatTimestampAmPm) {
            sb.append(hour < 12 ? " AM" : " PM");
        }
        if (chatTimestampBrackets) {
            sb.append(']');
        }
        sb.append(' ');
        return sb.toString();
    }

    // ---- Lunar chat: tabs routing --------------------------------------------------------

    private static void chatEnsureTabs() {
        synchronized (CHAT_LOCK) {
            if (chatTabCount > 0) {
                return;
            }
            chatTabNames[0] = "ALL";
            chatTabKinds[0] = CHAT_TAB_ALL;
            chatTabEnabled[0] = true;
            chatTabUnreadBadge[0] = true;
            chatTabInactiveMinutes[0] = 10;
            chatTabSounds[0] = "none";
            chatTabCount = 1;
        }
    }

    private static int chatRouteTabsLocked(String text, String sender) {
        int mask = 1;
        for (int t = 1; t < chatTabCount && t < 31; t++) {
            if (!chatTabEnabled[t]) {
                continue;
            }
            if (chatTabMatches(t, text, sender)) {
                mask |= 1 << t;
                if (chatTabHideFromAll[t]) {
                    mask &= ~1;
                }
                if (t != chatActiveTab && chatTabUnread[t] < 999) {
                    chatTabUnread[t]++;
                }
            }
        }
        return mask;
    }

    private static boolean chatTabMatches(int tab, String text, String sender) {
        int kind = chatTabKinds[tab];
        if (kind == CHAT_TAB_PM) {
            return text.startsWith("From ") || text.startsWith("To ") || text.startsWith("From:")
                    || text.startsWith("To:") || (sender != null && text.contains(sender + " whispers"));
        }
        if (kind == CHAT_TAB_PLAYER) {
            String name = chatTabNames[tab];
            if (name == null || name.isEmpty()) {
                return false;
            }
            if (sender != null && sender.equalsIgnoreCase(name)) {
                return true;
            }
            return chatContainsIgnoreCase(text, name);
        }
        if (kind == CHAT_TAB_CUSTOM) {
            return chatPatternsMatch(chatTabPatterns[tab], text);
        }
        return false;
    }

    /** Wildcard rule set: {@code ;}-separated, {@code -} prefix negates, {@code *}/{@code ?} wildcards. */
    private static boolean chatPatternsMatch(String patterns, String text) {
        if (patterns == null || patterns.isEmpty() || text == null) {
            return false;
        }
        boolean anyPositive = false;
        boolean positiveHit = false;
        int start = 0;
        while (start <= patterns.length()) {
            int sep = patterns.indexOf(';', start);
            String raw = (sep < 0 ? patterns.substring(start) : patterns.substring(start, sep)).trim();
            start = sep < 0 ? patterns.length() + 1 : sep + 1;
            if (raw.isEmpty()) {
                continue;
            }
            boolean negate = raw.charAt(0) == '-';
            String pattern = negate ? raw.substring(1).trim() : raw;
            if (pattern.isEmpty()) {
                continue;
            }
            boolean hit = chatWildcardMatch(pattern, text);
            if (negate) {
                if (hit) {
                    return false;
                }
            } else {
                anyPositive = true;
                if (hit) {
                    positiveHit = true;
                }
            }
        }
        return !anyPositive || positiveHit;
    }

    /** Case-insensitive {@code *}/{@code ?} match; falls back to a substring test with no wildcard. */
    private static boolean chatWildcardMatch(String pattern, String text) {
        int p = 0;
        int t = 0;
        int star = -1;
        int mark = 0;
        int pl = pattern.length();
        int tl = text.length();
        while (t < tl) {
            if (p < pl && (pattern.charAt(p) == '?'
                    || chatCharEqualsIgnoreCase(pattern.charAt(p), text.charAt(t)))) {
                p++;
                t++;
            } else if (p < pl && pattern.charAt(p) == '*') {
                star = p;
                p++;
                mark = t;
            } else if (star >= 0) {
                p = star + 1;
                mark++;
                t = mark;
            } else {
                break;
            }
        }
        while (p < pl && pattern.charAt(p) == '*') {
            p++;
        }
        if (p == pl && t == tl) {
            return true;
        }
        return pattern.indexOf('*') < 0 && pattern.indexOf('?') < 0
                && chatContainsIgnoreCase(text, pattern);
    }

    // ---- Lunar chat: input field ---------------------------------------------------------

    /** Opens the input model; the caller renders it and forwards keys. */
    public static void openChatInput() {
        chatInputOpen = true;
        chatOpenMillis = System.currentTimeMillis();
        chatHistoryIndex = -1;
        chatCompleteIndex = 0;
        chatCompleteToken = "";
        if (!chatTabsRemember) {
            chatSelectTab(0);
        }
        chatScrollPos = 0;
        chatScrolled = false;
    }

    /** Closes the input, dropping the draft (vanilla GuiChat behaviour). */
    public static void closeChatInput() {
        chatInputOpen = false;
        chatInput.setLength(0);
        chatInputCursor = 0;
        chatHistoryIndex = -1;
        chatDraft = "";
        chatCompleteIndex = 0;
        chatCompleteToken = "";
        chatScrollPos = 0;
        chatScrolled = false;
    }

    public static boolean isChatInputOpen() {
        return chatInputOpen;
    }

    /** True while the chat draws open: input field open or the peek key held. */
    public static boolean isChatOpen() {
        return chatInputOpen || chatPeekHeld;
    }

    public static String getChatInputText() {
        return chatInput.toString();
    }

    /** Replaces the draft and puts the cursor at its end; capped at the current maximum. */
    public static void setChatInputText(String text) {
        chatInput.setLength(0);
        if (text != null) {
            chatInput.append(truncate(text, getChatInputMaxLength()));
        }
        chatInputCursor = chatInput.length();
        chatHistoryIndex = -1;
    }

    public static int getChatInputCursor() {
        return chatInputCursor;
    }

    /** Raw cap before the tab prefix: 100 vanilla, 256 Hypixel, 10000 singleplayer. */
    public static int getChatInputRawMaxLength() {
        int max = CHAT_INPUT_MAX;
        if (chatLongSingleplayer && chatSingleplayer) {
            max = CHAT_INPUT_MAX_MESSAGE;
        } else if (chatModernLengthHypixel && "hypixel".equalsIgnoreCase(chatServerBrand)) {
            max = CHAT_INPUT_MAX_COMMAND;
        }
        if (chatServerMaxLength > 0) {
            max = chatServerMaxLength;
        }
        return max < 1 ? 1 : max;
    }

    /** Cap of the typed text: the raw cap reduced by the active tab prefix. */
    public static int getChatInputMaxLength() {
        int room = getChatInputRawMaxLength() - getChatInputPrefix().length();
        return room < 1 ? 1 : room;
    }

    /** Prefix for the active tab: {@code /r } for PM, {@code /msg <name> } for players. */
    public static String getChatInputPrefix() {
        chatEnsureTabs();
        int t = chatActiveTab;
        if (t <= 0 || t >= chatTabCount) {
            return "";
        }
        if (chatTabKinds[t] == CHAT_TAB_PM) {
            return "/r ";
        }
        if (chatTabKinds[t] == CHAT_TAB_PLAYER) {
            String name = chatTabNames[t];
            return name == null ? "" : "/msg " + name + " ";
        }
        String custom = chatTabPrefixes[t];
        return custom == null ? "" : custom;
    }

    /**
     * Handles one key press on the input model. Returns one of the CHAT_INPUT_* codes;
     * Enter reports SUBMIT (call {@link #chatInputSubmit()} to get the outgoing line) and
     * Tab reports COMPLETE (call {@link #chatComplete(String[])}).
     */
    public static int chatInputKey(int keyCode) {
        if (!chatInputOpen) {
            return chatPopupKey(keyCode) ? CHAT_INPUT_CONSUMED : CHAT_INPUT_IGNORED;
        }
        switch (keyCode) {
            case Keyboard.KEY_ESCAPE:
                closeChatInput();
                return CHAT_INPUT_CLOSE;
            case Keyboard.KEY_RETURN:
            case Keyboard.KEY_NUMPADENTER:
                return CHAT_INPUT_SUBMIT;
            case Keyboard.KEY_BACK:
                if (chatInputCursor > 0) {
                    chatInput.deleteCharAt(chatInputCursor - 1);
                    chatInputCursor--;
                }
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_DELETE:
                if (chatInputCursor < chatInput.length()) {
                    chatInput.deleteCharAt(chatInputCursor);
                }
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_LEFT:
                if (chatInputCursor > 0) {
                    chatInputCursor--;
                }
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_RIGHT:
                if (chatInputCursor < chatInput.length()) {
                    chatInputCursor++;
                }
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_HOME:
                chatInputCursor = 0;
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_END:
                chatInputCursor = chatInput.length();
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_UP:
                chatHistoryUp();
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_DOWN:
                chatHistoryDown();
                return CHAT_INPUT_CONSUMED;
            case Keyboard.KEY_TAB:
                return CHAT_INPUT_COMPLETE;
            default:
                return CHAT_INPUT_IGNORED;
        }
    }

    /**
     * One routed key: the special-key path first, then the printable character.
     * Returns the same CHAT_INPUT_* codes as {@link #chatInputKey(int)}.
     */
    public static int chatInputKey(char c, int keyCode) {
        int result = chatInputKey(keyCode);
        if (result == CHAT_INPUT_IGNORED && chatInputOpen && chatInputChar(c)) {
            return CHAT_INPUT_CONSUMED;
        }
        return result;
    }

    /** Inserts one printable character at the cursor; false when full or not open. */
    public static boolean chatInputChar(char c) {
        if (!chatInputOpen || c < ' ' || c == '\u007f') {
            return false;
        }
        if (chatInput.length() >= getChatInputMaxLength()) {
            return false;
        }
        chatInput.insert(chatInputCursor, c);
        chatInputCursor++;
        chatHistoryIndex = -1;
        return true;
    }

    /**
     * Builds the outgoing line (tab prefix applied, capped at the raw maximum), records it
     * in the sent history and closes the input. Returns null for an empty draft.
     */
    public static String chatInputSubmit() {
        if (!chatInputOpen) {
            return null;
        }
        String typed = chatInput.toString();
        if (typed.trim().isEmpty()) {
            closeChatInput();
            return null;
        }
        String full = getChatInputPrefix() + typed;
        int max = getChatInputRawMaxLength();
        if (full.length() > max) {
            full = full.substring(0, max);
        }
        chatRecordSent(full);
        closeChatInput();
        return full;
    }

    // ---- Lunar chat: live input routing --------------------------------------------------
    // onFrame polls LWJGL state instead of draining its event queues, so the game keeps
    // every key and click. Routing runs only while the overlay is active and no screen is
    // open (mc.m == null): the vanilla GuiChat is a screen, so it can never double-handle
    // with this path. Cancelling the game's own event needs an agent hook; until then a
    // routed click still reaches the world (see the chat UI report).

    /**
     * Pops the line submitted through the routed chat input, or null when nothing was sent.
     * The agent bridge is the sender: the helper owns the field, not the connection.
     */
    public static String pollChatOutgoing() {
        // Command-generated lines (sendcoords, warp, locraw) share this bridge with the
        // chat input; the bounded command ring drains first so a typed line is never lost.
        String queued = commandPollOutgoing();
        if (queued != null) {
            return queued;
        }
        String out = chatOutgoing;
        chatOutgoing = null;
        return out;
    }

    /**
     * Pops the last routed popup/button result: {@code popup:<label>},
     * {@code popup-close}, or {@code button:<action>}; null when nothing was clicked.
     */
    public static String pollChatPendingAction() {
        String out = chatPendingAction;
        chatPendingAction = null;
        return out;
    }

    /**
     * Routes live mouse and keyboard input into the chat UI once per frame. Called from
     * {@link #onFrame(Object)} under the overlay gate.
     *
     * Priority while chat is open: popup card (insertion order), Apollo buttons (reverse
     * order), tabs, input field. While chat is closed only the popup option keys run; that
     * dispatch lives inside {@link #chatInputKey(int)}. Never throws.
     */
    private static void chatInputTick(ave mc) {
        if (mc == null || mc.m != null || !chatOverlayEnabled || chatHidden) {
            // Vanilla screen (or hidden overlay): drop the edge baseline so the first
            // frame back does not fire a key held through the screen.
            chatEdgesStale = true;
            return;
        }
        try {
            avn fr = mc.k;
            if (fr == null) {
                return;
            }
            avr sr = new avr(mc);
            int sw = sr.a();
            int sh = sr.b();
            if (sw <= 0 || sh <= 0) {
                return;
            }
            chatEnsureKeyMap();
            int mouseX = -1;
            int mouseY = -1;
            try {
                int dw = Math.max(1, mc.d);
                int dh = Math.max(1, mc.e);
                mouseX = Mouse.getX() * sw / dw;
                mouseY = sh - Mouse.getY() * sh / dh - 1;
            } catch (Throwable ignored) {
                // No mouse on this thread: clicks stay off, keys still route.
            }
            if (chatEdgesStale || (chatInputOpen && !chatInputWasOpen)) {
                chatSeedHeldState();
            }
            chatEdgesStale = false;
            chatInputWasOpen = chatInputOpen;
            chatPollMouse(fr, mouseX, mouseY, sw, sh);
            chatPollKeys();
            chatRepeatTick();
        } catch (Throwable ignored) {
            // UI input only: never let a routing failure reach the helper fail-safe.
        }
    }

    private static void chatPollMouse(avn fr, int mouseX, int mouseY, int sw, int sh) {
        boolean left = chatMouseHeld(0);
        boolean right = chatMouseHeld(1);
        boolean middle = chatMouseHeld(2);
        boolean leftEdge = left && !chatLastLeftDown;
        boolean rightEdge = right && !chatLastRightDown;
        boolean middleEdge = middle && !chatLastMiddleDown;
        chatLastLeftDown = left;
        chatLastRightDown = right;
        chatLastMiddleDown = middle;
        if (!isChatOpen() || mouseX < 0 || (!leftEdge && !rightEdge && !middleEdge)) {
            return;
        }
        // LWJGL order is 0 left, 1 right, 2 middle; the chat API speaks Lunar's
        // 0 left, 1 middle, 2 right.
        int button = leftEdge ? 0 : (rightEdge ? 2 : 1);
        if (leftEdge) {
            int hit = chatPopupHit(fr, mouseX, mouseY, sw, sh);
            if (hit != CHAT_POPUP_HIT_NONE) {
                int index = chatPopupHitIndex;
                String label = hit >= 0 ? getChatPopupOption(index, hit) : null;
                chatPopupClick(fr, mouseX, mouseY, sw, sh);
                if (hit == CHAT_POPUP_HIT_CLOSE) {
                    chatPendingAction = "popup-close";
                } else if (label != null) {
                    chatPendingAction = truncate("popup:" + label, CHAT_PENDING_MAX);
                }
                return;
            }
            String action = chatButtonClick(mouseX, mouseY, sw, sh);
            if (action != null) {
                chatPendingAction = truncate("button:" + action, CHAT_PENDING_MAX);
                return;
            }
        }
        if (chatTabsActive && chatTabClick(fr, mouseX, mouseY, sw, sh, button) != -1) {
            return;
        }
        if (leftEdge && chatInputOpen && mouseY >= sh - 14 && mouseY < sh - 2) {
            chatPlaceCaret(fr, mouseX, sw);
        }
    }

    private static void chatPollKeys() {
        try {
            // One probe: a missing keyboard would otherwise throw on all 256 reads.
            Keyboard.isKeyDown(Keyboard.KEY_A);
        } catch (Throwable t) {
            return;
        }
        for (int key = 1; key < CHAT_KEY_COUNT; key++) {
            boolean down = chatKeyHeld(key);
            boolean was = chatKeyDown[key];
            chatKeyDown[key] = down;
            if (down && !was) {
                chatHandleKeyEdge(key);
            }
        }
    }

    private static void chatHandleKeyEdge(int key) {
        if (!chatInputOpen) {
            // Closed: chatInputKey feeds the popup Y/N/none/X path, which owns the
            // 250 ms debounce and requires no modifiers.
            if (!chatModifiersDown()) {
                chatInputKey(key);
            }
            return;
        }
        int result = chatInputKey(chatCharForKey(key), key);
        if (result == CHAT_INPUT_SUBMIT) {
            String line = chatInputSubmit();
            if (line != null && !line.isEmpty()) {
                // Client commands are consumed here; only a line the registry does not
                // know goes to the server unchanged (Lunar cancels on match only).
                if (line.charAt(0) != COMMAND_PREFIX || !commandDispatch(line)) {
                    chatOutgoing = truncate(line, CHAT_PENDING_MAX);
                } else if (commandFeedback != null && !commandFeedback.isEmpty()) {
                    addChatMessage(commandFeedback);
                }
            }
            chatRepeatKey = -1;
        } else if (result == CHAT_INPUT_COMPLETE) {
            chatComplete(getCommandCompletions(chatInput.substring(0, chatInputCursor)));
            chatRepeatKey = -1;
        } else if (result == CHAT_INPUT_CONSUMED) {
            chatRepeatKey = key;
            chatRepeatNextMillis = System.currentTimeMillis() + CHAT_KEY_REPEAT_DELAY_MILLIS;
        } else {
            chatRepeatKey = -1;
        }
    }

    /** Key repeat for the one held key: backspace, arrows and typed characters. */
    private static void chatRepeatTick() {
        if (!chatInputOpen || chatRepeatKey <= 0) {
            chatRepeatKey = -1;
            return;
        }
        if (!chatKeyHeld(chatRepeatKey)) {
            chatRepeatKey = -1;
            return;
        }
        long now = System.currentTimeMillis();
        if (now < chatRepeatNextMillis) {
            return;
        }
        chatRepeatNextMillis = now + CHAT_KEY_REPEAT_INTERVAL_MILLIS;
        if (chatInputKey(chatCharForKey(chatRepeatKey), chatRepeatKey) != CHAT_INPUT_CONSUMED) {
            chatRepeatKey = -1;
        }
    }

    /** Marks every held key and button as already down, so opening types nothing. */
    private static void chatSeedHeldState() {
        for (int key = 1; key < CHAT_KEY_COUNT; key++) {
            chatKeyDown[key] = chatKeyHeld(key);
        }
        chatLastLeftDown = chatMouseHeld(0);
        chatLastRightDown = chatMouseHeld(1);
        chatLastMiddleDown = chatMouseHeld(2);
        chatRepeatKey = -1;
    }

    private static boolean chatKeyHeld(int key) {
        try {
            return key > 0 && key < CHAT_KEY_COUNT && Keyboard.isKeyDown(key);
        } catch (Throwable t) {
            return false;
        }
    }

    private static boolean chatMouseHeld(int button) {
        try {
            return Mouse.isButtonDown(button);
        } catch (Throwable t) {
            return false;
        }
    }

    private static boolean chatModifiersDown() {
        return chatKeyHeld(Keyboard.KEY_LSHIFT) || chatKeyHeld(Keyboard.KEY_RSHIFT)
                || chatKeyHeld(Keyboard.KEY_LCONTROL) || chatKeyHeld(Keyboard.KEY_RCONTROL)
                || chatKeyHeld(Keyboard.KEY_LMENU) || chatKeyHeld(Keyboard.KEY_RMENU);
    }

    /** US-layout character for a key, 0 when the key types nothing. Shift picks the pair. */
    private static char chatCharForKey(int key) {
        if (key <= 0 || key >= CHAT_KEY_COUNT) {
            return 0;
        }
        boolean shift = chatKeyHeld(Keyboard.KEY_LSHIFT) || chatKeyHeld(Keyboard.KEY_RSHIFT);
        return shift ? chatKeyCharShift[key] : chatKeyChar[key];
    }

    /**
     * US-layout key-to-character table, built once. Non-US layouts and IME composition
     * need the event character, which would mean draining the game's queue - an agent
     * hook concern, not this poll path.
     */
    private static void chatEnsureKeyMap() {
        if (chatKeyMapBuilt) {
            return;
        }
        chatKeyMapBuilt = true;
        int[] letterKeys = {
            Keyboard.KEY_A, Keyboard.KEY_B, Keyboard.KEY_C, Keyboard.KEY_D, Keyboard.KEY_E,
            Keyboard.KEY_F, Keyboard.KEY_G, Keyboard.KEY_H, Keyboard.KEY_I, Keyboard.KEY_J,
            Keyboard.KEY_K, Keyboard.KEY_L, Keyboard.KEY_M, Keyboard.KEY_N, Keyboard.KEY_O,
            Keyboard.KEY_P, Keyboard.KEY_Q, Keyboard.KEY_R, Keyboard.KEY_S, Keyboard.KEY_T,
            Keyboard.KEY_U, Keyboard.KEY_V, Keyboard.KEY_W, Keyboard.KEY_X, Keyboard.KEY_Y,
            Keyboard.KEY_Z
        };
        String lower = "abcdefghijklmnopqrstuvwxyz";
        String upper = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        for (int i = 0; i < letterKeys.length; i++) {
            chatKeyChar[letterKeys[i]] = lower.charAt(i);
            chatKeyCharShift[letterKeys[i]] = upper.charAt(i);
        }
        int[] digitKeys = {
            Keyboard.KEY_0, Keyboard.KEY_1, Keyboard.KEY_2, Keyboard.KEY_3, Keyboard.KEY_4,
            Keyboard.KEY_5, Keyboard.KEY_6, Keyboard.KEY_7, Keyboard.KEY_8, Keyboard.KEY_9
        };
        int[] numpadKeys = {
            Keyboard.KEY_NUMPAD0, Keyboard.KEY_NUMPAD1, Keyboard.KEY_NUMPAD2,
            Keyboard.KEY_NUMPAD3, Keyboard.KEY_NUMPAD4, Keyboard.KEY_NUMPAD5,
            Keyboard.KEY_NUMPAD6, Keyboard.KEY_NUMPAD7, Keyboard.KEY_NUMPAD8,
            Keyboard.KEY_NUMPAD9
        };
        String digits = "0123456789";
        String shiftedDigits = ")!@#$%^&*(";
        for (int i = 0; i < digitKeys.length; i++) {
            chatKeyChar[digitKeys[i]] = digits.charAt(i);
            chatKeyCharShift[digitKeys[i]] = shiftedDigits.charAt(i);
            chatKeyChar[numpadKeys[i]] = digits.charAt(i);
        }
        chatKeyChar[Keyboard.KEY_SPACE] = ' ';
        chatKeyCharShift[Keyboard.KEY_SPACE] = ' ';
        chatKeyChar[Keyboard.KEY_MINUS] = '-';
        chatKeyCharShift[Keyboard.KEY_MINUS] = '_';
        chatKeyChar[Keyboard.KEY_EQUALS] = '=';
        chatKeyCharShift[Keyboard.KEY_EQUALS] = '+';
        chatKeyChar[Keyboard.KEY_LBRACKET] = '[';
        chatKeyCharShift[Keyboard.KEY_LBRACKET] = '{';
        chatKeyChar[Keyboard.KEY_RBRACKET] = ']';
        chatKeyCharShift[Keyboard.KEY_RBRACKET] = '}';
        chatKeyChar[Keyboard.KEY_BACKSLASH] = '\\';
        chatKeyCharShift[Keyboard.KEY_BACKSLASH] = '|';
        chatKeyChar[Keyboard.KEY_SEMICOLON] = ';';
        chatKeyCharShift[Keyboard.KEY_SEMICOLON] = ':';
        chatKeyChar[Keyboard.KEY_APOSTROPHE] = '\'';
        chatKeyCharShift[Keyboard.KEY_APOSTROPHE] = '"';
        chatKeyChar[Keyboard.KEY_COMMA] = ',';
        chatKeyCharShift[Keyboard.KEY_COMMA] = '<';
        chatKeyChar[Keyboard.KEY_PERIOD] = '.';
        chatKeyCharShift[Keyboard.KEY_PERIOD] = '>';
        chatKeyChar[Keyboard.KEY_SLASH] = '/';
        chatKeyCharShift[Keyboard.KEY_SLASH] = '?';
        chatKeyChar[Keyboard.KEY_GRAVE] = '`';
        chatKeyCharShift[Keyboard.KEY_GRAVE] = '~';
        chatKeyChar[Keyboard.KEY_MULTIPLY] = '*';
        chatKeyChar[Keyboard.KEY_ADD] = '+';
        chatKeyChar[Keyboard.KEY_SUBTRACT] = '-';
        chatKeyChar[Keyboard.KEY_DECIMAL] = '.';
        chatKeyChar[Keyboard.KEY_DIVIDE] = '/';
    }

    /** Places the input caret at the clicked column; clicks past the text land at its end. */
    private static void chatPlaceCaret(avn fr, int mouseX, int sw) {
        int textX = chatEmojiPickerButton && chatEmojiPickerSide == CHAT_PICKER_LEFT ? 18 : 4;
        String text = chatInput.toString();
        int maxWidth = sw - 4 - textX;
        int start = 0;
        while (start < chatInputCursor
                && fr.a(text.substring(start, chatInputCursor)) > maxWidth) {
            start++;
        }
        int target = mouseX - textX + fr.a(text.substring(0, start));
        int width = 0;
        for (int i = start; i < text.length(); i++) {
            char ch = text.charAt(i);
            String glyph = ch < HUD_ASCII.length ? HUD_ASCII[ch] : String.valueOf(ch);
            int next = width + fr.a(glyph);
            if (target < next) {
                chatInputCursor = i;
                return;
            }
            width = next;
        }
        chatInputCursor = text.length();
    }

    private static void chatSetInput(String text) {
        chatInput.setLength(0);
        if (text != null) {
            chatInput.append(truncate(text, getChatInputMaxLength()));
        }
        chatInputCursor = chatInput.length();
    }

    private static void chatRecordSent(String line) {
        if (line == null || line.isEmpty()) {
            return;
        }
        if (chatSentCount > 0) {
            String last = chatSentHistoryAt(0);
            if (line.equals(last)) {
                return;
            }
        }
        chatSent[chatSentHead % CHAT_MAX_SENT_HISTORY] = line;
        chatSentHead++;
        if (chatSentCount < CHAT_MAX_SENT_HISTORY) {
            chatSentCount++;
        }
    }

    private static String chatSentHistoryAt(int age) {
        if (age < 0 || age >= chatSentCount) {
            return "";
        }
        int slot = (chatSentHead - 1 - age + CHAT_MAX_SENT_HISTORY * 2) % CHAT_MAX_SENT_HISTORY;
        String line = chatSent[slot];
        return line == null ? "" : line;
    }

    private static void chatHistoryUp() {
        if (chatSentCount <= 0) {
            return;
        }
        if (chatHistoryIndex < 0) {
            chatDraft = chatInput.toString();
            chatHistoryIndex = 0;
        } else if (chatHistoryIndex < chatSentCount - 1) {
            chatHistoryIndex++;
        }
        chatSetInput(chatSentHistoryAt(chatHistoryIndex));
    }

    private static void chatHistoryDown() {
        if (chatHistoryIndex < 0) {
            return;
        }
        if (chatHistoryIndex > 0) {
            chatHistoryIndex--;
            chatSetInput(chatSentHistoryAt(chatHistoryIndex));
        } else {
            chatHistoryIndex = -1;
            chatSetInput(chatDraft);
            chatDraft = "";
        }
    }

    public static int getChatSentHistoryCount() {
        return chatSentCount;
    }

    public static String getChatSentHistory(int age) {
        return chatSentHistoryAt(age);
    }

    /**
     * Tab-completes the token before the cursor against {@code candidates} (at most 32 are
     * read). Repeated calls cycle through the matching candidates.
     */
    public static boolean chatComplete(String[] candidates) {
        if (candidates == null || candidates.length == 0 || !chatInputOpen) {
            return false;
        }
        int start = chatInputCursor;
        while (start > 0 && chatInput.charAt(start - 1) != ' ') {
            start--;
        }
        String token = chatInput.substring(start, chatInputCursor);
        if (!chatCompleteToken.isEmpty() && chatStartsWithIgnoreCase(token, chatCompleteToken)) {
            // Mid-cycle: strip the applied candidate back to the base token and match again.
            if (token.length() > chatCompleteToken.length()) {
                chatInput.replace(start, chatInputCursor, chatCompleteToken);
                chatInputCursor = start + chatCompleteToken.length();
                token = chatCompleteToken;
            }
        } else {
            chatCompleteToken = token;
            chatCompleteIndex = 0;
        }
        int limit = Math.min(candidates.length, 32);
        for (int n = 0; n < limit; n++) {
            int i = (chatCompleteIndex + n) % limit;
            String candidate = candidates[i];
            if (candidate == null || candidate.isEmpty()) {
                continue;
            }
            if (!chatStartsWithIgnoreCase(candidate, token)) {
                continue;
            }
            chatInput.replace(start, chatInputCursor, candidate);
            chatInputCursor = start + candidate.length();
            chatCompleteIndex = (i + 1) % limit;
            return true;
        }
        return false;
    }

    // ---- Lunar chat: tabs ----------------------------------------------------------------

    /** Adds a tab; returns its index or -1 when full or the name is blank. */
    public static int addChatTab(String name, int kind, String prefix, String patterns) {
        String clean = cleanLine(name, 24);
        if (clean == null) {
            return -1;
        }
        chatEnsureTabs();
        synchronized (CHAT_LOCK) {
            if (chatTabCount >= CHAT_MAX_TABS) {
                return -1;
            }
            int t = chatTabCount;
            chatTabNames[t] = clean;
            chatTabKinds[t] = kind >= CHAT_TAB_ALL && kind <= CHAT_TAB_CUSTOM ? kind : CHAT_TAB_CUSTOM;
            chatTabPrefixes[t] = prefix == null ? null : truncate(prefix.trim(), 48);
            chatTabPatterns[t] = patterns == null ? null : truncate(patterns.trim(), 128);
            chatTabUnread[t] = 0;
            chatTabEnabled[t] = true;
            chatTabHideFromAll[t] = false;
            chatTabSounds[t] = "none";
            chatTabOverrideBg[t] = false;
            chatTabBgColors[t] = 0x80000000;
            chatTabUnreadBadge[t] = true;
            chatTabCloseInactive[t] = false;
            chatTabInactiveMinutes[t] = 10;
            chatTabCount++;
            return t;
        }
    }

    /** Removes tab {@code index}; the ALL tab at 0 cannot be removed. */
    public static boolean removeChatTab(int index) {
        synchronized (CHAT_LOCK) {
            if (index <= 0 || index >= chatTabCount) {
                return false;
            }
            for (int i = index; i < chatTabCount - 1; i++) {
                chatTabNames[i] = chatTabNames[i + 1];
                chatTabKinds[i] = chatTabKinds[i + 1];
                chatTabPrefixes[i] = chatTabPrefixes[i + 1];
                chatTabPatterns[i] = chatTabPatterns[i + 1];
                chatTabUnread[i] = chatTabUnread[i + 1];
                chatTabEnabled[i] = chatTabEnabled[i + 1];
                chatTabHideFromAll[i] = chatTabHideFromAll[i + 1];
                chatTabSounds[i] = chatTabSounds[i + 1];
                chatTabOverrideBg[i] = chatTabOverrideBg[i + 1];
                chatTabBgColors[i] = chatTabBgColors[i + 1];
                chatTabUnreadBadge[i] = chatTabUnreadBadge[i + 1];
                chatTabCloseInactive[i] = chatTabCloseInactive[i + 1];
                chatTabInactiveMinutes[i] = chatTabInactiveMinutes[i + 1];
            }
            int last = chatTabCount - 1;
            chatTabNames[last] = null;
            chatTabKinds[last] = 0;
            chatTabPrefixes[last] = null;
            chatTabPatterns[last] = null;
            chatTabUnread[last] = 0;
            chatTabEnabled[last] = false;
            chatTabHideFromAll[last] = false;
            chatTabSounds[last] = null;
            chatTabOverrideBg[last] = false;
            chatTabBgColors[last] = 0;
            chatTabUnreadBadge[last] = false;
            chatTabCloseInactive[last] = false;
            chatTabInactiveMinutes[last] = 10;
            chatTabCount = last;
            if (chatActiveTab == index) {
                chatActiveTab = 0;
            } else if (chatActiveTab > index) {
                chatActiveTab--;
            }
            return true;
        }
    }

    public static int getChatTabCount() {
        chatEnsureTabs();
        synchronized (CHAT_LOCK) {
            return chatTabCount;
        }
    }

    public static String getChatTabName(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatTabCount ? chatTabNames[index] : null;
        }
    }

    public static int getChatTabKind(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatTabCount ? chatTabKinds[index] : CHAT_TAB_ALL;
        }
    }

    public static int getChatTabUnread(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatTabCount ? chatTabUnread[index] : 0;
        }
    }

    public static String getChatTabPrefix(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatTabCount ? chatTabPrefixes[index] : null;
        }
    }

    public static String getChatTabPatterns(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatTabCount ? chatTabPatterns[index] : null;
        }
    }

    public static int getChatActiveTab() {
        return chatActiveTab;
    }

    /** Selects a tab, clears its unread count and resets scroll. */
    public static void chatSelectTab(int tab) {
        synchronized (CHAT_LOCK) {
            if (tab < 0 || tab >= chatTabCount) {
                return;
            }
            int prev = chatActiveTab;
            chatActiveTab = tab;
            chatTabUnread[tab] = 0;
            chatLastTabOpenMillis = System.currentTimeMillis();
            if (chatTabCloseOnSwitch && prev != tab && chatTabKinds[prev] == CHAT_TAB_PLAYER) {
                removeChatTab(prev);
            }
            chatScrollPos = 0;
            chatScrolled = false;
        }
    }

    /** Cycles the active tab by {@code dir} (+1/-1), wrapping over the ALL tab. */
    public static int chatCycleTab(int dir) {
        synchronized (CHAT_LOCK) {
            if (chatTabCount <= 1) {
                return chatActiveTab;
            }
            int next = (chatActiveTab + (dir >= 0 ? 1 : -1) + chatTabCount) % chatTabCount;
            chatActiveTab = next;
            chatTabUnread[next] = 0;
            return next;
        }
    }

    /** Selects the nth tab for the 1..9 keys; false when that tab does not exist. */
    public static boolean chatSelectTabNumber(int number) {
        int index = number - 1;
        if (index < 0 || index >= getChatTabCount()) {
            return false;
        }
        chatSelectTab(index);
        return true;
    }

    // ---- Lunar chat: popups --------------------------------------------------------------

    /** Copies one popup slot (store fields and render state) to another. Caller holds CHAT_LOCK. */
    private static void chatPopupShift(int from, int to) {
        chatPopupIds[to] = chatPopupIds[from];
        chatPopupTitles[to] = chatPopupTitles[from];
        chatPopupDescriptions[to] = chatPopupDescriptions[from];
        chatPopupOptions[to] = chatPopupOptions[from];
        chatPopupEnds[to] = chatPopupEnds[from];
        chatPopupCreated[to] = chatPopupCreated[from];
        chatPopupEase[to] = chatPopupEase[from];
        chatPopupSmoothY[to] = chatPopupSmoothY[from];
        chatPopupHiddenFlag[to] = chatPopupHiddenFlag[from];
        chatPopupSmoothInit[to] = chatPopupSmoothInit[from];
    }

    /** Clears one popup slot. Caller holds CHAT_LOCK. */
    private static void chatPopupClearSlot(int slot) {
        chatPopupIds[slot] = null;
        chatPopupTitles[slot] = null;
        chatPopupDescriptions[slot] = null;
        chatPopupOptions[slot] = null;
        chatPopupEnds[slot] = 0L;
        chatPopupCreated[slot] = 0L;
        chatPopupEase[slot] = 0.0f;
        chatPopupSmoothY[slot] = 0.0f;
        chatPopupHiddenFlag[slot] = false;
        chatPopupSmoothInit[slot] = false;
    }

    /** Pushes one popup; id replaces an existing entry. Duration 0 uses the option/rule value. */
    public static boolean addChatPopup(String id, String title, String[] options, long durationMillis) {
        return addChatPopup(id, title, null, options, durationMillis);
    }

    /** Pushes one popup with a wrapped description block; id replaces an existing entry. */
    public static boolean addChatPopup(String id, String title, String description,
            String[] options, long durationMillis) {
        String cleanId = cleanLine(id, 32);
        String cleanTitle = cleanLine(title, 96);
        if (cleanId == null || cleanTitle == null) {
            return false;
        }
        String cleanDesc = description == null ? null : cleanLine(description, 512);
        long now = System.currentTimeMillis();
        long end;
        if (durationMillis > 0L) {
            end = now + durationMillis;
        } else if (chatPopupsOverrideDuration) {
            end = now + chatPopupsDurationSeconds * 1000L;
        } else {
            end = now + chatPopupDefaultSeconds(cleanTitle) * 1000L;
        }
        if (end <= now) {
            return false;
        }
        synchronized (CHAT_LOCK) {
            // Drop expired entries first so a full store never keeps dead popups.
            int write = 0;
            for (int read = 0; read < chatPopupCount; read++) {
                if (chatPopupTitles[read] == null || chatPopupEnds[read] <= now) {
                    continue;
                }
                if (write != read) {
                    chatPopupShift(read, write);
                }
                write++;
            }
            for (int i = write; i < chatPopupCount; i++) {
                chatPopupClearSlot(i);
            }
            chatPopupCount = write;
            int slot = -1;
            for (int i = 0; i < chatPopupCount; i++) {
                if (cleanId.equals(chatPopupIds[i])) {
                    slot = i;
                    break;
                }
            }
            if (slot < 0) {
                if (chatPopupCount >= CHAT_MAX_POPUPS) {
                    for (int i = 0; i < CHAT_MAX_POPUPS - 1; i++) {
                        chatPopupShift(i + 1, i);
                    }
                    chatPopupClearSlot(CHAT_MAX_POPUPS - 1);
                    slot = CHAT_MAX_POPUPS - 1;
                } else {
                    slot = chatPopupCount;
                    chatPopupCount++;
                }
            }
            chatPopupIds[slot] = cleanId;
            chatPopupTitles[slot] = cleanTitle;
            chatPopupDescriptions[slot] = cleanDesc;
            chatPopupEnds[slot] = end;
            chatPopupCreated[slot] = now;
            chatPopupEase[slot] = 0.0f;
            chatPopupSmoothY[slot] = 0.0f;
            chatPopupHiddenFlag[slot] = false;
            chatPopupSmoothInit[slot] = false;
            String[] stored = new String[CHAT_MAX_POPUP_OPTIONS];
            if (options != null) {
                int out = 0;
                for (int o = 0; o < options.length && out < CHAT_MAX_POPUP_OPTIONS; o++) {
                    String option = cleanLine(options[o], 48);
                    if (option != null) {
                        stored[out++] = option;
                    }
                }
            }
            chatPopupOptions[slot] = stored;
            return true;
        }
    }

    public static void clearChatPopups() {
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < CHAT_MAX_POPUPS; i++) {
                chatPopupClearSlot(i);
            }
            chatPopupCount = 0;
            for (int i = 0; i < CHAT_MAX_POPUPS; i++) {
                chatPopupSmoothInit[i] = false;
            }
            chatPopupPillLastCount = 0;
        }
    }

    public static int getChatPopupCount() {
        synchronized (CHAT_LOCK) {
            return chatPopupCount;
        }
    }

    public static String getChatPopupId(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatPopupCount ? chatPopupIds[index] : null;
        }
    }

    public static String getChatPopupTitle(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatPopupCount ? chatPopupTitles[index] : null;
        }
    }

    public static String getChatPopupDescription(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatPopupCount ? chatPopupDescriptions[index] : null;
        }
    }

    /** Cards painted on the last frame (hidden/overflowing cards excluded). */
    public static int getChatPopupVisibleCount() {
        return chatPopupVisibleCount;
    }

    /** Live cards beyond the painted ones, the {@code +N more} count. */
    public static int getChatPopupMoreCount() {
        return chatPopupMoreCount;
    }

    /** Store index of the card returned by the last {@link #chatPopupHit}. */
    public static int getChatPopupHitIndex() {
        return chatPopupHitIndex;
    }

    public static long getChatPopupEndMillis(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatPopupCount ? chatPopupEnds[index] : 0L;
        }
    }

    public static String getChatPopupOption(int index, int option) {
        synchronized (CHAT_LOCK) {
            if (index < 0 || index >= chatPopupCount || chatPopupOptions[index] == null
                    || option < 0 || option >= CHAT_MAX_POPUP_OPTIONS) {
                return null;
            }
            return chatPopupOptions[index][option];
        }
    }

    /** Default duration for a rule-matched popup title, in seconds. */
    public static long getChatPopupRuleSeconds(String text) {
        return chatPopupDefaultSeconds(text == null ? "" : text);
    }

    private static long chatPopupDefaultSeconds(String text) {
        for (int i = 0; i < CHAT_POPUP_RULES; i++) {
            if (chatPopupRulePatterns[i] != null
                    && chatContainsIgnoreCase(text, chatPopupRulePatterns[i])) {
                return chatPopupRuleSeconds[i];
            }
        }
        return 15L;
    }

    // ---- Lunar chat: Apollo buttons ------------------------------------------------------

    /** Adds one server chat button ({@code action} is command/openUrl/clientAction). */
    public static boolean addChatButton(String label, String action, String value) {
        return addChatButton(label, action, value, 0, 0, 320, 20);
    }

    /**
     * Adds one server chat button inside the 320x20 container. The rect must satisfy
     * {@code x >= 0, y >= 0, w > 0, h > 0, x + w <= 320, y + h <= 20}; invalid rects are dropped.
     */
    public static boolean addChatButton(String label, String action, String value,
            int x, int y, int w, int h) {
        String cleanLabel = cleanLine(label, 64);
        String cleanAction = cleanLine(action, 16);
        if (cleanLabel == null || cleanAction == null) {
            return false;
        }
        if (x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > 320 || y + h > 20) {
            return false;
        }
        String cleanValue = value == null ? "" : truncate(value.trim(), 256);
        synchronized (CHAT_LOCK) {
            if (chatButtonCount >= CHAT_MAX_BUTTONS) {
                return false;
            }
            int slot = chatButtonCount;
            chatButtonLabels[slot] = cleanLabel;
            chatButtonActions[slot] = cleanAction + ":" + cleanValue;
            chatButtonX[slot] = x;
            chatButtonY[slot] = y;
            chatButtonW[slot] = w;
            chatButtonH[slot] = h;
            chatButtonScale[slot] = 1.0f;
            chatButtonCircle[slot] = false;
            chatButtonCount++;
            return true;
        }
    }

    /**
     * Rows of {@code label|action|value[|x|y|w|h[|scale]]}; at most 100 are processed per
     * message, 25 stay live. Rows without a rect use the whole 320x20 box.
     */
    public static int addChatButtons(String[] rows) {
        if (rows == null) {
            return 0;
        }
        int added = 0;
        int limit = Math.min(rows.length, CHAT_MAX_BUTTONS_PER_MESSAGE);
        for (int i = 0; i < limit; i++) {
            String row = rows[i];
            if (row == null) {
                continue;
            }
            String[] f = row.split("\\|", -1);
            if (f.length < 2) {
                continue;
            }
            int x = 0;
            int y = 0;
            int w = 320;
            int h = 20;
            if (f.length >= 7) {
                try {
                    x = Integer.parseInt(f[3].trim());
                    y = Integer.parseInt(f[4].trim());
                    w = Integer.parseInt(f[5].trim());
                    h = Integer.parseInt(f[6].trim());
                } catch (NumberFormatException ignored) {
                    x = 0;
                    y = 0;
                    w = 320;
                    h = 20;
                }
            }
            if (addChatButton(f[0], f[1], f.length > 2 ? f[2] : "", x, y, w, h)) {
                if (f.length > 7) {
                    try {
                        setChatButtonScale(chatButtonCount - 1, Float.parseFloat(f[7].trim()));
                    } catch (NumberFormatException ignored) {
                        // Keep the default scale.
                    }
                }
                added++;
            }
        }
        return added;
    }

    public static void clearChatButtons() {
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < CHAT_MAX_BUTTONS; i++) {
                chatButtonLabels[i] = null;
                chatButtonActions[i] = null;
                chatButtonX[i] = 0;
                chatButtonY[i] = 0;
                chatButtonW[i] = 0;
                chatButtonH[i] = 0;
                chatButtonScale[i] = 1.0f;
                chatButtonCircle[i] = false;
            }
            chatButtonCount = 0;
        }
    }

    public static int getChatButtonCount() {
        synchronized (CHAT_LOCK) {
            return chatButtonCount;
        }
    }

    public static String getChatButtonLabel(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount ? chatButtonLabels[index] : null;
        }
    }

    public static String getChatButtonAction(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount ? chatButtonActions[index] : null;
        }
    }

    public static int getChatButtonX(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount ? chatButtonX[index] : 0;
        }
    }

    public static int getChatButtonY(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount ? chatButtonY[index] : 0;
        }
    }

    public static int getChatButtonW(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount ? chatButtonW[index] : 0;
        }
    }

    public static int getChatButtonH(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount ? chatButtonH[index] : 0;
        }
    }

    public static float getChatButtonScale(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount ? chatButtonScale[index] : 1.0f;
        }
    }

    /** Content scale, clamped to Lunar's 0.25..4.0; invalid values fall back to 1. */
    public static void setChatButtonScale(int index, float scale) {
        synchronized (CHAT_LOCK) {
            if (index < 0 || index >= chatButtonCount) {
                return;
            }
            chatButtonScale[index] = Float.isNaN(scale) || Float.isInfinite(scale) || scale <= 0.0f
                    ? 1.0f : Math.max(0.25f, Math.min(4.0f, scale));
        }
    }

    public static boolean isChatButtonCircle(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatButtonCount && chatButtonCircle[index];
        }
    }

    public static void setChatButtonCircle(int index, boolean circle) {
        synchronized (CHAT_LOCK) {
            if (index >= 0 && index < chatButtonCount) {
                chatButtonCircle[index] = circle;
            }
        }
    }

    /** Bed-chat / suggestion-overlay gates for button and popup clicks (both false by default). */
    public static void setChatBedScreen(boolean bed) {
        chatBedScreen = bed;
    }

    public static boolean isChatBedScreen() {
        return chatBedScreen;
    }

    public static void setChatSuggestionOverlay(boolean visible) {
        chatSuggestionOverlay = visible;
    }

    public static boolean isChatSuggestionOverlay() {
        return chatSuggestionOverlay;
    }

    // ---- Lunar chat: player heads --------------------------------------------------------

    /** Registers a skin texture path for a sender; blank clears it. */
    public static void setChatHeadTexture(String player, String texturePath) {
        String name = cleanLine(player, 16);
        if (name == null) {
            return;
        }
        synchronized (CHAT_LOCK) {
            int slot = chatHeadSlotOrCreate(name);
            if (slot < 0) {
                return;
            }
            chatHeadPaths[slot] = texturePath == null || texturePath.trim().isEmpty()
                    ? null : truncate(texturePath.trim(), 128);
        }
    }

    /** Registers a bound GL texture id for a sender's head; 0 clears it. */
    public static void setChatHeadTextureId(String player, int textureId) {
        String name = cleanLine(player, 16);
        if (name == null) {
            return;
        }
        synchronized (CHAT_LOCK) {
            int slot = chatHeadSlotOrCreate(name);
            if (slot < 0) {
                return;
            }
            chatHeadTextureIds[slot] = textureId;
        }
    }

    public static void clearChatHeads() {
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < CHAT_MAX_HEADS; i++) {
                chatHeadNames[i] = null;
                chatHeadPaths[i] = null;
                chatHeadTextureIds[i] = 0;
            }
            chatHeadCount = 0;
        }
    }

    public static int getChatHeadCount() {
        synchronized (CHAT_LOCK) {
            return chatHeadCount;
        }
    }

    public static String getChatHeadTexturePath(int index) {
        synchronized (CHAT_LOCK) {
            return index >= 0 && index < chatHeadCount ? chatHeadPaths[index] : null;
        }
    }

    private static int chatHeadSlotOrCreate(String name) {
        for (int i = 0; i < chatHeadCount; i++) {
            if (name.equalsIgnoreCase(chatHeadNames[i])) {
                return i;
            }
        }
        if (chatHeadCount >= CHAT_MAX_HEADS) {
            return -1;
        }
        chatHeadNames[chatHeadCount] = name;
        chatHeadPaths[chatHeadCount] = null;
        chatHeadTextureIds[chatHeadCount] = 0;
        return chatHeadCount++;
    }

    /** Slot with a usable head (path or texture id), or -1. Caller holds CHAT_LOCK. */
    private static int chatHeadSlot(String sender) {
        if (sender == null) {
            return -1;
        }
        for (int i = 0; i < chatHeadCount; i++) {
            if (!sender.equalsIgnoreCase(chatHeadNames[i])) {
                continue;
            }
            if (chatHeadTextureIds[i] != 0 || chatHeadPaths[i] != null) {
                return i;
            }
            return -1;
        }
        return -1;
    }

    // ---- Lunar chat: rendering -----------------------------------------------------------
    // The overlay draws after the vanilla HUD and after our HUD pass, in GUI units (vanilla's
    // scaled resolution), with its own GL state save/restore: the same set drawHud saves.

    private static void renderChatOverlay(ave mc) {
        avn fr = mc.k;
        if (fr == null || chatHidden || !chatOverlayEnabled) {
            return;
        }
        avr sr = new avr(mc);
        int sw = sr.a();
        int sh = sr.b();
        if (sw <= 0 || sh <= 0) {
            return;
        }
        if (colorBuf == null) {
            colorBuf = BufferUtils.createFloatBuffer(16);
            lineBuf = BufferUtils.createFloatBuffer(16);
            intBuf = BufferUtils.createIntBuffer(16);
        }

        intBuf.clear();
        GL11.glGetInteger(GL11.GL_MATRIX_MODE, intBuf);
        int prevMatrixMode = intBuf.get(0);
        boolean prevBlend = GL11.glIsEnabled(GL11.GL_BLEND);
        boolean prevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
        boolean prevLighting = GL11.glIsEnabled(GL11.GL_LIGHTING);
        boolean prevFog = GL11.glIsEnabled(GL11.GL_FOG);
        boolean prevAlpha = GL11.glIsEnabled(GL11.GL_ALPHA_TEST);
        boolean prevTexture = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);
        boolean prevCull = GL11.glIsEnabled(GL11.GL_CULL_FACE);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_TEXTURE_BINDING_2D, intBuf);
        int prevTextureId = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_BLEND_SRC, intBuf);
        int prevBlendSrc = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_BLEND_DST, intBuf);
        int prevBlendDst = intBuf.get(0);
        colorBuf.clear();
        GL11.glGetFloat(GL11.GL_CURRENT_COLOR, colorBuf);
        float prevR = colorBuf.get(0);
        float prevG = colorBuf.get(1);
        float prevB = colorBuf.get(2);
        float prevA = colorBuf.get(3);
        lineBuf.clear();
        GL11.glGetFloat(GL11.GL_LINE_WIDTH, lineBuf);
        float prevLineWidth = lineBuf.get(0);

        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glOrtho(0.0, sw, sh, 0.0, 1000.0, 3000.0);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glTranslatef(0.0f, 0.0f, -2000.0f);
        try {
            GL11.glDisable(GL11.GL_DEPTH_TEST);
            GL11.glDisable(GL11.GL_LIGHTING);
            GL11.glDisable(GL11.GL_FOG);
            GL11.glDisable(GL11.GL_ALPHA_TEST);
            GL11.glDisable(GL11.GL_CULL_FACE);
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            chatDraw(fr, mc, sw, sh);
        } finally {
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPopMatrix();
            GL11.glMatrixMode(GL11.GL_PROJECTION);
            GL11.glPopMatrix();
            GL11.glMatrixMode(prevMatrixMode);
            restoreEnabled(GL11.GL_BLEND, prevBlend);
            restoreEnabled(GL11.GL_DEPTH_TEST, prevDepth);
            restoreEnabled(GL11.GL_LIGHTING, prevLighting);
            restoreEnabled(GL11.GL_FOG, prevFog);
            restoreEnabled(GL11.GL_ALPHA_TEST, prevAlpha);
            restoreEnabled(GL11.GL_CULL_FACE, prevCull);
            restoreEnabled(GL11.GL_TEXTURE_2D, prevTexture);
            GL11.glBlendFunc(prevBlendSrc, prevBlendDst);
            GL11.glLineWidth(prevLineWidth);
            GL11.glColor4f(prevR, prevG, prevB, prevA);
            if (prevTextureId != 0) {
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, prevTextureId);
            }
        }
    }

    /** Draws the chat stack, tabs, input, popups and buttons once per frame. */
    private static void chatDraw(avn fr, ave mc, int sw, int sh) {
        boolean open = isChatOpen();
        long now = System.currentTimeMillis();
        float f = chatClampFloat(chatOpacity, 0.0f, 1.0f) * 0.9f + 0.1f;
        float scale = chatClampFloat(chatScale, 0.25f, 2.0f);
        int chatWidth = (int) (chatClampFloat(chatWidthSetting, 0.0f, 1.0f) * (320 - 40) + 40);
        int chatHeight = (int) ((open
                ? chatClampFloat(chatHeightFocused, 0.0f, 1.0f)
                : chatClampFloat(chatHeightUnfocused, 0.0f, 1.0f)) * (180 - 20) + 20);
        int visibleLines = chatHeight / CHAT_LINE_HEIGHT;
        if (chatMaxLines > 0 && chatMaxLines < visibleLines) {
            visibleLines = chatMaxLines;
        }
        visibleLines = chatClampInt(visibleLines, 1, CHAT_MAX_VISIBLE_LINES);
        int innerWidth = (int) Math.ceil(chatWidth / scale);

        chatUpdateSmooth(now);

        int mouseX = -1;
        int mouseY = -1;
        try {
            int dw = Math.max(1, mc.d);
            int dh = Math.max(1, mc.e);
            mouseX = Mouse.getX() * sw / dw;
            mouseY = sh - Mouse.getY() * sh / dh - 1;
        } catch (Throwable ignored) {
            // Headless or no mouse: hover states stay off.
        }

        GL11.glPushMatrix();
        try {
            GL11.glTranslatef(2.0f, sh - 28 - (chatLift ? CHAT_LIFT : 0), 0.0f);
            GL11.glScalef(scale, scale, 1.0f);
            if (chatSmooth && !chatScrolled) {
                GL11.glTranslatef(0.0f,
                        CHAT_LINE_HEIGHT - CHAT_LINE_HEIGHT * chatSmoothPercent, 0.0f);
            }
            if (open) {
                chatDrawOpenBackground(innerWidth, visibleLines);
            }
            int drawn = chatDrawLines(fr, innerWidth, visibleLines, open, now);
            if (open && drawn > 0 && getChatMessageCount() > drawn) {
                chatDrawScrollbar(drawn);
            }
        } finally {
            GL11.glPopMatrix();
        }

        if (chatTabsActive && (open || chatShowTabOutsideChat) && getChatTabCount() > 0) {
            chatDrawTabs(fr, mc, sw, sh, open, f, now, mouseX, mouseY);
        }
        if (open && chatInputOpen) {
            chatDrawInput(fr, sw, sh, now);
        }
        chatDrawPopups(fr, sw, sh, now, mouseX, mouseY);
        if (open && getChatButtonCount() > 0) {
            chatDrawButtons(fr, sw, sh, mouseX, mouseY);
        }
    }

    /** Advances the ease-out-quart smooth offset: speed 1..10 maps to a 0.001..0.01 lerp. */
    private static void chatUpdateSmooth(long now) {
        if (chatSmoothLastMillis == 0L) {
            chatSmoothLastMillis = now;
        }
        long delta = now - chatSmoothLastMillis;
        chatSmoothLastMillis = now;
        if (delta < 0L) {
            delta = 0L;
        } else if (delta > 100L) {
            delta = 100L;
        }
        float speedLerp = 0.001f + (chatClampInt(chatSmoothSpeed, 1, 10) - 1) / 9.0f * 0.009f;
        chatSmoothPercent += speedLerp * delta;
        chatSmoothPercent = chatClampFloat(chatSmoothPercent, 0.0f, 1.0f);
    }

    /** Visible line budget from the height options (no font needed). */
    public static int chatVisibleLineCount() {
        boolean open = isChatOpen();
        int height = (int) ((open
                ? chatClampFloat(chatHeightFocused, 0.0f, 1.0f)
                : chatClampFloat(chatHeightUnfocused, 0.0f, 1.0f)) * (180 - 20) + 20);
        int lines = height / CHAT_LINE_HEIGHT;
        if (chatMaxLines > 0 && chatMaxLines < lines) {
            lines = chatMaxLines;
        }
        return chatClampInt(lines, 1, CHAT_MAX_VISIBLE_LINES);
    }

    /** Mouse wheel over chat: 7 lines per notch, 1 with Shift (chatPeekScrolling gate). */
    public static void chatWheel(int notches, boolean shift) {
        if (notches == 0) {
            return;
        }
        int visible = chatVisibleLineCount();
        synchronized (CHAT_LOCK) {
            if (chatCount <= visible) {
                chatScrollPos = 0;
                chatScrolled = false;
                return;
            }
            chatScrollPos += notches * (shift ? 1 : 7);
            int max = chatCount - visible;
            chatScrollPos = chatClampInt(chatScrollPos, 0, max);
            chatScrolled = chatScrollPos > 0;
        }
    }

    public static int getChatScrollPos() {
        return chatScrollPos;
    }

    public static boolean isChatScrolled() {
        return chatScrolled;
    }

    public static void resetChatScroll() {
        chatScrollPos = 0;
        chatScrolled = false;
    }

    /** Draws stored lines newest-first from the anchor upward; returns the rows drawn. */
    private static int chatDrawLines(avn fr, int width, int visibleLines, boolean open, long now) {
        int drawn = 0;
        int row = 0;
        int age = chatScrollPos;
        int limit = getChatMessageCount();
        float eased = 1.0f - (float) Math.pow(1.0 - chatSmoothPercent, 4.0);
        while (row < visibleLines && age < limit && drawn < CHAT_MAX_DRAWN) {
            String text = chatTextAt(age);
            if (text == null) {
                age++;
                continue;
            }
            long time = chatTimeAt(age);
            int stack = chatStackAt(age);
            String sender = chatSenderAt(age);
            int stampLength = chatStampAt(age);
            int ageTicks = (int) ((now - time) / CHAT_TICK_MILLIS);
            if (ageTicks < 0) {
                ageTicks = 0;
            }
            if (ageTicks >= CHAT_FADE_TICKS && !open) {
                age++;
                continue;
            }
            double d = ageTicks / (double) CHAT_FADE_TICKS;
            d = 1.0 - d;
            d *= 10.0;
            d = d < 0.0 ? 0.0 : (d > 1.0 ? 1.0 : d);
            d *= d;
            int alpha = (int) (255.0 * d);
            if (open) {
                alpha = 255;
            }
            alpha = (int) (alpha * (chatClampFloat(chatOpacity, 0.0f, 1.0f) * 0.9f + 0.1f));
            if (chatSmooth && !chatScrolled && age == chatScrollPos) {
                alpha = (int) (alpha * eased);
            }
            boolean hasHead = chatHeads && chatHasHead(sender);
            int textInset = hasHead ? 12 : 0;
            int wrapWidth = width - textInset;
            if (wrapWidth < 8) {
                wrapWidth = 8;
            }
            String display = stack > 1 ? text + " [x" + stack + "]" : text;
            int segments = chatWrap(fr, display, wrapWidth);
            for (int seg = 0; seg < segments && row < visibleLines && drawn < CHAT_MAX_DRAWN; seg++) {
                if (alpha > 3) {
                    int bg = (int) ((alpha / 2) * chatClampFloat(chatBackgroundOpacity, 0.0f, 1.0f));
                    if (bg > 0) {
                        fillRect(0.0f, -row * CHAT_LINE_HEIGHT - CHAT_LINE_HEIGHT,
                                width + 4.0f, CHAT_LINE_HEIGHT, bg << 24);
                    }
                    float lineY = -row * CHAT_LINE_HEIGHT - 8;
                    if (hasHead && seg == segments - 1) {
                        chatDrawHead(fr, sender, 0.0f, -row * CHAT_LINE_HEIGHT - CHAT_LINE_HEIGHT,
                                alpha);
                    }
                    chatDrawSegmentText(fr, display, chatWrapStart[seg], chatWrapEnd[seg],
                            stampLength, text.length(), textInset, lineY, alpha,
                            isChatMessagePing(age));
                }
                row++;
                drawn++;
            }
            age++;
        }
        return drawn;
    }

    /**
     * Draws one wrapped segment splitting the timestamp range (timestamp colour), the body
     * (white, or the ping tint) and the {@code [xN]} suffix (gray).
     */
    private static void chatDrawSegmentText(avn fr, String display, int segStart, int segEnd,
            int stampLength, int textLength, float x, float y, int alpha, boolean ping) {
        int white = (alpha << 24) | 0xFFFFFF;
        int stampColor = (alpha << 24) | (chatTimestampColor & 0xFFFFFF);
        int bracketColor = (alpha << 24) | (chatBracketsColor & 0xFFFFFF);
        int suffixColor = (alpha << 24) | 0xAAAAAA;
        int pos = segStart;
        while (pos < segEnd) {
            int color;
            int end;
            if (pos < stampLength) {
                end = Math.min(segEnd, stampLength);
                // Per character so the brackets and the time can differ in colour.
                for (int i = pos; i < end; i++) {
                    char c = display.charAt(i);
                    String part = String.valueOf(c);
                    int charColor = c == '[' || c == ']' ? bracketColor : stampColor;
                    chatText(fr, part, x, y, charColor, chatShadow);
                    x += fr.a(part);
                }
                pos = end;
                continue;
            } else if (pos < textLength) {
                end = Math.min(segEnd, textLength);
                color = ping ? ((alpha << 24) | 0xFFFF55) : white;
            } else {
                end = segEnd;
                color = suffixColor;
            }
            String part = display.substring(pos, end);
            chatText(fr, part, x, y, color, chatShadow);
            x += fr.a(part);
            pos = end;
        }
    }

    /** Text run with the chat pass's texture toggling. */
    private static void chatText(avn fr, String text, float x, float y, int color, boolean shadow) {
        if (fr == null || text == null || text.isEmpty()) {
            return;
        }
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        try {
            fr.a(text, x, y, color, shadow);
        } finally {
            GL11.glDisable(GL11.GL_TEXTURE_2D);
        }
    }

    /** 8x8 face plus hat overlay from a 64x64 skin, or a generated placeholder face. */
    private static void chatDrawHead(avn fr, String sender, float x, float y, int alpha) {
        int tex;
        synchronized (CHAT_LOCK) {
            int slot = chatHeadSlot(sender);
            if (slot < 0) {
                return;
            }
            tex = chatHeadTextureIds[slot];
        }
        if (tex != 0) {
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, tex);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, alpha / 255.0f);
            try {
                chatTexturedQuad(x, y, 8.0f, 8.0f, 8.0f / 64.0f, 8.0f / 64.0f,
                        16.0f / 64.0f, 16.0f / 64.0f);
                chatTexturedQuad(x, y, 8.0f, 8.0f, 40.0f / 64.0f, 8.0f / 64.0f,
                        48.0f / 64.0f, 16.0f / 64.0f);
            } finally {
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, 0);
                GL11.glDisable(GL11.GL_TEXTURE_2D);
                GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            }
            return;
        }
        int face = chatHeadColor(sender);
        fillRect(x, y, 8.0f, 8.0f, (face & 0xFFFFFF) | (alpha << 24));
        fillRect(x, y, 8.0f, 3.0f, 0xFFFFFF | (alpha << 24));
        fillRect(x + 2.0f, y + 4.0f, 1.0f, 1.0f, 0x202020 | (alpha << 24));
        fillRect(x + 5.0f, y + 4.0f, 1.0f, 1.0f, 0x202020 | (alpha << 24));
    }

    /** Stable per-name face colour: the name hash picks a hue. */
    private static int chatHeadColor(String name) {
        int hash = name == null ? 0 : name.hashCode();
        float hue = ((hash % 360) + 360) % 360 / 360.0f;
        return hsbToRgb(hue, 0.55f, 0.85f);
    }

    private static boolean chatHasHead(String sender) {
        synchronized (CHAT_LOCK) {
            return chatHeadSlot(sender) >= 0;
        }
    }

    private static void chatTexturedQuad(float x, float y, float w, float h,
            float u1, float v1, float u2, float v2) {
        GL11.glBegin(GL11.GL_QUADS);
        try {
            GL11.glTexCoord2f(u1, v1);
            GL11.glVertex2f(x, y);
            GL11.glTexCoord2f(u2, v1);
            GL11.glVertex2f(x + w, y);
            GL11.glTexCoord2f(u2, v2);
            GL11.glVertex2f(x + w, y + h);
            GL11.glTexCoord2f(u1, v2);
            GL11.glVertex2f(x, y + h);
        } finally {
            GL11.glEnd();
        }
    }

    /** Open-chat backdrop: 127*opacity alpha over the drawn area (research/65 §1.3.2). */
    private static void chatDrawOpenBackground(int width, int visibleLines) {
        int bg = (int) (127.0f * chatClampFloat(chatOpacity, 0.0f, 1.0f)
                * chatClampFloat(chatBackgroundOpacity, 0.0f, 1.0f));
        if (bg <= 0) {
            return;
        }
        int bottom = visibleLines * CHAT_LINE_HEIGHT + 1;
        fillRect(0.0f, chatLift ? -CHAT_LIFT : 0.0f, width + 4.0f, bottom, bg << 24);
    }

    /** Vanilla scrollbar: total/shown/pos/thumb maths, drawn 3 px left of the text origin. */
    private static void chatDrawScrollbar(int drawn) {
        int total = getChatMessageCount() * CHAT_LINE_HEIGHT + getChatMessageCount();
        int shown = drawn * CHAT_LINE_HEIGHT + drawn;
        if (total <= 0 || shown <= 0) {
            return;
        }
        int pos = chatScrollPos * shown / total;
        int thumb = shown * shown / total;
        if (thumb < 1) {
            thumb = 1;
        }
        if (thumb > shown) {
            thumb = shown;
        }
        int alpha = pos > 0 ? 170 : 96;
        GL11.glPushMatrix();
        try {
            GL11.glTranslatef(-3.0f, 0.0f, 0.0f);
            fillRect(0.0f, -pos - thumb, 2.0f, thumb,
                    (chatScrolled ? 0xCC3333 : 0x3333AA) | (alpha << 24));
            fillRect(2.0f, -pos - thumb, 1.0f, thumb, 0xCCCCCC | (alpha << 24));
        } finally {
            GL11.glPopMatrix();
        }
    }

    /**
     * Word-wraps one message into the scratch segment tables; returns the segment count.
     * Width is measured word by word (font width is additive), so the cost is linear in
     * words, and the segment cap keeps a hostile line bounded.
     */
    private static int chatWrap(avn fr, String text, int width) {
        chatWrapCount = 0;
        if (fr == null || text == null || text.isEmpty() || width <= 0) {
            return 0;
        }
        int length = text.length();
        int pos = 0;
        while (pos < length && chatWrapCount < CHAT_WRAP_MAX) {
            int lineStart = pos;
            int lineEnd = pos;
            int lineWidth = 0;
            while (lineEnd < length) {
                int wordEnd = lineEnd;
                while (wordEnd < length && text.charAt(wordEnd) != ' ') {
                    wordEnd++;
                }
                String word = text.substring(lineEnd, wordEnd);
                int wordWidth = fr.a(word);
                int spaceWidth = lineEnd == lineStart ? 0 : fr.a(" ");
                if (lineWidth + spaceWidth + wordWidth > width && lineEnd > lineStart) {
                    break;
                }
                if (wordWidth > width && lineEnd == lineStart) {
                    // One word wider than the line: split it by characters.
                    int fit = lineStart;
                    int w = 0;
                    while (fit < wordEnd) {
                        int cw = fr.a(text.charAt(fit));
                        if (w + cw > width && fit > lineStart) {
                            break;
                        }
                        w += cw;
                        fit++;
                    }
                    lineEnd = fit;
                    break;
                }
                lineWidth += spaceWidth + wordWidth;
                lineEnd = wordEnd;
                while (lineEnd < length && text.charAt(lineEnd) == ' ') {
                    lineEnd++;
                }
            }
            if (lineEnd == lineStart) {
                lineEnd = lineStart + 1;
            }
            chatWrapStart[chatWrapCount] = lineStart;
            chatWrapEnd[chatWrapCount] = lineEnd;
            chatWrapCount++;
            pos = lineEnd;
        }
        return chatWrapCount;
    }

    // ---- Lunar chat: strip, input, popups and buttons ------------------------------------

    /** Lays out the visible tab strip; shared by the draw and the click test. */
    private static void chatTabLayout(avn fr, int sw) {
        chatEnsureTabs();
        int startX = 2;
        int gap = 2;
        int arrow = 11;
        int rightLimit = sw - (chatSearchActive ? 44 : 2);
        if (chatSearchCounterX > 0) {
            rightLimit = Math.min(rightLimit, chatSearchCounterX - 4);
        }
        int total = 0;
        synchronized (CHAT_LOCK) {
            for (int t = 0; t < chatTabCount; t++) {
                if (!chatTabEnabled[t]) {
                    continue;
                }
                total += chatTabWidth(fr, t) + (t > 0 ? gap : 0);
            }
        }
        chatTabOverflow = total > rightLimit - 2;
        int left = startX + (chatTabOverflow ? arrow + gap : 0);
        int right = rightLimit - (chatTabOverflow ? arrow + gap : 0);
        chatTabArrowLeftX = startX;
        chatTabArrowRightX = rightLimit - arrow;
        chatTabRightBound = right;
        chatTabLayCount = 0;
        int drawX = left;
        synchronized (CHAT_LOCK) {
            int start = chatClampInt(chatTabScrollOffset, 0, Math.max(0, chatTabCount - 1));
            if (chatActiveTab >= 0 && chatActiveTab < chatTabCount && chatActiveTab < start) {
                start = chatActiveTab;
                chatTabScrollOffset = start;
            }
            for (int t = start; t < chatTabCount; t++) {
                if (!chatTabEnabled[t]) {
                    continue;
                }
                int w = chatTabWidth(fr, t);
                // The last partially visible tab stays in the list and is scissor-clipped.
                if (drawX >= right || chatTabLayCount >= CHAT_MAX_TABS) {
                    break;
                }
                chatTabLayIndex[chatTabLayCount] = t;
                chatTabLayX[chatTabLayCount] = drawX;
                chatTabLayW[chatTabLayCount] = w;
                chatTabLayCount++;
                drawX += w + gap;
            }
        }
    }

    private static int chatTabWidth(avn fr, int t) {
        String name = chatTabNames[t] == null ? "" : chatTabNames[t];
        int w = fr.a(name) + 7;
        if (chatTabKinds[t] == CHAT_TAB_PLAYER) {
            w += 9;
        }
        return w;
    }

    /**
     * Tab row top. The row hangs off the chat bottom (H-27); the Apollo button box pushes it
     * up by 22 px (row at H-49, buttons at H-48..H-28).
     */
    private static int chatTabRowY(int sh) {
        float chatBottom = 27.0f;
        float offset = 0.0f;
        if (chatTabsActive && isChatOpen() && getChatButtonCount() > 0) {
            offset = 49.0f - chatBottom;
        } else if (chatShowTabOutsideChat && !isChatOpen()) {
            offset = 27.0f - chatBottom;
        }
        return (int) (sh - chatBottom - offset);
    }

    /** Tab strip (research/95 §1.2): 12 px row, 2 px gaps, 11 px arrows, clipped overflow. */
    private static void chatDrawTabs(avn fr, ave mc, int sw, int sh, boolean open, float f, long now,
            int mouseX, int mouseY) {
        chatTabLayout(fr, sw);
        int y = chatTabRowY(sh);
        float fade = chatTabFade(now, open);
        int alpha = (int) (fade * f * 255.0f);
        if (alpha <= 3) {
            return;
        }
        if (chatTabOverflow) {
            chatDrawTabArrow(fr, chatTabArrowLeftX, y, false, alpha, mouseX, mouseY);
            chatDrawTabArrow(fr, chatTabArrowRightX, y, true, alpha, mouseX, mouseY);
        }
        boolean scissorWas = GL11.glIsEnabled(GL11.GL_SCISSOR_TEST);
        boolean clip = chatTabOverflow && !scissorWas;
        if (clip) {
            int dw = Math.max(1, mc.d);
            int dh = Math.max(1, mc.e);
            int clipX = 15;
            int clipW = Math.max(0, chatTabRightBound - clipX);
            GL11.glEnable(GL11.GL_SCISSOR_TEST);
            GL11.glScissor(clipX * dw / Math.max(1, sw),
                    (sh - (y - 1 + 13)) * dh / Math.max(1, sh),
                    clipW * dw / Math.max(1, sw), 13 * dh / Math.max(1, sh));
        }
        try {
            for (int i = 0; i < chatTabLayCount; i++) {
                int t = chatTabLayIndex[i];
                int x = chatTabLayX[i];
                int w = chatTabLayW[i];
                boolean hovered = mouseX >= x && mouseX < x + w
                        && mouseY >= y && mouseY < y + 12;
                int tabBg = chatTabOverrideBg[t] ? chatTabBgColors[t] : 0x80000000;
                if (open) {
                    int bgAlpha = chatScaleAlpha(tabBg >>> 24);
                    if (bgAlpha > 0) {
                        fillRect(x, y, w, 12.0f, (bgAlpha << 24) | (tabBg & 0xFFFFFF));
                    }
                } else if (t == chatActiveTab) {
                    fillRect(x, y, w, 12.0f, (alpha << 24) | (tabBg & 0xFFFFFF));
                }
                if (hovered) {
                    fillRect(x, y, w, 12.0f, 0x33FFFFFF);
                }
                int textColor;
                if (t == chatActiveTab) {
                    textColor = open ? chatTabPulseColor(now, 255) : ((alpha << 24) | 0xFFFFFF);
                } else if (hovered) {
                    textColor = (alpha << 24) | 0xFFFFA0;
                } else {
                    textColor = (alpha << 24) | 0xA0A0A0;
                }
                String name = chatTabNames[t] == null ? "" : chatTabNames[t];
                chatText(fr, name, x + 4.0f, y + 2.0f, textColor, true);
                if (chatTabKinds[t] == CHAT_TAB_PLAYER) {
                    boolean closeHover = mouseX >= x + w - 10 && mouseX < x + w
                            && mouseY >= y && mouseY < y + 12;
                    chatText(fr, "x", x + w - 8.0f, y + 2.0f,
                            closeHover ? 0xFFFF5555 : 0xFF808080, false);
                }
                if (chatTabUnreadBadge[t] && t != chatActiveTab && chatTabUnread[t] > 0) {
                    hudRoundedRect(x + w - 3.0f, y - 1.0f, 4.0f, 4.0f, 2.0f, 0xFFED4245);
                }
            }
        } finally {
            if (clip) {
                GL11.glDisable(GL11.GL_SCISSOR_TEST);
            }
        }
    }

    /** Backing-alpha factor from inputFieldOpacity: 0..10 maps to 0..2. */
    private static float chatInputOpacityFactor() {
        return chatInputOpacity / 10.0f * 2.0f;
    }

    /** Applies the input-opacity factor to one alpha byte, capped at 255. */
    private static int chatScaleAlpha(int alpha) {
        int scaled = (int) (alpha * chatInputOpacityFactor());
        return scaled < 0 ? 0 : (scaled > 255 ? 255 : scaled);
    }

    private static void chatDrawTabArrow(avn fr, int x, int y, boolean right, int alpha,
            int mouseX, int mouseY) {
        boolean hovered = mouseX >= x && mouseX < x + 11 && mouseY >= y && mouseY < y + 12;
        int rgb = hovered ? 0xFFFFA0 : 0xA0A0A0;
        chatText(fr, right ? ">" : "<", x + 3.0f, y + 2.0f, (alpha << 24) | rgb, true);
    }

    /** Active tab pulse: 1200 ms from chat open, 300 ms half-cycles, squared ease, FF -> A0. */
    private static int chatTabPulseColor(long now, int rowAlpha) {
        long elapsed = now - chatOpenMillis;
        if (chatOpenMillis <= 0L || elapsed >= 1200L) {
            return (rowAlpha << 24) | 0xFFFFFF;
        }
        float t = (elapsed % 300L) / 300.0f;
        t *= t;
        boolean up = (elapsed / 300L) % 2L == 1L;
        float blend = up ? 1.0f - t : t;
        int a = (int) ((255.0f - blend * 95.0f) * rowAlpha / 255.0f);
        return (chatClampInt(a, 0, 255) << 24) | 0xFFFFFF;
    }

    /**
     * Tab alpha: when chat is open, a 5-tick-in / 20-tick-out curve from the open timestamp;
     * outside chat, the 200-tick curve from the last tab or line activity.
     */
    private static float chatTabFade(long now, boolean open) {
        if (open) {
            if (chatOpenMillis <= 0L) {
                return 1.0f;
            }
            float age = (now - chatOpenMillis) / (float) CHAT_TICK_MILLIS;
            float a = chatClampFloat(Math.min(age / 5.0f, (100.0f - age) / 20.0f), 0.0f, 1.0f);
            return a * a;
        }
        if (chatPeekHeld || chatTabsShowTabWithoutMessages) {
            return 1.0f;
        }
        long latest = Math.max(chatLastTabOpenMillis, chatLastLineAddedMillis);
        if (latest <= 0L) {
            return 0.0f;
        }
        long ageTicks = (now - latest) / CHAT_TICK_MILLIS;
        if (ageTicks < 0L) {
            return 0.0f;
        }
        float a = chatClampFloat((1.0f - ageTicks / 200.0f) * 10.0f, 0.0f, 1.0f);
        return a * a;
    }

    /**
     * Input line: 12 px backing rect at (2, H-14, W-4), text at (4, H-12) in 0xFFE0E0E0,
     * placeholder for a non-ALL tab, PM recipient suffix, vanilla cursor rules.
     */
    private static void chatDrawInput(avn fr, int sw, int sh, long now) {
        float factor = chatInputOpacityFactor();
        int alpha = (int) Math.min(255.0f, 128.0f * factor);
        if (alpha > 0) {
            fillRect(2.0f, sh - 14.0f, sw - 4.0f, 12.0f, alpha << 24);
        }
        int textX = chatEmojiPickerButton && chatEmojiPickerSide == CHAT_PICKER_LEFT ? 18 : 4;
        String text = chatInput.toString();
        int maxWidth = sw - 4 - textX;
        int start = 0;
        while (start < chatInputCursor
                && fr.a(text.substring(start, chatInputCursor)) > maxWidth) {
            start++;
        }
        if (text.isEmpty() && chatActiveTab != CHAT_TAB_ALL) {
            String placeholder = chatTabPlaceholder();
            chatText(fr, placeholder, textX, sh - 12.0f, 0x80808080, false);
        }
        String shown = text.substring(start);
        chatText(fr, shown, textX, sh - 12.0f, 0xFFE0E0E0, true);
        if (!text.isEmpty() && chatActiveTab > 0 && chatActiveTab < getChatTabCount()
                && chatTabKinds[chatActiveTab] == CHAT_TAB_PM && chatTabLockRecipient
                && !text.startsWith("/")) {
            String name = chatTabNames[chatActiveTab];
            if (name != null && !name.isEmpty()) {
                String suffix = "\u00a7o(to " + name + ")";
                int suffixX = textX + fr.a(text + "_ ");
                int rightEdge = sw - 4 - (chatEmojiPickerSide == CHAT_PICKER_RIGHT ? 14 : 0);
                if (suffixX + fr.a(suffix) <= rightEdge) {
                    chatText(fr, suffix, suffixX, sh - 12.0f, 0x80808080, false);
                }
            }
        }
        if ((now / 300L) % 2L == 0L) {
            if (chatInputCursor >= text.length()) {
                int caretX = textX + fr.a(text.substring(start));
                chatText(fr, "_", caretX, sh - 12.0f, 0xFFE0E0E0, true);
            } else {
                int caretX = textX + fr.a(text.substring(start, chatInputCursor));
                fillRect(caretX - 1.0f, sh - 13.0f, 1.0f, 10.0f, 0xFFD0D0D0);
            }
        }
    }

    /** Placeholder for the active non-ALL tab, matching Lunar's three lang keys. */
    private static String chatTabPlaceholder() {
        int t = chatActiveTab;
        if (t <= 0 || t >= getChatTabCount()) {
            return "";
        }
        String name = chatTabNames[t] == null ? "" : chatTabNames[t];
        if (chatTabKinds[t] == CHAT_TAB_PM) {
            return chatTabLockRecipient ? "Replying to " + name + "..." : "Replying...";
        }
        if (chatTabKinds[t] == CHAT_TAB_PLAYER) {
            return "Messaging " + name + "...";
        }
        return "Sending to " + name + "...";
    }

    /** Lunar popup card width and inner description width. */
    private static final int CHAT_POPUP_WIDTH = 200;
    private static final int CHAT_POPUP_DESC_WIDTH = 188;
    private static final int CHAT_POPUP_GAP = 4;

    private static int chatPopupOptionCount(int index) {
        int n = 0;
        for (int o = 0; o < CHAT_MAX_POPUP_OPTIONS; o++) {
            if (getChatPopupOption(index, o) != null) {
                n++;
            }
        }
        return n;
    }

    /** Wrapped description lines, capped at Lunar's 5. */
    private static int chatPopupLines(avn fr, int index) {
        String desc;
        synchronized (CHAT_LOCK) {
            desc = index >= 0 && index < chatPopupCount ? chatPopupDescriptions[index] : null;
        }
        if (fr == null || desc == null || desc.isEmpty()) {
            return 0;
        }
        return Math.min(5, chatWrap(fr, desc, CHAT_POPUP_DESC_WIDTH));
    }

    /** 16 + 10*descriptionLines + (options ? 14 : 0) + 6, Lunar's card height. */
    private static int chatPopupCardHeight(avn fr, int index) {
        int bodyBottom = 16 + chatPopupLines(fr, index) * 10;
        return (chatPopupOptionCount(index) == 0 ? bodyBottom : bodyBottom + 2 + 12) + 6;
    }

    private static float chatPopupX(int sw) {
        switch (chatPopupsPosition) {
            case CHAT_POPUP_TOP_LEFT:
            case CHAT_POPUP_BOTTOM_LEFT:
                return 5.0f;
            case CHAT_POPUP_TOP_RIGHT:
            case CHAT_POPUP_BOTTOM_RIGHT:
                return sw - 5.0f - CHAT_POPUP_WIDTH;
            default:
                return (sw - CHAT_POPUP_WIDTH) / 2.0f;
        }
    }

    /** Stack origin: 50 top-center, 5 top corners, bottom base above tabs/buttons. */
    private static float chatPopupBaseY(int sh) {
        switch (chatPopupsPosition) {
            case CHAT_POPUP_TOP_CENTER:
                return 50.0f;
            case CHAT_POPUP_TOP_LEFT:
            case CHAT_POPUP_TOP_RIGHT:
                return 5.0f;
            default:
                int tabsH = chatTabsActive ? 27 : 0;
                int buttonsH = !isChatOpen() || getChatButtonCount() <= 0
                        ? 0 : (chatTabsActive ? 28 : 16) + 20;
                return Math.max(14, Math.max(tabsH, buttonsH)) + 2.0f;
        }
    }

    private static boolean chatPopupBottomAnchored() {
        return chatPopupsPosition == CHAT_POPUP_BOTTOM_LEFT
                || chatPopupsPosition == CHAT_POPUP_BOTTOM_RIGHT;
    }

    private static int chatMulAlpha(int argb, int alpha) {
        int a = (argb >>> 24) * (alpha < 0 ? 0 : (alpha > 255 ? 255 : alpha)) / 255;
        return (a << 24) | (argb & 0xFFFFFF);
    }

    /**
     * Popup cards: Lunar's 200 px card, insertion-order stack, exponential ease/slide.
     * Fills the frame scratch so the hit test uses exactly the painted rects.
     */
    private static void chatPopupFrame(avn fr, int sw, int sh, long now, boolean advance) {
        if (advance) {
            synchronized (CHAT_LOCK) {
                for (int i = chatPopupCount - 1; i >= 0; i--) {
                    if (chatPopupTitles[i] == null || chatPopupEnds[i] <= now) {
                        chatRemovePopupAtLocked(i);
                    }
                }
            }
        }
        int max = chatClampInt(chatPopupsMaxShown, 1, 10);
        float baseX = chatPopupX(sw);
        float baseY = chatPopupBaseY(sh);
        boolean bottom = chatPopupBottomAnchored();
        float bottomLimit = sh - baseY - 5.0f;
        int stored = 0;
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < chatPopupCount && stored < CHAT_MAX_POPUPS; i++) {
                if (chatPopupTitles[i] != null && chatPopupEnds[i] > now) {
                    chatPopupOrder[stored++] = i;
                }
            }
        }
        int shown = 0;
        float cursor = 0.0f;
        int tracked = 0;
        for (int n = 0; n < stored && n < max; n++) {
            int idx = chatPopupOrder[n];
            int h = chatPopupCardHeight(fr, idx);
            // 16 px is reserved for every card except the last stored one.
            float reserve = shown < stored - 1 ? 16.0f : 0.0f;
            boolean hidden = shown > 0 && cursor + h + reserve > bottomLimit;
            float targetY = bottom ? sh - baseY - cursor - h : baseY + cursor;
            chatPopupTracked[tracked] = idx;
            chatPopupTrackedH[tracked] = h;
            chatPopupTargetY[tracked] = targetY;
            chatPopupTrackedHidden[tracked] = hidden;
            tracked++;
            if (hidden) {
                // Lunar breaks here: later cards are not processed until space frees.
                break;
            }
            cursor += h + CHAT_POPUP_GAP;
            shown++;
        }
        chatPopupTrackedCount = tracked;
        chatPopupVisibleCount = shown;
        chatPopupMoreCount = stored - shown;

        long deltaMs = advance ? now - chatPopupLastFrameMillis : 0L;
        if (advance) {
            chatPopupLastFrameMillis = now;
        }
        float dt = chatClampFloat(Math.min(1000L, Math.max(0L, deltaMs)) / 1000.0f, 0.0f, 1.0f);
        float k = 1.0f - (float) Math.exp(-Math.min(1.0f, dt) * 15.0f);

        synchronized (CHAT_LOCK) {
            for (int n = 0; n < tracked; n++) {
                int idx = chatPopupTracked[n];
                float targetEase = chatPopupTrackedHidden[n] ? 0.0f : 1.0f;
                if (advance) {
                    if (!chatPopupSmoothInit[idx]) {
                        chatPopupEase[idx] = targetEase;
                        chatPopupSmoothY[idx] = chatPopupTargetY[n];
                        chatPopupSmoothInit[idx] = true;
                    } else {
                        chatPopupEase[idx] += (targetEase - chatPopupEase[idx]) * k;
                        chatPopupSmoothY[idx] += (chatPopupTargetY[n] - chatPopupSmoothY[idx]) * k;
                    }
                }
                chatPopupHiddenFlag[idx] = chatPopupTrackedHidden[n];
                float ease = chatPopupEase[idx];
                float smoothY = chatPopupSmoothY[idx];
                float drawX;
                float drawY;
                float alpha;
                if (chatPopupsPosition == CHAT_POPUP_TOP_CENTER) {
                    drawX = baseX;
                    drawY = smoothY - 8.0f * (1.0f - ease);
                    alpha = ease;
                } else {
                    boolean left = chatPopupsPosition == CHAT_POPUP_TOP_LEFT
                            || chatPopupsPosition == CHAT_POPUP_BOTTOM_LEFT;
                    drawX = baseX + (left ? -1.0f : 1.0f) * 205.0f * (1.0f - ease);
                    drawY = smoothY;
                    alpha = 1.0f;
                }
                int options = chatPopupOptionCount(idx);
                chatPopupDrawX[n] = drawX;
                chatPopupDrawY[n] = drawY;
                chatPopupDrawAlpha[n] = alpha;
                chatPopupDrawOptionCount[n] = options;
                chatPopupDrawOptionY[n] = (int) (drawY + 16 + 10 * chatPopupLines(fr, idx)) + 2;
                chatPopupDrawButtonW[n] = options <= 0 ? 0.0f
                        : (CHAT_POPUP_DESC_WIDTH - 3.0f * (options - 1)) / options;
            }
        }

        float pillTarget = bottom ? sh - baseY - cursor - 12.0f : baseY + cursor;
        if (advance) {
            if (chatPopupPillLastCount <= 0) {
                chatPopupPillY = pillTarget;
            } else {
                chatPopupPillY += (pillTarget - chatPopupPillY) * k;
            }
        }
        chatPopupPillLastCount = chatPopupMoreCount;

        if (advance) {
            synchronized (CHAT_LOCK) {
                for (int n = tracked - 1; n >= 0; n--) {
                    int idx = chatPopupTracked[n];
                    if (chatPopupHiddenFlag[idx] && chatPopupEase[idx] < 0.01f) {
                        chatRemovePopupAtLocked(idx);
                    }
                }
            }
        }
    }

    private static void chatDrawPopups(avn fr, int sw, int sh, long now,
            int mouseX, int mouseY) {
        chatPopupFrame(fr, sw, sh, now, true);
        for (int pass = 0; pass < 2; pass++) {
            for (int n = 0; n < chatPopupTrackedCount; n++) {
                boolean hidden = chatPopupTrackedHidden[n];
                if ((pass == 0) != hidden) {
                    continue;
                }
                float alpha = chatPopupDrawAlpha[n];
                if (alpha < 0.05f) {
                    continue;
                }
                chatDrawPopupCard(fr, n, alpha, now, mouseX, mouseY);
            }
        }
        if (chatPopupMoreCount > 0) {
            String label = "+" + chatPopupMoreCount + " more";
            float pillW = fr.a(label) + 8.0f;
            float pillX = chatPopupX(sw) + (CHAT_POPUP_WIDTH - pillW) / 2.0f;
            float pillY = chatPopupPillY;
            hudRoundedRect(pillX, pillY, pillW, 12.0f, 4.0f, 0xAF000000);
            hudRoundedRect(pillX, pillY, pillW, 12.0f, 3.0f, 0x40252525);
            hudRoundedRect(pillX + 1.0f, pillY + 1.0f, pillW - 2.0f, 10.0f,
                    1.0f, 0x20FFFFFF);
            chatText(fr, label, pillX + 4.0f, pillY + 2.0f, 0xFFB0B0B0, false);
        }
    }

    private static void chatDrawPopupCard(avn fr, int n, float alpha, long now,
            int mouseX, int mouseY) {
        int idx = chatPopupTracked[n];
        float x = chatPopupDrawX[n];
        float y = chatPopupDrawY[n];
        int h = chatPopupTrackedH[n];
        int a = (int) (chatClampFloat(alpha, 0.0f, 1.0f) * 255.0f);
        hudRoundedRect(x, y, CHAT_POPUP_WIDTH, h, 5.0f, chatMulAlpha(0xAF000000, a));
        hudRoundedRect(x, y, CHAT_POPUP_WIDTH, h, 4.0f, chatMulAlpha(0x40252525, a));
        hudRoundedRect(x + 1.0f, y + 1.0f, CHAT_POPUP_WIDTH - 2.0f, h - 2.0f,
                1.75f, chatMulAlpha(0x20FFFFFF, a));
        String title = getChatPopupTitle(idx);
        if (title == null) {
            title = "";
        }
        long end = getChatPopupEndMillis(idx);
        int rightBound = 194;
        int seconds = (int) ((Math.max(0L, end - now) + 999L) / 1000L);
        String countdown = (seconds / 60) + ":" + (seconds % 60 < 10 ? "0" : "")
                + (seconds % 60);
        int countdownW = fr.a(countdown);
        chatText(fr, countdown, x + rightBound - countdownW, y + 6.0f,
                chatMulAlpha(0xFF9A9A9A, a), false);
        rightBound -= countdownW + 4;
        chatText(fr, chatTruncate(fr, "\u00a7l" + title, rightBound - 6),
                x + 6.0f, y + 6.0f, chatMulAlpha(0xFFFFFFFF, a), true);
        float closeX = x + 195.0f - fr.a("x");
        boolean closeHover = mouseX >= x + 186 && mouseX < x + CHAT_POPUP_WIDTH
                && mouseY >= y && mouseY < y + 16;
        chatText(fr, "x", closeX, y + 5.0f,
                closeHover ? chatMulAlpha(0xFFFFFFFF, a) : chatMulAlpha(0xFF8C8C8C, a), false);

        String desc;
        synchronized (CHAT_LOCK) {
            desc = idx >= 0 && idx < chatPopupCount ? chatPopupDescriptions[idx] : null;
        }
        if (desc != null && !desc.isEmpty()) {
            int lines = Math.min(5, chatWrap(fr, desc, CHAT_POPUP_DESC_WIDTH));
            for (int i = 0; i < lines; i++) {
                chatText(fr, desc.substring(chatWrapStart[i], chatWrapEnd[i]),
                        x + 6.0f, y + 16.0f + i * 10.0f, chatMulAlpha(0xFFE0E0E0, a), true);
            }
        }

        long created;
        synchronized (CHAT_LOCK) {
            created = idx >= 0 && idx < chatPopupCount ? chatPopupCreated[idx] : 0L;
        }
        long duration = created > 0L ? end - created : 0L;
        if (duration > 0L) {
            float fraction = chatClampFloat(1.0f - (now - created) / (float) duration,
                    0.0f, 1.0f);
            fillRect(x + 4.0f, y + h - 3.5f, 192.0f * fraction, 1.0f,
                    chatMulAlpha(0x80FFFFFF, a));
        }

        int options = chatPopupDrawOptionCount[n];
        float buttonW = chatPopupDrawButtonW[n];
        int optionY = chatPopupDrawOptionY[n];
        for (int o = 0; o < options; o++) {
            String label = getChatPopupOption(idx, o);
            if (label == null) {
                continue;
            }
            float bx = x + 6.0f + o * (buttonW + 3.0f);
            float by = optionY;
            if (n == 0 && !isChatOpen()) {
                int key = o == 0 ? chatPopupsFirstKeybind
                        : (o == 1 ? chatPopupsSecondKeybind : chatPopupsThirdKeybind);
                label = label + " \u00a77[" + Keyboard.getKeyName(key) + "]";
            }
            boolean hover = mouseX >= bx && mouseX < bx + buttonW
                    && mouseY >= by && mouseY < by + 12;
            hudRoundedRect(bx, by, buttonW, 12.0f, 4.0f,
                    chatMulAlpha(hover ? 0x50FFFFFF : 0x25FFFFFF, a));
            hudRoundedRect(bx, by, buttonW, 12.0f, 3.0f, chatMulAlpha(0x40252525, a));
            hudRoundedRect(bx + 1.0f, by + 1.0f, buttonW - 2.0f, 10.0f, 1.0f,
                    chatMulAlpha(0x20FFFFFF, a));
            int textW = fr.a(label);
            if (textW <= buttonW - 4.0f) {
                chatText(fr, label, bx + (buttonW - textW) / 2.0f, by + 2.0f,
                        chatMulAlpha(0xFFFFFFFF, a), true);
            } else {
                chatText(fr, fitText(fr, label, (int) buttonW - 4), bx + 2.0f, by + 2.0f,
                        chatMulAlpha(0xFFFFFFFF, a), true);
            }
        }
    }

    /** Truncates to a pixel width, keeping section codes paired. */
    private static String chatTruncate(avn fr, String text, int width) {
        if (text == null || fr == null || fr.a(text) <= width) {
            return text;
        }
        StringBuilder out = new StringBuilder();
        int i = 0;
        while (i < text.length()) {
            String next;
            if (text.charAt(i) == '\u00a7' && i + 1 < text.length()) {
                next = text.substring(i, i + 2);
                i += 2;
            } else {
                next = String.valueOf(text.charAt(i));
                i++;
            }
            if (fr.a(out.toString() + next) > width) {
                break;
            }
            out.append(next);
        }
        if (out.length() > 0 && out.charAt(out.length() - 1) == '\u00a7') {
            out.setLength(out.length() - 1);
        }
        return out.toString();
    }

    /** Apollo button container origin: (2, H - (tabs ? 28 : 16) - 20). */
    private static float chatButtonBaseY(int sh) {
        return sh - (chatTabsActive ? 28 : 16) - 20.0f;
    }

    /** Per-channel lighten toward white, alpha unchanged. */
    private static int chatLighten(int argb, float amount) {
        int a = argb >>> 24;
        int r = (argb >> 16) & 0xFF;
        int g = (argb >> 8) & 0xFF;
        int b = argb & 0xFF;
        r += (int) ((255 - r) * amount);
        g += (int) ((255 - g) * amount);
        b += (int) ((255 - b) * amount);
        return (a << 24) | (chatClampInt(r, 0, 255) << 16)
                | (chatClampInt(g, 0, 255) << 8) | chatClampInt(b, 0, 255);
    }

    /** Apollo buttons: one 320x20 container, each button at its server rect. */
    private static void chatDrawButtons(avn fr, int sw, int sh, int mouseX, int mouseY) {
        float baseY = chatButtonBaseY(sh);
        int count = getChatButtonCount();
        for (int i = 0; i < count; i++) {
            String label = getChatButtonLabel(i);
            int bw = getChatButtonW(i);
            int bh = getChatButtonH(i);
            if (label == null || bw <= 0 || bh <= 0) {
                continue;
            }
            float bx = 2.0f + getChatButtonX(i);
            float by = baseY + getChatButtonY(i);
            boolean circle = isChatButtonCircle(i);
            boolean hover;
            if (circle) {
                float cx = bx + bw / 2.0f;
                float cy = by + bh / 2.0f;
                float r = Math.min(bw, bh) / 2.0f;
                float dx = mouseX - cx;
                float dy = mouseY - cy;
                hover = dx * dx + dy * dy <= r * r;
            } else {
                hover = mouseX >= bx && mouseX < bx + bw && mouseY >= by && mouseY < by + bh;
            }
            float radius = circle ? Math.min(bw, bh) / 2.0f
                    : Math.min(3.0f, Math.min(bw, bh) / 2.0f);
            hudRoundedRect(bx, by, bw, bh, radius,
                    hover ? chatLighten(0x28FFFFFF, 0.15f) : 0x28FFFFFF);
            hudRoundedOutline(bx, by, bw, bh, radius, 1.0f,
                    hover ? chatLighten(0x80252525, 0.15f) : 0x80252525);
            float scale = chatClampFloat(getChatButtonScale(i), 0.25f, 4.0f);
            int textW = fr.a(label);
            float centreX = bx + bw / 2.0f;
            float centreY = by + bh / 2.0f;
            if (scale == 1.0f) {
                chatText(fr, label, Math.round(centreX - textW / 2.0f),
                        Math.round(centreY - fr.a / 2.0f) + 1, 0xFFFFFFFF, true);
            } else {
                GL11.glPushMatrix();
                try {
                    GL11.glTranslatef(centreX, centreY, 0.0f);
                    GL11.glScalef(scale, scale, 1.0f);
                    chatText(fr, label, -textW / 2.0f, -fr.a / 2.0f + 1.0f,
                            0xFFFFFFFF, scale >= 1.0f);
                } finally {
                    GL11.glPopMatrix();
                }
            }
        }
    }

    /**
     * Tab strip click: returns the tab index, -1 for a miss, -2/-3 for the overflow arrows,
     * -4 when a player tab's close box was clicked. Left click selects; right click on a
     * player tab removes it.
     */
    public static int chatTabClick(avn fr, int mouseX, int mouseY, int sw, int sh) {
        return chatTabClick(fr, mouseX, mouseY, sw, sh, 0);
    }

    /** {@link #chatTabClick(avn, int, int, int, int)} with the mouse button (0 left, 2 right). */
    public static int chatTabClick(avn fr, int mouseX, int mouseY, int sw, int sh, int button) {
        if (fr == null || isChatBedScreen() || chatSuggestionOverlay) {
            return -1;
        }
        int rowY = chatTabRowY(sh);
        if (mouseY < rowY || mouseY >= rowY + 12) {
            return -1;
        }
        chatTabLayout(fr, sw);
        if (chatTabOverflow && button == 0) {
            if (mouseX >= chatTabArrowLeftX && mouseX < chatTabArrowLeftX + 11) {
                chatTabScrollOffset = Math.max(0, chatTabScrollOffset - 1);
                return -2;
            }
            if (mouseX >= chatTabArrowRightX && mouseX < chatTabArrowRightX + 11) {
                chatTabScrollOffset = Math.min(Math.max(0, getChatTabCount() - 1),
                        chatTabScrollOffset + 1);
                return -3;
            }
        }
        for (int i = 0; i < chatTabLayCount; i++) {
            int x = chatTabLayX[i];
            int w = chatTabLayW[i];
            if (mouseX >= x && mouseX < x + w) {
                int t = chatTabLayIndex[i];
                if (chatTabKinds[t] == CHAT_TAB_PLAYER
                        && (button == 2 || (button == 0 && mouseX >= x + w - 10))) {
                    removeChatTab(t);
                    return -4;
                }
                if (button == 0) {
                    chatSelectTab(t);
                    return t;
                }
                return -1;
            }
        }
        return -1;
    }

    /** Wheel over the tab strip: accumulates notches and scrolls the visible window. */
    public static void chatTabWheel(float delta) {
        if (!chatTabOverflow) {
            chatTabScrollOffset = 0;
            chatTabWheelAccum = 0.0f;
            return;
        }
        chatTabWheelAccum += delta;
        while (chatTabWheelAccum >= 1.0f) {
            chatTabWheelAccum -= 1.0f;
            chatTabScrollOffset++;
        }
        while (chatTabWheelAccum <= -1.0f) {
            chatTabWheelAccum += 1.0f;
            chatTabScrollOffset--;
        }
        chatTabScrollOffset = chatClampInt(chatTabScrollOffset, 0,
                Math.max(0, getChatTabCount() - 1));
    }

    /** Apollo button click, top-most first; returns the stored {@code action:value} or null. */
    public static String chatButtonClick(int mouseX, int mouseY, int sw, int sh) {
        if (!isChatOpen() || isChatBedScreen() || chatSuggestionOverlay) {
            return null;
        }
        float baseY = chatButtonBaseY(sh);
        synchronized (CHAT_LOCK) {
            for (int i = chatButtonCount - 1; i >= 0; i--) {
                if (chatButtonLabels[i] == null || chatButtonW[i] <= 0 || chatButtonH[i] <= 0) {
                    continue;
                }
                float bx = 2.0f + chatButtonX[i];
                float by = baseY + chatButtonY[i];
                boolean hit;
                if (chatButtonCircle[i]) {
                    float cx = bx + chatButtonW[i] / 2.0f;
                    float cy = by + chatButtonH[i] / 2.0f;
                    float r = Math.min(chatButtonW[i], chatButtonH[i]) / 2.0f;
                    float dx = mouseX - cx;
                    float dy = mouseY - cy;
                    hit = dx * dx + dy * dy <= r * r;
                } else {
                    hit = mouseX >= bx && mouseX <= bx + chatButtonW[i]
                            && mouseY >= by && mouseY <= by + chatButtonH[i];
                }
                if (hit) {
                    return chatButtonActions[i];
                }
            }
        }
        return null;
    }

    /**
     * Popup hit test in insertion order: close box [186,200)x[0,16), option row, then the
     * card body. Hidden cards are skipped; the hit card is left in {@link #chatPopupHitIndex}.
     */
    public static int chatPopupHit(avn fr, int mouseX, int mouseY, int sw, int sh) {
        chatPopupHitIndex = -1;
        if (fr == null || isChatBedScreen() || chatSuggestionOverlay) {
            return CHAT_POPUP_HIT_NONE;
        }
        long now = System.currentTimeMillis();
        chatPopupFrame(fr, sw, sh, now, false);
        for (int n = 0; n < chatPopupTrackedCount; n++) {
            if (chatPopupTrackedHidden[n]) {
                continue;
            }
            float x = chatPopupDrawX[n];
            float y = chatPopupDrawY[n];
            int h = chatPopupTrackedH[n];
            if (mouseX < x || mouseX >= x + CHAT_POPUP_WIDTH || mouseY < y || mouseY >= y + h) {
                continue;
            }
            chatPopupHitIndex = chatPopupTracked[n];
            if (mouseX >= x + 186.0f && mouseY < y + 16.0f) {
                return CHAT_POPUP_HIT_CLOSE;
            }
            int options = chatPopupDrawOptionCount[n];
            float buttonW = chatPopupDrawButtonW[n];
            int optionY = chatPopupDrawOptionY[n];
            if (mouseY >= optionY && mouseY < optionY + 12) {
                for (int o = 0; o < options; o++) {
                    float bx = x + 6.0f + o * (buttonW + 3.0f);
                    if (mouseX >= bx && mouseX < bx + buttonW) {
                        return o;
                    }
                }
            }
            return CHAT_POPUP_HIT_CARD;
        }
        return CHAT_POPUP_HIT_NONE;
    }

    /** Popup option click; removes the popup and returns the option label, or null. */
    public static String chatPopupClick(avn fr, int mouseX, int mouseY, int sw, int sh) {
        int hit = chatPopupHit(fr, mouseX, mouseY, sw, sh);
        int index = chatPopupHitIndex;
        if (hit >= 0) {
            String label = getChatPopupOption(index, hit);
            chatRemovePopupAt(index);
            return label;
        }
        if (hit == CHAT_POPUP_HIT_CLOSE) {
            chatRemovePopupAt(index);
        }
        return null;
    }

    /**
     * Y/N/none option keys and the X dismiss key on the oldest popup. Only with chat
     * closed and a 250 ms debounce after an action.
     */
    public static boolean chatPopupKey(int keyCode) {
        return chatPopupKeyOption(keyCode) != null;
    }

    /**
     * Same dispatch as {@link #chatPopupKey}, returning the selected option label,
     * {@code ""} for the dismiss key, or null when the key did nothing.
     */
    public static String chatPopupKeyOption(int keyCode) {
        if (keyCode <= 0 || isChatOpen() || isChatBedScreen() || chatSuggestionOverlay) {
            return null;
        }
        long now = System.currentTimeMillis();
        if (now < chatPopupKeyDebounceUntil) {
            return null;
        }
        int oldest = -1;
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < chatPopupCount; i++) {
                if (chatPopupTitles[i] != null && chatPopupEnds[i] > now) {
                    oldest = i;
                    break;
                }
            }
        }
        if (oldest < 0) {
            return null;
        }
        if (keyCode == chatPopupsDismissKeybind) {
            chatRemovePopupAt(oldest);
            chatPopupKeyDebounceUntil = now + 250L;
            return "";
        }
        for (int o = 0; o < CHAT_MAX_POPUP_OPTIONS; o++) {
            int key = o == 0 ? chatPopupsFirstKeybind
                    : (o == 1 ? chatPopupsSecondKeybind : chatPopupsThirdKeybind);
            if (key != 0 && key == keyCode && getChatPopupOption(oldest, o) != null) {
                String label = getChatPopupOption(oldest, o);
                chatRemovePopupAt(oldest);
                chatPopupKeyDebounceUntil = now + 250L;
                return label;
            }
        }
        return null;
    }

    private static void chatRemovePopupAt(int index) {
        synchronized (CHAT_LOCK) {
            chatRemovePopupAtLocked(index);
        }
    }

    /** Caller holds CHAT_LOCK (or is inside chatPopupFrame's synchronized walk). */
    private static void chatRemovePopupAtLocked(int index) {
        if (index < 0 || index >= chatPopupCount) {
            return;
        }
        for (int i = index; i < chatPopupCount - 1; i++) {
            chatPopupShift(i + 1, i);
        }
        chatPopupClearSlot(chatPopupCount - 1);
        chatPopupCount--;
    }

    // ---- Sound playback bridge -----------------------------------------------------------
    // Reflection over the 1.8.9 audio stack (bpz SoundHandler, bpf PositionedSoundRecord,
    // bpa PositionedSound, jy ResourceLocation) so a renamed or missing member degrades to
    // silence instead of breaking the helper. Every entry point catches Throwable, logs at
    // most once per 10 s and never rethrows into the game.
    //
    // Contract with ojbs-core::sound (the Rust side owns all ids and config, the agent pushes
    // them through these setters; this side only plays):
    //   setSoundVolume(int)                <- general Lunar sounds volume, 0..100
    //   setSoundVolumeFor(String, int)     <- SoundOption volume / kill slot volume, 0..100
    //   playSound(String, float, float)    <- SoundEvent::resource(), SoundOption resource id
    //   playUiButton()                    <- SoundEvent::UiButton with the 50 ms debounce
    //   playKillSound()                   <- the KillSoundType slot the Rust tracker picked
    //   playNotification(String)          <- SoundEvent::Notification / friend message
    //   playTrack(String) / stopTrack()    <- Playlist::current() / next()
    // File-backed options (file:/custom: mp3/wav/ogg) need a streaming source and a codec the
    // vanilla helper does not carry; ojbs-core validates them and the agent passes the
    // resolved resource id here. Calls from any thread are safe: off-thread requests are
    // queued (bounded) and drained by onFrame on the render thread.

    /** Highest accepted volume value. */
    public static final int SOUND_VOLUME_MAX = 100;
    /** Most per-sound volume overrides kept. */
    public static final int MAX_SOUND_SETTINGS = 64;
    /** Button sounds closer together than this are dropped (Lunar's debounce). */
    public static final long UI_SOUND_DEBOUNCE_MILLIS = 50L;

    private static final int MAX_SOUND_ID_LENGTH = 128;
    private static final int SOUND_QUEUE_CAPACITY = 16;
    private static final int SOUND_ACTION_PLAY = 0;
    private static final int SOUND_ACTION_PLAY_TRACK = 1;
    private static final int SOUND_ACTION_STOP_TRACK = 2;
    private static final long SOUND_ERROR_LOG_MILLIS = 10000L;
    private static final Object SOUND_LOCK = new Object();

    private static final String[] soundSettingIds = new String[MAX_SOUND_SETTINGS];
    private static final int[] soundSettingVolumes = new int[MAX_SOUND_SETTINGS];
    private static int soundSettingCount;

    private static final String[] soundQueueIds = new String[SOUND_QUEUE_CAPACITY];
    private static final float[] soundQueueVolumes = new float[SOUND_QUEUE_CAPACITY];
    private static final float[] soundQueuePitches = new float[SOUND_QUEUE_CAPACITY];
    private static final int[] soundQueueActions = new int[SOUND_QUEUE_CAPACITY];
    private static int soundQueueCount;

    private static volatile int soundVolume = SOUND_VOLUME_MAX;
    private static volatile String killSoundId = "minecraft:random.orb";
    private static volatile int killSoundVolume = SOUND_VOLUME_MAX;
    private static volatile String notificationSoundId = "minecraft:random.orb";
    private static volatile int notificationSoundVolume = SOUND_VOLUME_MAX;

    // Reflection handles, resolved once on first use.
    private static Object soundHandler;
    private static java.lang.reflect.Method soundPlayMethod;
    private static java.lang.reflect.Method soundStopMethod;
    private static java.lang.reflect.Method soundIsPlayingMethod;
    private static java.lang.reflect.Method soundCreateMethod;
    private static java.lang.reflect.Constructor<?> soundLocationConstructor;
    private static java.lang.reflect.Field soundVolumeField;
    private static java.lang.reflect.Field soundPitchField;
    private static boolean soundResolveAttempted;
    private static long lastSoundErrorMillis;

    private static Object currentTrack;
    private static volatile String currentTrackId = "";
    private static long lastUiSoundMillis;

    /** General volume multiplier for every helper sound, 0..100. */
    public static void setSoundVolume(int volume) {
        soundVolume = clampVolume(volume);
    }

    public static int getSoundVolume() {
        return soundVolume;
    }

    /**
     * Per-sound volume override, 0..100, keyed by resource id. At most
     * {@link #MAX_SOUND_SETTINGS} ids are kept; adding past the cap drops the oldest.
     * Unknown ids keep the default {@link #SOUND_VOLUME_MAX}.
     */
    public static void setSoundVolumeFor(String id, int volume) {
        String clean = cleanSoundId(id);
        if (clean == null) {
            return;
        }
        int value = clampVolume(volume);
        synchronized (SOUND_LOCK) {
            for (int i = 0; i < soundSettingCount; i++) {
                if (clean.equals(soundSettingIds[i])) {
                    soundSettingVolumes[i] = value;
                    return;
                }
            }
            if (soundSettingCount >= MAX_SOUND_SETTINGS) {
                for (int i = 0; i < MAX_SOUND_SETTINGS - 1; i++) {
                    soundSettingIds[i] = soundSettingIds[i + 1];
                    soundSettingVolumes[i] = soundSettingVolumes[i + 1];
                }
                soundSettingCount = MAX_SOUND_SETTINGS - 1;
            }
            soundSettingIds[soundSettingCount] = clean;
            soundSettingVolumes[soundSettingCount] = value;
            soundSettingCount++;
        }
    }

    public static int getSoundVolumeFor(String id) {
        String clean = cleanSoundId(id);
        return clean == null ? SOUND_VOLUME_MAX : soundVolumeFor(clean);
    }

    /**
     * Plays one registered sound by resource id. Volume is multiplied by the general
     * volume and the per-sound override, then clamped by the game; pitch is clamped to
     * the vanilla 0.5..2.0 range. Never throws.
     */
    public static void playSound(String id, float volume, float pitch) {
        try {
            String clean = cleanSoundId(id);
            if (clean == null) {
                return;
            }
            if (isSoundThread()) {
                soundPlayNow(clean, volume, pitch);
            } else {
                enqueueSound(SOUND_ACTION_PLAY, clean, volume, pitch);
            }
        } catch (Throwable t) {
            logSoundError("playSound", t);
        }
    }

    /** Button click sound, debounced to one per {@link #UI_SOUND_DEBOUNCE_MILLIS}. */
    public static void playUiButton() {
        try {
            long now = System.currentTimeMillis();
            synchronized (SOUND_LOCK) {
                if (now >= lastUiSoundMillis && now - lastUiSoundMillis < UI_SOUND_DEBOUNCE_MILLIS) {
                    return;
                }
                lastUiSoundMillis = now;
            }
            playSound("minecraft:ui.button.click", 0.5f, 1.0f);
        } catch (Throwable t) {
            logSoundError("playUiButton", t);
        }
    }

    /** Plays the configured kill sound at its slot volume. Never throws. */
    public static void playKillSound() {
        try {
            playSound(killSoundId, killSoundVolume / 100.0f, 1.0f);
        } catch (Throwable t) {
            logSoundError("playKillSound", t);
        }
    }

    /**
     * Plays a notification sound. A blank or null id falls back to the configured
     * notification sound. Never throws.
     */
    public static void playNotification(String id) {
        try {
            String clean = cleanSoundId(id);
            if (clean == null) {
                clean = notificationSoundId;
            }
            playSound(clean, notificationSoundVolume / 100.0f, 1.0f);
        } catch (Throwable t) {
            logSoundError("playNotification", t);
        }
    }

    /**
     * Plays a track (music/stream source) and remembers it so {@link #stopTrack()}
     * can stop it. A new track replaces the previous one. Never throws.
     */
    public static void playTrack(String id) {
        try {
            String clean = cleanSoundId(id);
            if (clean == null) {
                return;
            }
            if (isSoundThread()) {
                playTrackNow(clean);
            } else {
                enqueueSound(SOUND_ACTION_PLAY_TRACK, clean, 1.0f, 1.0f);
            }
        } catch (Throwable t) {
            logSoundError("playTrack", t);
        }
    }

    /** Stops the track started by {@link #playTrack(String)}. Never throws. */
    public static void stopTrack() {
        try {
            if (isSoundThread()) {
                stopTrackNow();
            } else {
                enqueueSound(SOUND_ACTION_STOP_TRACK, "", 0.0f, 1.0f);
            }
        } catch (Throwable t) {
            logSoundError("stopTrack", t);
        }
    }

    public static String getCurrentTrackId() {
        return currentTrackId;
    }

    /** True while the last track is still reported as playing by the sound handler. */
    public static boolean isTrackPlaying() {
        try {
            Object track = currentTrack;
            if (track == null || !soundResolve() || soundIsPlayingMethod == null) {
                return false;
            }
            return Boolean.TRUE.equals(soundIsPlayingMethod.invoke(soundHandler, track));
        } catch (Throwable t) {
            logSoundError("isTrackPlaying", t);
            return false;
        }
    }

    /** Sets the id and volume used by {@link #playKillSound()}. Never throws. */
    public static void setKillSound(String id, int volume) {
        String clean = cleanSoundId(id);
        if (clean != null) {
            killSoundId = clean;
        }
        killSoundVolume = clampVolume(volume);
    }

    public static String getKillSoundId() {
        return killSoundId;
    }

    /** Sets the id and volume used by {@link #playNotification(String)}. Never throws. */
    public static void setNotificationSound(String id, int volume) {
        String clean = cleanSoundId(id);
        if (clean != null) {
            notificationSoundId = clean;
        }
        notificationSoundVolume = clampVolume(volume);
    }

    /** True once the SoundHandler bridge resolved against the running game. */
    public static boolean isSoundAvailable() {
        try {
            return soundResolve();
        } catch (Throwable t) {
            return false;
        }
    }

    /** One-line summary of the sound bridge state; always safe to call. */
    public static String getSoundDebugLine() {
        int queued;
        boolean available;
        synchronized (SOUND_LOCK) {
            queued = soundQueueCount;
            available = soundHandler != null;
        }
        String track = currentTrackId;
        return "sound vol=" + soundVolume
                + " track=" + (track.isEmpty() ? "-" : track)
                + " kill=" + killSoundId
                + " avail=" + available
                + " queued=" + queued;
    }

    /** Drains queued sound requests. Runs on the render thread from onFrame. */
    private static void soundDrainQueue() {
        int budget = SOUND_QUEUE_CAPACITY;
        while (budget-- > 0) {
            int action;
            String id;
            float volume;
            float pitch;
            synchronized (SOUND_LOCK) {
                if (soundQueueCount == 0) {
                    return;
                }
                action = soundQueueActions[0];
                id = soundQueueIds[0];
                volume = soundQueueVolumes[0];
                pitch = soundQueuePitches[0];
                soundQueueDropOldestLocked();
            }
            if (action == SOUND_ACTION_PLAY_TRACK) {
                playTrackNow(id);
            } else if (action == SOUND_ACTION_STOP_TRACK) {
                stopTrackNow();
            } else {
                soundPlayNow(id, volume, pitch);
            }
        }
    }

    private static void enqueueSound(int action, String id, float volume, float pitch) {
        synchronized (SOUND_LOCK) {
            if (soundQueueCount >= SOUND_QUEUE_CAPACITY) {
                soundQueueDropOldestLocked();
            }
            int slot = soundQueueCount++;
            soundQueueActions[slot] = action;
            soundQueueIds[slot] = id;
            soundQueueVolumes[slot] = volume;
            soundQueuePitches[slot] = pitch;
        }
    }

    private static void soundQueueDropOldestLocked() {
        for (int i = 0; i < soundQueueCount - 1; i++) {
            soundQueueActions[i] = soundQueueActions[i + 1];
            soundQueueIds[i] = soundQueueIds[i + 1];
            soundQueueVolumes[i] = soundQueueVolumes[i + 1];
            soundQueuePitches[i] = soundQueuePitches[i + 1];
        }
        int last = soundQueueCount - 1;
        soundQueueActions[last] = SOUND_ACTION_PLAY;
        soundQueueIds[last] = null;
        soundQueueVolumes[last] = 0.0f;
        soundQueuePitches[last] = 0.0f;
        soundQueueCount = last;
    }

    /** True when the caller is the Minecraft client thread. */
    private static boolean isSoundThread() {
        try {
            ave mc = ave.A();
            return mc != null && mc.aJ();
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * Resolves the SoundHandler bridge once: Minecraft's SoundHandler, its play/stop/
     * is-playing methods taking an ISound, the PositionedSoundRecord factory, the
     * ResourceLocation constructor and the positioned-sound volume/pitch fields. All or
     * nothing: a partial resolve leaves the bridge unavailable rather than half wired.
     */
    private static boolean soundResolve() {
        synchronized (SOUND_LOCK) {
            if (soundResolveAttempted) {
                return soundHandler != null && soundPlayMethod != null;
            }
            soundResolveAttempted = true;
            try {
                ave mc = ave.A();
                if (mc == null) {
                    soundResolveAttempted = false;
                    return false;
                }
                Object handler = mc.getClass().getMethod("W").invoke(mc);
                if (handler == null) {
                    soundResolveAttempted = false;
                    return false;
                }
                java.lang.reflect.Method play = null;
                java.lang.reflect.Method stop = null;
                java.lang.reflect.Method playing = null;
                Class<?> isound = Class.forName("bpj");
                java.lang.reflect.Method[] methods = handler.getClass().getMethods();
                for (int i = 0; i < methods.length; i++) {
                    java.lang.reflect.Method method = methods[i];
                    Class<?>[] params = method.getParameterTypes();
                    if (params.length != 1 || !params[0].equals(isound)) {
                        continue;
                    }
                    if ("a".equals(method.getName()) && method.getReturnType() == void.class) {
                        play = method;
                    } else if ("b".equals(method.getName())
                            && method.getReturnType() == void.class) {
                        stop = method;
                    } else if ("c".equals(method.getName())
                            && method.getReturnType() == boolean.class) {
                        playing = method;
                    }
                }
                Class<?> locationClass = Class.forName("jy");
                java.lang.reflect.Constructor<?> locationConstructor =
                        locationClass.getConstructor(String.class, String.class);
                Class<?> recordClass = Class.forName("bpf");
                java.lang.reflect.Method create = recordClass.getMethod("a", locationClass);
                Class<?> positionedClass = Class.forName("bpa");
                java.lang.reflect.Field volumeField = positionedClass.getDeclaredField("b");
                volumeField.setAccessible(true);
                java.lang.reflect.Field pitchField = positionedClass.getDeclaredField("c");
                pitchField.setAccessible(true);
                soundHandler = handler;
                soundPlayMethod = play;
                soundStopMethod = stop;
                soundIsPlayingMethod = playing;
                soundCreateMethod = create;
                soundLocationConstructor = locationConstructor;
                soundVolumeField = volumeField;
                soundPitchField = pitchField;
                return soundPlayMethod != null;
            } catch (Throwable t) {
                soundHandler = null;
                logSoundError("resolve", t);
                return false;
            }
        }
    }

    /** Creates and plays one sound; returns the ISound for later stop, or null. */
    private static Object soundPlayNow(String id, float volume, float pitch) {
        if (!soundResolve()) {
            return null;
        }
        try {
            String domain = "minecraft";
            String path = id;
            int colon = id.indexOf(':');
            if (colon > 0) {
                domain = id.substring(0, colon);
                path = id.substring(colon + 1);
            }
            if (path.isEmpty()) {
                return null;
            }
            Object location = soundLocationConstructor.newInstance(domain, path);
            Object sound = soundCreateMethod.invoke(null, location);
            if (sound == null) {
                return null;
            }
            float master = soundVolume / 100.0f;
            float perSound = soundVolumeFor(id) / 100.0f;
            if (soundVolumeField != null) {
                soundVolumeField.setFloat(sound, clamp01(volume) * master * perSound);
            }
            if (soundPitchField != null) {
                soundPitchField.setFloat(sound, clampPitch(pitch));
            }
            soundPlayMethod.invoke(soundHandler, sound);
            return sound;
        } catch (Throwable t) {
            logSoundError("play", t);
            return null;
        }
    }

    private static void playTrackNow(String id) {
        stopTrackNow();
        Object sound = soundPlayNow(id, 1.0f, 1.0f);
        if (sound != null) {
            currentTrack = sound;
            currentTrackId = id;
        }
    }

    private static void stopTrackNow() {
        Object track = currentTrack;
        currentTrack = null;
        currentTrackId = "";
        if (track == null || !soundResolve() || soundStopMethod == null) {
            return;
        }
        try {
            soundStopMethod.invoke(soundHandler, track);
        } catch (Throwable t) {
            logSoundError("stopTrack", t);
        }
    }

    private static int soundVolumeFor(String id) {
        synchronized (SOUND_LOCK) {
            for (int i = 0; i < soundSettingCount; i++) {
                if (id.equals(soundSettingIds[i])) {
                    return soundSettingVolumes[i];
                }
            }
        }
        return SOUND_VOLUME_MAX;
    }

    private static String cleanSoundId(String id) {
        if (id == null) {
            return null;
        }
        String clean = id.trim();
        if (clean.isEmpty() || clean.length() > MAX_SOUND_ID_LENGTH) {
            return null;
        }
        for (int i = 0; i < clean.length(); i++) {
            char c = clean.charAt(i);
            if (c <= ' ' || c == 0x7f) {
                return null;
            }
        }
        return clean;
    }

    private static int clampVolume(int volume) {
        if (volume < 0) {
            return 0;
        }
        return volume > SOUND_VOLUME_MAX ? SOUND_VOLUME_MAX : volume;
    }

    private static float clamp01(float value) {
        if (!(value >= 0.0f)) {
            return 0.0f;
        }
        return value > 1.0f ? 1.0f : value;
    }

    private static float clampPitch(float value) {
        if (!(value >= 0.5f)) {
            return 0.5f;
        }
        return value > 2.0f ? 2.0f : value;
    }

    private static void logSoundError(String where, Throwable t) {
        long now = System.currentTimeMillis();
        if (now >= lastSoundErrorMillis && now - lastSoundErrorMillis < SOUND_ERROR_LOG_MILLIS) {
            return;
        }
        lastSoundErrorMillis = now;
        System.err.println("[ojbs] sound " + where + " failed: " + t);
    }

    // ---- Client command registry (research/120) -------------------------------------------
    // Port of Lunar's ClientCommand framework (research/120 §1-2): fixed '/' prefix,
    // case-sensitive literal match, whitespace-only tokens, no quote handling, terminal
    // greedy argument. Everything is parallel arrays - the helper ships a fixed class list,
    // so no per-command object and no inner class exists.
    //
    // Entry points:
    //   executeClientCommand(String)    agent/JNI: run one line, echo feedback, return it
    //   getCommandCompletions(String)   agent/JNI: tab values for the text before the cursor
    //   pollChatOutgoing()              the next server-bound line (command queue first)
    //   pollPendingAction()             what a stubbed handler queued for the agent
    //
    // Handlers return their feedback string; a handler with multi-line output echoes it
    // itself and returns null. Extra arguments after the declared spec fail the parse,
    // exactly like Brigadier.

    /** Client command prefix: fixed '/', like Lunar (research/120 §1.1). */
    public static final char COMMAND_PREFIX = '/';
    /** Maximum whitespace-separated tokens read from one command line. */
    public static final int COMMAND_MAX_ARGS = 16;
    /** Maximum characters kept from one argument. */
    public static final int COMMAND_MAX_ARG_CHARS = 256;
    /** Maximum characters kept from one pending action. */
    public static final int COMMAND_MAX_PENDING = 160;
    /** Pending agent actions kept before the oldest is dropped. */
    public static final int COMMAND_MAX_PENDING_ACTIONS = 16;
    /** Server-bound command lines kept before the agent polls them. */
    public static final int COMMAND_MAX_OUTGOING = 8;
    /** Player names kept by the chat-waypoint blacklist (Lunar's resets on restart). */
    public static final int COMMAND_MAX_BLACKLIST = 64;
    /** Warp names kept for /warp completion. */
    public static final int COMMAND_MAX_WARPS = 128;
    /** Item ids kept for /lcitem completion. */
    public static final int COMMAND_MAX_ITEMS = 128;
    /** Tier lines kept per provider. */
    public static final int COMMAND_MAX_TIER_LINES = 16;
    /** Players with pushed tier data. */
    public static final int COMMAND_MAX_TIER_PLAYERS = 8;
    /** Longest duration accepted by the duration parser: one year. */
    public static final long COMMAND_MAX_DURATION_MILLIS = 365L * 24L * 60L * 60L * 1000L;
    /** Completion values returned at most. */
    public static final int COMMAND_MAX_COMPLETIONS = 64;

    private static final Object COMMAND_LOCK = new Object();

    // Argument kinds, Lunar's parser set (research/120 §1.2).
    private static final int ARG_STRING = 0;
    private static final int ARG_GREEDY = 1;
    private static final int ARG_INT = 2;
    private static final int ARG_DOUBLE = 3;
    private static final int ARG_DURATION = 4;
    private static final int ARG_PLAYER = 5;
    private static final int ARG_ENUM = 6;

    // Registry indices; the order is the order COMMAND_NAMES declares.
    private static final int CMD_SENDCOORDS = 0;
    private static final int CMD_WARP = 1;
    private static final int CMD_LCDWP = 2;
    private static final int CMD_CHATWAYPOINTBLACKLIST = 3;
    private static final int CMD_LCITEM = 4;
    private static final int CMD_PV = 5;
    private static final int CMD_LCPV = 6;
    private static final int CMD_LCTIERS = 7;
    private static final int CMD_ROUTE = 8;
    private static final int CMD_TESTCMD = 9;
    private static final int CMD_LOCRAW = 10;
    private static final int CMD_TOGGLE = 11;
    private static final int CMD_WAYPOINT = 12;
    private static final int CMD_HUD = 13;
    private static final int CMD_HELP = 14;
    private static final int CMD_CONFIG = 15;

    /** Registered command names, matched case-sensitively against the first token. */
    private static final String[] COMMAND_NAMES = {
        "sendcoords", "warp", "lcdwp", "chatwaypointblacklist", "lcitem", "pv", "lcpv",
        "lctiers", "route", "testcmd", "locraw", "toggle", "waypoint", "hud", "help", "config"
    };
    /**
     * Alias lists, one row per command. Lunar's framework has no alias mechanism (the only
     * same-action pair is pv/lcpv, selected by a setting), so every row is empty; the table
     * exists so an alias can be added without touching the dispatch.
     */
    private static final String[][] COMMAND_ALIASES = new String[COMMAND_NAMES.length][];
    /**
     * Argument spec, one token per argument: {@code req:} or {@code opt:} + kind
     * ({@code string|greedy|int|double|duration|player|enum}) + optional {@code :values}
     * for enums. A missing spec means the command takes no arguments.
     */
    private static final String[] COMMAND_ARGS = {
        "opt:enum:all,party,guild,officer,coop", // sendcoords
        "opt:greedy",                            // warp
        "opt:enum:deleteall",                    // lcdwp
        "req:string",                            // chatwaypointblacklist (usage on a bad name)
        "opt:greedy",                            // lcitem
        "req:player",                            // pv
        "req:player",                            // lcpv
        "opt:player",                            // lctiers
        "opt:greedy",                            // route
        "req:enum:word,greedy,username,int,double,time opt:greedy", // testcmd
        "",                                      // locraw
        "req:string opt:enum:on,off",             // toggle
        "req:enum:add,remove,list opt:greedy",    // waypoint
        "opt:string",                            // hud
        "",                                      // help
        "opt:greedy"                             // config
    };

    /** Route subcommands, the static map from ndyozxjoysoalj (research/120 §2.1). */
    private static final String[] ROUTE_SUBCOMMANDS = {
        "help", "save", "start", "clone", "cancel", "reset", "info", "show", "delete",
        "select", "deselect", "section", "list", "meta", "sectionmeta", "whitelist", "blacklist"
    };
    /** Route subcommands that are nested groups needing a child. */
    private static final String[] ROUTE_GROUPS = {"meta", "sectionmeta", "whitelist", "blacklist"};
    /** One-line usage per route subcommand, same order as ROUTE_SUBCOMMANDS. */
    private static final String[] ROUTE_USAGE = {
        "help", "save <name>", "start [section]", "clone <name> <new>", "cancel",
        "reset", "info", "show [name]", "delete <name>", "select <name>", "deselect",
        "section <name>", "list", "meta <get|set|hide>", "sectionmeta <get|set|hide>",
        "whitelist <add|remove|list>", "blacklist <add|remove|list>"
    };

    /** sendcoords mode -> channel prefix, same order as the enum (research/120 §2.1). */
    private static final String[] SENDCOORDS_MODES = {"all", "party", "guild", "officer", "coop"};
    private static final String[] SENDCOORDS_CHANNELS = {"/ac ", "/pc ", "/gc ", "/oc ", "/cc "};

    // Parsed line: token[0] is the command, commandArgValues holds the spec arguments.
    private static final String[] commandTokens = new String[COMMAND_MAX_ARGS];
    private static final String[] commandArgValues = new String[COMMAND_MAX_ARGS];
    private static int commandArgCount;

    /** Feedback of the last dispatch; null when the handler produced none. */
    private static String commandFeedback;

    // Server-bound lines (bounded ring, drained by pollChatOutgoing).
    private static final String[] commandOutgoingLines = new String[COMMAND_MAX_OUTGOING];
    private static int commandOutgoingHead;
    private static int commandOutgoingCount;

    // Stubbed-handler actions for the agent (bounded ring, drained by pollPendingAction).
    private static final String[] commandPendingActions =
            new String[COMMAND_MAX_PENDING_ACTIONS];
    private static int commandPendingHead;
    private static int commandPendingCount;

    // Stores a handler reads. Every one is bounded; setters are safe from any thread.
    private static final String[] commandBlacklist = new String[COMMAND_MAX_BLACKLIST];
    private static int commandBlacklistCount;
    private static final String[] commandWarps = new String[COMMAND_MAX_WARPS];
    private static int commandWarpCount;
    private static final String[] commandItems = new String[COMMAND_MAX_ITEMS];
    private static int commandItemCount;
    private static volatile String lastLocRaw = "";

    // Tier data pushed by the agent; a name without data prints the documented format
    // with placeholders. Oldest slot is reused when full.
    private static final String[] tierPlayerNames = new String[COMMAND_MAX_TIER_PLAYERS];
    private static final String[] tierProviders = new String[COMMAND_MAX_TIER_PLAYERS];
    private static final String[] tierOverallLines = new String[COMMAND_MAX_TIER_PLAYERS];
    private static final String[][] tierModeLines =
            new String[COMMAND_MAX_TIER_PLAYERS][COMMAND_MAX_TIER_LINES];
    private static final int[] tierModeCounts = new int[COMMAND_MAX_TIER_PLAYERS];
    private static int tierPlayerCount;

    // Completion scratch, one bounded pass at a time (TAB only, never per frame).
    private static final String[] commandCompletion = new String[COMMAND_MAX_COMPLETIONS];
    private static int commandCompletionCount;

    // ---- Client command registry: entry points -------------------------------------------

    /**
     * Agent/JNI entry: runs one client command line, echoes its feedback into chat and
     * returns it. Returns null when the line is not a client command (no '/' prefix or an
     * unregistered name), so the caller can send it to the server unchanged. Never throws.
     */
    public static String executeClientCommand(String line) {
        try {
            if (!commandDispatch(line)) {
                return null;
            }
            String feedback = commandFeedback;
            if (feedback != null && !feedback.isEmpty()) {
                addChatMessage(feedback);
            }
            return feedback;
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * Tab values for the text before the cursor (agent/JNI and the helper's own TAB path).
     * Bounded to {@link #COMMAND_MAX_COMPLETIONS}; never null, never throws.
     */
    public static String[] getCommandCompletions(String beforeCursor) {
        try {
            return commandCompletions(beforeCursor);
        } catch (Throwable t) {
            return new String[0];
        }
    }

    /** Next pending action queued for the agent, or null. Oldest first. */
    public static String pollPendingAction() {
        synchronized (COMMAND_LOCK) {
            if (commandPendingCount <= 0) {
                return null;
            }
            String out = commandPendingActions[commandPendingHead];
            commandPendingActions[commandPendingHead] = null;
            commandPendingHead = (commandPendingHead + 1) % COMMAND_MAX_PENDING_ACTIONS;
            commandPendingCount--;
            return out;
        }
    }

    /** True when {@code name} is blacklisted from creating temporary chat waypoints. */
    public static boolean isChatWaypointBlacklisted(String name) {
        if (name == null) {
            return false;
        }
        synchronized (COMMAND_LOCK) {
            for (int i = 0; i < commandBlacklistCount; i++) {
                if (name.equalsIgnoreCase(commandBlacklist[i])) {
                    return true;
                }
            }
        }
        return false;
    }

    public static int getChatWaypointBlacklistCount() {
        synchronized (COMMAND_LOCK) {
            return commandBlacklistCount;
        }
    }

    /** Server warp list for /warp completion; null or blank entries are dropped. */
    public static void setWarpList(String[] warps) {
        synchronized (COMMAND_LOCK) {
            commandWarpCount = 0;
            if (warps == null) {
                return;
            }
            for (int i = 0; i < warps.length && commandWarpCount < COMMAND_MAX_WARPS; i++) {
                String warp = commandCleanToken(warps[i], 32);
                if (warp != null) {
                    commandWarps[commandWarpCount++] = warp;
                }
            }
        }
    }

    /** SkyBlock item ids for /lcitem completion. */
    public static void setItemList(String[] items) {
        synchronized (COMMAND_LOCK) {
            commandItemCount = 0;
            if (items == null) {
                return;
            }
            for (int i = 0; i < items.length && commandItemCount < COMMAND_MAX_ITEMS; i++) {
                String item = commandCleanToken(items[i], 48);
                if (item != null) {
                    commandItems[commandItemCount++] = item;
                }
            }
        }
    }

    /**
     * Tier data for /lctiers: provider name, the "Overall: ..." line and per-mode lines.
     * Replaces the row for an existing player, appends otherwise, reuses the oldest slot
     * when full. Null lines are dropped.
     */
    public static void pushTierData(String player, String provider, String overall,
            String[] modes) {
        String name = commandCleanToken(player, 16);
        if (name == null) {
            return;
        }
        synchronized (COMMAND_LOCK) {
            int slot = -1;
            for (int i = 0; i < tierPlayerCount; i++) {
                if (name.equalsIgnoreCase(tierPlayerNames[i])) {
                    slot = i;
                    break;
                }
            }
            if (slot < 0) {
                if (tierPlayerCount < COMMAND_MAX_TIER_PLAYERS) {
                    slot = tierPlayerCount++;
                } else {
                    slot = 0; // bounded: the oldest row is the one at 0 after the shift below
                    for (int i = 0; i < COMMAND_MAX_TIER_PLAYERS - 1; i++) {
                        tierPlayerNames[i] = tierPlayerNames[i + 1];
                        tierProviders[i] = tierProviders[i + 1];
                        tierOverallLines[i] = tierOverallLines[i + 1];
                        tierModeLines[i] = tierModeLines[i + 1];
                        tierModeCounts[i] = tierModeCounts[i + 1];
                    }
                    slot = COMMAND_MAX_TIER_PLAYERS - 1;
                }
            }
            tierPlayerNames[slot] = name;
            tierProviders[slot] = commandCleanToken(provider, 48);
            tierOverallLines[slot] = overall == null ? null : truncate(overall.trim(), 96);
            String[] lines = new String[COMMAND_MAX_TIER_LINES];
            int n = 0;
            if (modes != null) {
                for (int i = 0; i < modes.length && n < COMMAND_MAX_TIER_LINES; i++) {
                    if (modes[i] != null && !modes[i].trim().isEmpty()) {
                        lines[n++] = truncate(modes[i].trim(), 96);
                    }
                }
            }
            tierModeLines[slot] = lines;
            tierModeCounts[slot] = n;
        }
    }

    /**
     * Stores the parsed /locraw reply. Lunar gets a JSON object from the server; the four
     * fields it shows are extracted with a bounded scan, anything else is ignored.
     */
    public static void setLocRawReply(String reply) {
        if (reply == null || reply.trim().isEmpty()) {
            lastLocRaw = "";
            return;
        }
        String json = truncate(reply.replace('\r', ' ').replace('\n', ' '), 512);
        StringBuilder sb = new StringBuilder();
        commandAppendJsonField(sb, json, "server");
        commandAppendJsonField(sb, json, "gametype");
        commandAppendJsonField(sb, json, "mode");
        commandAppendJsonField(sb, json, "map");
        lastLocRaw = truncate(sb.length() == 0 ? json : sb.toString(), COMMAND_MAX_PENDING);
    }

    public static String getLocRaw() {
        return lastLocRaw;
    }

    // ---- Client command registry: dispatch -----------------------------------------------

    /** Tokenises, matches and runs one line; false when it is not a client command. */
    private static boolean commandDispatch(String line) {
        commandFeedback = null;
        if (line == null || line.isEmpty() || line.charAt(0) != COMMAND_PREFIX) {
            return false;
        }
        int count = commandTokenize(line, commandTokens);
        if (count == 0 || commandTokens[0].length() < 2) {
            return false;
        }
        // Exactly one leading '/' is stripped before the literal match (CommandParser).
        int cmd = commandFind(commandTokens[0].substring(1));
        if (cmd < 0) {
            return false;
        }
        if (!commandParse(cmd, count)) {
            commandFeedback = "Failed to execute command: " + truncate(line, 120);
            return true;
        }
        try {
            commandFeedback = commandRun(cmd);
        } catch (Throwable t) {
            commandFeedback = "Failed to execute command: " + truncate(line, 120);
        }
        return true;
    }

    /** Registry index for an exact (case-sensitive) command name or alias; -1 unknown. */
    private static int commandFind(String name) {
        if (name == null) {
            return -1;
        }
        for (int i = 0; i < COMMAND_NAMES.length; i++) {
            if (name.equals(COMMAND_NAMES[i])) {
                return i;
            }
        }
        for (int i = 0; i < COMMAND_ALIASES.length; i++) {
            String[] aliases = COMMAND_ALIASES[i];
            if (aliases == null) {
                continue;
            }
            for (int a = 0; a < aliases.length; a++) {
                if (name.equals(aliases[a])) {
                    return i;
                }
            }
        }
        return -1;
    }

    /** Whitespace split, no quoting; at most {@code out.length} tokens, each capped. */
    private static int commandTokenize(String line, String[] out) {
        int count = 0;
        int i = 0;
        int n = line.length();
        while (i < n && count < out.length) {
            while (i < n && (line.charAt(i) == ' ' || line.charAt(i) == '\t')) {
                i++;
            }
            if (i >= n) {
                break;
            }
            int start = i;
            while (i < n && line.charAt(i) != ' ' && line.charAt(i) != '\t') {
                i++;
            }
            out[count++] = truncate(line.substring(start, i), COMMAND_MAX_ARG_CHARS);
        }
        return count;
    }

    /** Validates and stores the arguments of one command; false on a parse failure. */
    private static boolean commandParse(int cmd, int tokenCount) {
        commandArgCount = 0;
        String spec = COMMAND_ARGS[cmd];
        int t = 1;
        if (spec.isEmpty()) {
            return tokenCount <= 1;
        }
        String[] specs = spec.split(" ");
        for (int a = 0; a < specs.length && a < COMMAND_MAX_ARGS; a++) {
            String argSpec = specs[a];
            boolean required = argSpec.startsWith("req:");
            String body = argSpec.substring(4);
            int colon = body.indexOf(':');
            String kindName = colon < 0 ? body : body.substring(0, colon);
            String values = colon < 0 ? null : body.substring(colon + 1);
            int kind = commandKindFromName(kindName);
            if (kind < 0) {
                return false;
            }
            if (t >= tokenCount) {
                if (required) {
                    return false;
                }
                break;
            }
            if (kind == ARG_GREEDY) {
                StringBuilder sb = new StringBuilder();
                while (t < tokenCount) {
                    if (sb.length() > 0) {
                        sb.append(' ');
                    }
                    sb.append(commandTokens[t++]);
                }
                commandArgValues[a] = truncate(sb.toString(), COMMAND_MAX_ARG_CHARS);
            } else {
                String token = commandTokens[t++];
                if (kind == ARG_INT && !commandIsInt(token)) {
                    return false;
                }
                if (kind == ARG_DOUBLE && !commandIsDouble(token)) {
                    return false;
                }
                if (kind == ARG_DURATION && commandParseDuration(token) < 0) {
                    return false;
                }
                if (kind == ARG_PLAYER && !commandIsPlayer(token)) {
                    return false;
                }
                if (kind == ARG_ENUM && !commandInList(values, token)) {
                    return false;
                }
                commandArgValues[a] = token;
            }
            commandArgCount = a + 1;
        }
        return t >= tokenCount;
    }

    private static int commandKindFromName(String name) {
        if ("string".equals(name)) {
            return ARG_STRING;
        }
        if ("greedy".equals(name)) {
            return ARG_GREEDY;
        }
        if ("int".equals(name) || "integer".equals(name)) {
            return ARG_INT;
        }
        if ("double".equals(name)) {
            return ARG_DOUBLE;
        }
        if ("duration".equals(name) || "time".equals(name)) {
            return ARG_DURATION;
        }
        if ("player".equals(name)) {
            return ARG_PLAYER;
        }
        if ("enum".equals(name)) {
            return ARG_ENUM;
        }
        return -1;
    }

    /** Argument {@code index} of the parsed line, or null. */
    private static String commandArg(int index) {
        return index >= 0 && index < commandArgCount ? commandArgValues[index] : null;
    }

    /** Runs one parsed command. Returns its feedback, or null when it has none. */
    private static String commandRun(int cmd) {
        switch (cmd) {
            case CMD_SENDCOORDS: return commandSendCoords();
            case CMD_WARP: return commandWarp();
            case CMD_LCDWP: return commandLcdwp();
            case CMD_CHATWAYPOINTBLACKLIST: return commandChatWaypointBlacklist();
            case CMD_LCITEM: return commandLcItem();
            case CMD_PV:
            case CMD_LCPV: return commandProfileViewer();
            case CMD_LCTIERS: return commandLcTiers();
            case CMD_ROUTE: return commandRoute();
            case CMD_TESTCMD: return commandTestCmd();
            case CMD_LOCRAW: return commandLocRaw();
            case CMD_TOGGLE: return commandToggle();
            case CMD_WAYPOINT: return commandWaypoint();
            case CMD_HUD: return commandHud();
            case CMD_HELP: return commandHelp();
            case CMD_CONFIG: return commandConfig();
            default: return null;
        }
    }

    // ---- Client command registry: server-bound output and pending actions ----------------

    private static void commandQueueOutgoing(String line) {
        if (line == null || line.isEmpty()) {
            return;
        }
        synchronized (COMMAND_LOCK) {
            if (commandOutgoingCount >= COMMAND_MAX_OUTGOING) {
                commandOutgoingHead = (commandOutgoingHead + 1) % COMMAND_MAX_OUTGOING;
                commandOutgoingCount--;
            }
            int slot = (commandOutgoingHead + commandOutgoingCount) % COMMAND_MAX_OUTGOING;
            commandOutgoingLines[slot] = truncate(line, CHAT_PENDING_MAX);
            commandOutgoingCount++;
        }
    }

    private static String commandPollOutgoing() {
        synchronized (COMMAND_LOCK) {
            if (commandOutgoingCount <= 0) {
                return null;
            }
            String out = commandOutgoingLines[commandOutgoingHead];
            commandOutgoingLines[commandOutgoingHead] = null;
            commandOutgoingHead = (commandOutgoingHead + 1) % COMMAND_MAX_OUTGOING;
            commandOutgoingCount--;
            return out;
        }
    }

    private static void commandQueuePending(String action) {
        if (action == null || action.isEmpty()) {
            return;
        }
        synchronized (COMMAND_LOCK) {
            if (commandPendingCount >= COMMAND_MAX_PENDING_ACTIONS) {
                commandPendingHead = (commandPendingHead + 1) % COMMAND_MAX_PENDING_ACTIONS;
                commandPendingCount--;
            }
            int slot = (commandPendingHead + commandPendingCount) % COMMAND_MAX_PENDING_ACTIONS;
            commandPendingActions[slot] = truncate(action, COMMAND_MAX_PENDING);
            commandPendingCount++;
        }
    }

    // ---- Client command handlers ---------------------------------------------------------

    /** /sendcoords [all|party|guild|officer|coop]: the channel prefix plus position. */
    private static String commandSendCoords() {
        String mode = commandArg(0);
        String channel = "";
        if (mode != null) {
            for (int i = 0; i < SENDCOORDS_MODES.length; i++) {
                if (SENDCOORDS_MODES[i].equals(mode)) {
                    channel = SENDCOORDS_CHANNELS[i];
                    break;
                }
            }
        }
        bew player = commandLocalPlayer();
        if (player == null) {
            return "Failed to execute command: /sendcoords";
        }
        // Entity positions are doubles; chat shares block coordinates (floor), the same
        // rounding the F3 line and Hypixel's coordinate messages use [INFERRED].
        StringBuilder sb = new StringBuilder(48);
        sb.append(channel)
                .append("x: ").append((int) Math.floor(player.s))
                .append(", y: ").append((int) Math.floor(player.t))
                .append(", z: ").append((int) Math.floor(player.u));
        commandQueueOutgoing(sb.toString());
        return null;
    }

    /**
     * /warp [destination]: forwards as a normal chat message. The outgoing ring is the
     * recursion guard - the forwarded line never re-enters the command input.
     */
    private static String commandWarp() {
        String destination = commandArg(0);
        commandQueueOutgoing(destination == null ? "/warp" : "/warp " + destination);
        return null;
    }

    /**
     * /lcdwp [deleteall]: the saved dungeon waypoint store lives in the agent, not here.
     * With no store to clear, the documented "nothing to delete" feedback prints and the
     * request is queued for the agent.
     */
    private static String commandLcdwp() {
        String action = commandArg(0);
        if (action == null) {
            return "/lcdwp deleteall deletes every saved dungeon waypoint, across all rooms and boss floors.";
        }
        commandQueuePending("lcdwp:" + action);
        return "Nothing to delete.";
    }

    /** /chatwaypointblacklist <username>: the in-memory set Lunar resets on restart. */
    private static String commandChatWaypointBlacklist() {
        String name = commandArg(0);
        if (!commandIsPlayer(name)) {
            return "Usage: /chatwaypointblacklist <username>";
        }
        synchronized (COMMAND_LOCK) {
            boolean known = false;
            for (int i = 0; i < commandBlacklistCount; i++) {
                if (name.equalsIgnoreCase(commandBlacklist[i])) {
                    known = true;
                    break;
                }
            }
            if (!known) {
                if (commandBlacklistCount >= COMMAND_MAX_BLACKLIST) {
                    for (int i = 0; i < COMMAND_MAX_BLACKLIST - 1; i++) {
                        commandBlacklist[i] = commandBlacklist[i + 1];
                    }
                    commandBlacklistCount = COMMAND_MAX_BLACKLIST - 1;
                }
                commandBlacklist[commandBlacklistCount++] = name;
            }
        }
        return "Blacklisted " + name + " from creating temporary waypoints, this will reset"
                + " the next time you open your game.";
    }

    /**
     * /lcitem [remove|whitelist|<item>]: the SkyBlock item-model registry lives in the
     * agent. With no registry here, the documented usage prints (or the request queues).
     */
    private static String commandLcItem() {
        String action = commandArg(0);
        if (action == null) {
            return "Hold a SkyBlock item, then /lcitem <item> to change its model,"
                    + " /lcitem whitelist to keep its Hypixel model, or /lcitem remove to undo.";
        }
        commandQueuePending("lcitem:" + action);
        return "[ojbs] Queued /lcitem " + truncate(action, 48) + " for the item store.";
    }

    /**
     * /pv <name> and /lcpv <name>: the OSR profile-viewer route is not reachable from the
     * helper, so the route command it would run prints and the open queues for the agent.
     */
    private static String commandProfileViewer() {
        String name = commandArg(0);
        if (!commandIsPlayer(name)) {
            return "Failed to execute command: /pv";
        }
        commandQueuePending("profile_viewer:" + name);
        return "/profile_viewer " + name;
    }

    /** /lctiers [username]: the documented [TierTagger] block, pushed data if present. */
    private static String commandLcTiers() {
        String name = commandArg(0);
        if (name == null) {
            bew player = commandLocalPlayer();
            name = player == null ? "unknown" : hudShort(player.e_());
        }
        String provider = "tiertests.com"; // 1.8 tier source (lunar-lang tiertests)
        String overall = "Overall: #-- (--) --";
        String[] modes = null;
        int modeCount = 0;
        synchronized (COMMAND_LOCK) {
            for (int i = 0; i < tierPlayerCount; i++) {
                if (name.equalsIgnoreCase(tierPlayerNames[i])) {
                    if (tierProviders[i] != null) {
                        provider = tierProviders[i];
                    }
                    if (tierOverallLines[i] != null) {
                        overall = tierOverallLines[i];
                    }
                    modes = tierModeLines[i];
                    modeCount = tierModeCounts[i];
                    break;
                }
            }
        }
        StringBuilder sb = new StringBuilder(96);
        sb.append("[TierTagger] ").append(name).append("'s tiers (").append(provider).append("):");
        addChatMessage(sb.toString());
        addChatMessage(overall);
        for (int i = 0; i < modeCount && modes != null && i < modes.length; i++) {
            if (modes[i] != null) {
                addChatMessage(modes[i]);
            }
        }
        return null;
    }

    /** /route <sub>: parses the subcommand tree; the store-backed ones queue for the agent. */
    private static String commandRoute() {
        String sub = commandArg(0);
        if (sub == null || "help".equals(sub)) {
            addChatMessage("[LC] Route commands:");
            for (int i = 0; i < ROUTE_SUBCOMMANDS.length; i++) {
                addChatMessage("  /route " + ROUTE_USAGE[i]);
            }
            return null;
        }
        int index = -1;
        for (int i = 0; i < ROUTE_SUBCOMMANDS.length; i++) {
            if (ROUTE_SUBCOMMANDS[i].equals(sub)) {
                index = i;
                break;
            }
        }
        if (index < 0) {
            return "[LC] Unknown route subcommand '" + truncate(sub, 32) + "'. Try /route help.";
        }
        for (int i = 0; i < ROUTE_GROUPS.length; i++) {
            if (ROUTE_GROUPS[i].equals(sub)) {
                String child = commandArg(1);
                if (child == null) {
                    return "[LC] Usage: /route " + ROUTE_USAGE[index];
                }
            }
        }
        StringBuilder action = new StringBuilder("route:").append(sub);
        if (commandArgCount > 1 && commandArg(1) != null) {
            action.append(' ').append(commandArg(1));
        }
        commandQueuePending(action.toString());
        return "[LC] /route " + ROUTE_USAGE[index] + " needs the route store; queued.";
    }

    /** /testcmd word|greedy|username|int|double|time <v>: parser conformance harness. */
    private static String commandTestCmd() {
        String kind = commandArg(0);
        String value = commandArg(1);
        if (kind == null) {
            return "Failed to execute command: /testcmd";
        }
        if ("word".equals(kind)) {
            return value == null ? "Failed to execute command: /testcmd word" : "word: " + value;
        }
        if ("greedy".equals(kind)) {
            return value == null ? "Failed to execute command: /testcmd greedy" : "greedy: " + value;
        }
        if ("username".equals(kind)) {
            if (!commandIsPlayer(value)) {
                return "Failed to execute command: /testcmd username"
                        + (value == null ? "" : " " + value);
            }
            return "username: " + value;
        }
        if ("int".equals(kind)) {
            return commandIsInt(value) ? "int: " + value
                    : "Failed to execute command: /testcmd int" + (value == null ? "" : " " + value);
        }
        if ("double".equals(kind)) {
            return commandIsDouble(value) ? "double: " + value
                    : "Failed to execute command: /testcmd double"
                            + (value == null ? "" : " " + value);
        }
        if ("time".equals(kind)) {
            long millis = commandParseDuration(value);
            return millis < 0 ? "Failed to execute command: /testcmd time"
                    + (value == null ? "" : " " + value) : "time: " + millis + "ms";
        }
        return "Failed to execute command: /testcmd";
    }

    /** /locraw: sends the server query and prints the last parsed reply, if any. */
    private static String commandLocRaw() {
        commandQueueOutgoing("/locraw");
        String known = lastLocRaw;
        return known == null || known.isEmpty() ? null : "[LC] Last location: " + known;
    }

    /**
     * /toggle <module> [on|off]: HUD elements flip their real flag; other mods queue an
     * "enabled" edit for the agent, which owns the Rust registry.
     */
    private static String commandToggle() {
        String module = commandArg(0);
        String state = commandArg(1);
        Boolean wanted = state == null ? null : commandBool(state);
        if (state != null && wanted == null) {
            return "[ojbs] expected on or off";
        }
        int element = hudIndexOf(module);
        if (element >= 0) {
            boolean on = wanted == null ? !hudElementEnabled[element] : wanted.booleanValue();
            setHudElementEnabled(hudElementIds[element], on);
            return "[ojbs] " + hudElementIds[element] + " " + (on ? "on" : "off");
        }
        String[] fields = commandModRow(module);
        if (fields != null) {
            boolean on = wanted == null
                    ? !(fields.length > 2 && "true".equalsIgnoreCase(fields[2].trim()))
                    : wanted.booleanValue();
            addModEdit(fields[0], "enabled", on ? "true" : "false");
            return "[ojbs] queued " + fields[0] + " " + (on ? "on" : "off");
        }
        return "[ojbs] unknown module '" + truncate(module, 32) + "'";
    }

    /**
     * /waypoint add|remove|list: the named waypoint store lives in the agent. Every form
     * queues the action; list also reports the in-world marker count the helper can see.
     */
    private static String commandWaypoint() {
        String action = commandArg(0);
        StringBuilder queued = new StringBuilder("waypoint:").append(action);
        if (commandArgCount > 1 && commandArg(1) != null) {
            queued.append(' ').append(commandArg(1));
        }
        commandQueuePending(queued.toString());
        if ("list".equals(action)) {
            return "[ojbs] queued waypoint list (" + OjbsWorld.getMarkerCount() + " world markers)";
        }
        return "[ojbs] queued: " + truncate(queued.toString(), 96);
    }

    /** /hud [element]: no argument summarises the HUD, one argument prints that element. */
    private static String commandHud() {
        String id = commandArg(0);
        if (id == null) {
            int enabled = 0;
            for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
                if (hudElementEnabled[i]) {
                    enabled++;
                }
            }
            return "[ojbs] " + HUD_ELEMENT_COUNT + " HUD elements, " + enabled + " enabled.";
        }
        int i = hudIndexOf(id);
        if (i < 0) {
            return "[ojbs] unknown HUD element '" + truncate(id, 32) + "'";
        }
        return "[ojbs] " + hudElementIds[i] + (hudElementEnabled[i] ? " on" : " off")
                + " anchor=" + hudAnchorName(hudElementAnchor[i])
                + " x=" + hudElementX[i] + " y=" + hudElementY[i];
    }

    /** /help: every registered command, one line. */
    private static String commandHelp() {
        StringBuilder sb = new StringBuilder(160);
        sb.append("[ojbs] Commands:");
        for (int i = 0; i < COMMAND_NAMES.length; i++) {
            sb.append(' ').append(COMMAND_PREFIX).append(COMMAND_NAMES[i]);
        }
        return truncate(sb.toString(), CHAT_MAX_LINE_LENGTH);
    }

    /** /config: opens the mod menu when a game instance is reachable. */
    private static String commandConfig() {
        ave mc = null;
        try {
            mc = ave.A();
        } catch (Throwable ignored) {
            mc = null;
        }
        if (mc == null) {
            return "[ojbs] config: no game instance.";
        }
        openMenu(mc);
        return "[ojbs] menu opened.";
    }

    // ---- Client command registry: completion ---------------------------------------------

    private static String[] commandCompletions(String text) {
        commandCompletionCount = 0;
        if (text == null || text.isEmpty()) {
            return new String[0];
        }
        int n = text.length();
        int tokenStart = n;
        while (tokenStart > 0) {
            char c = text.charAt(tokenStart - 1);
            if (c == ' ' || c == '\t') {
                break;
            }
            tokenStart--;
        }
        String token = text.substring(tokenStart, n);
        // First token (nothing but blanks before it): complete command names.
        boolean firstToken = true;
        for (int i = 0; i < tokenStart; i++) {
            char c = text.charAt(i);
            if (c != ' ' && c != '\t') {
                firstToken = false;
                break;
            }
        }
        if (firstToken) {
            String prefix = token.isEmpty() ? String.valueOf(COMMAND_PREFIX) : token;
            for (int i = 0; i < COMMAND_NAMES.length; i++) {
                commandAddCompletion(COMMAND_PREFIX + COMMAND_NAMES[i], prefix);
                String[] aliases = COMMAND_ALIASES[i];
                if (aliases != null) {
                    for (int a = 0; a < aliases.length; a++) {
                        commandAddCompletion(COMMAND_PREFIX + aliases[a], prefix);
                    }
                }
            }
            return commandCompletionSnapshot();
        }
        // Which command, and which argument, is the cursor in?
        int firstEnd = 0;
        while (firstEnd < text.length() && text.charAt(firstEnd) != ' '
                && text.charAt(firstEnd) != '\t') {
            firstEnd++;
        }
        int cmd = commandFind(text.substring(1, firstEnd));
        if (cmd < 0) {
            return new String[0];
        }
        // Arguments before the token being completed: one token is the command itself.
        int tokensBefore = 0;
        int t = 0;
        while (t < tokenStart) {
            while (t < tokenStart && (text.charAt(t) == ' ' || text.charAt(t) == '\t')) {
                t++;
            }
            if (t >= tokenStart) {
                break;
            }
            while (t < tokenStart && text.charAt(t) != ' ' && text.charAt(t) != '\t') {
                t++;
            }
            tokensBefore++;
        }
        int argIndex = tokensBefore - 1;
        String spec = COMMAND_ARGS[cmd];
        if (spec.isEmpty()) {
            return new String[0];
        }
        String[] specs = spec.split(" ");
        if (argIndex >= specs.length) {
            return new String[0];
        }
        String body = specs[argIndex].substring(4);
        int colon = body.indexOf(':');
        String kindName = colon < 0 ? body : body.substring(0, colon);
        String values = colon < 0 ? null : body.substring(colon + 1);
        int kind = commandKindFromName(kindName);
        if (kind == ARG_ENUM) {
            if (values != null) {
                String[] options = values.split(",");
                for (int i = 0; i < options.length; i++) {
                    commandAddCompletion(options[i], token);
                }
            }
        } else if (kind == ARG_PLAYER) {
            commandAddPlayers(token);
        } else if (kind == ARG_DURATION) {
            commandAddCompletion("s", token);
            commandAddCompletion("m", token);
            commandAddCompletion("h", token);
            commandAddCompletion("d", token);
        } else {
            commandArgCompletions(cmd, argIndex, token);
        }
        return commandCompletionSnapshot();
    }

    /** Command-specific values for string and greedy arguments. */
    private static void commandArgCompletions(int cmd, int argIndex, String prefix) {
        if (cmd == CMD_WARP) {
            synchronized (COMMAND_LOCK) {
                for (int i = 0; i < commandWarpCount; i++) {
                    commandAddCompletion(commandWarps[i], prefix);
                }
            }
        } else if (cmd == CMD_LCITEM) {
            commandAddCompletion("remove", prefix);
            commandAddCompletion("whitelist", prefix);
            synchronized (COMMAND_LOCK) {
                for (int i = 0; i < commandItemCount; i++) {
                    commandAddCompletion(commandItems[i], prefix);
                }
            }
        } else if (cmd == CMD_ROUTE) {
            if (argIndex == 0) {
                for (int i = 0; i < ROUTE_SUBCOMMANDS.length; i++) {
                    commandAddCompletion(ROUTE_SUBCOMMANDS[i], prefix);
                }
            }
        } else if (cmd == CMD_TOGGLE) {
            if (argIndex == 0) {
                for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
                    commandAddCompletion(hudElementIds[i], prefix);
                }
                String[] rows = getModTable();
                for (int r = 0; r < rows.length; r++) {
                    int bar = rows[r] == null ? -1 : rows[r].indexOf('|');
                    if (bar > 0) {
                        commandAddCompletion(rows[r].substring(0, bar), prefix);
                    }
                }
            }
        } else if (cmd == CMD_WAYPOINT) {
            if (argIndex == 0) {
                commandAddCompletion("add", prefix);
                commandAddCompletion("remove", prefix);
                commandAddCompletion("list", prefix);
            }
        } else if (cmd == CMD_HUD) {
            if (argIndex == 0) {
                for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
                    commandAddCompletion(hudElementIds[i], prefix);
                }
            }
        } else if (cmd == CMD_TESTCMD && argIndex == 1) {
            // Duration suffixes for /testcmd time.
            commandAddCompletion("s", prefix);
            commandAddCompletion("m", prefix);
            commandAddCompletion("h", prefix);
            commandAddCompletion("d", prefix);
        }
    }

    /** Adds one completion value if it starts with {@code prefix}; de-duplicated. */
    private static void commandAddCompletion(String value, String prefix) {
        if (value == null || value.isEmpty() || commandCompletionCount >= COMMAND_MAX_COMPLETIONS) {
            return;
        }
        if (prefix != null && !prefix.isEmpty() && !value.startsWith(prefix)) {
            return;
        }
        for (int i = 0; i < commandCompletionCount; i++) {
            if (value.equals(commandCompletion[i])) {
                return;
            }
        }
        commandCompletion[commandCompletionCount++] = truncate(value, 64);
    }

    private static String[] commandCompletionSnapshot() {
        String[] out = new String[commandCompletionCount];
        System.arraycopy(commandCompletion, 0, out, 0, commandCompletionCount);
        return out;
    }

    /** Player names: local player first, then the world player list, bounded. */
    private static void commandAddPlayers(String prefix) {
        ave mc = null;
        try {
            mc = ave.A();
        } catch (Throwable ignored) {
            mc = null;
        }
        if (mc == null || mc.h == null) {
            return;
        }
        try {
            commandAddCompletion(mc.h.e_(), prefix);
            if (mc.f != null && mc.f.j != null) {
                int limit = mc.f.j.size();
                for (int i = 0; i < limit && commandCompletionCount < COMMAND_MAX_COMPLETIONS; i++) {
                    wn player = mc.f.j.get(i);
                    if (player != null) {
                        commandAddCompletion(player.e_(), prefix);
                    }
                }
            }
        } catch (Throwable ignored) {
            // Completion only: never let a world read failure escape.
        }
    }

    // ---- Client command registry: value helpers ------------------------------------------

    private static bew commandLocalPlayer() {
        try {
            ave mc = ave.A();
            return mc == null ? null : mc.h;
        } catch (Throwable t) {
            return null;
        }
    }

    /** Mod table row whose id or display name matches, or null. */
    private static String[] commandModRow(String idOrName) {
        if (idOrName == null) {
            return null;
        }
        String[] rows = getModTable();
        for (int r = 0; r < rows.length; r++) {
            if (rows[r] == null) {
                continue;
            }
            String[] fields = rows[r].split("\\|", -1);
            if (fields.length > 0 && fields[0].equalsIgnoreCase(idOrName)) {
                return fields;
            }
            if (fields.length > 1 && fields[1].equalsIgnoreCase(idOrName)) {
                return fields;
            }
        }
        return null;
    }

    private static Boolean commandBool(String text) {
        if (text == null) {
            return null;
        }
        if ("on".equalsIgnoreCase(text) || "true".equalsIgnoreCase(text)
                || "1".equals(text) || "yes".equalsIgnoreCase(text)) {
            return Boolean.TRUE;
        }
        if ("off".equalsIgnoreCase(text) || "false".equalsIgnoreCase(text)
                || "0".equals(text) || "no".equalsIgnoreCase(text)) {
            return Boolean.FALSE;
        }
        return null;
    }

    private static boolean commandInList(String values, String token) {
        if (values == null || token == null) {
            return false;
        }
        String[] options = values.split(",");
        for (int i = 0; i < options.length; i++) {
            if (options[i].equals(token)) {
                return true;
            }
        }
        return false;
    }

    private static boolean commandIsInt(String token) {
        if (token == null || token.isEmpty() || token.length() > 12) {
            return false;
        }
        int start = token.charAt(0) == '-' ? 1 : 0;
        if (start >= token.length()) {
            return false;
        }
        for (int i = start; i < token.length(); i++) {
            if (!Character.isDigit(token.charAt(i))) {
                return false;
            }
        }
        try {
            Integer.parseInt(token);
            return true;
        } catch (NumberFormatException e) {
            return false;
        }
    }

    private static boolean commandIsDouble(String token) {
        if (token == null || token.isEmpty() || token.length() > 32) {
            return false;
        }
        try {
            double value = Double.parseDouble(token);
            return !Double.isNaN(value) && !Double.isInfinite(value);
        } catch (NumberFormatException e) {
            return false;
        }
    }

    private static boolean commandIsPlayer(String token) {
        if (token == null || token.isEmpty() || token.length() > 16) {
            return false;
        }
        for (int i = 0; i < token.length(); i++) {
            char c = token.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                    || (c >= '0' && c <= '9') || c == '_';
            if (!ok) {
                return false;
            }
        }
        return true;
    }

    /**
     * Duration to millis: a run of {@code <number><s|m|h|d>} segments ("1h30m"), or a bare
     * number read as seconds. Returns -1 on a bad value or past the one-year cap.
     */
    private static long commandParseDuration(String text) {
        if (text == null || text.isEmpty() || text.length() > 32) {
            return -1L;
        }
        long total = 0L;
        int i = 0;
        int n = text.length();
        boolean any = false;
        while (i < n) {
            int start = i;
            while (i < n && Character.isDigit(text.charAt(i))) {
                i++;
            }
            if (i == start) {
                return -1L;
            }
            long value;
            try {
                value = Long.parseLong(text.substring(start, i));
            } catch (NumberFormatException e) {
                return -1L;
            }
            char unit = 's';
            if (i < n) {
                unit = text.charAt(i);
                i++;
            }
            long multiplier;
            if (unit == 's') {
                multiplier = 1000L;
            } else if (unit == 'm') {
                multiplier = 60000L;
            } else if (unit == 'h') {
                multiplier = 3600000L;
            } else if (unit == 'd') {
                multiplier = 86400000L;
            } else {
                return -1L;
            }
            if (value > COMMAND_MAX_DURATION_MILLIS / multiplier) {
                return -1L;
            }
            total += value * multiplier;
            if (total > COMMAND_MAX_DURATION_MILLIS) {
                return -1L;
            }
            any = true;
        }
        return any ? total : -1L;
    }

    /** One token kept from pushed data: trimmed, no controls, capped; null when empty. */
    private static String commandCleanToken(String value, int max) {
        if (value == null) {
            return null;
        }
        String clean = value.trim();
        if (clean.isEmpty()) {
            return null;
        }
        for (int i = 0; i < clean.length(); i++) {
            char c = clean.charAt(i);
            if (c < ' ' || c == 0x7f) {
                return null;
            }
        }
        return truncate(clean, max);
    }

    /** Appends {@code key: "value"} from a flat JSON reply when the key is present. */
    private static void commandAppendJsonField(StringBuilder sb, String json, String key) {
        int at = json.indexOf("\"" + key + "\"");
        if (at < 0) {
            return;
        }
        int colon = json.indexOf(':', at + key.length() + 2);
        if (colon < 0) {
            return;
        }
        int first = json.indexOf('"', colon + 1);
        if (first < 0) {
            return;
        }
        int second = json.indexOf('"', first + 1);
        if (second < 0) {
            return;
        }
        if (sb.length() > 0) {
            sb.append(" | ");
        }
        sb.append(key).append(": ").append(truncate(json.substring(first + 1, second), 48));
    }

    // ---- Lunar Web UI (WebOSR host) ------------------------------------------------------
    // Hosts Lunar's shipped HTML UI (com.moonsworth.webosr) inside the HUD pass. Every
    // webosr type is reached by reflection, so this file still compiles against 1.8.9 +
    // LWJGL only and the section stays inert on Java 8 or when lunar.jar is not on the
    // class path. The offscreen recipe is research/132: the game's own HWND for the WGL
    // context, a FileSystem serving the UI bundle plus the Ultralight resources, a CPU
    // GraphicsDriver that captures the BGRA uploads, the window.lunar shim, and the payload
    // providers that keep the React store from throwing.
    //
    // Feature gate: -Dojbs.webui=on|off (default off). Paths can be overridden with
    // -Dojbs.webui.ui=<bundle dir> and -Dojbs.webui.natives=<natives dir>; the optional
    // open/close key is -Dojbs.webui.key=<LWJGL key name> (default none). On hosts where the
    // LWJGL window handle cannot be read, -Dojbs.webui.hwnd=<handle> supplies one. The HUD
    // element id is "webui" (index 70), so the editor can place it. Any failure logs once
    // and disables webui only - the rest of the HUD never sees it.

    /** HUD index of the WebOSR host element. */
    public static final int WEBUI_ELEMENT = 70;

    private static final int WU_TEX_MAX = 4;
    private static final long WU_TEX_MAX_BYTES = 16L * 1024L * 1024L;
    private static final int WU_MAX_DIMENSION = 1920;
    private static final int WU_MIN_BROWSER = 64;
    private static final int WU_MAX_BROWSER_WIDTH = 1920;
    private static final int WU_MAX_BROWSER_HEIGHT = 1080;
    private static final int WU_DEFAULT_WIDTH = 854;
    private static final int WU_DEFAULT_HEIGHT = 480;
    private static final int WU_FILE_MAX_BYTES = 64 * 1024 * 1024;
    private static final int WU_LOG_MAX = 64;
    private static final int WU_BRIDGE_LOG_MAX = 32;
    private static final int WU_KEY_COUNT = 256;
    private static final Object WU_LOCK = new Object();

    // Feature state. Everything is lazy: class init never touches lunar.jar, LWJGL GL or
    // the user's .lunarclient directory.
    private static boolean webUiPropertiesRead;
    private static boolean webUiFeatureEnabled;
    private static volatile boolean webUiFailed;
    private static boolean webUiFailureLogged;
    private static volatile boolean webUiOpen;
    private static int webUiKey = Keyboard.KEY_NONE;
    private static boolean webUiToggleHeld;
    private static int webUiLogCount;
    private static int webUiBridgeCount;
    private static boolean webUiFocus;

    // webosr classes and members, resolved once by webUiEnsureInit.
    private static Class<?> wuWebOsrClass;
    private static Class<?> wuWebEngineClass;
    private static Class<?> wuBrowserClass;
    private static Class<?> wuUltralightConfigClass;
    private static Class<?> wuSystemConfigClass;
    private static Class<?> wuThreadConfigClass;
    private static Class<?> wuBrowserConfigClass;
    private static Class<?> wuRendererClass;
    private static Class<?> wuGraphicsDriverClass;
    private static Class<?> wuFileSystemClass;
    private static Class<?> wuPayloadClass;
    private static Class<?> wuClipboardClass;
    private static Class<?> wuLoggerClass;
    private static Class<?> wuFunctionJsClass;
    private static Class<?> wuBrowserListenerClass;
    private static Class<?> wuPromiseJsClass;
    private static Class<?> wuKeyboardActionClass;
    private static Class<?> wuMouseButtonClass;
    private static Class<?> wuMouseActionClass;
    private static java.lang.reflect.Method wuLoadLibrariesMethod;
    private static java.lang.reflect.Method wuCreateEngineMethod;
    private static java.lang.reflect.Method wuInvokeIterationMethod;
    private static java.lang.reflect.Method wuCreateSessionMethod;
    private static java.lang.reflect.Method wuCreateBrowserMethod;
    private static java.lang.reflect.Method wuBrowserLoadMethod;
    private static java.lang.reflect.Method wuBrowserTextureMethod;
    private static java.lang.reflect.Method wuBrowserConsumeMethod;
    private static java.lang.reflect.Method wuBrowserTriggerFocusMethod;
    private static java.lang.reflect.Method wuBrowserBindFunctionMethod;
    private static java.lang.reflect.Method wuBrowserTriggerMouseMethod;
    private static java.lang.reflect.Method wuBrowserTriggerKeyMethod;
    private static java.lang.reflect.Method wuBrowserTriggerScrollMethod;
    private static java.lang.reflect.Method wuBrowserTriggerResizeMethod;
    private static java.lang.reflect.Method wuBrowserWidthMethod;
    private static java.lang.reflect.Method wuBrowserHeightMethod;
    private static java.lang.reflect.Method wuBrowserEvalNoResultMethod;
    private static java.lang.reflect.Method wuPromiseResolveMethod;
    private static java.lang.reflect.Constructor<?> wuPayloadConstructor;
    private static Object wuEngine;
    private static Object wuSession;
    private static Object wuBrowser;
    private static java.util.List<File> wuFileRoots;
    private static int wuBrowserWidth = WU_DEFAULT_WIDTH;
    private static int wuBrowserHeight = WU_DEFAULT_HEIGHT;

    // CPU capture of the binding's texture uploads. Every buffer is bounded.
    private static final int[] wuTexId = new int[WU_TEX_MAX];
    private static final byte[][] wuTexBytes = new byte[WU_TEX_MAX][];
    private static final int[] wuTexWidth = new int[WU_TEX_MAX];
    private static final int[] wuTexHeight = new int[WU_TEX_MAX];
    private static final int[] wuTexStride = new int[WU_TEX_MAX];
    private static final boolean[] wuTexDirty = new boolean[WU_TEX_MAX];
    private static int wuTexCount;
    private static int wuTexNextId = 1;
    private static int wuFrontTextureId;
    private static int wuUploads;

    // GL side: one texture, (re)allocated when the browser size changes.
    private static int wuGlTexture;
    private static int wuGlWidth;
    private static int wuGlHeight;
    private static byte[] wuRgbaScratch;
    private static ByteBuffer wuGlBuffer;

    // Polled input edges (the game drains LWJGL's event queues before this runs).
    private static final boolean[] wuKeyDown = new boolean[WU_KEY_COUNT];
    private static final boolean[] wuMouseDown = new boolean[3];
    private static int wuLastMouseX = -1;
    private static int wuLastMouseY = -1;
    private static int wuLastWheel;

    // Clipboard bridge, written from the browser threads.
    private static volatile String wuClipboard = "";

    // uiState mirror: the browser's setWindowState / setSortState / setQuickNavigationState
    // callbacks are stored here and echoed back as the uiState payload (Lunar's
    // gpjbqlsdmpzxwg does the same on the game side). Bounded fixed arrays.
    private static final int WU_WINDOW_MAX = 16;
    private static final int WU_SORT_MAX = 8;
    private static final int WU_EVENT_MAX = 48;
    private static final int WU_ID_MAX = 64;
    private static final int WU_QUICK_NAV_MAX = 4096;
    private static final String[] wuWindowIds = new String[WU_WINDOW_MAX];
    private static final double[] wuWindowWidth = new double[WU_WINDOW_MAX];
    private static final double[] wuWindowHeight = new double[WU_WINDOW_MAX];
    private static final double[] wuWindowX = new double[WU_WINDOW_MAX];
    private static final double[] wuWindowY = new double[WU_WINDOW_MAX];
    private static final boolean[] wuWindowHasWidth = new boolean[WU_WINDOW_MAX];
    private static final boolean[] wuWindowHasHeight = new boolean[WU_WINDOW_MAX];
    private static final boolean[] wuWindowHasX = new boolean[WU_WINDOW_MAX];
    private static final boolean[] wuWindowHasY = new boolean[WU_WINDOW_MAX];
    private static final boolean[] wuWindowFullscreen = new boolean[WU_WINDOW_MAX];
    private static final boolean[] wuWindowHasFullscreen = new boolean[WU_WINDOW_MAX];
    private static final boolean[] wuWindowShown = new boolean[WU_WINDOW_MAX];
    private static final boolean[] wuWindowHasShown = new boolean[WU_WINDOW_MAX];
    private static int wuWindowCount;
    private static final String[] wuSortIds = new String[WU_SORT_MAX];
    private static final String[] wuSortValues = new String[WU_SORT_MAX];
    private static int wuSortCount;
    private static String wuQuickNavigation;
    private static boolean wuUiStateDirty;
    private static final String[] wuEventNames = new String[WU_EVENT_MAX];
    private static final String[] wuEventPayloads = new String[WU_EVENT_MAX];
    private static int wuEventCount;
    private static boolean wuPrimed;
    private static long wuPrimeUntilMillis;
    private static long wuLastPrimeMillis;
    private static boolean wuTrace;
    // Route pushes are queued from the JS bridge callback and evaluated after the next
    // iteration, so the browser is never re-entered from inside its own callback. The
    // dedupe window stops the app's setActiveRoute echo from feeding itself.
    private static String wuPendingRoute;
    private static boolean wuRoutePending;
    private static String wuLastRoute = "";
    private static long wuLastRouteMillis;

    /** HUD element measure: the browser quad's GUI-unit size, or an editor placeholder. */
    private static void hudMeasureWebUi(avn fr) {
        if (webUiCanDraw()) {
            float s = hudGetScale(WEBUI_ELEMENT);
            if (!(s > 0.0f)) {
                s = 1.0f;
            }
            hudElementContentWidth = Math.max(1, Math.round(wuBrowserWidth / s));
            hudElementContentHeight = Math.max(1, Math.round(wuBrowserHeight / s));
            hudElementVisible = true;
            return;
        }
        if (hudEditorOpen) {
            hudAddLine(webUiFeatureEnabled ? "webui (closed)" : "webui (off)",
                    hudElementTextColor[WEBUI_ELEMENT]);
            return;
        }
        hudElementVisible = false;
    }

    /** True when a captured browser frame can be drawn this pass. */
    private static boolean webUiCanDraw() {
        if (!webUiFeatureEnabled || webUiFailed || !webUiOpen || wuFrontTextureId <= 0) {
            return false;
        }
        int slot = webUiTextureSlot(wuFrontTextureId);
        return slot >= 0 && wuTexBytes[slot] != null && wuTexWidth[slot] > 0
                && wuTexHeight[slot] > 0;
    }

    /** One browser frame: pump the engine, pull the texture, forward input. */
    private static void webUiFrame(ave mc) {
        webUiReadProperties();
        if (!webUiFeatureEnabled || webUiFailed) {
            return;
        }
        if (webUiKey != Keyboard.KEY_NONE) {
            boolean down = Keyboard.isKeyDown(webUiKey);
            if (down && !webUiToggleHeld) {
                webUiToggleHeld = true;
                setWebUiOpen(!webUiOpen);
            } else if (!down) {
                webUiToggleHeld = false;
            }
        }
        if (!webUiOpen) {
            webUiApplyFocus(false);
            return;
        }
        try {
            webUiEnsureInit();
            wuInvokeIterationMethod.invoke(wuEngine);
            Object texture = wuBrowserTextureMethod.invoke(wuBrowser);
            if (texture instanceof Integer) {
                wuFrontTextureId = ((Integer) texture).intValue();
            }
            wuBrowserConsumeMethod.invoke(wuBrowser);
            webUiFlushRoute();
            webUiFlushEvents();
            webUiApplyFocus(true);
            boolean forward = hudEnabled && hudElementEnabled[WEBUI_ELEMENT] && mc.m == null;
            webUiPollInput(mc, forward);
        } catch (Throwable t) {
            webUiFail("frame", t);
        }
    }

    /** Reads the feature properties once. */
    private static void webUiReadProperties() {
        if (webUiPropertiesRead) {
            return;
        }
        webUiPropertiesRead = true;
        String value = System.getProperty("ojbs.webui", "off");
        String v = value == null ? "off" : value.trim();
        webUiFeatureEnabled = "on".equalsIgnoreCase(v) || "true".equalsIgnoreCase(v)
                || "1".equals(v);
        String key = System.getProperty("ojbs.webui.key", "");
        if (key != null && key.trim().length() > 0 && !"none".equalsIgnoreCase(key.trim())) {
            webUiKey = Keyboard.getKeyIndex(key.trim().toUpperCase(java.util.Locale.ROOT));
        }
        String trace = System.getProperty("ojbs.webui.trace", "off");
        wuTrace = trace != null && ("on".equalsIgnoreCase(trace.trim())
                || "true".equalsIgnoreCase(trace.trim()));
        if (webUiFeatureEnabled) {
            if (!hudEnabledOverride[WEBUI_ELEMENT]) {
                hudElementEnabled[WEBUI_ELEMENT] = true;
            }
            webUiOpen = true;
            hudMarkDirty();
        }
    }

    /** Enables or disables the WebOSR host at runtime (property value is the default). */
    public static void setWebUiEnabled(boolean enabled) {
        webUiReadProperties();
        webUiFeatureEnabled = enabled;
        if (enabled && !webUiFailed) {
            if (!hudEnabledOverride[WEBUI_ELEMENT]) {
                hudElementEnabled[WEBUI_ELEMENT] = true;
            }
            webUiOpen = true;
        } else {
            webUiOpen = false;
        }
        hudMarkDirty();
    }

    public static boolean isWebUiEnabled() {
        webUiReadProperties();
        return webUiFeatureEnabled && !webUiFailed;
    }

    public static boolean isWebUiOpen() {
        return webUiOpen;
    }

    /** Shows or hides the hosted UI; ignored when the feature is off or failed. */
    public static void setWebUiOpen(boolean open) {
        webUiReadProperties();
        webUiOpen = open && webUiFeatureEnabled && !webUiFailed;
        if (!webUiOpen) {
            webUiApplyFocus(false);
        }
        hudMarkDirty();
    }

    public static int getWebUiKey() {
        return webUiKey;
    }

    /** Open/close key, an LWJGL {@code Keyboard.KEY_*} value; {@code KEY_NONE} disables it. */
    public static void setWebUiKey(int key) {
        webUiKey = key;
    }

    public static boolean isWebUiFailed() {
        return webUiFailed;
    }

    /** One-line state for logs and the agent's debug overlay. Never throws. */
    public static String getWebUiDebug() {
        StringBuilder out = new StringBuilder(128);
        out.append("[ojbs-webui] ").append(webUiFeatureEnabled ? "on" : "off");
        out.append(" open=").append(webUiOpen);
        out.append(" failed=").append(webUiFailed);
        out.append(" engine=").append(wuEngine != null);
        out.append(" browser=").append(wuBrowser != null ? wuBrowserWidth + "x" + wuBrowserHeight : "none");
        out.append(" tex=").append(wuFrontTextureId);
        out.append(" uploads=").append(wuUploads);
        return out.toString();
    }

    /** Applies browser focus, once per change. */
    private static void webUiApplyFocus(boolean want) {
        if (wuBrowser == null || wuBrowserTriggerFocusMethod == null || webUiFocus == want) {
            return;
        }
        webUiFocus = want;
        try {
            wuBrowserTriggerFocusMethod.invoke(wuBrowser, Boolean.valueOf(want));
        } catch (Throwable t) {
            webUiFail("focus", t);
        }
    }

    /**
     * Forwards the helper's polled input to the browser. Mouse coordinates map the HUD
     * element's display-pixel rect onto the browser viewport (the HUD's y axis already
     * points down, matching the page); keys are edge-polled because Minecraft drains the
     * LWJGL event queue before onFrame runs.
     */
    private static void webUiPollInput(ave mc, boolean forward) {
        try {
            int screenW = mc.d > 0 ? mc.d : Display.getWidth();
            int screenH = mc.e > 0 ? mc.e : Display.getHeight();
            if (screenW <= 0 || screenH <= 0) {
                return;
            }
            float rx = hudRectX[WEBUI_ELEMENT];
            float ry = hudRectY[WEBUI_ELEMENT];
            float rw = hudRectW[WEBUI_ELEMENT];
            float rh = hudRectH[WEBUI_ELEMENT];
            int mouseX = Mouse.getX();
            int mouseY = screenH - Mouse.getY();
            boolean inside = forward && rw > 0.0f && rh > 0.0f
                    && mouseX >= rx && mouseX < rx + rw && mouseY >= ry && mouseY < ry + rh;
            int bx = 0;
            int by = 0;
            if (inside) {
                bx = (int) ((mouseX - rx) * wuBrowserWidth / rw);
                by = (int) ((mouseY - ry) * wuBrowserHeight / rh);
                bx = bx < 0 ? 0 : (bx >= wuBrowserWidth ? wuBrowserWidth - 1 : bx);
                by = by < 0 ? 0 : (by >= wuBrowserHeight ? wuBrowserHeight - 1 : by);
            }
            if (inside && (mouseX != wuLastMouseX || mouseY != wuLastMouseY)) {
                wuLastMouseX = mouseX;
                wuLastMouseY = mouseY;
                webUiSendMouse("NONE", "MOVED", bx, by);
            }
            for (int button = 0; button < 3; button++) {
                boolean down = Mouse.isButtonDown(button);
                if (down != wuMouseDown[button]) {
                    wuMouseDown[button] = down;
                    if (inside || !down) {
                        webUiSendMouse(button == 0 ? "LEFT" : (button == 1 ? "RIGHT" : "MIDDLE"),
                                down ? "DOWN" : "UP", bx, by);
                    }
                }
            }
            int wheel = Mouse.getDWheel();
            if (wheel != wuLastWheel) {
                int delta = wheel - wuLastWheel;
                wuLastWheel = wheel;
                if (inside) {
                    wuBrowserTriggerScrollMethod.invoke(wuBrowser, Integer.valueOf(0),
                            Integer.valueOf(delta), Integer.valueOf(bx), Integer.valueOf(by),
                            Integer.valueOf(webUiModifiers(true)));
                }
            }
            if (!forward) {
                java.util.Arrays.fill(wuKeyDown, false);
                java.util.Arrays.fill(wuMouseDown, false);
                return;
            }
            for (int vk = 0; vk < WU_KEY_COUNT; vk++) {
                boolean down = Keyboard.isKeyDown(vk);
                if (down == wuKeyDown[vk]) {
                    continue;
                }
                wuKeyDown[vk] = down;
                webUiSendKey(vk, down);
                if (down) {
                    char c = webUiKeyChar(vk);
                    if (c != 0) {
                        webUiSendChar(c);
                    }
                }
            }
        } catch (Throwable t) {
            webUiFail("input", t);
        }
    }

    /** Keyboard modifier mask used by the webosr input bridge. */
    private static int webUiModifiers(boolean withButtons) {
        int mask = 0;
        if (Keyboard.isKeyDown(Keyboard.KEY_LSHIFT) || Keyboard.isKeyDown(Keyboard.KEY_RSHIFT)) {
            mask |= 2;
        }
        if (Keyboard.isKeyDown(Keyboard.KEY_LCONTROL) || Keyboard.isKeyDown(Keyboard.KEY_RCONTROL)) {
            mask |= 4;
        }
        if (Keyboard.isKeyDown(Keyboard.KEY_LMENU) || Keyboard.isKeyDown(Keyboard.KEY_RMENU)) {
            mask |= 8;
        }
        if (withButtons) {
            if (Mouse.isButtonDown(0)) {
                mask |= 32;
            }
            if (Mouse.isButtonDown(1)) {
                mask |= 64;
            }
            if (Mouse.isButtonDown(2)) {
                mask |= 128;
            }
        }
        return mask;
    }

    private static void webUiSendMouse(String button, String action, int x, int y)
            throws Exception {
        Object b = webUiEnumValue(wuMouseButtonClass, button);
        Object a = webUiEnumValue(wuMouseActionClass, action);
        wuBrowserTriggerMouseMethod.invoke(wuBrowser, b, a, Integer.valueOf(x),
                Integer.valueOf(y), Integer.valueOf(webUiModifiers(true)));
    }

    private static void webUiSendKey(int vk, boolean down) throws Exception {
        Object action = webUiEnumValue(wuKeyboardActionClass, down ? "RAW_DOWN" : "UP");
        wuBrowserTriggerKeyMethod.invoke(wuBrowser, "", Integer.valueOf(vk), "",
                Integer.valueOf(vk), action, Integer.valueOf(webUiModifiers(false)));
    }

    private static void webUiSendChar(char c) throws Exception {
        String s = String.valueOf(c);
        Object action = webUiEnumValue(wuKeyboardActionClass, "CHAR");
        wuBrowserTriggerKeyMethod.invoke(wuBrowser, s, Integer.valueOf(0), s,
                Integer.valueOf(0), action, Integer.valueOf(0));
    }

    /** The character a key would type, US layout, shift applied; 0 when not printable. */
    private static char webUiKeyChar(int vk) {
        boolean shift = Keyboard.isKeyDown(Keyboard.KEY_LSHIFT)
                || Keyboard.isKeyDown(Keyboard.KEY_RSHIFT);
        if (vk >= Keyboard.KEY_A && vk <= Keyboard.KEY_Z) {
            char c = (char) ('a' + (vk - Keyboard.KEY_A));
            return shift ? Character.toUpperCase(c) : c;
        }
        if (vk >= Keyboard.KEY_1 && vk <= Keyboard.KEY_0) {
            String digits = "1234567890";
            String shifted = "!@#$%^&*()";
            int at = vk - Keyboard.KEY_1;
            return (shift ? shifted : digits).charAt(at);
        }
        if (vk >= Keyboard.KEY_NUMPAD0 && vk <= Keyboard.KEY_NUMPAD9) {
            return (char) ('0' + (vk - Keyboard.KEY_NUMPAD0));
        }
        switch (vk) {
            case Keyboard.KEY_SPACE: return ' ';
            case Keyboard.KEY_RETURN:
            case Keyboard.KEY_NUMPADENTER: return '\r';
            case Keyboard.KEY_TAB: return '\t';
            case Keyboard.KEY_MINUS: return shift ? '_' : '-';
            case Keyboard.KEY_EQUALS: return shift ? '+' : '=';
            case Keyboard.KEY_LBRACKET: return shift ? '{' : '[';
            case Keyboard.KEY_RBRACKET: return shift ? '}' : ']';
            case Keyboard.KEY_BACKSLASH: return shift ? '|' : '\\';
            case Keyboard.KEY_SEMICOLON: return shift ? ':' : ';';
            case Keyboard.KEY_APOSTROPHE: return shift ? '"' : '\'';
            case Keyboard.KEY_COMMA: return shift ? '<' : ',';
            case Keyboard.KEY_PERIOD: return shift ? '>' : '.';
            case Keyboard.KEY_SLASH: return shift ? '?' : '/';
            case Keyboard.KEY_GRAVE: return shift ? '~' : '`';
            default: return 0;
        }
    }

    /** Enum constant by name, without a compile-time dependency on the enum type. */
    private static Object webUiEnumValue(Class<?> type, String name) {
        Object[] values = type.getEnumConstants();
        if (values != null) {
            for (Object value : values) {
                if (name.equals(String.valueOf(value))) {
                    return value;
                }
            }
        }
        return null;
    }

    /** Resolves every webosr member and starts the engine + browser once. */
    private static void webUiEnsureInit() throws Exception {
        if (wuEngine != null) {
            return;
        }
        if (webUiFailed) {
            throw new IllegalStateException("webui already disabled");
        }
        ClassLoader loader = OjbsHelper.class.getClassLoader();
        if (loader == null) {
            loader = ClassLoader.getSystemClassLoader();
        }
        wuWebOsrClass = webUiClass(loader, "com.moonsworth.webosr.wrappers.WebOSR");
        wuWebEngineClass = webUiClass(loader, "com.moonsworth.webosr.wrappers.WebEngine");
        wuBrowserClass = webUiClass(loader, "com.moonsworth.webosr.wrappers.Browser");
        wuUltralightConfigClass = webUiClass(loader, "com.moonsworth.webosr.config.UltralightConfig");
        wuSystemConfigClass = webUiClass(loader, "com.moonsworth.webosr.config.SystemConfig");
        wuThreadConfigClass = webUiClass(loader, "com.moonsworth.webosr.config.ThreadConfig");
        wuBrowserConfigClass = webUiClass(loader, "com.moonsworth.webosr.config.BrowserConfig");
        wuRendererClass = webUiClass(loader, "com.moonsworth.webosr.gpu.Renderer");
        wuGraphicsDriverClass = webUiClass(loader, "com.moonsworth.webosr.gpu.GraphicsDriver");
        wuFileSystemClass = webUiClass(loader, "com.moonsworth.webosr.handler.FileSystem");
        wuPayloadClass = webUiClass(loader, "com.moonsworth.webosr.handler.FileSystem$Payload");
        wuClipboardClass = webUiClass(loader, "com.moonsworth.webosr.handler.Clipboard");
        wuLoggerClass = webUiClass(loader, "com.moonsworth.webosr.handler.Logger");
        wuFunctionJsClass = webUiClass(loader, "com.moonsworth.webosr.handler.FunctionJS");
        wuBrowserListenerClass = webUiClass(loader,
                "com.moonsworth.webosr.wrappers.Browser$Listener");
        wuPromiseJsClass = webUiClass(loader, "com.moonsworth.webosr.wrappers.PromiseJS");
        wuKeyboardActionClass = webUiClass(loader,
                "com.moonsworth.webosr.input.Keyboard$Action");
        wuMouseButtonClass = webUiClass(loader, "com.moonsworth.webosr.input.Mouse$Button");
        wuMouseActionClass = webUiClass(loader, "com.moonsworth.webosr.input.Mouse$Action");

        wuLoadLibrariesMethod = wuWebOsrClass.getMethod("loadLibraries");
        wuCreateEngineMethod = wuWebOsrClass.getMethod("createEngine", wuLoggerClass,
                wuUltralightConfigClass, wuThreadConfigClass);
        wuInvokeIterationMethod = wuWebEngineClass.getMethod("invokeIteration");
        wuCreateSessionMethod = wuWebEngineClass.getMethod("createSession", String.class,
                boolean.class);
        wuCreateBrowserMethod = wuWebEngineClass.getMethod("createBrowser",
                wuBrowserConfigClass);
        wuBrowserLoadMethod = wuBrowserClass.getMethod("load", String.class);
        wuBrowserTextureMethod = wuBrowserClass.getMethod("texture");
        wuBrowserConsumeMethod = wuBrowserClass.getMethod("consume");
        wuBrowserTriggerFocusMethod = wuBrowserClass.getMethod("triggerFocus", boolean.class);
        wuBrowserBindFunctionMethod = wuBrowserClass.getMethod("bindFunction", String.class,
                wuFunctionJsClass);
        wuBrowserTriggerMouseMethod = wuBrowserClass.getMethod("triggerMouseEvent",
                wuMouseButtonClass, wuMouseActionClass, int.class, int.class, int.class);
        wuBrowserTriggerKeyMethod = wuBrowserClass.getMethod("triggerKeyEvent", String.class,
                int.class, String.class, int.class, wuKeyboardActionClass, int.class);
        wuBrowserTriggerScrollMethod = wuBrowserClass.getMethod("triggerScrollEvent",
                int.class, int.class, int.class, int.class, int.class);
        wuBrowserTriggerResizeMethod = wuBrowserClass.getMethod("triggerResize", int.class,
                int.class);
        wuBrowserWidthMethod = wuBrowserClass.getMethod("width");
        wuBrowserHeightMethod = wuBrowserClass.getMethod("height");
        wuBrowserEvalNoResultMethod = wuBrowserClass.getMethod("evalNoResult", String.class);
        wuPromiseResolveMethod = wuPromiseJsClass.getMethod("_resolve", String.class);
        wuPayloadConstructor = wuPayloadClass.getConstructor(ByteBuffer.class, int.class,
                String.class, int.class);

        File natives = webUiFindNativesDir();
        if (natives == null) {
            throw new IllegalStateException("Ultralight natives not found (set -Dojbs.webui.natives)");
        }
        File ui = webUiFindUiDir();
        if (ui == null) {
            throw new IllegalStateException("Lunar UI bundle not found (set -Dojbs.webui.ui)");
        }
        wuFileRoots = new java.util.ArrayList<File>(2);
        wuFileRoots.add(ui.getCanonicalFile());
        wuFileRoots.add(natives.getCanonicalFile());
        webUiLoadNatives(natives);
        webUiLog("natives " + natives + ", ui " + ui);

        long hwnd = llGameWindowHandle();
        String hwndOverride = System.getProperty("ojbs.webui.hwnd");
        if (hwndOverride != null && hwndOverride.trim().length() > 0) {
            try {
                hwnd = Long.decode(hwndOverride.trim()).longValue();
            } catch (NumberFormatException ignored) {
                // malformed override: keep the handle read from the LWJGL window
            }
        }
        if (hwnd == 0L) {
            throw new IllegalStateException("game HWND unavailable");
        }

        Object config = wuUltralightConfigClass.getDeclaredConstructor().newInstance();
        wuSetField(config, "resourcePath", "resources/");
        wuSetField(config, "renderer", webUiEnumValue(wuRendererClass, "CUSTOM"));
        wuSetField(config, "customRenderer", webUiProxy(wuGraphicsDriverClass,
                (proxy, method, args) -> webUiGpuInvoke(proxy, method, args)));
        wuSetField(config, "fileSystem", webUiProxy(wuFileSystemClass,
                (proxy, method, args) -> webUiFileSystemInvoke(proxy, method, args)));
        wuSetField(config, "clipboard", webUiProxy(wuClipboardClass,
                (proxy, method, args) -> webUiClipboardInvoke(proxy, method, args)));
        Object system = wuSystemConfigClass.getDeclaredConstructor().newInstance();
        wuSetField(system, "display", Long.valueOf(0L));
        wuSetField(system, "window", Long.valueOf(hwnd));
        wuSetField(config, "system", system);
        wuSetField(config, "animationTimer", Double.valueOf(1.0 / 120.0));
        wuSetField(config, "scrollTimer", Double.valueOf(1.0 / 120.0));

        Object timers = wuThreadConfigClass.getDeclaredConstructor().newInstance();
        wuSetField(timers, "renderTimer", Double.valueOf(1.0 / 120.0));
        wuSetField(timers, "updateTimer", Double.valueOf(1.0 / 120.0));

        Object logger = webUiProxy(wuLoggerClass,
                (proxy, method, args) -> webUiLoggerInvoke(proxy, method, args));
        Object engine = wuCreateEngineMethod.invoke(null, logger, config, timers);
        if (engine == null) {
            throw new IllegalStateException("WebOSR.createEngine returned null");
        }
        wuEngine = engine;
        for (int i = 0; i < 20; i++) {
            wuInvokeIterationMethod.invoke(engine);
            Thread.sleep(2L);
        }

        wuSession = wuCreateSessionMethod.invoke(engine, "ojbs-webui", Boolean.FALSE);
        Object browserConfig = wuBrowserConfigClass.getDeclaredConstructor().newInstance();
        wuSetField(browserConfig, "width", Integer.valueOf(wuBrowserWidth));
        wuSetField(browserConfig, "height", Integer.valueOf(wuBrowserHeight));
        wuSetField(browserConfig, "initialScale", Double.valueOf(1.0));
        wuSetField(browserConfig, "session", wuSession);
        wuSetField(browserConfig, "eventHandler", webUiProxy(wuBrowserListenerClass,
                (proxy, method, args) -> webUiListenerInvoke(proxy, method, args)));
        wuSetField(browserConfig, "accelerated", Boolean.FALSE);
        wuSetField(browserConfig, "transparent", Boolean.FALSE);
        wuSetField(browserConfig, "javascript", Boolean.TRUE);
        wuSetField(browserConfig, "images", Boolean.TRUE);
        wuSetField(browserConfig, "initialFocus", Boolean.TRUE);
        Object browser = wuCreateBrowserMethod.invoke(engine, browserConfig);
        if (browser == null) {
            throw new IllegalStateException("WebEngine.createBrowser returned null");
        }
        wuBrowser = browser;
        Object function = webUiProxy(wuFunctionJsClass, (proxy, method, args) -> {
            if ("invoke".equals(method.getName())) {
                webUiBridgeInvoke(args);
            }
            return null;
        });
        wuBrowserBindFunctionMethod.invoke(browser, "lunarInternalInvoke", function);
        wuBrowserLoadMethod.invoke(browser, "file:///index.html");
        wuBrowserTriggerFocusMethod.invoke(browser, Boolean.TRUE);
        webUiFocus = true;
        wuLastMouseX = -1;
        wuLastMouseY = -1;
    }

    private static Class<?> webUiClass(ClassLoader loader, String name)
            throws ClassNotFoundException {
        return Class.forName(name, false, loader);
    }

    private static Object webUiProxy(Class<?> type, java.lang.reflect.InvocationHandler handler) {
        ClassLoader loader = type.getClassLoader();
        if (loader == null) {
            loader = ClassLoader.getSystemClassLoader();
        }
        return java.lang.reflect.Proxy.newProxyInstance(loader, new Class<?>[]{type}, handler);
    }

    private static void wuSetField(Object target, String name, Object value) throws Exception {
        java.lang.reflect.Field field = target.getClass().getField(name);
        field.set(target, value);
    }

    /** UI bundle directory: newest bundle with an index.html, or the property override. */
    private static File webUiFindUiDir() {
        String override = System.getProperty("ojbs.webui.ui");
        if (override != null && override.length() > 0) {
            File dir = new File(override);
            return new File(dir, "index.html").isFile() ? dir : null;
        }
        File base = new File(System.getProperty("user.home", "."), ".lunarclient/ui");
        File[] children = base.listFiles();
        File best = null;
        long bestTime = Long.MIN_VALUE;
        if (children != null) {
            for (File child : children) {
                if (child.isDirectory() && new File(child, "index.html").isFile()
                        && child.lastModified() > bestTime) {
                    bestTime = child.lastModified();
                    best = child;
                }
            }
        }
        return best;
    }

    /** Natives directory holding WebOSR-Binding.dll, or the property override. */
    private static File webUiFindNativesDir() {
        String override = System.getProperty("ojbs.webui.natives");
        if (override != null && override.length() > 0) {
            File dir = new File(override);
            return new File(dir, "WebOSR-Binding.dll").isFile() ? dir : null;
        }
        File base = new File(System.getProperty("user.home", "."),
                ".lunarclient/offline/multiver/natives");
        if (new File(base, "WebOSR-Binding.dll").isFile()) {
            return base;
        }
        File[] children = base.listFiles();
        File best = null;
        long bestTime = Long.MIN_VALUE;
        if (children != null) {
            for (File child : children) {
                if (child.isDirectory() && new File(child, "WebOSR-Binding.dll").isFile()
                        && child.lastModified() > bestTime) {
                    bestTime = child.lastModified();
                    best = child;
                }
            }
        }
        return best;
    }

    /**
     * Lunar's own load order, with an absolute-path fallback for when java.library.path does
     * not contain the natives directory (the usual case when the game is launched without
     * Lunar's launcher flags).
     */
    private static void webUiLoadNatives(File dir) {
        try {
            wuLoadLibrariesMethod.invoke(null);
            return;
        } catch (Throwable first) {
            webUiLog("loadLibraries failed, loading by path: " + first);
        }
        String[] order = {"msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll",
            "concrt140.dll", "UltralightCore.dll", "WebCore.dll", "Ultralight.dll",
            "WebOSR-Binding.dll"};
        int loaded = 0;
        for (String name : order) {
            File file = new File(dir, name);
            if (!file.isFile()) {
                continue;
            }
            try {
                System.load(file.getAbsolutePath());
                loaded++;
            } catch (Throwable t) {
                if ("WebOSR-Binding.dll".equals(name)) {
                    throw new IllegalStateException("cannot load " + name + ": " + t);
                }
            }
        }
        if (loaded == 0) {
            throw new IllegalStateException("no Ultralight libraries loaded from " + dir);
        }
    }

    /** Logs at most {@link #WU_LOG_MAX} lines, then one suppression notice. */
    private static void webUiLog(String message) {
        if (webUiLogCount >= WU_LOG_MAX) {
            if (webUiLogCount == WU_LOG_MAX) {
                webUiLogCount++;
                System.err.println("[ojbs] webui: further messages suppressed");
            }
            return;
        }
        webUiLogCount++;
        System.err.println("[ojbs] webui: "
                + (message == null ? "" : truncate(message, 400)));
    }

    /** Disables webui for the JVM, logging the first failure only. */
    private static void webUiFail(String where, Throwable t) {
        webUiFailed = true;
        webUiOpen = false;
        if (!webUiFailureLogged) {
            webUiFailureLogged = true;
            System.err.println("[ojbs] webui disabled (" + where + "): " + t);
        }
    }

    /** Default value for an unimplemented proxy method. */
    private static Object webUiDefaultValue(java.lang.reflect.Method method) {
        Class<?> ret = method.getReturnType();
        if (ret == Boolean.TYPE) {
            return Boolean.TRUE;
        }
        if (ret == Integer.TYPE) {
            return Integer.valueOf(0);
        }
        if (ret == Long.TYPE) {
            return Long.valueOf(0L);
        }
        if (ret == Double.TYPE) {
            return Double.valueOf(0.0);
        }
        if (ret == Float.TYPE) {
            return Float.valueOf(0.0f);
        }
        if (ret == Short.TYPE) {
            return Short.valueOf((short) 0);
        }
        if (ret == Byte.TYPE) {
            return Byte.valueOf((byte) 0);
        }
        if (ret == Character.TYPE) {
            return Character.valueOf((char) 0);
        }
        return null;
    }

    /** Object methods every proxy has to answer itself. */
    private static Object webUiProxyObjectMethod(Object proxy, String name, Object[] args,
            String label) {
        if ("equals".equals(name)) {
            return Boolean.valueOf(args != null && args.length == 1 && proxy == args[0]);
        }
        if ("hashCode".equals(name)) {
            return Integer.valueOf(System.identityHashCode(proxy));
        }
        if ("toString".equals(name)) {
            return label;
        }
        return null;
    }

    private static Object webUiLoggerInvoke(Object proxy, java.lang.reflect.Method method,
            Object[] args) {
        String name = method.getName();
        Object object = webUiProxyObjectMethod(proxy, name, args, "ojbs-webui-logger");
        if (object != null || "equals".equals(name) || "hashCode".equals(name)
                || "toString".equals(name)) {
            return object;
        }
        try {
            if ("onBrowserMessage".equals(name)) {
                String message = args != null && args.length > 2 ? String.valueOf(args[2]) : "";
                String source = args != null && args.length > 3 && args[3] != null
                        ? String.valueOf(args[3]) : "";
                int line = args != null && args.length > 4 && args[4] instanceof Integer
                        ? ((Integer) args[4]).intValue() : 0;
                webUiLog("browser " + message
                        + (source.length() > 0 ? " (" + source + ":" + line + ")" : ""));
            } else if ("onStandardOut".equals(name)) {
                webUiLog("ul-out " + (args != null && args.length > 1 ? args[1] : ""));
            } else if ("onStandardErr".equals(name)) {
                webUiLog("ul-err " + (args != null && args.length > 1 ? args[1] : ""));
            }
        } catch (Throwable t) {
            webUiLog("logger error: " + t);
        }
        return null;
    }

    private static Object webUiClipboardInvoke(Object proxy, java.lang.reflect.Method method,
            Object[] args) {
        String name = method.getName();
        Object object = webUiProxyObjectMethod(proxy, name, args, "ojbs-webui-clipboard");
        if (object != null || "equals".equals(name) || "hashCode".equals(name)
                || "toString".equals(name)) {
            return object;
        }
        if ("read".equals(name)) {
            return wuClipboard;
        }
        if ("write".equals(name)) {
            wuClipboard = args != null && args.length > 0 && args[0] != null
                    ? String.valueOf(args[0]) : "";
            return null;
        }
        if ("clear".equals(name)) {
            wuClipboard = "";
        }
        return null;
    }

    private static Object webUiFileSystemInvoke(Object proxy, java.lang.reflect.Method method,
            Object[] args) {
        String name = method.getName();
        Object object = webUiProxyObjectMethod(proxy, name, args, "ojbs-webui-filesystem");
        if (object != null || "equals".equals(name) || "hashCode".equals(name)
                || "toString".equals(name)) {
            return object;
        }
        try {
            if ("onRequest".equals(name)) {
                String url = args != null && args.length > 0 ? String.valueOf(args[0]) : "";
                File file = webUiResolveFile(url);
                if (file == null) {
                    webUiLog("404 " + url);
                    return wuPayloadConstructor.newInstance(ByteBuffer.allocateDirect(0),
                            Integer.valueOf(0), "application/octet-stream", Integer.valueOf(404));
                }
                long length = file.length();
                if (length < 0L || length > WU_FILE_MAX_BYTES) {
                    webUiLog("413 " + url + " (" + length + " bytes)");
                    return wuPayloadConstructor.newInstance(ByteBuffer.allocateDirect(0),
                            Integer.valueOf(0), "application/octet-stream", Integer.valueOf(413));
                }
                byte[] data = java.nio.file.Files.readAllBytes(file.toPath());
                ByteBuffer buffer = ByteBuffer.allocateDirect(data.length)
                        .order(java.nio.ByteOrder.nativeOrder());
                buffer.put(data);
                return wuPayloadConstructor.newInstance(buffer, Integer.valueOf(data.length),
                        webUiMime(file.getName()), Integer.valueOf(200));
            }
            if ("doesResourceExist".equals(name)) {
                String url = args != null && args.length > 0 ? String.valueOf(args[0]) : "";
                return Boolean.valueOf(webUiResolveFile(url) != null);
            }
        } catch (Throwable t) {
            webUiLog("fs error: " + t);
        }
        return webUiDefaultValue(method);
    }

    /** Resolves a file:/// URL against the UI bundle root and the natives root. */
    private static File webUiResolveFile(String url) {
        if (url == null || wuFileRoots == null) {
            return null;
        }
        String path = url;
        int scheme = path.indexOf("://");
        if (scheme >= 0) {
            path = path.substring(scheme + 3);
        }
        if (path.startsWith("/")) {
            path = path.substring(1);
        }
        path = path.replace('\\', '/');
        int cut = path.indexOf('?');
        if (cut >= 0) {
            path = path.substring(0, cut);
        }
        cut = path.indexOf('#');
        if (cut >= 0) {
            path = path.substring(0, cut);
        }
        if (path.isEmpty()) {
            path = "index.html";
        }
        if (path.indexOf("..") >= 0) {
            return null;
        }
        for (File root : wuFileRoots) {
            File file = new File(root, path);
            if (file.isFile()) {
                return file;
            }
        }
        return null;
    }

    private static String webUiMime(String name) {
        String lower = name.toLowerCase(java.util.Locale.ROOT);
        if (lower.endsWith(".html") || lower.endsWith(".htm")) {
            return "text/html";
        }
        if (lower.endsWith(".js") || lower.endsWith(".mjs")) {
            return "application/javascript";
        }
        if (lower.endsWith(".css")) {
            return "text/css";
        }
        if (lower.endsWith(".png")) {
            return "image/png";
        }
        if (lower.endsWith(".webp")) {
            return "image/webp";
        }
        if (lower.endsWith(".jpg") || lower.endsWith(".jpeg")) {
            return "image/jpeg";
        }
        if (lower.endsWith(".svg")) {
            return "image/svg+xml";
        }
        if (lower.endsWith(".ttf")) {
            return "font/ttf";
        }
        if (lower.endsWith(".woff")) {
            return "font/woff";
        }
        if (lower.endsWith(".woff2")) {
            return "font/woff2";
        }
        if (lower.endsWith(".json")) {
            return "application/json";
        }
        return "application/octet-stream";
    }

    private static Object webUiListenerInvoke(Object proxy, java.lang.reflect.Method method,
            Object[] args) {
        String name = method.getName();
        Object object = webUiProxyObjectMethod(proxy, name, args, "ojbs-webui-listener");
        if (object != null || "equals".equals(name) || "hashCode".equals(name)
                || "toString".equals(name)) {
            return object;
        }
        try {
            if ("onDocumentReady".equals(name)) {
                webUiEvalNoResult(WU_SHIM);
                webUiLog("window.lunar shim injected");
                return null;
            }
            if ("onFailLoading".equals(name)) {
                String url = args != null && args.length > 3 ? String.valueOf(args[3]) : "";
                String description = args != null && args.length > 4
                        ? String.valueOf(args[4]) : "";
                int code = args != null && args.length > 6 && args[6] instanceof Integer
                        ? ((Integer) args[6]).intValue() : 0;
                webUiLog("load failed " + url + " " + description + " code=" + code);
                return null;
            }
            if ("onNetworkRequest".equals(name)) {
                String url = args != null && args.length > 1 ? String.valueOf(args[1]) : "";
                return Boolean.valueOf(url.startsWith("file:///") || url.startsWith("data:")
                        || url.startsWith("blob:"));
            }
            if ("onEnforcePublicKey".equals(name)) {
                return null;
            }
            if ("onCreateChild".equals(name)) {
                return args != null && args.length > 0 ? args[0] : null;
            }
            if ("onBeginLoad".equals(name)) {
                wuPrimed = false;
                wuLastPrimeMillis = 0L;
                return null;
            }
            if ("onFinishLoad".equals(name)) {
                boolean main = args != null && args.length > 2 && args[2] instanceof Boolean
                        && ((Boolean) args[2]).booleanValue();
                if (main) {
                    webUiPrimeEvents();
                }
                return null;
            }
        } catch (Throwable t) {
            webUiFail("listener " + name, t);
            return null;
        }
        return webUiDefaultValue(method);
    }

    /** The single bound JS function: answers payload requests and mirrors route pushes. */
    private static void webUiBridgeInvoke(Object[] args) {
        Object promise = args != null && args.length > 0 ? args[0] : null;
        String boundName = args != null && args.length > 1 ? String.valueOf(args[1]) : "";
        String[] jsArgs = args != null && args.length > 3 && args[3] instanceof String[]
                ? (String[]) args[3] : new String[0];
        if (webUiBridgeCount < WU_BRIDGE_LOG_MAX) {
            webUiBridgeCount++;
            webUiLog("bridge " + boundName + " " + java.util.Arrays.toString(jsArgs));
        }
        String reply = "{}";
        try {
            if (jsArgs.length >= 2 && "requestPayload".equals(jsArgs[0])) {
                String payload = webUiPayload(jsArgs[1],
                        jsArgs.length > 2 ? jsArgs[2] : null);
                reply = payload == null ? "null" : payload;
            } else if (jsArgs.length >= 2 && "serverDiscovery".equals(jsArgs[0])) {
                reply = webUiServerDiscoveryInvoke(jsArgs[1], jsArgs);
            } else if (jsArgs.length >= 2 && "serverPing".equals(jsArgs[0])) {
                if ("ping".equals(jsArgs[1])) {
                    webUiQueueServerPing(jsArgs.length > 2 ? jsArgs[2] : null);
                }
                reply = "null";
            } else if (jsArgs.length >= 2 && "setActiveRoute".equals(jsArgs[0])) {
                webUiPushRoute(jsArgs[1]);
            } else if (jsArgs.length >= 3 && "setWindowState".equals(jsArgs[0])) {
                webUiNoteWindowState(jsArgs);
                reply = "null";
            } else if (jsArgs.length >= 3 && "setSortState".equals(jsArgs[0])) {
                webUiNoteSortState(jsArgs[1], jsArgs[2]);
                reply = "null";
            } else if (jsArgs.length >= 2 && "setQuickNavigationState".equals(jsArgs[0])) {
                webUiNoteQuickNavigation(jsArgs[1]);
                reply = "null";
            } else if (jsArgs.length >= 1
                    && ("setToastsVisible".equals(jsArgs[0]) || "setAllowKeybinds".equals(jsArgs[0])
                            || "setPickingColor".equals(jsArgs[0])
                            || "hideOverlay".equals(jsArgs[0])
                            || "playClickSound".equals(jsArgs[0]))) {
                reply = "null";
            }
        } catch (Throwable t) {
            webUiLog("bridge error: " + t);
        }
        if (promise != null) {
            try {
                wuPromiseResolveMethod.invoke(promise, reply);
            } catch (Throwable t) {
                // Already-completed promises are routine; never disable webui for one.
                webUiLog("resolve failed: " + t);
            }
        }
    }

    /** Queues a route event the way the host pushes it (window.lunarInternalAccept). */
    private static void webUiPushRoute(String route) {
        if (route == null || route.length() > 256) {
            return;
        }
        long now = System.currentTimeMillis();
        if (route.equals(wuLastRoute) && now - wuLastRouteMillis < 1000L) {
            return;
        }
        wuLastRoute = route;
        wuLastRouteMillis = now;
        wuPendingRoute = route;
        wuRoutePending = true;
    }

    /** Evaluates the queued route outside the bridge callback. */
    private static void webUiFlushRoute() {
        if (!wuRoutePending) {
            return;
        }
        wuRoutePending = false;
        String route = wuPendingRoute;
        wuPendingRoute = null;
        if (route != null) {
            webUiEvalNoResult("window.lunarInternalAccept && window.lunarInternalAccept('route',"
                    + " {route: " + webUiJsonString(route) + ", state: {}});");
        }
    }

    /** Minimal JSON string literal, bounded by the caller. */
    private static String webUiJsonString(String value) {
        StringBuilder out = new StringBuilder(value.length() + 2);
        out.append('"');
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"': out.append("\\\""); break;
                case '\\': out.append("\\\\"); break;
                case '\n': out.append("\\n"); break;
                case '\r': out.append("\\r"); break;
                case '\t': out.append("\\t"); break;
                default:
                    if (c < ' ') {
                        out.append("\\u");
                        String hex = Integer.toHexString(c);
                        for (int p = hex.length(); p < 4; p++) {
                            out.append('0');
                        }
                        out.append(hex);
                    } else {
                        out.append(c);
                    }
                    break;
            }
        }
        out.append('"');
        return out.toString();
    }

    private static void webUiEvalNoResult(String js) {
        if (wuBrowser == null || wuBrowserEvalNoResultMethod == null) {
            return;
        }
        try {
            wuBrowserEvalNoResultMethod.invoke(wuBrowser, js);
        } catch (Throwable t) {
            webUiLog("eval failed: " + t);
        }
    }

    /**
     * Payload providers, ported from the spike (research/132 fixes 5-8). The reply string is
     * dispatched straight into the slice reducer as {@code action.payload}, so it must be
     * the payload object itself - never wrapped in {"payload": ...}. Unknown names return
     * null, which the client skips, leaving the slice on its designed initial state.
     */
    private static String webUiPayload(String name) {
        return webUiPayload(name, null);
    }

    /**
     * Payload provider with the provider argument ({@code hudModProperty-fps} style
     * subscriptions pass the mod id as the second request argument).
     */
    private static String webUiPayload(String name, String argument) {
        if (name == null) {
            return null;
        }
        if ("hudModMetadata".equals(name) && argument != null) {
            try {
                String id = truncate(argument.trim(), MAX_MENU_ID_LENGTH);
                if ("fps".equalsIgnoreCase(id)) {
                    return "{\"metadata\":{\"fps\":" + fps + "}}";
                }
            } catch (Throwable ignored) {
                // no game state in a headless host
            }
            return "{\"metadata\":{}}";
        }
        if ("hudModProperty".equals(name) && argument != null) {
            try {
                int index = hudIndexOfMod(argument.trim());
                if (index < 0) {
                    return "{}";
                }
                return "{\"x\":" + webUiNumber(hudElementX[index]) + ",\"y\":"
                        + webUiNumber(hudElementY[index]) + ",\"scale\":"
                        + webUiNumber(hudGetScale(index)) + ",\"position\":"
                        + webUiJsonString(webUiSnakeAnchor(getHudElementAnchor(argument.trim())))
                        + "}";
            } catch (Throwable ignored) {
                return "{}";
            }
        }
        if (name == null) {
            return null;
        }
        if ("metadata".equals(name)) {
            return "{\"lunarInfo\":{\"branch\":\"unknown\",\"fullGitHash\":\"\","
                    + "\"production\":false,\"sentrySendErrors\":false,"
                    + "\"minecraftVersionStr\":\"1.8.9\",\"minecraftVersion\":47,"
                    + "\"version\":\"\",\"scale\":1,\"uiBranch\":\"unknown\","
                    + "\"uiGitHash\":\"\",\"modern\":false,\"legacy\":true},"
                    + "\"loaded\":true,\"topbarVisible\":false}";
        }
        if ("friends".equals(name)) {
            return "{\"friends\":[],\"friendRequests\":[],"
                    + "\"discord\":{\"isLinked\":false,\"isInCommunity\":false}}";
        }
        if ("conversations".equals(name)) {
            return "{\"threads\":[],\"service\":{\"participantLimit\":0,"
                    + "\"totalConversations\":0,\"maxMessageLength\":0,"
                    + "\"stickerPacks\":[],\"emojiCategories\":[]}}";
        }
        if ("accounts".equals(name)) {
            return webUiAccountsJson();
        }
        if ("mods".equals(name)) {
            return webUiModsJson();
        }
        if ("settings".equals(name)) {
            return webUiSettingsJson();
        }
        if ("uiState".equals(name)) {
            return webUiBuildUiState();
        }
        if ("language".equals(name)) {
            return webUiLanguageJson();
        }
        if ("assetsClient".equals(name)) {
            return webUiAssetsClientJson();
        }
        if ("profiles".equals(name) || "profile".equals(name)) {
            return webUiProfilesJson();
        }
        if ("notification".equals(name)) {
            return "{\"notifications\":[]}";
        }
        if ("hostedWorlds".equals(name)) {
            return "{\"isHostingWorld\":false,\"isInSomeonesHostedWorld\":false,"
                    + "\"whitelistedUUIDs\":[],\"players\":[],\"title\":\"\","
                    + "\"description\":\"\"}";
        }
        if ("waypoints".equals(name)) {
            return "{\"waypoints\":{},\"groups\":[],\"server\":\"\",\"loadedWorld\":\"\","
                    + "\"knownDimensions\":{},\"activeSortIndex\":0}";
        }
        if ("colors".equals(name)) {
            return "{\"colors\":[]}";
        }
        if ("blogPosts".equals(name)) {
            return "{\"blogPosts\":[]}";
        }
        if ("homeNavigation".equals(name)) {
            return "[]";
        }
        if ("homeRadio".equals(name)) {
            return "{\"currentSong\":\"\",\"musicPlaying\":false,\"volume\":0}";
        }
        if ("store".equals(name)) {
            return "{\"coins\":0}";
        }
        if ("outfits".equals(name)) {
            return "{\"outfits\":[],\"defaultOutfitId\":null}";
        }
        if ("lunarPlus".equals(name)) {
            return webUiLunarPlusJson();
        }
        if ("badges".equals(name)) {
            return "{\"ownedBadges\":[]}";
        }
        if ("cosmetics".equals(name)) {
            return "{\"types\":[],\"ownedCosmetics\":[],\"equippedCosmetics\":[],"
                    + "\"colors\":[],\"tags\":[],\"hiddenTypes\":[],"
                    + "\"unsupportedCosmeticTypes\":[],\"unsupportedOffHandTypes\":[],"
                    + "\"unsupportedItemMaterials\":[]}";
        }
        if ("emotes".equals(name)) {
            return "{\"ownedEmotes\":[],\"equippedEmotes\":[],\"freeLunarPlusEmote\":false,"
                    + "\"ownsLunarPlusEmote\":false}";
        }
        if ("sprays".equals(name)) {
            return "{\"ownedSprays\":[],\"equippedSprays\":[],\"freeLunarPlusSpray\":false,"
                    + "\"ownsLunarPlusSpray\":false}";
        }
        if ("savedSkins".equals(name)) {
            return webUiSavedSkinsJson();
        }
        if ("styngr".equals(name)) {
            return webUiStyngrJson();
        }
        if ("rewind".equals(name)) {
            return "{\"previewMode\":true,\"playhead\":0,\"paused\":false,"
                    + "\"dragging\":false,\"quickView\":false,\"ruleOfThirdsOverlay\":false,"
                    + "\"quartersOverlay\":false,\"rendering\":false,\"panelX\":0,"
                    + "\"panelY\":0,\"progress\":0}";
        }
        if ("rewindTimelinesList".equals(name)) {
            return "{\"timelines\":[]}";
        }
        if ("rewindPacks".equals(name)) {
            return "[]";
        }
        if ("rewindMedia".equals(name)) {
            return "{\"media\":[]}";
        }
        if ("rewindExport".equals(name)) {
            return "{\"properties\":[],\"timelines\":[],\"downloading\":false,"
                    + "\"downloadProgress\":0,\"downloadMessage\":\"\",\"encoders\":false}";
        }
        if ("rewindDev".equals(name)) {
            return "{\"enabled\":false,\"tick\":0,\"inputTicks\":[],\"inputMetadata\":\"\"}";
        }
        if ("rewindProperties".equals(name)) {
            return "{\"properties\":[],\"availableProperties\":[],\"showMods\":false,"
                    + "\"hideKeyframeControls\":false,\"canRedo\":false,\"canUndo\":false}";
        }
        if ("rewindTimeline".equals(name)) {
            return "{\"selectedLayer\":\"\",\"additionalSelectedLayers\":[],\"links\":[]}";
        }
        if ("rewindCreateProject".equals(name)) {
            return "{\"options\":[]}";
        }
        if ("rewindInteraction".equals(name)) {
            return "{}";
        }
        if ("cosmeticPreview".equals(name)) {
            return "null";
        }
        if ("skyblock".equals(name)) {
            return "{\"loaded\":true,\"spiritLeap\":{\"defaultMapView\":\"map\","
                    + "\"wheelLayout\":\"cardinal\",\"classOrder\":[],\"quickLeapScale\":1,"
                    + "\"alwaysTint\":false,\"lockClassPositions\":false,\"hoverPop\":true,"
                    + "\"hideSettings\":false,\"classColors\":{}},\"isOnSkyBlock\":false,"
                    + "\"locationId\":\"NONE\",\"locations\":[]}";
        }
        return null;
    }

    /**
     * Verbatim shape of Lunar's own window.lunar shim (fiqkzbejvrojso.oddxiiulnqffam): an
     * event bus on a <b> element plus a Proxy whose unknown properties become calls into the
     * bound lunarInternalInvoke function.
     */
    private static final String WU_SHIM =
            "if (!window.lunarInternalAccept) (function() {"
            + " let eventBus = document.createElement(\"b\");"
            + " window.lunarInternalAccept = function(name, data) {"
            + " eventBus.dispatchEvent(new CustomEvent(name, {detail: data})); };"
            + " window.lunarReady = true;"
            + " window.lunar = new Proxy({"
            + " subscribe(name, cb) { eventBus.addEventListener(name, cb); },"
            + " unsubscribe(name, cb) { eventBus.removeEventListener(name, cb); }"
            + " }, { get(obj, prop) {"
            + " if (obj.hasOwnProperty(prop)) return obj[prop];"
            + " return async (...args) => {"
            + " let val = window[`lunarInternalInvoke`](prop, ...args);"
            + " if (typeof val === 'symbol') return \"\";"
            + " return val; }; } });"
            + "})();";

    /** GraphicsDriver proxy: CPU capture of every binding upload, bounded and fail-soft. */
    private static Object webUiGpuInvoke(Object proxy, java.lang.reflect.Method method,
            Object[] args) {
        String name = method.getName();
        Object object = webUiProxyObjectMethod(proxy, name, args, "ojbs-webui-gpu");
        if (object != null || "equals".equals(name) || "hashCode".equals(name)
                || "toString".equals(name)) {
            return object;
        }
        try {
            synchronized (WU_LOCK) {
                if ("createTexture".equals(name)) {
                    return Integer.valueOf(webUiGpuCreateTexture());
                }
                if ("deleteTexture".equals(name)) {
                    webUiGpuDeleteTexture(webUiIntArg(args, 0));
                    return null;
                }
                if ("allocateTextureData".equals(name)) {
                    webUiGpuAllocate(webUiIntArg(args, 0), webUiIntArg(args, 1),
                            webUiIntArg(args, 2), webUiBufferArg(args, 3), webUiIntArg(args, 4));
                    return null;
                }
                if ("uploadToTexture".equals(name)) {
                    webUiGpuUpload(webUiIntArg(args, 0), webUiIntArg(args, 1),
                            webUiIntArg(args, 2), webUiIntArg(args, 3), webUiIntArg(args, 4),
                            webUiIntArg(args, 5), webUiIntArg(args, 6), webUiBufferArg(args, 7),
                            webUiIntArg(args, 8));
                    return null;
                }
                if ("readTexture".equals(name)) {
                    webUiGpuRead(webUiIntArg(args, 0), webUiIntArg(args, 1),
                            webUiIntArg(args, 2), webUiIntArg(args, 3), webUiIntArg(args, 4),
                            webUiBufferArg(args, 5), webUiIntArg(args, 6));
                    return null;
                }
            }
        } catch (Throwable t) {
            // A malformed upload is dropped; the browser keeps its last good frame.
        }
        return webUiDefaultValue(method);
    }

    private static int webUiIntArg(Object[] args, int index) {
        return args != null && index < args.length && args[index] instanceof Integer
                ? ((Integer) args[index]).intValue() : 0;
    }

    private static ByteBuffer webUiBufferArg(Object[] args, int index) {
        return args != null && index < args.length && args[index] instanceof ByteBuffer
                ? (ByteBuffer) args[index] : null;
    }

    private static int webUiGpuCreateTexture() {
        int id = wuTexNextId++;
        if (wuTexCount < WU_TEX_MAX) {
            int slot = wuTexCount++;
            wuTexId[slot] = id;
            wuTexBytes[slot] = null;
            wuTexWidth[slot] = 0;
            wuTexHeight[slot] = 0;
            wuTexStride[slot] = 0;
            wuTexDirty[slot] = false;
        }
        return id;
    }

    private static void webUiGpuDeleteTexture(int id) {
        int slot = webUiTextureSlot(id);
        if (slot >= 0) {
            wuTexBytes[slot] = null;
            wuTexWidth[slot] = 0;
            wuTexHeight[slot] = 0;
            wuTexStride[slot] = 0;
            wuTexDirty[slot] = false;
        }
    }

    private static void webUiGpuAllocate(int id, int width, int height, ByteBuffer src,
            int stride) {
        int slot = webUiTextureSlot(id);
        if (slot < 0 || width <= 0 || height <= 0) {
            return;
        }
        int w = Math.min(width, WU_MAX_DIMENSION);
        int h = Math.min(height, WU_MAX_DIMENSION);
        int st = stride <= 0 ? w * 4 : stride;
        if (st < w * 4) {
            st = w * 4;
        }
        long bytes = (long) st * (long) h;
        if (bytes <= 0L || bytes > WU_TEX_MAX_BYTES) {
            wuTexBytes[slot] = null;
            return;
        }
        wuTexWidth[slot] = w;
        wuTexHeight[slot] = h;
        wuTexStride[slot] = st;
        wuTexBytes[slot] = new byte[(int) bytes];
        wuTexDirty[slot] = true;
        if (src != null) {
            webUiGpuUpload(id, 0, st, 0, 0, w, h, src, src.position());
        }
    }

    /**
     * Copies one upload into the capture buffer. Argument order is the binding's:
     * {@code (texture, level, stride, x, y, w, h, src, offset)} (research/132 §2.3).
     * Incremental uploads (stride 0 + offset) are handled the same way the spike did.
     */
    private static void webUiGpuUpload(int id, int level, int stride, int x, int y, int w,
            int h, ByteBuffer src, int offset) {
        int slot = webUiTextureSlot(id);
        if (slot < 0 || level != 0 || src == null || w <= 0 || h <= 0) {
            return;
        }
        byte[] target = wuTexBytes[slot];
        if (target == null) {
            return;
        }
        int textureWidth = wuTexWidth[slot];
        int textureHeight = wuTexHeight[slot];
        int textureStride = wuTexStride[slot];
        if (x < 0 || y < 0 || x + w > textureWidth || y + h > textureHeight) {
            return;
        }
        int srcStride = stride <= 0 ? textureStride : stride;
        ByteBuffer source = src.duplicate();
        int capacity = source.capacity();
        int base = offset;
        long lastEnd = (long) base + (long) (h - 1) * (long) srcStride + (long) w * 4L;
        if (base < 0 || lastEnd > capacity) {
            // The binding reports a stale offset on incremental full-frame uploads
            // (stride 0, offset = one texture row). If the offset cannot address the
            // whole rect, the frame is the buffer from its start.
            base = 0;
        }
        if (wuTrace && wuUploads < 4) {
            webUiLog("upload id=" + id + " level=" + level + " stride=" + stride + " x=" + x
                    + " y=" + y + " w=" + w + " h=" + h + " off=" + offset
                    + " base=" + base + " rem=" + source.remaining() + " cap=" + capacity);
        }
        for (int row = 0; row < h; row++) {
            long srcOffset = (long) base + (long) row * (long) srcStride;
            long dstOffset = (long) (y + row) * (long) textureStride + (long) x * 4L;
            if (srcOffset < 0L || srcOffset + (long) w * 4L > capacity
                    || dstOffset < 0L || dstOffset + (long) w * 4L > target.length) {
                return;
            }
            source.position((int) srcOffset);
            source.get(target, (int) dstOffset, w * 4);
        }
        wuTexDirty[slot] = true;
        wuUploads++;
    }

    private static void webUiGpuRead(int id, int x, int y, int w, int h, ByteBuffer dst,
            int stride) {
        int slot = webUiTextureSlot(id);
        if (slot < 0 || dst == null || w <= 0 || h <= 0) {
            return;
        }
        byte[] source = wuTexBytes[slot];
        if (source == null) {
            return;
        }
        int textureStride = wuTexStride[slot];
        int dstStride = stride <= 0 ? w * 4 : stride;
        ByteBuffer target = dst.duplicate();
        int capacity = target.capacity();
        for (int row = 0; row < h; row++) {
            long srcOffset = (long) (y + row) * (long) textureStride + (long) x * 4L;
            long dstOffset = (long) row * (long) dstStride;
            if (srcOffset < 0L || srcOffset + (long) w * 4L > source.length
                    || dstOffset < 0L || dstOffset + (long) w * 4L > capacity) {
                return;
            }
            target.position((int) dstOffset);
            target.put(source, (int) srcOffset, w * 4);
        }
    }

    private static int webUiTextureSlot(int id) {
        for (int i = 0; i < wuTexCount; i++) {
            if (wuTexId[i] == id) {
                return i;
            }
        }
        return -1;
    }

    /** Keeps the native browser viewport at the element's display-pixel size. */
    private static void webUiMaybeResize(int pixelWidth, int pixelHeight) {
        int w = pixelWidth < WU_MIN_BROWSER ? WU_MIN_BROWSER
                : (pixelWidth > WU_MAX_BROWSER_WIDTH ? WU_MAX_BROWSER_WIDTH : pixelWidth);
        int h = pixelHeight < WU_MIN_BROWSER ? WU_MIN_BROWSER
                : (pixelHeight > WU_MAX_BROWSER_HEIGHT ? WU_MAX_BROWSER_HEIGHT : pixelHeight);
        if (Math.abs(w - wuBrowserWidth) <= 2 && Math.abs(h - wuBrowserHeight) <= 2) {
            return;
        }
        wuBrowserWidth = w;
        wuBrowserHeight = h;
        try {
            if (wuBrowser != null && wuBrowserTriggerResizeMethod != null) {
                wuBrowserTriggerResizeMethod.invoke(wuBrowser, Integer.valueOf(w),
                        Integer.valueOf(h));
            }
        } catch (Throwable t) {
            webUiLog("resize failed: " + t);
        }
    }

    /**
     * Draws the captured browser frame as one textured quad in the HUD's display-pixel space.
     * The whole GL attribute set is pushed and popped, so the surrounding HUD pass keeps its
     * blend, texture, colour and enable state even when this throws.
     */
    private static void hudDrawWebUi(avn fr, float x, float y, int w, int h) {
        if (!webUiCanDraw()) {
            if (hudEditorOpen) {
                hudRoundedRect(x, y, w, h, 0.0f, 0x80000000);
                hudDrawLines(fr, WEBUI_ELEMENT, x, y, w, h);
            }
            return;
        }
        int slot = webUiTextureSlot(wuFrontTextureId);
        if (slot < 0) {
            return;
        }
        webUiMaybeResize(Math.round(hudRectW[WEBUI_ELEMENT]),
                Math.round(hudRectH[WEBUI_ELEMENT]));
        hudFlushSolid();
        GL11.glPushAttrib(-1);
        try {
            synchronized (WU_LOCK) {
                if (wuTexDirty[slot]) {
                    webUiUploadTexture(slot);
                    wuTexDirty[slot] = false;
                }
            }
            if (wuGlTexture == 0) {
                return;
            }
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glDisable(GL11.GL_CULL_FACE);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, wuGlTexture);
            GL11.glBegin(GL11.GL_QUADS);
            try {
                GL11.glTexCoord2f(0.0f, 0.0f);
                GL11.glVertex2f(x, y);
                GL11.glTexCoord2f(1.0f, 0.0f);
                GL11.glVertex2f(x + w, y);
                GL11.glTexCoord2f(1.0f, 1.0f);
                GL11.glVertex2f(x + w, y + h);
                GL11.glTexCoord2f(0.0f, 1.0f);
                GL11.glVertex2f(x, y + h);
            } finally {
                GL11.glEnd();
            }
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, 0);
        } catch (Throwable t) {
            webUiFail("draw", t);
        } finally {
            GL11.glPopAttrib();
        }
    }

    /** Swizzles the captured BGRA rows into tightly packed RGBA and uploads them. */
    private static void webUiUploadTexture(int slot) {
        int w = wuTexWidth[slot];
        int h = wuTexHeight[slot];
        int stride = wuTexStride[slot];
        byte[] bgra = wuTexBytes[slot];
        if (w <= 0 || h <= 0 || stride < w * 4 || bgra == null) {
            return;
        }
        long need = (long) w * (long) h * 4L;
        if (need <= 0L || need > WU_TEX_MAX_BYTES) {
            return;
        }
        int size = (int) need;
        if (wuRgbaScratch == null || wuRgbaScratch.length < size) {
            wuRgbaScratch = new byte[size];
        }
        int out = 0;
        for (int row = 0; row < h; row++) {
            int base = row * stride;
            for (int col = 0; col < w; col++) {
                int at = base + col * 4;
                wuRgbaScratch[out++] = bgra[at + 2];
                wuRgbaScratch[out++] = bgra[at + 1];
                wuRgbaScratch[out++] = bgra[at];
                wuRgbaScratch[out++] = bgra[at + 3];
            }
        }
        if (wuGlTexture == 0) {
            wuGlTexture = GL11.glGenTextures();
            wuGlWidth = 0;
            wuGlHeight = 0;
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, wuGlTexture);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER,
                    GL11.GL_NEAREST);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER,
                    GL11.GL_LINEAR);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL11.GL_CLAMP);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL11.GL_CLAMP);
        } else {
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, wuGlTexture);
        }
        if (wuGlBuffer == null || wuGlBuffer.capacity() < size) {
            wuGlBuffer = BufferUtils.createByteBuffer(size);
        }
        wuGlBuffer.clear();
        wuGlBuffer.put(wuRgbaScratch, 0, size);
        wuGlBuffer.flip();
        if (wuGlWidth != w || wuGlHeight != h) {
            GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, w, h, 0, GL11.GL_RGBA,
                    GL11.GL_UNSIGNED_BYTE, wuGlBuffer);
            wuGlWidth = w;
            wuGlHeight = h;
        } else {
            GL11.glTexSubImage2D(GL11.GL_TEXTURE_2D, 0, 0, 0, w, h, GL11.GL_RGBA,
                    GL11.GL_UNSIGNED_BYTE, wuGlBuffer);
        }
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, 0);
    }

    // ---- Web UI host state: payloads and the data:* event stream -------------------------

    /** Queues one {@code data:<name>} event, coalescing by name and bounded by the ring. */
    private static void webUiQueueEvent(String name, String payload) {
        if (name == null || payload == null) {
            return;
        }
        for (int i = 0; i < wuEventCount; i++) {
            if (name.equals(wuEventNames[i])) {
                wuEventPayloads[i] = payload;
                return;
            }
        }
        if (wuEventCount >= WU_EVENT_MAX) {
            for (int i = 0; i < WU_EVENT_MAX - 1; i++) {
                wuEventNames[i] = wuEventNames[i + 1];
                wuEventPayloads[i] = wuEventPayloads[i + 1];
            }
            wuEventCount = WU_EVENT_MAX - 1;
        }
        wuEventNames[wuEventCount] = name;
        wuEventPayloads[wuEventCount] = payload;
        wuEventCount++;
    }

    /** Evaluates the queued events outside any bridge callback. */
    private static void webUiFlushEvents() {
        long now = System.currentTimeMillis();
        if (wuPrimed && now < wuPrimeUntilMillis) {
            // Providers subscribe when their React components mount, after the page's
            // load event. Re-sending the burst for a few seconds makes delivery
            // independent of that mount timing; events are idempotent.
            webUiPrimeEvents();
        }
        if (wuUiStateDirty) {
            wuUiStateDirty = false;
            webUiQueueEvent("uiState", webUiBuildUiState());
        }
        while (wuEventCount > 0) {
            String name = wuEventNames[0];
            String payload = wuEventPayloads[0];
            for (int i = 0; i < wuEventCount - 1; i++) {
                wuEventNames[i] = wuEventNames[i + 1];
                wuEventPayloads[i] = wuEventPayloads[i + 1];
            }
            wuEventCount--;
            webUiEvalNoResult("window.lunarInternalAccept && window.lunarInternalAccept("
                    + webUiJsonString("data:" + name) + ", " + payload + ");");
        }
        webUiFlushRawEvents();
    }

    /**
     * First host payload burst after the page finishes loading: the values every provider
     * subscribes to, plus the home route's event-driven menu data. Real Lunar streams these
     * with {@code data:<name>} events; the shapes here are the minimal valid ones its
     * reducers accept.
     */
    private static void webUiPrimeEvents() {
        long now = System.currentTimeMillis();
        if (!wuPrimed) {
            wuPrimed = true;
            wuPrimeUntilMillis = now + 5000L;
        }
        if (wuLastPrimeMillis != 0L && now - wuLastPrimeMillis < 500L) {
            return;
        }
        wuLastPrimeMillis = now;
        webUiSeedWindows();
        webUiQueueEvent("language", webUiLanguageJson());
        webUiQueueEvent("profiles", webUiProfilesJson());
        webUiQueueEvent("mods", webUiModsJson());
        webUiQueueEvent("hudModMetadata-fps", webUiPayload("hudModMetadata", "fps"));
        webUiQueueEvent("hudModProperty-fps", webUiPayload("hudModProperty", "fps"));
        webUiQueueEvent("settings", webUiSettingsJson());
        webUiQueueEvent("assetsClient", webUiAssetsClientJson());
        webUiQueueEvent("metadata", webUiPayload("metadata"));
        webUiQueueEvent("accounts", webUiAccountsJson());
        webUiQueueEvent("homeButtons", webUiHomeButtonsJson());
        webUiQueueEvent("homeTheme", webUiHomeThemeJson());
        webUiQueueEvent("homeNavigation", "[]");
        webUiQueueEvent("homeRadio", "{\"currentSong\":\"\",\"musicPlaying\":false,\"volume\":0}");
        webUiQueueEvent("promotion", "{\"promotions\":[]}");
        webUiQueueSocial();
        webUiQueueEvent("blogPosts", "{\"blogPosts\":[]}");
        webUiQueueEvent("alerts", "{\"alerts\":[]}");
        webUiQueueEvent("store", "{\"coins\":0}");
        webUiQueueEvent("outfits", "{\"outfits\":[],\"defaultOutfitId\":null}");
        webUiQueueEvent("lunarPlus", "{\"lunarPlus\":{\"isLunarPlus\":false,"
                + "\"logoColor\":\"#FFF\",\"plusColor\":\"#000000\"}}");
        wuUiStateDirty = false;
        webUiQueueEvent("uiState", webUiBuildUiState());
    }

    private static void webUiQueueSocial() {
        webUiQueueEvent("socialMedia", "{\"connected\":false,\"socials\":[]}");
    }

    /** Seeds the uiState window map from what the helper knows is on screen right now. */
    private static void webUiSeedWindows() {
        try {
            ave mc = ave.A();
            if (mc == null) {
                return;
            }
            if (mc.m instanceof OjbsScreen) {
                webUiSeedWindow("modmenu", mc.d, mc.e, 0, 0, true);
            }
            if (hudEditorOpen) {
                webUiSeedWindow("hud-editor", mc.d, mc.e, 0, 0, true);
            }
            if (chatInputOpen) {
                webUiSeedWindow("chat", 320, 180, 20, mc.e - 200, true);
            }
            if (hudRectW[WEBUI_ELEMENT] > 0.0f) {
                webUiSeedWindow("webui", Math.round(hudRectW[WEBUI_ELEMENT]),
                        Math.round(hudRectH[WEBUI_ELEMENT]), Math.round(hudRectX[WEBUI_ELEMENT]),
                        Math.round(hudRectY[WEBUI_ELEMENT]), true);
            }
        } catch (Throwable ignored) {
            // No game state in a headless host: the window map simply stays empty.
        }
    }

    private static int webUiWindowSlot(String id) {
        for (int i = 0; i < wuWindowCount; i++) {
            if (id.equals(wuWindowIds[i])) {
                return i;
            }
        }
        int slot;
        if (wuWindowCount < WU_WINDOW_MAX) {
            slot = wuWindowCount++;
        } else {
            slot = 0; // bounded: reuse the first slot once the table is full
        }
        wuWindowIds[slot] = id;
        wuWindowHasWidth[slot] = false;
        wuWindowHasHeight[slot] = false;
        wuWindowHasX[slot] = false;
        wuWindowHasY[slot] = false;
        wuWindowHasFullscreen[slot] = false;
        wuWindowHasShown[slot] = false;
        return slot;
    }

    private static void webUiSeedWindow(String id, int width, int height, int x, int y,
            boolean shown) {
        int slot = webUiWindowSlot(id);
        wuWindowWidth[slot] = width;
        wuWindowHeight[slot] = height;
        wuWindowX[slot] = x;
        wuWindowY[slot] = y;
        wuWindowHasWidth[slot] = true;
        wuWindowHasHeight[slot] = true;
        wuWindowHasX[slot] = true;
        wuWindowHasY[slot] = true;
        wuWindowShown[slot] = shown;
        wuWindowHasShown[slot] = true;
    }

    /**
     * setWindowState(id, width, height, x, y, fullscreen, shown) from the page, mirroring
     * Lunar's gpjbqlsdmpzxwg#pddrrrdrteyquw. Null/undefined fields are omitted, not zeroed.
     */
    private static void webUiNoteWindowState(String[] args) {
        if (args.length < 2) {
            return;
        }
        String id = sanitizeDisplay(args[1], WU_ID_MAX);
        if (id == null) {
            return;
        }
        int slot = webUiWindowSlot(id);
        Double number;
        number = args.length > 2 ? webUiParseDouble(args[2]) : null;
        if (number != null) {
            wuWindowWidth[slot] = number.doubleValue();
            wuWindowHasWidth[slot] = true;
        }
        number = args.length > 3 ? webUiParseDouble(args[3]) : null;
        if (number != null) {
            wuWindowHeight[slot] = number.doubleValue();
            wuWindowHasHeight[slot] = true;
        }
        number = args.length > 4 ? webUiParseDouble(args[4]) : null;
        if (number != null) {
            wuWindowX[slot] = number.doubleValue();
            wuWindowHasX[slot] = true;
        }
        number = args.length > 5 ? webUiParseDouble(args[5]) : null;
        if (number != null) {
            wuWindowY[slot] = number.doubleValue();
            wuWindowHasY[slot] = true;
        }
        Boolean flag = args.length > 6 ? webUiParseBoolean(args[6]) : null;
        if (flag != null) {
            wuWindowFullscreen[slot] = flag.booleanValue();
            wuWindowHasFullscreen[slot] = true;
        }
        flag = args.length > 7 ? webUiParseBoolean(args[7]) : null;
        if (flag != null) {
            wuWindowShown[slot] = flag.booleanValue();
            wuWindowHasShown[slot] = true;
        }
        wuUiStateDirty = true;
    }

    private static void webUiNoteSortState(String id, String value) {
        String key = sanitizeDisplay(id, WU_ID_MAX);
        String sort = sanitizeDisplay(value, WU_ID_MAX);
        if (key == null || sort == null) {
            return;
        }
        for (int i = 0; i < wuSortCount; i++) {
            if (key.equals(wuSortIds[i])) {
                wuSortValues[i] = sort;
                wuUiStateDirty = true;
                return;
            }
        }
        if (wuSortCount >= WU_SORT_MAX) {
            return;
        }
        wuSortIds[wuSortCount] = key;
        wuSortValues[wuSortCount] = sort;
        wuSortCount++;
        wuUiStateDirty = true;
    }

    private static void webUiNoteQuickNavigation(String json) {
        if (json == null) {
            return;
        }
        String value = json.trim();
        if (value.length() < 2 || value.length() > WU_QUICK_NAV_MAX
                || value.charAt(0) != '{' || value.charAt(value.length() - 1) != '}') {
            return;
        }
        wuQuickNavigation = value;
        wuUiStateDirty = true;
    }

    private static Double webUiParseDouble(String value) {
        if (value == null) {
            return null;
        }
        String text = value.trim();
        if (text.length() == 0 || "null".equals(text) || "undefined".equals(text)) {
            return null;
        }
        try {
            double parsed = Double.parseDouble(text);
            if (Double.isNaN(parsed) || Double.isInfinite(parsed)) {
                return null;
            }
            return Double.valueOf(parsed);
        } catch (NumberFormatException ignored) {
            return null;
        }
    }

    private static Boolean webUiParseBoolean(String value) {
        if (value == null) {
            return null;
        }
        String text = value.trim();
        if ("true".equalsIgnoreCase(text)) {
            return Boolean.TRUE;
        }
        if ("false".equalsIgnoreCase(text)) {
            return Boolean.FALSE;
        }
        return null;
    }

    /** The uiState payload: window geometry the page persisted, sorts and quick navigation. */
    private static String webUiBuildUiState() {
        StringBuilder out = new StringBuilder(512);
        out.append("{\"windows\":{");
        boolean first = true;
        for (int i = 0; i < wuWindowCount; i++) {
            String id = wuWindowIds[i];
            if (id == null) {
                continue;
            }
            boolean any = wuWindowHasWidth[i] || wuWindowHasHeight[i] || wuWindowHasX[i]
                    || wuWindowHasY[i] || wuWindowHasFullscreen[i] || wuWindowHasShown[i];
            if (!any) {
                continue;
            }
            if (!first) {
                out.append(',');
            }
            first = false;
            out.append(webUiJsonString(id)).append(":{");
            boolean field = true;
            if (wuWindowHasWidth[i]) {
                out.append("\"width\":").append(webUiNumber(wuWindowWidth[i]));
                field = false;
            }
            if (wuWindowHasHeight[i]) {
                if (!field) {
                    out.append(',');
                }
                out.append("\"height\":").append(webUiNumber(wuWindowHeight[i]));
                field = false;
            }
            if (wuWindowHasX[i]) {
                if (!field) {
                    out.append(',');
                }
                out.append("\"x\":").append(webUiNumber(wuWindowX[i]));
                field = false;
            }
            if (wuWindowHasY[i]) {
                if (!field) {
                    out.append(',');
                }
                out.append("\"y\":").append(webUiNumber(wuWindowY[i]));
                field = false;
            }
            if (wuWindowHasFullscreen[i]) {
                if (!field) {
                    out.append(',');
                }
                out.append("\"fullscreen\":").append(wuWindowFullscreen[i]);
                field = false;
            }
            if (wuWindowHasShown[i]) {
                if (!field) {
                    out.append(',');
                }
                out.append("\"shown\":").append(wuWindowShown[i]);
            }
            out.append('}');
        }
        out.append("},\"sorts\":{");
        for (int i = 0; i < wuSortCount; i++) {
            if (i > 0) {
                out.append(',');
            }
            out.append(webUiJsonString(wuSortIds[i])).append(':')
                    .append(webUiJsonString(wuSortValues[i]));
        }
        out.append('}');
        if (wuQuickNavigation != null) {
            out.append(",\"quickNavigation\":").append(wuQuickNavigation);
        }
        out.append('}');
        return out.toString();
    }

    /** JSON number, integral values without the trailing .0. */
    private static String webUiNumber(double value) {
        if (value == Math.rint(value) && Math.abs(value) < 1.0e15) {
            return Long.toString((long) value);
        }
        return Double.toString(value);
    }

    /**
     * English strings for the keys the host emits; Pm falls back to the key itself. The map is
     * Lunar's own en_US tree (lang/lunar/en_US.json, shipped in lunar-lang.jar), pruned to the
     * sections the HTML UI reads and bounded to {@link #WU_LANG_MAX_BYTES}. {@code defaultLang}
     * stays the small built-in map so one reply never carries the tree twice.
     */
    private static String webUiLanguageJson() {
        String map = webUiLanguageMap();
        if (map == null) {
            map = webUiLanguageFallback();
        }
        return "{\"active\":\"en_US\",\"default\":\"en_US\",\"available\":[\"en_US\"],"
                + "\"forceUnicode\":false,\"japaneseGlyphVariants\":false,\"lang\":" + map
                + ",\"defaultLang\":" + webUiLanguageFallback() + "}";
    }

    /** Hand-written fallback for the handful of keys the host emitted before the lang tree. */
    private static String webUiLanguageFallback() {
        return "{\"gui\":{\"components\":{\"singleplayer\":\"Singleplayer\","
                + "\"multiplayer\":\"Multiplayer\",\"discover\":\"Discover\"}},"
                + "\"settings\":{\"labels\":{\"store\":\"Store\"}},"
                + "\"main_menu\":{\"themes\":{\"storeOpenedTitle\":\"Store\","
                + "\"storeOpenedMessage\":\"Opening the store...\","
                + "\"storeFailedTitle\":\"Store unavailable\","
                + "\"storeFailedMessage\":\"Could not open the store\"}}}";
    }

    /** Mods payload from the pushed mod table, the same rows the menu screen reads. */
    private static String webUiModsJson() {
        StringBuilder out = new StringBuilder(1024);
        out.append("{\"details\":[");
        String[] table = modTable;
        int count = 0;
        for (int r = 0; r < table.length && count < MAX_MODS; r++) {
            String row = table[r];
            if (row == null) {
                continue;
            }
            String[] fields = row.split("\\|", -1);
            String id = fields.length > 0 ? fields[0].trim() : "";
            if (id.length() == 0) {
                continue;
            }
            if (count > 0) {
                out.append(',');
            }
            count++;
            String name = fields.length > 1 ? fields[1].trim() : id;
            boolean enabled = fields.length > 2 && "true".equalsIgnoreCase(fields[2].trim());
            String category = fields.length > 3 ? fields[3].trim() : "general";
            out.append("{\"id\":").append(webUiJsonString(truncate(id, MAX_MENU_ID_LENGTH)))
                    .append(",\"name\":").append(webUiJsonString(
                            truncate(name, MAX_MENU_NAME_LENGTH)))
                    .append(",\"enabled\":").append(enabled)
                    .append(",\"allowed\":true,\"category\":").append(webUiJsonString(
                            truncate(category, MAX_MENU_NAME_LENGTH)))
                    .append(",\"children\":[]}");
        }
        out.append("]}");
        return out.toString();
    }

    private static String webUiSettingsJson() {
        return "{\"general\":[],\"performance\":[],\"controls\":[],\"rewind\":[],"
                + "\"features\":" + webUiFeaturesJson() + ",\"settings\":{}}";
    }

    /** assetsclient state: server discovery ready over our bounded server list. */
    private static String webUiAssetsClientJson() {
        java.util.List<Object> saved = webUiSavedServers();
        java.util.List<Object> mapped = webUiMappingServers();
        int total = Math.min(WU_SERVER_MAX, saved.size() + mapped.size());
        return "{\"state\":\"ready\",\"cosmeticState\":\"disconnected\","
                + "\"serverDiscovery\":{\"state\":\"ready\",\"totalServers\":" + total
                + ",\"gameTypes\":" + webUiGameTypesJson(saved, mapped) + "},"
                + "\"allowFriendRequests\":true,\"lastSeenVisibility\":\"UNSPECIFIED\","
                + "\"cosmeticOwnershipVisibility\":\"UNSPECIFIED\",\"admin\":false,"
                + "\"friends\":[],\"friendRequests\":[],\"onlineStatus\":\"OFFLINE\","
                + "\"discord\":{\"isLinked\":false,\"isInCommunity\":false}}";
    }

    /** The profiles slice: Lunar's profile manager list, loaded so the shell stops waiting. */
    private static String webUiProfilesJson() {
        if (wuProfilesRead) {
            return wuProfilesJson;
        }
        wuProfilesRead = true;
        java.util.List<Object> profiles = new java.util.ArrayList<Object>();
        java.util.List<Object> defaults = new java.util.ArrayList<Object>();
        String active = "Default";
        Object root = webUiJsonParse(webUiReadText(
                webUiLunarFile("settings/game/profile_manager.json"), WU_PROFILES_FILE_MAX));
        if (root instanceof java.util.List) {
            java.util.List<?> items = (java.util.List<?>) root;
            for (int i = 0; i < items.size() && profiles.size() < WU_PROFILE_MAX; i++) {
                if (!(items.get(i) instanceof java.util.Map)) {
                    continue;
                }
                java.util.Map<?, ?> item = (java.util.Map<?, ?>) items.get(i);
                String name = webUiMapString(item, "name", WU_TEXT_MAX);
                if (name == null) {
                    continue;
                }
                java.util.LinkedHashMap<String, Object> profile =
                        new java.util.LinkedHashMap<String, Object>();
                String display = webUiMapString(item, "displayName", WU_TEXT_MAX);
                profile.put("name", name);
                profile.put("displayName", display == null ? name : display);
                profile.put("default", Boolean.valueOf(Boolean.TRUE.equals(item.get("default"))));
                profile.put("active", Boolean.valueOf(Boolean.TRUE.equals(item.get("active"))));
                profile.put("iconName", webUiMapString(item, "iconName", WU_TEXT_MAX));
                profile.put("server", webUiMapString(item, "server", WU_TEXT_MAX));
                profiles.add(profile);
                if (Boolean.TRUE.equals(item.get("default")) && defaults.size() < WU_PROFILE_MAX) {
                    defaults.add(profile);
                }
                if (Boolean.TRUE.equals(item.get("active"))) {
                    active = name;
                }
            }
        }
        StringBuilder out = new StringBuilder(1024);
        out.append("{\"loaded\":true,\"activeProfile\":")
                .append(webUiJsonString(active))
                .append(",\"defaultProfiles\":");
        webUiJsonAppend(defaults, out);
        out.append(",\"profiles\":");
        webUiJsonAppend(profiles, out);
        out.append('}');
        wuProfilesJson = out.toString();
        return wuProfilesJson;
    }

    /** Home menu buttons; ids double as language keys. */
    private static String webUiHomeButtonsJson() {
        return "{\"buttons\":["
                + "{\"id\":\"multiplayer\",\"style\":\"primary\",\"type\":\"vanilla\",\"icon\":1},"
                + "{\"id\":\"singleplayer\",\"style\":\"primary\",\"type\":\"vanilla\",\"icon\":2},"
                + "{\"id\":\"settings.labels.store\",\"style\":\"store\",\"type\":\"external\",\"icon\":3}"
                + "]}";
    }

    /** Home theme payload: one selectable theme, no seasonal additions. */
    private static String webUiHomeThemeJson() {
        int year = java.util.Calendar.getInstance().get(java.util.Calendar.YEAR);
        return "{\"themes\":[{\"id\":\"default\",\"name\":\"Default\",\"splash\":\"\","
                + "\"isSelected\":true,\"additions\":[]}],\"theme\":\"default\","
                + "\"additions\":[],\"year\":" + year + ",\"balloonHighscore\":0}";
    }

    // ---- Web UI host data: JSON, language tree, accounts, servers, features ----------------
    // Everything below feeds the payload providers above. Reads are bounded, fail-soft and
    // cached; a missing file or resource leaves the provider on its honest empty shape.

    /** Bound on nesting the Web UI JSON reader accepts from disk or resources. */
    private static final int WU_JSON_DEPTH_MAX = 32;
    private static final int WU_LANG_FILE_MAX = 2 * 1024 * 1024;
    private static final int WU_LANG_MAX_BYTES = 160 * 1024;
    private static final int WU_ACCOUNTS_FILE_MAX = 1024 * 1024;
    private static final int WU_PROFILES_FILE_MAX = 256 * 1024;
    private static final int WU_MODS_FILE_MAX = 256 * 1024;
    private static final int WU_SERVERS_FILE_MAX = 64 * 1024;
    private static final int WU_MAPPINGS_FILE_MAX = 16 * 1024 * 1024;
    private static final int WU_SERVER_MAX = 48;
    private static final int WU_SERVER_LIST_MAX = 8;
    private static final int WU_GAMETYPE_MAX = 8;
    private static final int WU_ACCOUNT_MAX = 8;
    private static final int WU_PROFILE_MAX = 16;
    private static final int WU_FEATURE_MAX = 48;
    private static final int WU_FEATURE_OPTION_MAX = 32;
    private static final int WU_SAVED_SKIN_MAX = 32;
    private static final int WU_JAMS_FILE_MAX = 1024 * 1024;
    private static final int WU_STYNGR_MAX = 64;
    private static final int WU_TEXT_MAX = 256;
    private static final int WU_PING_TIMEOUT_MILLIS = 4000;
    private static final int WU_PING_RESPONSE_MAX = 64 * 1024;
    private static final int WU_PING_INFLIGHT_MAX = 8;

    private static boolean wuLangRead;
    private static String wuLangMapJson;
    private static boolean wuAccountsRead;
    private static String wuAccountsJson;
    private static boolean wuProfilesRead;
    private static String wuProfilesJson;
    private static boolean wuSavedServersRead;
    private static java.util.List<Object> wuSavedServers;
    private static boolean wuMappedServersRead;
    private static java.util.List<Object> wuMappedServers;
    private static boolean wuDiscoveryRead;
    private static String wuDiscoveryJson;
    private static boolean wuFeaturesRead;
    private static String wuFeaturesJson;
    private static final java.util.HashSet<String> wuPingsInFlight =
            new java.util.HashSet<String>();

    /** Tolerant JSON reader: object -> LinkedHashMap, array -> ArrayList, else primitives. */
    private static Object webUiJsonParse(String text) {
        if (text == null) {
            return null;
        }
        try {
            int[] pos = new int[]{0};
            Object value = webUiJsonValue(text, pos, 0);
            webUiJsonSkip(text, pos);
            return value;
        } catch (Throwable t) {
            return null;
        }
    }

    private static void webUiJsonSkip(String text, int[] pos) {
        while (pos[0] < text.length() && Character.isWhitespace(text.charAt(pos[0]))) {
            pos[0]++;
        }
    }

    private static Object webUiJsonValue(String text, int[] pos, int depth) {
        if (depth > WU_JSON_DEPTH_MAX) {
            throw new IllegalArgumentException("json nesting exceeds " + WU_JSON_DEPTH_MAX);
        }
        webUiJsonSkip(text, pos);
        if (pos[0] >= text.length()) {
            throw new IllegalArgumentException("json ended early");
        }
        char c = text.charAt(pos[0]);
        if (c == '{') {
            pos[0]++;
            java.util.LinkedHashMap<String, Object> map =
                    new java.util.LinkedHashMap<String, Object>();
            webUiJsonSkip(text, pos);
            if (pos[0] < text.length() && text.charAt(pos[0]) == '}') {
                pos[0]++;
                return map;
            }
            while (true) {
                webUiJsonSkip(text, pos);
                if (pos[0] >= text.length() || text.charAt(pos[0]) != '"') {
                    throw new IllegalArgumentException("json object key expected");
                }
                String key = webUiJsonString(text, pos);
                webUiJsonSkip(text, pos);
                if (pos[0] >= text.length() || text.charAt(pos[0]) != ':') {
                    throw new IllegalArgumentException("json object colon expected");
                }
                pos[0]++;
                map.put(key, webUiJsonValue(text, pos, depth + 1));
                webUiJsonSkip(text, pos);
                if (pos[0] >= text.length()) {
                    throw new IllegalArgumentException("json object ended early");
                }
                char d = text.charAt(pos[0]++);
                if (d == '}') {
                    return map;
                }
                if (d != ',') {
                    throw new IllegalArgumentException("json object separator expected");
                }
            }
        }
        if (c == '[') {
            pos[0]++;
            java.util.ArrayList<Object> list = new java.util.ArrayList<Object>();
            webUiJsonSkip(text, pos);
            if (pos[0] < text.length() && text.charAt(pos[0]) == ']') {
                pos[0]++;
                return list;
            }
            while (true) {
                list.add(webUiJsonValue(text, pos, depth + 1));
                webUiJsonSkip(text, pos);
                if (pos[0] >= text.length()) {
                    throw new IllegalArgumentException("json array ended early");
                }
                char d = text.charAt(pos[0]++);
                if (d == ']') {
                    return list;
                }
                if (d != ',') {
                    throw new IllegalArgumentException("json array separator expected");
                }
            }
        }
        if (c == '"') {
            return webUiJsonString(text, pos);
        }
        if (text.startsWith("true", pos[0])) {
            pos[0] += 4;
            return Boolean.TRUE;
        }
        if (text.startsWith("false", pos[0])) {
            pos[0] += 5;
            return Boolean.FALSE;
        }
        if (text.startsWith("null", pos[0])) {
            pos[0] += 4;
            return null;
        }
        int start = pos[0];
        while (pos[0] < text.length()) {
            char n = text.charAt(pos[0]);
            if ((n >= '0' && n <= '9') || n == '-' || n == '+' || n == '.' || n == 'e'
                    || n == 'E') {
                pos[0]++;
            } else {
                break;
            }
        }
        if (start == pos[0]) {
            throw new IllegalArgumentException("json value expected");
        }
        String number = text.substring(start, pos[0]);
        if (number.indexOf('.') >= 0 || number.indexOf('e') >= 0 || number.indexOf('E') >= 0) {
            return Double.valueOf(number);
        }
        try {
            return Long.valueOf(number);
        } catch (NumberFormatException ignored) {
            return Double.valueOf(number);
        }
    }

    /** Parses and discards one JSON value; used to project huge documents field by field. */
    private static void webUiJsonSkipValue(String text, int[] pos, int depth) {
        if (depth > WU_JSON_DEPTH_MAX) {
            throw new IllegalArgumentException("json nesting exceeds " + WU_JSON_DEPTH_MAX);
        }
        webUiJsonSkip(text, pos);
        if (pos[0] >= text.length()) {
            throw new IllegalArgumentException("json ended early");
        }
        char c = text.charAt(pos[0]);
        if (c == '{') {
            pos[0]++;
            webUiJsonSkip(text, pos);
            if (pos[0] < text.length() && text.charAt(pos[0]) == '}') {
                pos[0]++;
                return;
            }
            while (true) {
                webUiJsonSkip(text, pos);
                webUiJsonString(text, pos);
                webUiJsonSkip(text, pos);
                if (pos[0] >= text.length() || text.charAt(pos[0]) != ':') {
                    throw new IllegalArgumentException("json object colon expected");
                }
                pos[0]++;
                webUiJsonSkipValue(text, pos, depth + 1);
                webUiJsonSkip(text, pos);
                char d = text.charAt(pos[0]++);
                if (d == '}') {
                    return;
                }
                if (d != ',') {
                    throw new IllegalArgumentException("json object separator expected");
                }
            }
        }
        if (c == '[') {
            pos[0]++;
            webUiJsonSkip(text, pos);
            if (pos[0] < text.length() && text.charAt(pos[0]) == ']') {
                pos[0]++;
                return;
            }
            while (true) {
                webUiJsonSkipValue(text, pos, depth + 1);
                webUiJsonSkip(text, pos);
                char d = text.charAt(pos[0]++);
                if (d == ']') {
                    return;
                }
                if (d != ',') {
                    throw new IllegalArgumentException("json array separator expected");
                }
            }
        }
        if (c == '"') {
            webUiJsonString(text, pos);
            return;
        }
        int start = pos[0];
        while (pos[0] < text.length() && ",}] \t\r\n".indexOf(text.charAt(pos[0])) < 0) {
            pos[0]++;
        }
        if (start == pos[0]) {
            throw new IllegalArgumentException("json value expected");
        }
    }

    private static String webUiJsonString(String text, int[] pos) {
        pos[0]++;
        StringBuilder out = new StringBuilder();
        while (pos[0] < text.length()) {
            char c = text.charAt(pos[0]++);
            if (c == '"') {
                return out.toString();
            }
            if (c != '\\') {
                out.append(c);
                continue;
            }
            if (pos[0] >= text.length()) {
                break;
            }
            char esc = text.charAt(pos[0]++);
            switch (esc) {
                case '"': out.append('"'); break;
                case '\\': out.append('\\'); break;
                case '/': out.append('/'); break;
                case 'b': out.append('\b'); break;
                case 'f': out.append('\f'); break;
                case 'n': out.append('\n'); break;
                case 'r': out.append('\r'); break;
                case 't': out.append('\t'); break;
                case 'u':
                    if (pos[0] + 4 > text.length()) {
                        throw new IllegalArgumentException("json unicode escape truncated");
                    }
                    out.append((char) Integer.parseInt(text.substring(pos[0], pos[0] + 4), 16));
                    pos[0] += 4;
                    break;
                default:
                    throw new IllegalArgumentException("json bad escape");
            }
        }
        throw new IllegalArgumentException("json string unterminated");
    }

    /** Serializes a parsed tree (or any Map/List/primitive) back to compact JSON. */
    private static String webUiJsonText(Object value) {
        StringBuilder out = new StringBuilder();
        webUiJsonAppend(value, out);
        return out.toString();
    }

    private static void webUiJsonAppend(Object value, StringBuilder out) {
        if (value == null) {
            out.append("null");
            return;
        }
        if (value instanceof String) {
            out.append(webUiJsonString((String) value));
            return;
        }
        if (value instanceof Boolean) {
            out.append(((Boolean) value).booleanValue() ? "true" : "false");
            return;
        }
        if (value instanceof Double || value instanceof Float) {
            double d = ((Number) value).doubleValue();
            out.append(Double.isNaN(d) || Double.isInfinite(d) ? "0" : webUiNumber(d));
            return;
        }
        if (value instanceof Number) {
            out.append(value.toString());
            return;
        }
        if (value instanceof java.util.Map) {
            out.append('{');
            boolean first = true;
            for (java.util.Map.Entry<?, ?> entry : ((java.util.Map<?, ?>) value).entrySet()) {
                if (!first) {
                    out.append(',');
                }
                first = false;
                out.append(webUiJsonString(String.valueOf(entry.getKey()))).append(':');
                webUiJsonAppend(entry.getValue(), out);
            }
            out.append('}');
            return;
        }
        if (value instanceof java.util.List) {
            out.append('[');
            java.util.List<?> list = (java.util.List<?>) value;
            for (int i = 0; i < list.size(); i++) {
                if (i > 0) {
                    out.append(',');
                }
                webUiJsonAppend(list.get(i), out);
            }
            out.append(']');
            return;
        }
        out.append(webUiJsonString(String.valueOf(value)));
    }

    private static java.util.Map<?, ?> webUiMap(Object value) {
        return value instanceof java.util.Map ? (java.util.Map<?, ?>) value : null;
    }

    private static java.util.List<?> webUiList(Object value) {
        return value instanceof java.util.List ? (java.util.List<?>) value : null;
    }

    private static String webUiMapString(java.util.Map<?, ?> map, String key, int maxLength) {
        if (map == null) {
            return null;
        }
        Object value = map.get(key);
        if (value == null) {
            return null;
        }
        String text = String.valueOf(value).trim();
        if (text.length() == 0) {
            return null;
        }
        return truncate(text, maxLength);
    }

    private static Object webUiJsonPath(Object root, String path) {
        Object node = root;
        String[] parts = path.split("\\.");
        for (int i = 0; i < parts.length; i++) {
            if (!(node instanceof java.util.Map)) {
                return null;
            }
            node = ((java.util.Map<?, ?>) node).get(parts[i]);
            if (node == null) {
                return null;
            }
        }
        return node;
    }

    @SuppressWarnings("unchecked")
    private static void webUiJsonPutPath(java.util.Map<String, Object> into, String path,
            Object value) {
        String[] parts = path.split("\\.");
        java.util.Map<String, Object> node = into;
        for (int i = 0; i < parts.length - 1; i++) {
            Object child = node.get(parts[i]);
            if (!(child instanceof java.util.Map)) {
                child = new java.util.LinkedHashMap<String, Object>();
                node.put(parts[i], child);
            }
            node = (java.util.Map<String, Object>) child;
        }
        node.put(parts[parts.length - 1], value);
    }

    @SuppressWarnings("unchecked")
    private static void webUiJsonMerge(java.util.Map<String, Object> into,
            java.util.Map<?, ?> from) {
        for (java.util.Map.Entry<?, ?> entry : from.entrySet()) {
            String key = String.valueOf(entry.getKey());
            Object old = into.get(key);
            Object value = entry.getValue();
            if (old instanceof java.util.Map && value instanceof java.util.Map) {
                webUiJsonMerge((java.util.Map<String, Object>) old,
                        (java.util.Map<?, ?>) value);
            } else {
                into.put(key, value);
            }
        }
    }

    private static File webUiLunarFile(String relative) {
        return new File(new File(System.getProperty("user.home", "."), ".lunarclient"),
                relative.replace('/', File.separatorChar));
    }

    private static File webUiLauncherFile(String name) {
        String appData = System.getenv("APPDATA");
        File base = appData == null || appData.trim().length() == 0
                ? new File(System.getProperty("user.home", "."), "AppData/Roaming/ojbs")
                : new File(appData, "ojbs");
        return new File(base, name);
    }

    private static String webUiReadText(File file, int maxBytes) {
        byte[] data = webUiReadFile(file, maxBytes);
        return data == null ? null : new String(data,
                java.nio.charset.StandardCharsets.UTF_8);
    }

    private static byte[] webUiReadFile(File file, int maxBytes) {
        if (file == null || !file.isFile()) {
            return null;
        }
        java.io.FileInputStream in = null;
        try {
            long length = file.length();
            if (length <= 0L || length > maxBytes) {
                return null;
            }
            in = new java.io.FileInputStream(file);
            byte[] data = new byte[(int) length];
            int off = 0;
            while (off < data.length) {
                int n = in.read(data, off, data.length - off);
                if (n < 0) {
                    break;
                }
                off += n;
            }
            return off == data.length ? data : null;
        } catch (Throwable t) {
            return null;
        } finally {
            if (in != null) {
                try {
                    in.close();
                } catch (Throwable ignored) {
                    // read-only, nothing to recover
                }
            }
        }
    }

    private static byte[] webUiReadResource(String path, int maxBytes) {
        java.io.InputStream in = null;
        try {
            in = OjbsHelper.class.getResourceAsStream(path);
            if (in == null && OjbsHelper.class.getClassLoader() != null) {
                in = OjbsHelper.class.getClassLoader().getResourceAsStream(
                        path.startsWith("/") ? path.substring(1) : path);
            }
            if (in == null) {
                return null;
            }
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int total = 0;
            while (total < maxBytes) {
                int n = in.read(buffer, 0, Math.min(buffer.length, maxBytes - total));
                if (n < 0) {
                    break;
                }
                out.write(buffer, 0, n);
                total += n;
            }
            return total == 0 ? null : out.toByteArray();
        } catch (Throwable t) {
            return null;
        } finally {
            if (in != null) {
                try {
                    in.close();
                } catch (Throwable ignored) {
                    // resource stream, nothing to recover
                }
            }
        }
    }

    /** Sections of Lunar's en_US tree kept for the HTML UI, highest value first. */
    private static final String[] WU_LANG_PATHS = {
        "gui", "main_menu", "settings.labels", "settings.buttons", "user", "messages",
        "time", "date", "shared_info", "polling_rate", "lunar", "live_experience",
        "language", "rewind", "safety", "features", "popups",
    };

    /**
     * Lunar's en_US language tree pruned to {@link #WU_LANG_PATHS} and capped at
     * {@link #WU_LANG_MAX_BYTES}. Served from lunar-lang.jar ({@code /lang/lunar/en_US.json})
     * on the game classpath; null when the resource is missing or unparsable.
     */
    private static String webUiLanguageMap() {
        if (wuLangRead) {
            return wuLangMapJson;
        }
        wuLangRead = true;
        try {
            byte[] data = webUiReadResource("/lang/lunar/en_US.json", WU_LANG_FILE_MAX);
            Object root = data == null ? null
                    : webUiJsonParse(new String(data,
                            java.nio.charset.StandardCharsets.UTF_8));
            if (!(root instanceof java.util.Map)) {
                return null;
            }
            java.util.LinkedHashMap<String, Object> kept =
                    new java.util.LinkedHashMap<String, Object>();
            int total = 0;
            for (int i = 0; i < WU_LANG_PATHS.length; i++) {
                Object sub = webUiJsonPath(root, WU_LANG_PATHS[i]);
                if (sub == null) {
                    continue;
                }
                java.util.LinkedHashMap<String, Object> one =
                        new java.util.LinkedHashMap<String, Object>();
                webUiJsonPutPath(one, WU_LANG_PATHS[i], sub);
                String section = webUiJsonText(one);
                if (total + section.length() > WU_LANG_MAX_BYTES) {
                    continue;
                }
                webUiJsonMerge(kept, one);
                total += section.length();
            }
            if (!kept.isEmpty()) {
                wuLangMapJson = webUiJsonText(kept);
            }
        } catch (Throwable ignored) {
            // fall back to the hand-written map
        }
        return wuLangMapJson;
    }

    /**
     * The accounts payload: Lunar's account store (settings/game/accounts.json) projected to
     * the fields the UI reads. Never includes tokens; a missing store yields the empty shape.
     */
    private static String webUiAccountsJson() {
        if (wuAccountsRead) {
            return wuAccountsJson;
        }
        wuAccountsRead = true;
        java.util.List<Object> accounts = new java.util.ArrayList<Object>();
        Object selected = null;
        Object root = webUiJsonParse(webUiReadText(
                webUiLunarFile("settings/game/accounts.json"), WU_ACCOUNTS_FILE_MAX));
        java.util.Map<?, ?> doc = webUiMap(root);
        String activeId = webUiMapString(doc, "activeAccountLocalId", WU_TEXT_MAX);
        java.util.Map<?, ?> byId = doc == null ? null : webUiMap(doc.get("accounts"));
        if (byId != null) {
            for (Object key : byId.keySet()) {
                if (accounts.size() >= WU_ACCOUNT_MAX) {
                    break;
                }
                java.util.Map<?, ?> account = webUiMap(byId.get(key));
                if (account == null) {
                    continue;
                }
                String localId = webUiMapString(account, "localId", WU_TEXT_MAX);
                if (localId == null) {
                    localId = truncate(String.valueOf(key), WU_TEXT_MAX);
                }
                java.util.Map<?, ?> minecraft = webUiMap(account.get("minecraftProfile"));
                String username = webUiMapString(account, "username", WU_TEXT_MAX);
                if (username == null) {
                    username = webUiMapString(minecraft, "name", WU_TEXT_MAX);
                }
                String uuid = webUiDashedUuid(webUiMapString(minecraft, "id", WU_TEXT_MAX));
                if (username == null || uuid == null) {
                    continue;
                }
                java.util.LinkedHashMap<String, Object> entry =
                        new java.util.LinkedHashMap<String, Object>();
                entry.put("uuid", uuid);
                entry.put("username", username);
                entry.put("localId", localId);
                entry.put("type", webUiMapString(account, "type", WU_TEXT_MAX));
                entry.put("loading", Boolean.FALSE);
                entry.put("invalid", Boolean.FALSE);
                accounts.add(entry);
                if (activeId != null && activeId.equals(localId)) {
                    selected = entry;
                }
            }
        }
        if (selected == null && !accounts.isEmpty()) {
            selected = accounts.get(0);
        }
        StringBuilder out = new StringBuilder(512);
        out.append("{\"accounts\":");
        webUiJsonAppend(accounts, out);
        out.append(",\"selectedAccount\":");
        webUiJsonAppend(selected, out);
        out.append(",\"loggingIn\":false,\"addingAccount\":false}");
        wuAccountsJson = out.toString();
        return wuAccountsJson;
    }

    /** 32 hex digits (or an already dashed id) to the dashed UUID the UI renders. */
    private static String webUiDashedUuid(String raw) {
        if (raw == null) {
            return null;
        }
        String hex = raw.trim().replace("-", "");
        if (hex.length() != 32) {
            return truncate(raw.trim(), WU_TEXT_MAX);
        }
        for (int i = 0; i < hex.length(); i++) {
            if (Character.digit(hex.charAt(i), 16) < 0) {
                return truncate(raw.trim(), WU_TEXT_MAX);
            }
        }
        return hex.substring(0, 8) + "-" + hex.substring(8, 12) + "-" + hex.substring(12, 16)
                + "-" + hex.substring(16, 20) + "-" + hex.substring(20);
    }

    // ---- Web UI server discovery and feature map ------------------------------------------

    /** Top-level mappings fields kept per server; everything else is parsed and dropped. */
    private static final String[] WU_MAPPING_KEYS = {
        "id", "name", "primaryAddress", "primaryColor", "addresses", "regions", "gameTypes",
        "images", "inactive",
    };

    /** Saved servers from the launcher's servers.json, as bounded discovery entries. */
    private static java.util.List<Object> webUiSavedServers() {
        if (wuSavedServersRead) {
            return wuSavedServers;
        }
        wuSavedServersRead = true;
        java.util.List<Object> entries = new java.util.ArrayList<Object>();
        Object root = webUiJsonParse(webUiReadText(
                webUiLauncherFile("servers.json"), WU_SERVERS_FILE_MAX));
        java.util.List<?> items = webUiList(root);
        if (items != null) {
            for (int i = 0; i < items.size() && entries.size() < WU_SERVER_MAX; i++) {
                java.util.Map<?, ?> item = webUiMap(items.get(i));
                if (item == null) {
                    continue;
                }
                String address = webUiMapString(item, "address", WU_TEXT_MAX);
                if (address == null) {
                    continue;
                }
                String name = webUiMapString(item, "name", WU_TEXT_MAX);
                java.util.LinkedHashMap<String, Object> entry =
                        webUiServerEntry(name == null ? address : name, address);
                Object port = item.get("port");
                if (port instanceof Number) {
                    int p = ((Number) port).intValue();
                    if (p > 0 && p <= 65535) {
                        entry.put("port", Integer.valueOf(p));
                    }
                }
                String note = webUiMapString(item, "note", WU_TEXT_MAX);
                if (note != null) {
                    entry.put("note", note);
                }
                entries.add(entry);
            }
        }
        wuSavedServers = entries;
        return wuSavedServers;
    }

    private static java.util.LinkedHashMap<String, Object> webUiServerEntry(String name,
            String address) {
        java.util.LinkedHashMap<String, Object> entry =
                new java.util.LinkedHashMap<String, Object>();
        entry.put("id", address);
        entry.put("name", name);
        entry.put("address", address);
        java.util.List<Object> addresses = new java.util.ArrayList<Object>(1);
        addresses.add(address);
        entry.put("addresses", addresses);
        entry.put("regions", new java.util.ArrayList<Object>());
        entry.put("gameTypes", new java.util.ArrayList<Object>());
        entry.put("logo", "");
        entry.put("background", "");
        return entry;
    }

    /** Lunar mappings snapshot: -Dojbs.webui.mappings, else %APPDATA%\ojbs\server-mappings.json. */
    private static File webUiMappingsFile() {
        String override = System.getProperty("ojbs.webui.mappings", "");
        if (override != null && override.trim().length() > 0) {
            return new File(override.trim());
        }
        return webUiLauncherFile("server-mappings.json");
    }

    /**
     * Projected read of Lunar's server mappings (servers.json). Each array entry is parsed
     * field by field and only {@link #WU_MAPPING_KEYS} are materialised, so a multi-megabyte
     * document never becomes a full object tree. Bounded to {@link #WU_SERVER_MAX}.
     */
    private static java.util.List<Object> webUiMappingServers() {
        if (wuMappedServersRead) {
            return wuMappedServers;
        }
        wuMappedServersRead = true;
        java.util.List<Object> entries = new java.util.ArrayList<Object>();
        String text = webUiReadText(webUiMappingsFile(), WU_MAPPINGS_FILE_MAX);
        if (text != null) {
            try {
                int[] pos = new int[]{0};
                webUiJsonSkip(text, pos);
                if (pos[0] < text.length() && text.charAt(pos[0]) == '[') {
                    pos[0]++;
                    while (entries.size() < WU_SERVER_MAX) {
                        webUiJsonSkip(text, pos);
                        if (pos[0] >= text.length()) {
                            break;
                        }
                        char c = text.charAt(pos[0]);
                        if (c == ']') {
                            break;
                        }
                        if (c == ',') {
                            pos[0]++;
                            continue;
                        }
                        if (c != '{') {
                            webUiJsonSkipValue(text, pos, 0);
                            continue;
                        }
                        java.util.LinkedHashMap<String, Object> kept =
                                new java.util.LinkedHashMap<String, Object>();
                        webUiMappingFields(text, pos, kept);
                        java.util.LinkedHashMap<String, Object> entry =
                                webUiMappingEntry(kept);
                        if (entry != null) {
                            entries.add(entry);
                        }
                    }
                }
            } catch (Throwable ignored) {
                // a malformed snapshot keeps whatever was read before the error
            }
        }
        wuMappedServers = entries;
        return wuMappedServers;
    }

    private static void webUiMappingFields(String text, int[] pos,
            java.util.Map<String, Object> out) {
        pos[0]++; // {
        webUiJsonSkip(text, pos);
        if (pos[0] < text.length() && text.charAt(pos[0]) == '}') {
            pos[0]++;
            return;
        }
        while (true) {
            webUiJsonSkip(text, pos);
            String key = webUiJsonString(text, pos);
            webUiJsonSkip(text, pos);
            if (pos[0] >= text.length() || text.charAt(pos[0]) != ':') {
                throw new IllegalArgumentException("json object colon expected");
            }
            pos[0]++;
            boolean keep = false;
            for (int i = 0; i < WU_MAPPING_KEYS.length; i++) {
                if (WU_MAPPING_KEYS[i].equals(key)) {
                    keep = true;
                    break;
                }
            }
            if (keep) {
                out.put(key, webUiJsonValue(text, pos, 1));
            } else {
                webUiJsonSkipValue(text, pos, 1);
            }
            webUiJsonSkip(text, pos);
            char d = text.charAt(pos[0]++);
            if (d == '}') {
                return;
            }
            if (d != ',') {
                throw new IllegalArgumentException("json object separator expected");
            }
        }
    }

    private static java.util.LinkedHashMap<String, Object> webUiMappingEntry(
            java.util.Map<String, Object> kept) {
        if (Boolean.TRUE.equals(kept.get("inactive"))) {
            return null;
        }
        java.util.List<?> rawAddresses = webUiList(kept.get("addresses"));
        String address = webUiMapString(kept, "primaryAddress", WU_TEXT_MAX);
        if (address == null && rawAddresses != null && !rawAddresses.isEmpty()) {
            address = truncate(String.valueOf(rawAddresses.get(0)).trim(), WU_TEXT_MAX);
        }
        if (address == null) {
            return null;
        }
        String name = webUiMapString(kept, "name", WU_TEXT_MAX);
        java.util.LinkedHashMap<String, Object> entry =
                webUiServerEntry(name == null ? address : name, address);
        String id = webUiMapString(kept, "id", WU_TEXT_MAX);
        if (id != null) {
            entry.put("id", id);
        }
        String color = webUiMapString(kept, "primaryColor", WU_TEXT_MAX);
        if (color != null) {
            entry.put("primaryColor", color);
        }
        java.util.List<Object> addresses = new java.util.ArrayList<Object>();
        if (rawAddresses != null) {
            for (int i = 0; i < rawAddresses.size() && addresses.size() < WU_SERVER_LIST_MAX;
                    i++) {
                String value = truncate(String.valueOf(rawAddresses.get(i)).trim(), WU_TEXT_MAX);
                if (value.length() > 0) {
                    addresses.add(value);
                }
            }
        }
        if (addresses.isEmpty()) {
            addresses.add(address);
        }
        entry.put("addresses", addresses);
        entry.put("regions", webUiStringList(kept.get("regions"), WU_SERVER_LIST_MAX));
        entry.put("gameTypes", webUiStringList(kept.get("gameTypes"), WU_GAMETYPE_MAX));
        java.util.Map<?, ?> images = webUiMap(kept.get("images"));
        if (images != null) {
            String logo = webUiMapString(images, "logo-64", WU_TEXT_MAX);
            if (logo == null) {
                logo = webUiMapString(images, "logo", WU_TEXT_MAX);
            }
            if (logo != null) {
                entry.put("logo", logo);
            }
            String background = webUiMapString(images, "background-480", WU_TEXT_MAX);
            if (background == null) {
                background = webUiMapString(images, "background", WU_TEXT_MAX);
            }
            if (background != null) {
                entry.put("background", background);
            }
        }
        return entry;
    }

    /** Bounded string copy of a parsed JSON array (or a lone string). */
    private static java.util.List<Object> webUiStringList(Object value, int max) {
        java.util.List<Object> out = new java.util.ArrayList<Object>();
        java.util.List<?> list = webUiList(value);
        if (list != null) {
            for (int i = 0; i < list.size() && out.size() < max; i++) {
                String text = truncate(String.valueOf(list.get(i)).trim(), WU_TEXT_MAX);
                if (text.length() > 0) {
                    out.add(text);
                }
            }
        } else if (value instanceof String) {
            String text = truncate(((String) value).trim(), WU_TEXT_MAX);
            if (text.length() > 0) {
                out.add(text);
            }
        }
        return out;
    }

    /** Game type badges for assetsClient.serverDiscovery: unique names, icon 0. */
    private static String webUiGameTypesJson(java.util.List<Object> saved,
            java.util.List<Object> mapped) {
        java.util.LinkedHashSet<String> names = new java.util.LinkedHashSet<String>();
        java.util.List<Object>[] groups = new java.util.List[]{saved, mapped};
        for (int g = 0; g < groups.length; g++) {
            java.util.List<Object> group = groups[g];
            for (int i = 0; i < group.size() && names.size() < WU_GAMETYPE_MAX; i++) {
                java.util.Map<?, ?> entry = webUiMap(group.get(i));
                if (entry == null) {
                    continue;
                }
                java.util.List<?> types = webUiList(entry.get("gameTypes"));
                if (types == null) {
                    continue;
                }
                for (int t = 0; t < types.size() && names.size() < WU_GAMETYPE_MAX; t++) {
                    names.add(String.valueOf(types.get(t)));
                }
            }
        }
        StringBuilder out = new StringBuilder("[");
        int i = 0;
        for (String name : names) {
            if (i++ > 0) {
                out.append(',');
            }
            out.append("{\"name\":").append(webUiJsonString(name))
                    .append(",\"icon\":0}");
        }
        return out.append(']').toString();
    }

    private static java.util.Map<?, ?> webUiFindMapping(java.util.List<Object> mapped,
            java.util.Map<?, ?> entry) {
        String address = webUiMapString(entry, "address", WU_TEXT_MAX);
        if (address == null) {
            return null;
        }
        for (int i = 0; i < mapped.size(); i++) {
            java.util.Map<?, ?> candidate = webUiMap(mapped.get(i));
            if (candidate == null) {
                continue;
            }
            java.util.List<?> addresses = webUiList(candidate.get("addresses"));
            if (addresses != null) {
                for (int a = 0; a < addresses.size(); a++) {
                    if (address.equalsIgnoreCase(String.valueOf(addresses.get(a)))) {
                        return candidate;
                    }
                }
            }
        }
        return null;
    }

    /**
     * discoverServers reply: Lunar ServerSection objects built from the saved servers and,
     * when a mappings snapshot is available, Lunar's mapping entries (enriched into the
     * saved ones by address). Bounded by {@link #WU_SERVER_MAX}.
     */
    private static String webUiDiscoverySectionsJson() {
        if (wuDiscoveryRead) {
            return wuDiscoveryJson;
        }
        wuDiscoveryRead = true;
        java.util.List<Object> saved = webUiSavedServers();
        java.util.List<Object> mapped = webUiMappingServers();
        java.util.List<Object> your = new java.util.ArrayList<Object>();
        for (int i = 0; i < saved.size(); i++) {
            java.util.Map<?, ?> source = webUiMap(saved.get(i));
            java.util.LinkedHashMap<String, Object> entry =
                    new java.util.LinkedHashMap<String, Object>();
            if (source != null) {
                for (java.util.Map.Entry<?, ?> field : source.entrySet()) {
                    entry.put(String.valueOf(field.getKey()), field.getValue());
                }
            }
            java.util.Map<?, ?> match = webUiFindMapping(mapped, source);
            if (match != null) {
                for (String field : new String[]{"id", "regions", "gameTypes", "logo",
                        "background", "primaryColor"}) {
                    Object value = match.get(field);
                    if (value != null && (!(value instanceof String)
                            || ((String) value).length() > 0)) {
                        entry.put(field, value);
                    }
                }
            }
            your.add(entry);
        }
        java.util.List<Object> featured = new java.util.ArrayList<Object>();
        for (int i = 0; i < mapped.size() && your.size() + featured.size() < WU_SERVER_MAX;
                i++) {
            java.util.Map<?, ?> candidate = webUiMap(mapped.get(i));
            boolean known = false;
            for (int y = 0; y < your.size() && !known; y++) {
                known = webUiFindMapping(java.util.Collections.singletonList(candidate),
                        webUiMap(your.get(y))) != null;
            }
            if (!known) {
                featured.add(candidate);
            }
        }
        StringBuilder out = new StringBuilder(4096);
        out.append('[');
        if (!your.isEmpty()) {
            out.append(webUiServerSection("yourServers", "Your Servers", your));
        }
        if (!featured.isEmpty()) {
            if (!your.isEmpty()) {
                out.append(',');
            }
            out.append(webUiServerSection("featured", "Featured", featured));
        }
        out.append(']');
        wuDiscoveryJson = out.toString();
        return wuDiscoveryJson;
    }

    private static String webUiServerSection(String id, String name,
            java.util.List<Object> entries) {
        StringBuilder out = new StringBuilder(2048);
        out.append("{\"id\":").append(webUiJsonString(id))
                .append(",\"name\":").append(webUiJsonString(name))
                .append(",\"icon\":0,\"showNotInterested\":false,\"cardSize\":\"md\",\"cards\":[");
        for (int i = 0; i < entries.size(); i++) {
            if (i > 0) {
                out.append(',');
            }
            webUiAppendServerCard(out, webUiMap(entries.get(i)));
        }
        out.append("],\"description\":\"\"}");
        return out.toString();
    }

    private static void webUiAppendServerCard(StringBuilder out, java.util.Map<?, ?> entry) {
        if (entry == null) {
            out.append("null");
            return;
        }
        String address = webUiMapString(entry, "address", WU_TEXT_MAX);
        String name = webUiMapString(entry, "name", WU_TEXT_MAX);
        String id = webUiMapString(entry, "id", WU_TEXT_MAX);
        if (id == null) {
            id = address;
        }
        out.append("{\"recommendationId\":")
                .append(webUiJsonString("ojbs:" + address))
                .append(",\"serverMappingsId\":").append(webUiJsonString(id))
                .append(",\"name\":").append(webUiJsonString(name))
                .append(",\"logoUrl\":").append(webUiJsonString(webUiEmptyIfNull(
                        entry.get("logo"))))
                .append(",\"backgroundUrl\":").append(webUiJsonString(webUiEmptyIfNull(
                        entry.get("background"))));
        String color = webUiMapString(entry, "primaryColor", WU_TEXT_MAX);
        if (color != null) {
            out.append(",\"primaryColor\":").append(webUiJsonString(color));
        }
        out.append(",\"primaryAddress\":").append(webUiJsonString(address))
                .append(",\"badge\":\"BADGE_UNSPECIFIED\",\"lastJoined\":null")
                .append(",\"gameTypes\":");
        webUiAppendGameTypeObjects(out, entry.get("gameTypes"));
        out.append(",\"announcement\":null,\"regionCodes\":");
        webUiAppendStringArray(out, entry.get("regions"));
        out.append('}');
    }

    private static void webUiAppendGameTypeObjects(StringBuilder out, Object value) {
        out.append('[');
        java.util.List<?> types = webUiList(value);
        if (types != null) {
            for (int i = 0; i < types.size() && i < WU_GAMETYPE_MAX; i++) {
                if (i > 0) {
                    out.append(',');
                }
                out.append("{\"name\":")
                        .append(webUiJsonString(truncate(String.valueOf(types.get(i)),
                                WU_TEXT_MAX)))
                        .append(",\"icon\":0}");
            }
        }
        out.append(']');
    }

    private static void webUiAppendStringArray(StringBuilder out, Object value) {
        out.append('[');
        java.util.List<?> list = webUiList(value);
        if (list != null) {
            for (int i = 0; i < list.size() && i < WU_SERVER_LIST_MAX; i++) {
                if (i > 0) {
                    out.append(',');
                }
                out.append(webUiJsonString(truncate(String.valueOf(list.get(i)),
                        WU_TEXT_MAX)));
            }
        }
        out.append(']');
    }

    private static String webUiEmptyIfNull(Object value) {
        return value instanceof String ? (String) value : "";
    }

    /** searchServers reply: the flat card list filtered by name or address. */
    private static String webUiServerSearchJson(String query) {
        String needle = query == null ? "" : query.trim().toLowerCase(java.util.Locale.ROOT);
        java.util.List<Object> all = new java.util.ArrayList<Object>();
        all.addAll(webUiSavedServers());
        all.addAll(webUiMappingServers());
        StringBuilder out = new StringBuilder(2048);
        out.append('[');
        int count = 0;
        for (int i = 0; i < all.size() && count < WU_SERVER_MAX; i++) {
            java.util.Map<?, ?> entry = webUiMap(all.get(i));
            String name = webUiMapString(entry, "name", WU_TEXT_MAX);
            String address = webUiMapString(entry, "address", WU_TEXT_MAX);
            if (needle.length() > 0
                    && (name == null || !name.toLowerCase(java.util.Locale.ROOT).contains(needle))
                    && (address == null
                            || !address.toLowerCase(java.util.Locale.ROOT).contains(needle))) {
                continue;
            }
            if (count > 0) {
                out.append(',');
            }
            count++;
            webUiAppendServerCard(out, entry);
        }
        out.append(']');
        return out.toString();
    }

    /** Bridge methods of the serverDiscovery provider. */
    private static String webUiServerDiscoveryInvoke(String method, String[] args) {
        if (method == null) {
            return "null";
        }
        if ("discoverServers".equals(method)) {
            return webUiDiscoverySectionsJson();
        }
        if ("searchServers".equals(method)) {
            return webUiServerSearchJson(args.length > 2 ? args[2] : "");
        }
        if ("loadAutocompleteSuggestions".equals(method)) {
            return "[]";
        }
        if ("loadServerModal".equals(method)) {
            return "{}";
        }
        return "null";
    }

    /**
     * settings.features: feature id -> Lunar option nodes. Values come from the active
     * profile's mods.json (settings/game/&lt;profile&gt;/mods.json) and from the pushed option
     * specs; the feature/option pairs the HTML UI reads but those files may omit are added
     * explicitly. Unknown values are never invented - a node only exists when a value does.
     */
    private static String webUiFeaturesJson() {
        if (wuFeaturesRead) {
            return wuFeaturesJson;
        }
        wuFeaturesRead = true;
        java.util.LinkedHashMap<String, java.util.List<Object>> features =
                new java.util.LinkedHashMap<String, java.util.List<Object>>();
        Object root = webUiJsonParse(webUiReadText(webUiLunarModsFile(), WU_MODS_FILE_MAX));
        java.util.Map<?, ?> doc = webUiMap(root);
        if (doc != null) {
            for (Object key : doc.keySet()) {
                if (features.size() >= WU_FEATURE_MAX) {
                    break;
                }
                String id = webUiFeatureId(String.valueOf(key));
                if (id == null) {
                    continue;
                }
                java.util.List<Object> options = new java.util.ArrayList<Object>();
                webUiFeatureOptions(doc.get(key), options, 0);
                features.put(id, options);
            }
        }
        String[] table = modTable;
        for (int r = 0; r < table.length; r++) {
            String row = table[r];
            if (row == null) {
                continue;
            }
            String[] fields = row.split("\\|", -1);
            String id = fields.length > 0 ? fields[0].trim() : "";
            if (id.length() == 0) {
                continue;
            }
            String[] specs;
            synchronized (MENU_LOCK) {
                int slot = indexOfModLocked(id);
                specs = slot < 0 ? null : optionSpecs[slot];
            }
            if (specs == null) {
                continue;
            }
            for (int i = 0; i < specs.length; i++) {
                String spec = specs[i];
                if (spec == null) {
                    continue;
                }
                String[] parts = spec.split("\\|", -1);
                if (parts.length < 2) {
                    continue;
                }
                String key = parts[0].trim();
                String type = parts[1].trim();
                String value = parts.length > 2 ? parts[2].trim() : "";
                if (key.length() > 0) {
                    webUiAddFeatureOption(features, id, key, webUiSpecValue(type, value));
                }
            }
        }
        // Pairs the UI reads through settings.features that mods.json may not carry.
        webUiAddFeatureOption(features, "WAYPOINTS", "waypointBeams", Boolean.TRUE);
        webUiAddFeatureOption(features, "WAYPOINTS", "highlightWaypointBlock", Boolean.TRUE);
        webUiAddFeatureOption(features, "WAYPOINTS", "waypointShowDistance", Boolean.FALSE);
        webUiAddFeatureOption(features, "WAYPOINTS", "confirmDelete", Boolean.TRUE);

        StringBuilder out = new StringBuilder(4096);
        out.append('{');
        boolean first = true;
        for (java.util.Map.Entry<String, java.util.List<Object>> entry : features.entrySet()) {
            if (!first) {
                out.append(',');
            }
            first = false;
            out.append(webUiJsonString(entry.getKey())).append(':');
            webUiJsonAppend(entry.getValue(), out);
        }
        out.append('}');
        wuFeaturesJson = out.toString();
        return wuFeaturesJson;
    }

    /**
     * Active profile's mods.json: the profile marked active in profile_manager.json, else
     * "Default". A name with path separators is refused and falls back.
     */
    private static File webUiLunarModsFile() {
        String profile = "Default";
        Object root = webUiJsonParse(webUiReadText(
                webUiLunarFile("settings/game/profile_manager.json"), WU_PROFILES_FILE_MAX));
        java.util.List<?> profiles = webUiList(root);
        if (profiles != null) {
            for (int i = 0; i < profiles.size(); i++) {
                java.util.Map<?, ?> profileMap = webUiMap(profiles.get(i));
                if (profileMap != null && Boolean.TRUE.equals(profileMap.get("active"))) {
                    String name = webUiMapString(profileMap, "name", WU_TEXT_MAX);
                    if (name != null && name.indexOf('/') < 0 && name.indexOf('\\') < 0
                            && name.indexOf("..") < 0) {
                        profile = name;
                    }
                    break;
                }
            }
        }
        return webUiLunarFile("settings/game/" + profile + "/mods.json");
    }

    private static void webUiFeatureOptions(Object node, java.util.List<Object> out, int depth) {
        if (out.size() >= WU_FEATURE_OPTION_MAX || depth > 4) {
            return;
        }
        java.util.Map<?, ?> map = webUiMap(node);
        if (map == null) {
            return;
        }
        for (java.util.Map.Entry<?, ?> entry : map.entrySet()) {
            if (out.size() >= WU_FEATURE_OPTION_MAX) {
                return;
            }
            String key = String.valueOf(entry.getKey());
            Object value = entry.getValue();
            if ("options".equals(key)) {
                java.util.Map<?, ?> options = webUiMap(value);
                if (options != null) {
                    for (java.util.Map.Entry<?, ?> option : options.entrySet()) {
                        Object scalar = webUiScalar(option.getValue());
                        if (scalar == null) {
                            java.util.Map<?, ?> nested = webUiMap(option.getValue());
                            scalar = nested == null ? null : webUiScalar(nested.get("value"));
                        }
                        webUiAddOptionNode(out, String.valueOf(option.getKey()), scalar);
                    }
                }
                continue;
            }
            if (value instanceof java.util.Map) {
                java.util.Map<?, ?> child = (java.util.Map<?, ?>) value;
                if (child.containsKey("options")) {
                    webUiFeatureOptions(child, out, depth + 1);
                } else if (child.containsKey("value")) {
                    webUiAddOptionNode(out, key, webUiScalar(child.get("value")));
                } else {
                    webUiFeatureOptions(child, out, depth + 1);
                }
                continue;
            }
            if (value instanceof java.util.List) {
                continue;
            }
            if ("enabled".equals(key) || webUiScalar(value) != null) {
                webUiAddOptionNode(out, key, webUiScalar(value));
            }
        }
    }

    private static void webUiAddFeatureOption(
            java.util.Map<String, java.util.List<Object>> features, String featureId,
            String optionId, Object value) {
        Object scalar = webUiScalar(value);
        String feature = webUiFeatureId(featureId);
        if (scalar == null || feature == null) {
            return;
        }
        java.util.List<Object> list = features.get(feature);
        if (list == null) {
            if (features.size() >= WU_FEATURE_MAX) {
                return;
            }
            list = new java.util.ArrayList<Object>();
            features.put(feature, list);
        }
        webUiAddOptionNode(list, optionId, scalar);
    }

    private static void webUiAddOptionNode(java.util.List<Object> out, String id, Object value) {
        Object scalar = webUiScalar(value);
        String option = webUiFeatureId(id);
        if (scalar == null || option == null || out.size() >= WU_FEATURE_OPTION_MAX) {
            return;
        }
        for (int i = 0; i < out.size(); i++) {
            java.util.Map<?, ?> node = webUiMap(out.get(i));
            if (node != null && option.equals(node.get("id"))) {
                return;
            }
        }
        java.util.LinkedHashMap<String, Object> node =
                new java.util.LinkedHashMap<String, Object>();
        node.put("id", option);
        node.put("name", truncate(option, MAX_MENU_NAME_LENGTH));
        node.put("value", scalar);
        node.put("default", scalar);
        node.put("isDefault", Boolean.TRUE);
        node.put("children", new java.util.ArrayList<Object>());
        out.add(node);
    }

    /** A feature/option id: trimmed, capped and free of control characters. */
    private static String webUiFeatureId(String value) {
        if (value == null) {
            return null;
        }
        String text = truncate(value.trim(), MAX_MENU_ID_LENGTH);
        if (text.length() == 0) {
            return null;
        }
        for (int i = 0; i < text.length(); i++) {
            if (text.charAt(i) < ' ') {
                return null;
            }
        }
        return text;
    }

    private static Object webUiScalar(Object value) {
        if (value instanceof String || value instanceof Boolean || value instanceof Number) {
            return value;
        }
        return null;
    }

    /** Typed value of a pushed option spec field. */
    private static Object webUiSpecValue(String type, String value) {
        String t = type == null ? "" : type.toLowerCase(java.util.Locale.ROOT);
        if ("boolean".equals(t)) {
            return Boolean.valueOf("true".equalsIgnoreCase(value));
        }
        if ("int".equals(t) || "integer".equals(t) || "long".equals(t) || "short".equals(t)
                || "byte".equals(t) || "float".equals(t) || "number".equals(t)
                || "double".equals(t)) {
            try {
                double parsed = Double.parseDouble(value);
                if (!Double.isNaN(parsed) && !Double.isInfinite(parsed)) {
                    return Double.valueOf(parsed);
                }
            } catch (NumberFormatException ignored) {
                // not numeric after all: keep it a string
            }
        }
        return value == null ? "" : value;
    }

    // ---- Web UI server ping ----------------------------------------------------------------

    /** Raw (non data:) events, e.g. serverPing:result, queued from ping worker threads. */
    private static final String[] wuRawEventNames = new String[WU_EVENT_MAX];
    private static final String[] wuRawEventPayloads = new String[WU_EVENT_MAX];
    private static int wuRawEventCount;

    /** Starts one bounded status ping for the address; repeats and overflow are dropped. */
    private static void webUiQueueServerPing(String address) {
        if (address == null) {
            return;
        }
        final String target = truncate(address.trim(), WU_TEXT_MAX);
        if (target.length() == 0) {
            return;
        }
        synchronized (WU_LOCK) {
            if (wuPingsInFlight.size() >= WU_PING_INFLIGHT_MAX
                    || wuPingsInFlight.contains(target)) {
                return;
            }
            wuPingsInFlight.add(target);
        }
        try {
            java.util.concurrent.CompletableFuture.runAsync(() -> webUiPingServer(target));
        } catch (Throwable t) {
            synchronized (WU_LOCK) {
                wuPingsInFlight.remove(target);
            }
        }
    }

    /**
     * 1.8.9 server list ping (protocol 47) with a hard timeout, bounded response and one
     * queued {@code serverPing:result}. Runs off the engine thread; never throws.
     */
    private static void webUiPingServer(String address) {
        java.net.Socket socket = null;
        String status = "error";
        int playersOnline = -1;
        int playersMax = -1;
        long ping = -1L;
        String error = "Unable to ping server.";
        try {
            String host = address;
            int port = 25565;
            int colon = address.lastIndexOf(':');
            if (colon > 0 && colon < address.length() - 1) {
                String portText = address.substring(colon + 1);
                boolean digits = portText.length() > 0;
                for (int i = 0; i < portText.length(); i++) {
                    digits = digits && Character.isDigit(portText.charAt(i));
                }
                if (digits) {
                    host = address.substring(0, colon);
                    port = Integer.parseInt(portText);
                }
            }
            if (host.length() > 0 && host.charAt(0) == '[' && host.endsWith("]")) {
                host = host.substring(1, host.length() - 1);
            }
            long start = System.currentTimeMillis();
            socket = new java.net.Socket();
            socket.connect(new java.net.InetSocketAddress(host, port), WU_PING_TIMEOUT_MILLIS);
            socket.setSoTimeout(WU_PING_TIMEOUT_MILLIS);
            java.io.OutputStream out = socket.getOutputStream();
            java.io.ByteArrayOutputStream handshake = new java.io.ByteArrayOutputStream();
            webUiWriteVarInt(handshake, 0);
            webUiWriteVarInt(handshake, 47);
            webUiWriteString(handshake, host);
            handshake.write((port >> 8) & 0xFF);
            handshake.write(port & 0xFF);
            webUiWriteVarInt(handshake, 1);
            byte[] handshakeBytes = handshake.toByteArray();
            webUiWriteVarInt(out, handshakeBytes.length);
            out.write(handshakeBytes);
            out.write(new byte[]{1, 0});
            out.flush();
            java.io.InputStream in = socket.getInputStream();
            int length = webUiReadVarInt(in);
            if (length <= 0 || length > WU_PING_RESPONSE_MAX) {
                throw new java.io.IOException("bad status length " + length);
            }
            byte[] data = new byte[length];
            int off = 0;
            while (off < data.length) {
                int n = in.read(data, off, data.length - off);
                if (n < 0) {
                    break;
                }
                off += n;
            }
            if (off != data.length) {
                throw new java.io.IOException("status truncated");
            }
            int[] pos = new int[]{0};
            int packetId = webUiReadVarInt(data, pos);
            int stringLength = webUiReadVarInt(data, pos);
            if (packetId != 0 || stringLength < 0 || stringLength > data.length - pos[0]) {
                throw new java.io.IOException("bad status packet");
            }
            String json = new String(data, pos[0], stringLength,
                    java.nio.charset.StandardCharsets.UTF_8);
            java.util.Map<?, ?> root = webUiMap(webUiJsonParse(json));
            java.util.Map<?, ?> players = root == null ? null : webUiMap(root.get("players"));
            if (players != null) {
                Object online = players.get("online");
                Object max = players.get("max");
                playersOnline = online instanceof Number ? ((Number) online).intValue() : -1;
                playersMax = max instanceof Number ? ((Number) max).intValue() : -1;
            }
            ping = System.currentTimeMillis() - start;
            status = "success";
            error = null;
        } catch (Throwable t) {
            error = t.getMessage() == null ? error
                    : truncate(t.getMessage(), WU_TEXT_MAX);
        } finally {
            if (socket != null) {
                try {
                    socket.close();
                } catch (Throwable ignored) {
                    // best effort
                }
            }
            synchronized (WU_LOCK) {
                wuPingsInFlight.remove(address);
            }
            StringBuilder payload = new StringBuilder(160);
            payload.append("{\"address\":").append(webUiJsonString(address))
                    .append(",\"status\":").append(webUiJsonString(status))
                    .append(",\"ping\":").append(ping)
                    .append(",\"playersOnline\":").append(playersOnline)
                    .append(",\"playersMax\":").append(playersMax);
            if (error != null) {
                payload.append(",\"error\":").append(webUiJsonString(error));
            }
            payload.append('}');
            webUiQueueRawEvent("serverPing:result", payload.toString());
        }
    }

    private static void webUiQueueRawEvent(String name, String payload) {
        if (name == null || payload == null) {
            return;
        }
        synchronized (WU_LOCK) {
            for (int i = 0; i < wuRawEventCount; i++) {
                if (name.equals(wuRawEventNames[i])) {
                    wuRawEventPayloads[i] = payload;
                    return;
                }
            }
            if (wuRawEventCount >= WU_EVENT_MAX) {
                return;
            }
            wuRawEventNames[wuRawEventCount] = name;
            wuRawEventPayloads[wuRawEventCount] = payload;
            wuRawEventCount++;
        }
    }

    private static void webUiFlushRawEvents() {
        while (true) {
            String name;
            String payload;
            synchronized (WU_LOCK) {
                if (wuRawEventCount <= 0) {
                    return;
                }
                name = wuRawEventNames[0];
                payload = wuRawEventPayloads[0];
                for (int i = 0; i < wuRawEventCount - 1; i++) {
                    wuRawEventNames[i] = wuRawEventNames[i + 1];
                    wuRawEventPayloads[i] = wuRawEventPayloads[i + 1];
                }
                wuRawEventCount--;
                wuRawEventNames[wuRawEventCount] = null;
                wuRawEventPayloads[wuRawEventCount] = null;
            }
            webUiEvalNoResult("window.lunarInternalAccept && window.lunarInternalAccept("
                    + webUiJsonString(name) + ", " + payload + ");");
        }
    }

    private static void webUiWriteVarInt(java.io.OutputStream out, int value) throws java.io.IOException {
        while (true) {
            int bits = value & 0x7F;
            value >>>= 7;
            if (value == 0) {
                out.write(bits);
                return;
            }
            out.write(bits | 0x80);
        }
    }

    private static void webUiWriteString(java.io.OutputStream out, String text)
            throws java.io.IOException {
        byte[] bytes = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        webUiWriteVarInt(out, bytes.length);
        out.write(bytes);
    }

    private static int webUiReadVarInt(java.io.InputStream in) throws java.io.IOException {
        int value = 0;
        int shift = 0;
        while (shift < 35) {
            int b = in.read();
            if (b < 0) {
                throw new java.io.IOException("varint truncated");
            }
            value |= (b & 0x7F) << shift;
            if ((b & 0x80) == 0) {
                return value;
            }
            shift += 7;
        }
        throw new java.io.IOException("varint too long");
    }

    private static int webUiReadVarInt(byte[] data, int[] pos) throws java.io.IOException {
        int value = 0;
        int shift = 0;
        while (shift < 35) {
            if (pos[0] >= data.length) {
                throw new java.io.IOException("varint truncated");
            }
            int b = data[pos[0]++] & 0xFF;
            value |= (b & 0x7F) << shift;
            if ((b & 0x80) == 0) {
                return value;
            }
            shift += 7;
        }
        throw new java.io.IOException("varint too long");
    }

    /** camelCase anchor id to the snake_case name the HTML HUD style mapper expects. */
    private static String webUiSnakeAnchor(String anchor) {
        if (anchor == null || anchor.length() == 0) {
            return "top_left";
        }
        StringBuilder out = new StringBuilder(anchor.length() + 4);
        for (int i = 0; i < anchor.length(); i++) {
            char c = anchor.charAt(i);
            if (Character.isUpperCase(c)) {
                out.append('_').append(Character.toLowerCase(c));
            } else {
                out.append(c);
            }
        }
        return out.toString();
    }

    /** lunarPlus payload: the bridge object plus the colour pickers' option lists. */
    private static String webUiLunarPlusJson() {
        return "{\"lunarPlus\":{\"isLunarPlus\":false,\"logoColor\":\"#FFFFFF\","
                + "\"plusColor\":\"#000000\"},\"availableLogoColors\":[],"
                + "\"availableColors\":[],\"selectedLogoColor\":null,"
                + "\"selectedPlusColor\":null}";
    }

    /** savedSkins payload from Lunar's saved_skins.json (texture url -> name/type). */
    private static String webUiSavedSkinsJson() {
        java.util.List<Object> skins = new java.util.ArrayList<Object>();
        Object root = webUiJsonParse(webUiReadText(
                webUiLunarFile("settings/game/saved_skins.json"), WU_PROFILES_FILE_MAX));
        java.util.Map<?, ?> doc = webUiMap(root);
        if (doc != null) {
            int index = 0;
            for (java.util.Map.Entry<?, ?> entry : doc.entrySet()) {
                if (skins.size() >= WU_SAVED_SKIN_MAX) {
                    break;
                }
                java.util.Map<?, ?> value = webUiMap(entry.getValue());
                if (value == null) {
                    continue;
                }
                String url = truncate(String.valueOf(entry.getKey()), 2 * WU_TEXT_MAX);
                String hash = url;
                int slash = url.lastIndexOf('/');
                if (slash >= 0 && slash + 1 < url.length()) {
                    hash = url.substring(slash + 1);
                }
                String name = webUiMapString(value, "name", WU_TEXT_MAX);
                String type = webUiMapString(value, "type", WU_TEXT_MAX);
                java.util.LinkedHashMap<String, Object> skin =
                        new java.util.LinkedHashMap<String, Object>();
                skin.put("hash", hash);
                skin.put("name", name == null ? hash : name);
                skin.put("type", type == null ? "classic" : type);
                skin.put("favoriteIndex", Integer.valueOf(index));
                java.util.LinkedHashMap<String, Object> inner =
                        new java.util.LinkedHashMap<String, Object>();
                inner.put("hash", hash);
                skin.put("skin", inner);
                skins.add(skin);
                index++;
            }
        }
        return "{\"savedSkins\":" + webUiJsonText(skins) + ",\"actual\":null}";
    }

    /** styngr payload from Lunar's jams.json, projected to the fields the jam list reads. */
    private static String webUiStyngrJson() {
        java.util.List<Object> items = new java.util.ArrayList<Object>();
        Object root = webUiJsonParse(webUiReadText(
                webUiLunarFile("settings/game/jams.json"), WU_JAMS_FILE_MAX));
        java.util.Map<?, ?> doc = webUiMap(root);
        java.util.List<?> jams = doc == null ? null : webUiList(doc.get("jams"));
        if (jams != null) {
            for (int i = 0; i < jams.size() && items.size() < WU_STYNGR_MAX; i++) {
                java.util.Map<?, ?> jam = webUiMap(jams.get(i));
                if (jam == null) {
                    continue;
                }
                java.util.LinkedHashMap<String, Object> item =
                        new java.util.LinkedHashMap<String, Object>();
                item.put("id", webUiScalar(jam.get("id")));
                item.put("name", webUiMapString(jam, "name", WU_TEXT_MAX));
                item.put("image", webUiMapString(jam, "image", 2 * WU_TEXT_MAX));
                item.put("song", webUiMapString(jam, "song", WU_TEXT_MAX));
                item.put("artist", webUiMapString(jam, "artist", WU_TEXT_MAX));
                item.put("album", webUiMapString(jam, "album", WU_TEXT_MAX));
                item.put("lyrics", webUiMapString(jam, "lyrics", 4 * WU_TEXT_MAX));
                item.put("durationMillis", webUiScalar(jam.get("durationMillis")));
                item.put("genres", webUiStringList(jam.get("genres"), 16));
                items.add(item);
            }
        }
        return "{\"items\":" + webUiJsonText(items) + "}";
    }

    // CHAT_SECTION_ANCHOR
}
