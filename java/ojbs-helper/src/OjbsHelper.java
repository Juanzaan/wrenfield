import org.lwjgl.BufferUtils;
import org.lwjgl.input.Keyboard;
import org.lwjgl.input.Mouse;
import org.lwjgl.opengl.EXTFramebufferObject;
import org.lwjgl.opengl.GL11;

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
    /** Number of HUD elements carried by the helper. */
    public static final int HUD_ELEMENT_COUNT = 23;
    /** Maximum scoreboard rows Lunar keeps. */
    public static final int HUD_MAX_SCOREBOARD_ROWS = 15;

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

    private static final String[] hudElementIds = {
        "watermark", "clock", "cps", "keystrokes", "coordinates", "direction", "fps",
        "ping", "armor-status", "potion-effects", "saturation", "potion-counter",
        "day-counter", "server-address", "memory", "playtime", "velocity", "reach",
        "scoreboard", "staff_list", "item_counter", "xp_bar", "food_bar"
    };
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
    private static int hudElementLineCount;
    private static int hudElementContentWidth;
    private static int hudElementContentHeight;
    private static boolean hudElementVisible;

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

    private static float hudGuiScale;
    private static boolean hudUseMinecraftGuiScale;
    private static boolean hudClock24h;
    private static int hudPotionMode;
    private static boolean hudScoreboardLockToVanilla;
    private static long hudSessionStartMillis;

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
            hudElementTextColor[i] = HUD_TEXT_COLOR;
            hudElementPanelColor[i] = HUD_PANEL_COLOR;
            hudElementBorderColor[i] = HUD_BORDER_COLOR;
        }
        // Defaults mirror crates/ojbs-core/src/modules.rs: anchor and inward dx/dy.
        hudApplyDefaults(0, HUD_ANCHOR_TOP_LEFT, 14, 14);
        hudApplyDefaults(1, HUD_ANCHOR_TOP_LEFT, 14, 50);
        hudApplyDefaults(2, HUD_ANCHOR_BOTTOM_LEFT, 20, 20);
        hudApplyDefaults(3, HUD_ANCHOR_BOTTOM_RIGHT, 24, 24);
        hudApplyDefaults(4, HUD_ANCHOR_TOP_LEFT, 14, 86);
        hudApplyDefaults(5, HUD_ANCHOR_TOP_LEFT, 14, 122);
        hudApplyDefaults(6, HUD_ANCHOR_TOP_RIGHT, 14, 14);
        hudApplyDefaults(7, HUD_ANCHOR_TOP_RIGHT, 14, 50);
        hudApplyDefaults(8, HUD_ANCHOR_TOP_LEFT, 14, 158);
        hudApplyDefaults(9, HUD_ANCHOR_TOP_LEFT, 14, 194);
        hudApplyDefaults(10, HUD_ANCHOR_TOP_LEFT, 14, 250);
        hudApplyDefaults(11, HUD_ANCHOR_TOP_LEFT, 14, 286);
        hudApplyDefaults(12, HUD_ANCHOR_TOP_LEFT, 14, 322);
        hudApplyDefaults(13, HUD_ANCHOR_TOP_RIGHT, 14, 86);
        hudApplyDefaults(14, HUD_ANCHOR_TOP_RIGHT, 14, 122);
        hudApplyDefaults(15, HUD_ANCHOR_TOP_RIGHT, 14, 158);
        hudApplyDefaults(16, HUD_ANCHOR_BOTTOM_LEFT, 20, 56);
        hudApplyDefaults(17, HUD_ANCHOR_BOTTOM_LEFT, 20, 88);
        hudApplyDefaults(18, HUD_ANCHOR_TOP_RIGHT, 14, 194);
        hudApplyDefaults(19, HUD_ANCHOR_BOTTOM_RIGHT, 24, 160);
        hudApplyDefaults(20, HUD_ANCHOR_BOTTOM_LEFT, 20, 120);
        hudApplyDefaults(21, HUD_ANCHOR_BOTTOM_LEFT, 20, 152);
        hudApplyDefaults(22, HUD_ANCHOR_BOTTOM_LEFT, 20, 184);
        // Scoreboard draws its own header/body panels and text inset.
        hudElementBackground[18] = false;
        hudElementShadow[18] = false;
        // Armor status draws its own panel with Lunar's 4 px total pad.
        hudElementBackground[8] = false;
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

    /** Maximum mod rows accepted by {@link #setModTable(String[])}. */
    public static final int MAX_MODS = 64;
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
     *   <li>{@code int}: value in min..max, step 1.</li>
     *   <li>{@code float}: value in min..max, step {@code (max-min)/100} floored at 0.01.</li>
     *   <li>{@code enum}: value is the selected choice, default is the comma-separated
     *       choice list, min/max are the first/last choice indexes.</li>
     *   <li>{@code color}: value is an ARGB hex string; {@code colour} is accepted as an
     *       alias so the screen's HSV picker sees the row.</li>
     * </ul>
     */
    public static final int OPTION_SPEC_FIELDS = 7;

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
        if (rows != null) {
            for (int i = 0; i < rows.length && n < MAX_MODS; i++) {
                String row = sanitizeModRow(rows[i]);
                if (row != null) {
                    clean[n++] = row;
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
                String spec = sanitizeOptionSpec(specs[i]);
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

    private static String sanitizeOptionSpec(String spec) {
        if (spec == null) {
            return null;
        }
        String[] f = spec.split("\\|", -1);
        String key = sanitizeId(f.length > 0 ? f[0] : null);
        if (key == null) {
            return null;
        }
        String type = f.length > 1 ? f[1].trim().toLowerCase(java.util.Locale.ROOT) : "boolean";
        if ("colour".equals(type)) {
            type = "color";
        }
        if (!"boolean".equals(type) && !"int".equals(type) && !"float".equals(type)
                && !"enum".equals(type) && !"color".equals(type)) {
            type = "boolean";
        }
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
        String label = sanitizeDisplay(f.length > 6 ? f[6] : null, MAX_MENU_NAME_LENGTH);
        if (label == null) {
            label = key;
        }
        return key + "|" + type + "|" + value + "|" + def + "|" + min + "|" + max + "|" + label;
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

    // ---- Lunar HUD framework: anchor model ----------------------------------------------

    private static void hudApplyDefaults(int i, int anchor, int dx, int dy) {
        hudElementAnchor[i] = anchor;
        hudElementX[i] = hudInwardX(anchor, dx);
        hudElementY[i] = hudInwardY(anchor, dy);
    }

    private static float hudInwardX(int anchor, float dx) {
        return hudIsRightFamily(anchor) ? -dx : dx;
    }

    private static float hudInwardY(int anchor, float dy) {
        return hudIsBottomFamily(anchor) ? -dy : dy;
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

    // ---- Lunar HUD framework: scale -----------------------------------------------------

    /** Lunar {@code fffhzjqphggrtu#getScale}. */
    private static float hudGetScale(int i) {
        float mcScale = hudMinecraftGuiScale();
        float gui = hudUseMinecraftGuiScale ? mcScale
                : (hudGuiScale > 0.0f ? hudGuiScale : 1.0f / mcScale);
        if (!(gui > 0.0f)) {
            gui = 1.0f;
        }
        float s = hudUseMinecraftGuiScale ? 1.0f / gui : hudElementScale[i] / gui;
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
        int color = hudAlphaFloor(argb);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        try {
            if (!chroma) {
                fr.a(text, x, y, color, shadow);
                return;
            }
            String plain = hudStripFormatting(text);
            float cx = x;
            for (int i = 0; i < plain.length(); i++) {
                String ch = plain.substring(i, i + 1);
                int cc = hudChromaColor(color, cx + y, chromaSpeed, chromaType, width, height);
                fr.a(ch, cx, y, cc, shadow);
                cx += fr.a(ch);
            }
        } finally {
            GL11.glDisable(GL11.GL_TEXTURE_2D);
        }
    }

    // ---- Lunar HUD framework: element drawing -------------------------------------------

    private static void hudMarkDirty() {
        hudCacheDirty = true;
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
     * Lunar {@code fffhzjqphggrtu#weuzcolpbkacmn}: resolve the anchor in unscaled space,
     * then push/scale so the whole element (panel, border, text) grows from its pivot.
     */
    private static void hudDrawElement(avn fr, ave mc, int i, int sw, int sh) {
        if (!hudElementEnabled[i]) {
            hudRectW[i] = 0.0f;
            return;
        }
        float s = hudGetScale(i);
        hudMeasureElement(fr, mc, i);
        if (!hudElementVisible) {
            hudRectW[i] = 0.0f;
            return;
        }
        int w = hudElementBackground[i] ? hudElementContentWidth + 8 : hudElementContentWidth;
        int h = hudElementBackground[i] ? hudElementContentHeight + 8 : hudElementContentHeight;
        GL11.glPushMatrix();
        try {
            GL11.glScalef(s, s, 1.0f);
            float unscaledW = sw / s;
            float unscaledH = sh / s;
            float x = hudAnchorOriginX(hudElementAnchor[i], unscaledW, w) + hudElementX[i] / s;
            float y = hudAnchorOriginY(hudElementAnchor[i], unscaledH, h) + hudElementY[i] / s;
            if (i == 18 && hudScoreboardLockToVanilla) {
                // Lunar lockToVanillaPosition: the vanilla sidebar slot.
                x = unscaledW - w - 1.0f;
                y = unscaledH / 2.0f + hudScoreboardRowCount * 9.0f / 3.0f - h;
            }
            hudRectX[i] = x * s;
            hudRectY[i] = y * s;
            hudRectW[i] = w * s;
            hudRectH[i] = h * s;
            hudUpdateClips(sw, sh, System.currentTimeMillis());
            hudDrawElementBody(fr, mc, i, x, y, w, h, hudClipTop[i], hudClipBottom[i],
                    hudClipLeft[i], hudClipRight[i]);
        } finally {
            GL11.glPopMatrix();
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
                    HUD_BORDER_THICKNESS, hudElementBorderColor[i], ct, cb, cl, cr);
        }
        switch (i) {
            case 3:
                hudDrawKeystrokes(fr, x, y);
                break;
            case 7:
                hudDrawPing(fr, mc, x, y, w, h);
                break;
            case 8:
                hudDrawArmorStatus(fr, mc, x, y, w, h);
                break;
            case 18:
                hudDrawScoreboard(fr, x, y, w, h);
                break;
            case 21:
                hudDrawXpBar(fr, mc.h, x, y, w, h);
                break;
            case 22:
                hudDrawFoodBar(fr, mc.h, x, y, w, h);
                break;
            default:
                hudDrawLines(fr, i, x, y, w, h);
                break;
        }
    }

    /** Text rows: 4 px inset when a background is present, Lunar's 1.88 baseline. */
    private static void hudDrawLines(avn fr, int i, float x, float y, int w, int h) {
        int n = hudElementLineCount;
        if (n <= 0) {
            return;
        }
        int lineH = fr.a;
        int total = n * lineH;
        boolean background = hudElementBackground[i];
        for (int l = 0; l < n; l++) {
            String line = hudElementLines[l];
            if (line == null) {
                continue;
            }
            int textW = fr.a(line);
            float tx;
            if (hudElementAlign[i] == HUD_ALIGN_CENTER) {
                tx = x + w / 2.0f - textW / 2.0f;
            } else if (hudElementAlign[i] == HUD_ALIGN_RIGHT) {
                tx = x + w - (background ? 4 : 0) - textW;
            } else {
                tx = x + (background ? 4 : 0);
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
     * Keystrokes: Lunar's box solver. W sits one gap right of the A/S/D column start,
     * SPACE spans the row under the middle, and the mouse pair splits the last row.
     * Each box's fill and text colour are animated by a press float: 75 ms in, then
     * the fade-out starts after a 75 ms delay and runs 500 ms.
     */
    private static void hudDrawKeystrokes(avn fr, float x, float y) {
        int box = 18;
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
        hudKeyBox(fr, x, y + (box + gap) * 2, full, box, "SPACE", spaceAnim);
        hudKeyBox(fr, x, y + (box + gap) * 3, half, box, "LMB", lmbAnim);
        hudKeyBox(fr, x + half + gap, y + (box + gap) * 3, half, box, "RMB", rmbAnim);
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
        hudRoundedRect(x, y, w, h, radius, hudLerpArgb(HUD_PANEL_COLOR, 0x6FFFFFFF, anim));
        hudRoundedOutline(x, y, w, h, radius, 1.0f, HUD_BORDER_COLOR);
        int textW = fr.a(label);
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
        hudRoundedRect(x, y + headerTop, w, fh, HUD_CORNER_RADIUS, HUD_SCOREBOARD_COLOR);
        hudRoundedRect(x, y + bodyTop, w, h - fh, HUD_CORNER_RADIUS, HUD_SCOREBOARD_COLOR);
        if (hudElementBorder[18]) {
            hudRoundedOutline(x, y, w, h, HUD_CORNER_RADIUS, HUD_BORDER_THICKNESS,
                    hudElementBorderColor[18]);
        }
        boolean shadow = hudElementShadow[18];
        for (int i = 0; i < rows; i++) {
            String name = hudScoreboardNames[i];
            if (name == null) {
                continue;
            }
            float rowY = y + h - (i + 1) * fh;
            String row = name + ": " + hudScoreboardScores[i];
            hudDrawText(fr, row, x + 2.0f, rowY, -1, shadow, hudElementChroma[18],
                    hudElementChromaSpeed[18], hudElementChromaType[18], w, h);
        }
        String title = hudScoreboardTitle;
        if (title != null && !title.isEmpty()) {
            int titleW = fr.a(title);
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
                hudAddLine(right > 0 ? left + " | " + right + " CPS" : left + " CPS",
                        hudElementTextColor[2]);
                break;
            }
            case 3:
                hudElementContentWidth = 56;
                hudElementContentHeight = 75;
                return;
            case 4: {
                if (player == null) {
                    hudAddLine("X: --, Y: --, Z: --", hudElementTextColor[4]);
                    break;
                }
                hudAddLine("X: " + hudFixed(player.s) + ", Y: " + hudFixed(player.t)
                        + ", Z: " + hudFixed(player.u) + ", " + hudCardinal(player.y),
                        hudElementTextColor[4]);
                break;
            }
            case 5: {
                if (player == null) {
                    hudAddLine("--", hudElementTextColor[5]);
                    break;
                }
                hudAddLine(hudCardinal(player.y) + " " + hudFixed1(player.y) + " / "
                        + hudFixed1(player.z), hudElementTextColor[5]);
                break;
            }
            case 6:
                hudAddLine(fps + " FPS", hudElementTextColor[6]);
                break;
            case 7: {
                int ping = hudPing(mc);
                String text = ping < 0 ? "[--ms]" : "[" + ping + "ms]";
                hudAddLine(text, hudElementTextColor[7]);
                hudElementContentWidth = HUD_PING_BARS_WIDTH + 2 + fr.a(text);
                hudElementContentHeight = Math.max(HUD_PING_BARS_HEIGHT, fr.a);
                return;
            }
            case 8: {
                int pieces = hudArmorCount(player);
                if (pieces <= 0) {
                    hudElementVisible = false;
                    return;
                }
                hudElementContentWidth = 20;
                hudElementContentHeight = pieces * 18 + 2;
                return;
            }
            case 9:
                hudPotionLines(fr, player);
                break;
            case 10: {
                int food = 0;
                float saturation = 0.0f;
                if (player != null && player.cl() != null) {
                    food = player.cl().a();
                    saturation = player.cl().e();
                }
                hudAddLine("Sat: " + hudFixed(saturation) + " Food: " + food,
                        hudElementTextColor[10]);
                break;
            }
            case 11:
                hudAddLine("Potions: " + hudPotionCount(player), hudElementTextColor[11]);
                break;
            case 12: {
                long day = 0L;
                if (mc.f != null) {
                    day = mc.f.K() / 24000L;
                }
                hudAddLine("Day: " + day, hudElementTextColor[12]);
                break;
            }
            case 13: {
                String address = hudServerAddress(mc);
                hudAddLine(address, hudElementTextColor[13]);
                break;
            }
            case 14: {
                Runtime runtime = Runtime.getRuntime();
                long used = (runtime.totalMemory() - runtime.freeMemory()) >> 20;
                long max = runtime.maxMemory() >> 20;
                hudAddLine("Mem: " + used + "/" + max + " MB", hudElementTextColor[14]);
                break;
            }
            case 15:
                hudAddLine("Playtime: " + hudPlaytime(), hudElementTextColor[15]);
                break;
            case 16: {
                if (player == null) {
                    hudAddLine("Vel: --", hudElementTextColor[16]);
                    break;
                }
                double speed = Math.sqrt(player.v * player.v + player.x * player.x) * 20.0;
                hudAddLine("Vel: " + hudFixed(speed), hudElementTextColor[16]);
                break;
            }
            case 17: {
                String reach = hudReachText(mc, player);
                hudAddLine(reach, hudElementTextColor[17]);
                break;
            }
            case 18:
                hudMeasureScoreboard(fr, mc);
                return;
            case 19:
                hudStaffLines(mc);
                break;
            case 20: {
                zx held = player == null ? null : player.bA();
                if (held == null) {
                    hudAddLine("--", hudElementTextColor[20]);
                } else {
                    hudAddLine(hudShort(held.q()) + " x" + held.b, hudElementTextColor[20]);
                }
                break;
            }
            case 21:
                hudElementContentWidth = 80 + 3 + fr.a("Lv 30");
                hudElementContentHeight = fr.a;
                return;
            case 22:
                hudElementContentWidth = 80 + 3 + fr.a("Food 20/20");
                hudElementContentHeight = fr.a;
                return;
            default:
                break;
        }
        if (hudElementLineCount <= 0) {
            hudElementVisible = false;
            return;
        }
        int maxWidth = 0;
        for (int l = 0; l < hudElementLineCount; l++) {
            if (hudElementLines[l] == null) {
                continue;
            }
            int lineWidth = fr.a(hudElementLines[l]);
            if (lineWidth > maxWidth) {
                maxWidth = lineWidth;
            }
        }
        hudElementContentWidth = maxWidth;
        hudElementContentHeight = hudElementLineCount == 1
                ? fr.a : hudElementLineCount * fr.a + hudElementLineCount;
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

    /**
     * Armor status: one item icon per worn piece in a column, 2 px gap, panel pad 2/3.
     * Icons go through RenderItem's GUI paths, the same calls the vanilla inventory uses,
     * including the durability overlay.
     */
    private static void hudDrawArmorStatus(avn fr, ave mc, float x, float y, int w, int h) {
        float radius = hudElementRounded[8] ? HUD_CORNER_RADIUS : 0.0f;
        hudRoundedRect(x, y, w, h, radius, hudElementPanelColor[8]);
        if (hudElementBorder[8]) {
            hudRoundedOutline(x, y, w, h, radius, HUD_BORDER_THICKNESS,
                    hudElementBorderColor[8]);
        }
        if (mc.h == null || mc.h.bi == null || mc.h.bi.b == null) {
            return;
        }
        bjh renderer = mc.ag();
        if (renderer == null) {
            return;
        }
        boolean prevTexture = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);
        boolean prevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
        boolean prevLighting = GL11.glIsEnabled(GL11.GL_LIGHTING);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glEnable(GL11.GL_DEPTH_TEST);
        GL11.glDisable(GL11.GL_LIGHTING);
        try {
            int row = 0;
            for (int slot = 0; slot < mc.h.bi.b.length && slot < 4; slot++) {
                zx stack = mc.h.bi.b[slot];
                if (stack == null) {
                    continue;
                }
                int ix = (int) (x + 2.0f);
                int iy = (int) (y + 3.0f + row * 18.0f);
                GL11.glPushMatrix();
                try {
                    renderer.a(stack, ix, iy);
                    renderer.a(fr, stack, ix, iy);
                } finally {
                    GL11.glPopMatrix();
                }
                row++;
            }
        } finally {
            restoreEnabled(GL11.GL_TEXTURE_2D, prevTexture);
            restoreEnabled(GL11.GL_DEPTH_TEST, prevDepth);
            restoreEnabled(GL11.GL_LIGHTING, prevLighting);
        }
    }

    /** Ping: 5-bar icon at 2x plus the bracketed millisecond text. */
    private static void hudDrawPing(avn fr, ave mc, float x, float y, int w, int h) {
        int ping = hudPing(mc);
        int tier = hudPingTier(ping);
        for (int b = 0; b < 5; b++) {
            setColor(b < tier ? hudPingColor(ping) : 0xFF606060);
            hudQuad(x + b * 4.0f, y + (h - HUD_PING_BARS_HEIGHT) / 2.0f, 2.0f,
                    HUD_PING_BARS_HEIGHT);
        }
        String text = ping < 0 ? "[--ms]" : "[" + ping + "ms]";
        hudDrawText(fr, text, x + HUD_PING_BARS_WIDTH + 2.0f, y + (h - fr.a) / 2.0f,
                hudElementTextColor[7], hudElementShadow[7], hudElementChroma[7],
                hudElementChromaSpeed[7], hudElementChromaType[7], w, h);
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

    /** Dynamic ping colour: green at 0 ms through red at 1000 ms. */
    private static int hudPingColor(int ping) {
        int p = ping < 0 ? 0 : (ping > 1000 ? 1000 : ping);
        float hue = (1.0f - p / 1000.0f) * 0.33f;
        return hsbToRgb(hue, 1.0f, 1.0f);
    }

    private static void hudPotionLines(avn fr, bew player) {
        if (player == null) {
            return;
        }
        java.util.Collection<?> effects;
        try {
            effects = player.bl();
        } catch (Throwable t) {
            return;
        }
        if (effects == null || effects.isEmpty()) {
            return;
        }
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
            int amplifier = effect.c();
            hudPotionSeconds[shown] = effect.b() / 20;
            StringBuilder sb = new StringBuilder(24);
            sb.append(name);
            if (amplifier > 0 && hudPotionMode != 1) {
                sb.append(' ').append(hudRoman(amplifier + 1));
            }
            if (hudPotionMode != 2) {
                sb.append(' ').append(hudDuration(hudPotionSeconds[shown]));
            }
            hudAddLine(sb.toString(), hudElementTextColor[9]);
            shown++;
        }
        if (hudPotionMode == 2 && shown > 0) {
            // Vanilla style: duration in a right-hand column, aligned in pixels.
            int column = 0;
            for (int i = 0; i < shown; i++) {
                int lineWidth = fr.a(hudElementLines[i]);
                if (lineWidth > column) {
                    column = lineWidth;
                }
            }
            column += 2;
            for (int i = 0; i < shown; i++) {
                StringBuilder sb = new StringBuilder(hudElementLines[i]);
                int guard = 0;
                while (fr.a(sb.toString()) < column && guard < 64) {
                    sb.append(' ');
                    guard++;
                }
                sb.append(hudDuration(hudPotionSeconds[i]));
                hudElementLines[i] = sb.toString();
            }
        }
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
                return "singleplayer";
            }
            return hudShort(data.b);
        } catch (Throwable t) {
            return "singleplayer";
        }
    }

    private static String hudReachText(ave mc, bew player) {
        if (player == null || !hudHasAttack) {
            return "Reach: --";
        }
        long age = System.currentTimeMillis() - hudLastAttackMillis;
        // Lunar shows a hit for four ticks (200 ms) and then drops it.
        if (age < 0L || age > 200L) {
            return "Reach: --";
        }
        double range = 4.5;
        double distance = hudLastAttackDistance;
        if (distance > range) {
            distance = range;
        }
        return "Reach: " + hudFixed(distance);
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
                    hudScoreboardTitle = hudShort(title);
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
                            hudScoreboardNames[hudScoreboardRowCount] = hudShort(name);
                            hudScoreboardScores[hudScoreboardRowCount] = score.c();
                            hudScoreboardRowCount++;
                        }
                    }
                }
            }
        }
        int rows = hudScoreboardRowCount;
        if (hudScoreboardTitle == null && rows == 0) {
            hudElementVisible = false;
            return;
        }
        int widest = hudScoreboardTitle == null ? 0 : fr.a(hudScoreboardTitle);
        for (int i = 0; i < rows; i++) {
            int lineWidth = fr.a(hudScoreboardNames[i]) + fr.a(": ")
                    + fr.a(Integer.toString(hudScoreboardScores[i]));
            if (lineWidth > widest) {
                widest = lineWidth;
            }
        }
        hudElementContentWidth = widest + 4;
        hudElementContentHeight = rows * fr.a + 10;
    }

    // ---- Lunar HUD framework: live values ------------------------------------------------

    private static String hudClockText() {
        java.util.Calendar cal = java.util.Calendar.getInstance();
        int hour = cal.get(java.util.Calendar.HOUR_OF_DAY);
        int minute = cal.get(java.util.Calendar.MINUTE);
        if (hudClock24h) {
            return hudPad2(hour) + ":" + hudPad2(minute);
        }
        int h12 = hour % 12;
        if (h12 == 0) {
            h12 = 12;
        }
        return h12 + ":" + hudPad2(minute) + " " + (hour < 12 ? "AM" : "PM");
    }

    private static String hudDuration(int seconds) {
        int s = seconds < 0 ? 0 : seconds;
        return (s / 60) + ":" + hudPad2(s % 60);
    }

    private static String hudPlaytime() {
        long now = System.currentTimeMillis();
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

    private static String hudFixed(double value) {
        return String.format(java.util.Locale.US, "%.2f", Double.valueOf(value));
    }

    private static String hudFixed1(double value) {
        return String.format(java.util.Locale.US, "%.1f", Double.valueOf(value));
    }

    private static String hudCardinal(float yaw) {
        float y = yaw % 360.0f;
        if (y < 0.0f) {
            y += 360.0f;
        }
        if (y < 45.0f || y >= 315.0f) {
            return "S";
        }
        if (y < 135.0f) {
            return "W";
        }
        if (y < 225.0f) {
            return "N";
        }
        return "E";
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
                hudRightClicks[hudRightClickHead % HUD_CLICK_RING] = now;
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
     * there and shown for four ticks.
     */
    private static void hudRecordAttack(ave mc, long now) {
        if (mc == null || mc.h == null || mc.i == null) {
            return;
        }
        bew player = mc.h;
        pk target = mc.i;
        double dx = target.s - player.s;
        double dy = (target.t + target.aS()) - (player.t + player.aS());
        double dz = target.u - player.u;
        hudLastAttackDistance = Math.sqrt(dx * dx + dy * dy + dz * dz);
        hudLastAttackMillis = now;
        hudHasAttack = true;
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

    private static boolean hudCacheBegin(int width, int height) {
        if (!hudCacheEnabled || width <= 0 || height <= 0) {
            return false;
        }
        if (!hudCacheReady(width, height)) {
            return false;
        }
        EXTFramebufferObject.glBindFramebufferEXT(
                EXTFramebufferObject.GL_FRAMEBUFFER_EXT, hudFbo);
        return true;
    }

    private static void hudCacheEnd(int width, int height) {
        EXTFramebufferObject.glBindFramebufferEXT(
                EXTFramebufferObject.GL_FRAMEBUFFER_EXT, 0);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, hudFboTexture);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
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
        GL11.glDisable(GL11.GL_TEXTURE_2D);
    }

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


    /** Filled quad; the caller has already set the colour. */
    private static void hudQuad(float x, float y, float w, float h) {
        if (w <= 0.0f || h <= 0.0f) {
            return;
        }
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

    /** Four triangles sweeping {@code k * PI/8}, k = 0..4, the corner arc table. */
    private static void hudQuarterDisc(float cx, float cy, float r, int sx, int sy) {
        GL11.glBegin(GL11.GL_TRIANGLE_FAN);
        try {
            GL11.glVertex2f(cx, cy);
            for (int k = 0; k <= 4; k++) {
                double angle = k * Math.PI / 8.0;
                GL11.glVertex2f(cx + sx * r * (float) Math.cos(angle),
                        cy + sy * r * (float) Math.sin(angle));
            }
        } finally {
            GL11.glEnd();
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

    /** One corner of the stroke: a triangle strip between the outer and inner arc. */
    private static void hudCornerStroke(float cx, float cy, float r, float thickness,
            int sx, int sy) {
        float inner = r - thickness;
        if (inner < 0.0f) {
            inner = 0.0f;
        }
        GL11.glBegin(GL11.GL_TRIANGLE_STRIP);
        try {
            for (int k = 0; k <= 4; k++) {
                double angle = k * Math.PI / 8.0;
                float cos = (float) Math.cos(angle);
                float sin = (float) Math.sin(angle);
                GL11.glVertex2f(cx + sx * r * cos, cy + sy * r * sin);
                GL11.glVertex2f(cx + sx * inner * cos, cy + sy * inner * sin);
            }
        } finally {
            GL11.glEnd();
        }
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

            frameCount++;
            updateFps();
            hudPollClicks(mc);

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
            // In-world cosmetics pass runs after the vanilla HUD, outside the HUD toggle, and
            // only while no screen is open. OjbsWorld.render never throws; the guard is
            // belt-and-braces so a missing/broken world class cannot kill the HUD helper.
            if (mc.m == null) {
                try {
                    OjbsWorld.render(mc);
                } catch (Throwable ignored) {
                }
            }
            consecutiveErrors = 0;
        } catch (Throwable t) {
            consecutiveErrors++;
            if (!errorLogged) {
                errorLogged = true;
                System.err.println("[ojbs] onFrame failed (disables after " + MAX_CONSECUTIVE_ERRORS
                        + " consecutive errors): " + t);
                t.printStackTrace();
            }
            if (consecutiveErrors >= MAX_CONSECUTIVE_ERRORS) {
                disabled = true;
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

        if (colorBuf == null) {
            colorBuf = BufferUtils.createFloatBuffer(16);
            // GL_LINE_WIDTH is a single float, but LWJGL's glGetFloat requires a buffer sized
            // for the maximum parameter count of the queried state (16), not the actual count.
            lineBuf = BufferUtils.createFloatBuffer(16);
            // LWJGL 2 checks glGetInteger buffers against 16 elements regardless of the queried
            // state, so the save/restore scratch buffer must be 16 ints even for single values.
            intBuf = BufferUtils.createIntBuffer(16);
        }

        // --- save state -----------------------------------------------------------------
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

        colorBuf.clear();
        GL11.glGetFloat(GL11.GL_COLOR_CLEAR_VALUE, colorBuf);
        float prevClearR = colorBuf.get(0);
        float prevClearG = colorBuf.get(1);
        float prevClearB = colorBuf.get(2);
        float prevClearA = colorBuf.get(3);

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

            boolean cacheActive = hudCacheBegin(sw, sh);
            if (cacheActive) {
                try {
                    long now = System.currentTimeMillis();
                    // Redraw at most every 50 ms, immediately when the HUD is dirty.
                    if (hudCacheDirty || hudCacheLastMillis == 0L
                            || now - hudCacheLastMillis >= HUD_CACHE_THROTTLE_MILLIS
                            || now < hudCacheLastMillis) {
                        hudCacheDirty = false;
                        hudCacheLastMillis = now;
                        GL11.glClearColor(0.0f, 0.0f, 0.0f, 0.0f);
                        GL11.glClear(GL11.GL_COLOR_BUFFER_BIT);
                        GL11.glEnable(GL11.GL_BLEND);
                        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
                        drawHudContent(fr, sw, sh);
                    }
                } finally {
                    hudCacheEnd(sw, sh);
                    GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
                }
            } else {
                drawHudContent(fr, sw, sh);
            }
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
            GL11.glClearColor(prevClearR, prevClearG, prevClearB, prevClearA);
            GL11.glColor4f(prevR, prevG, prevB, prevA);
            if (prevTextureId != 0) {
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, prevTextureId);
            }
        }
    }

    private static void drawHudContent(avn fr, int sw, int sh) {
        long now = System.currentTimeMillis();
        // Every element goes through the Lunar transform: push, scale, anchor resolve,
        // draw, pop. Draw order is the element table order.
        ave mc = ave.A();
        if (mc != null) {
            for (int i = 0; i < HUD_ELEMENT_COUNT; i++) {
                hudDrawElement(fr, mc, i, sw, sh);
            }
        }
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
                int cw = bar + pad + fr.a(cosmetics) + pad;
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

    /**
     * Draws text with GL_TEXTURE_2D enabled: the HUD pass keeps texturing disabled for its
     * flat fills, but the font renderer draws textured glyph quads and would otherwise
     * paint solid colored blocks.
     */
    private static void hudText(avn fr, String text, float x, float y, int color) {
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
}
