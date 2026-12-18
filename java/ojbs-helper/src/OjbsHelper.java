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
            // Sound requests queued by off-thread callers are played here, on the render
            // thread. A failing sound never counts towards the helper fail-safe.
            try {
                soundDrainQueue();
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

    // Input field.
    private static final StringBuilder chatInput = new StringBuilder(256);
    private static int chatInputCursor;
    private static boolean chatInputOpen;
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

    // Popups.
    private static final String[] chatPopupIds = new String[CHAT_MAX_POPUPS];
    private static final String[] chatPopupTitles = new String[CHAT_MAX_POPUPS];
    private static final String[][] chatPopupOptions =
            new String[CHAT_MAX_POPUPS][CHAT_MAX_POPUP_OPTIONS];
    private static final long[] chatPopupEnds = new long[CHAT_MAX_POPUPS];
    private static int chatPopupCount;
    private static int chatPopupsMaxShown = 5;
    private static int chatPopupsDurationSeconds = 15;
    private static boolean chatPopupsOverrideDuration;
    private static int chatPopupsPosition = CHAT_POPUP_TOP_CENTER;
    private static final String[] chatPopupRulePatterns = new String[CHAT_POPUP_RULES];
    private static final long[] chatPopupRuleSeconds = new long[CHAT_POPUP_RULES];

    // Apollo chat buttons.
    private static final String[] chatButtonLabels = new String[CHAT_MAX_BUTTONS];
    private static final String[] chatButtonActions = new String[CHAT_MAX_BUTTONS];
    private static int chatButtonCount;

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

    /** Peek: draws the chat visually without opening the input (chatPeekKeybind held). */
    public static void setChatPeekHeld(boolean held) {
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

    /** inputFieldOpacity 0..10, default 5; 5 and above is fully opaque. */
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
            chatTabCount = 1;
        }
    }

    private static int chatRouteTabsLocked(String text, String sender) {
        int mask = 1;
        for (int t = 1; t < chatTabCount && t < 31; t++) {
            if (chatTabMatches(t, text, sender)) {
                mask |= 1 << t;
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
            return CHAT_INPUT_IGNORED;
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
            }
            int last = chatTabCount - 1;
            chatTabNames[last] = null;
            chatTabKinds[last] = 0;
            chatTabPrefixes[last] = null;
            chatTabPatterns[last] = null;
            chatTabUnread[last] = 0;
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

    /** Pushes one popup; id replaces an existing entry. Duration 0 uses the option/rule value. */
    public static boolean addChatPopup(String id, String title, String[] options, long durationMillis) {
        String cleanId = cleanLine(id, 32);
        String cleanTitle = cleanLine(title, 96);
        if (cleanId == null || cleanTitle == null) {
            return false;
        }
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
                    chatPopupIds[write] = chatPopupIds[read];
                    chatPopupTitles[write] = chatPopupTitles[read];
                    chatPopupOptions[write] = chatPopupOptions[read];
                    chatPopupEnds[write] = chatPopupEnds[read];
                }
                write++;
            }
            for (int i = write; i < chatPopupCount; i++) {
                chatPopupIds[i] = null;
                chatPopupTitles[i] = null;
                chatPopupOptions[i] = null;
                chatPopupEnds[i] = 0L;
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
                        chatPopupIds[i] = chatPopupIds[i + 1];
                        chatPopupTitles[i] = chatPopupTitles[i + 1];
                        chatPopupOptions[i] = chatPopupOptions[i + 1];
                        chatPopupEnds[i] = chatPopupEnds[i + 1];
                    }
                    slot = CHAT_MAX_POPUPS - 1;
                } else {
                    slot = chatPopupCount;
                    chatPopupCount++;
                }
            }
            chatPopupIds[slot] = cleanId;
            chatPopupTitles[slot] = cleanTitle;
            chatPopupEnds[slot] = end;
            String[] stored = new String[CHAT_MAX_POPUP_OPTIONS];
            if (options != null) {
                for (int o = 0; o < options.length && o < CHAT_MAX_POPUP_OPTIONS; o++) {
                    stored[o] = cleanLine(options[o], 48);
                }
            }
            chatPopupOptions[slot] = stored;
            return true;
        }
    }

    public static void clearChatPopups() {
        synchronized (CHAT_LOCK) {
            for (int i = 0; i < CHAT_MAX_POPUPS; i++) {
                chatPopupIds[i] = null;
                chatPopupTitles[i] = null;
                chatPopupOptions[i] = null;
                chatPopupEnds[i] = 0L;
            }
            chatPopupCount = 0;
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
        String cleanLabel = cleanLine(label, 64);
        String cleanAction = cleanLine(action, 16);
        if (cleanLabel == null || cleanAction == null) {
            return false;
        }
        String cleanValue = value == null ? "" : truncate(value.trim(), 256);
        synchronized (CHAT_LOCK) {
            if (chatButtonCount >= CHAT_MAX_BUTTONS) {
                return false;
            }
            chatButtonLabels[chatButtonCount] = cleanLabel;
            chatButtonActions[chatButtonCount] = cleanAction + ":" + cleanValue;
            chatButtonCount++;
            return true;
        }
    }

    /** Rows of {@code label|action|value}; at most 100 are processed, 25 stay live. */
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
            if (addChatButton(f[0], f[1], f.length > 2 ? f[2] : "")) {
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
            chatDrawTabs(fr, sw, sh, open, f, now, mouseX, mouseY);
        }
        if (open && chatInputOpen) {
            chatDrawInput(fr, sw, sh, now);
        }
        chatDrawPopups(fr, sw, sh, now);
        if (open && getChatButtonCount() > 0) {
            chatDrawButtons(fr, sw, sh);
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
        int rightLimit = sw - 2;
        int total = 0;
        synchronized (CHAT_LOCK) {
            for (int t = 0; t < chatTabCount; t++) {
                total += chatTabWidth(fr, t) + (t > 0 ? gap : 0);
            }
        }
        chatTabOverflow = total > rightLimit - startX;
        int left = startX + (chatTabOverflow ? arrow + gap : 0);
        int right = rightLimit - (chatTabOverflow ? arrow + gap : 0);
        chatTabArrowLeftX = startX;
        chatTabArrowRightX = rightLimit - arrow;
        chatTabLayCount = 0;
        int drawX = left;
        synchronized (CHAT_LOCK) {
            int start = chatClampInt(chatTabScrollOffset, 0, Math.max(0, chatTabCount - 1));
            for (int t = start; t < chatTabCount; t++) {
                int w = chatTabWidth(fr, t);
                if (drawX + w > right || chatTabLayCount >= CHAT_MAX_TABS) {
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
        return w < 7 ? 7 : w;
    }

    /** Tab strip (research/29 §2.2): 12 px row at [H-27, H-15), 2 px gaps, 11 px arrows. */
    private static void chatDrawTabs(avn fr, int sw, int sh, boolean open, float f, long now,
            int mouseX, int mouseY) {
        chatTabLayout(fr, sw);
        int y = sh - 27;
        float fade = open ? 1.0f : chatTabFade(now);
        int alpha = (int) (fade * f * 255.0f);
        if (alpha <= 3) {
            return;
        }
        if (chatTabOverflow) {
            chatDrawTabArrow(fr, chatTabArrowLeftX, y, false, alpha, mouseX, mouseY);
            chatDrawTabArrow(fr, chatTabArrowRightX, y, true, alpha, mouseX, mouseY);
        }
        for (int i = 0; i < chatTabLayCount; i++) {
            int t = chatTabLayIndex[i];
            int x = chatTabLayX[i];
            int w = chatTabLayW[i];
            boolean hovered = mouseX >= x && mouseX < x + w && mouseY >= y && mouseY < y + 12;
            fillRect(x, y, w, 12.0f, (alpha / 2) << 24);
            if (hovered) {
                fillRect(x, y, w, 12.0f, 0x33FFFFFF);
            }
            int textColor;
            if (t == chatActiveTab) {
                textColor = chatTabPulseColor(now, alpha);
            } else if (hovered) {
                textColor = (alpha << 24) | 0xFFFFA0;
            } else {
                textColor = (alpha << 24) | 0xA0A0A0;
            }
            String name = chatTabNames[t] == null ? "" : chatTabNames[t];
            chatText(fr, fitText(fr, name, w - 8), x + 4.0f, y + 2.0f, textColor, false);
            if (chatTabKinds[t] == CHAT_TAB_PLAYER) {
                boolean closeHover = mouseX >= x + w - 8 && mouseX < x + w
                        && mouseY >= y + 2 && mouseY < y + 10;
                chatText(fr, "x", x + w - 8.0f, y + 2.0f,
                        closeHover ? 0xFFFF5555 : 0xFF808080, false);
            }
            if (chatTabUnread[t] > 0) {
                hudRoundedRect(x + w - 3.0f, y - 1.0f, 4.0f, 4.0f, 2.0f, 0xFFED4245);
            }
        }
    }

    private static void chatDrawTabArrow(avn fr, int x, int y, boolean right, int alpha,
            int mouseX, int mouseY) {
        boolean hovered = mouseX >= x && mouseX < x + 11 && mouseY >= y && mouseY < y + 12;
        int color = (alpha << 24) | (hovered ? 0xFFFFFF : 0xA0A0A0);
        chatText(fr, right ? ">" : "<", x + 3.0f, y + 2.0f, color, false);
    }

    /** Active tab pulse: 1200 ms span, 300 ms period, squared easing, FF -> A0. */
    private static int chatTabPulseColor(long now, int rowAlpha) {
        float period = 300.0f;
        float t = (now % 1200L) / period;
        float phase = t % 2.0f;
        if (phase > 1.0f) {
            phase = 2.0f - phase;
        }
        phase = chatClampFloat(phase, 0.0f, 1.0f);
        float eased = phase * phase;
        int a = (int) ((255.0f - eased * 95.0f) * rowAlpha / 255.0f);
        return (a << 24) | 0xFFFFFF;
    }

    /** Outside-chat tab fade: same 200-tick curve as the lines, from the newest message. */
    private static float chatTabFade(long now) {
        if (getChatMessageCount() <= 0) {
            return 0.0f;
        }
        long ageTicks = (now - chatTimeAt(0)) / CHAT_TICK_MILLIS;
        if (ageTicks < 0) {
            ageTicks = 0;
        }
        if (ageTicks >= CHAT_FADE_TICKS) {
            return 0.0f;
        }
        float a = (1.0f - ageTicks / (float) CHAT_FADE_TICKS) * 10.0f;
        a = chatClampFloat(a, 0.0f, 1.0f);
        return a * a;
    }

    /** Input line: backing rect at (2, H-14, W-2, H-2), text at (4, H-12), blinking caret. */
    private static void chatDrawInput(avn fr, int sw, int sh, long now) {
        float factor = chatClampFloat(chatInputOpacity / 5.0f, 0.0f, 1.0f);
        int alpha = (int) (128 * factor);
        if (alpha > 0) {
            fillRect(2.0f, sh - 14.0f, sw - 4.0f, 12.0f, alpha << 24);
        }
        String prefix = getChatInputPrefix();
        String text = chatInput.toString();
        int maxWidth = sw - 8;
        int prefixWidth = fr.a(prefix);
        int start = 0;
        while (start < chatInputCursor
                && prefixWidth + fr.a(text.substring(start, chatInputCursor)) > maxWidth) {
            start++;
        }
        int x = 4 + prefixWidth;
        if (!prefix.isEmpty()) {
            chatText(fr, prefix, 4.0f, sh - 12.0f, 0xFFAAAAAA, chatShadow);
        }
        String shown = text.substring(start);
        chatText(fr, shown, x, sh - 12.0f, 0xFFFFFFFF, chatShadow);
        if ((now / 300L) % 2L == 0L) {
            int caret = x + fr.a(text.substring(start, chatInputCursor));
            fillRect(caret, sh - 13.0f, 1.0f, 10.0f, 0xFFD0D0D0);
        }
    }

    /** Card height of one popup: title plus one row per option, 4 px pad. */
    private static int chatPopupCardHeight(avn fr, int index) {
        int lines = 1;
        for (int o = 0; o < CHAT_MAX_POPUP_OPTIONS; o++) {
            if (getChatPopupOption(index, o) != null) {
                lines++;
            }
        }
        return 8 + lines * (fr.a + 1);
    }

    private static float chatPopupX(int sw) {
        int w = 180;
        switch (chatPopupsPosition) {
            case CHAT_POPUP_TOP_LEFT:
            case CHAT_POPUP_BOTTOM_LEFT:
                return 4.0f;
            case CHAT_POPUP_TOP_RIGHT:
            case CHAT_POPUP_BOTTOM_RIGHT:
                return sw - w - 4.0f;
            default:
                return (sw - w) / 2.0f;
        }
    }

    private static float chatPopupY(int sh, int shown, int cardH) {
        if (chatPopupsPosition == CHAT_POPUP_BOTTOM_LEFT
                || chatPopupsPosition == CHAT_POPUP_BOTTOM_RIGHT) {
            return sh - 40 - cardH - shown * (cardH + 2.0f);
        }
        return 24.0f + shown * (cardH + 2.0f);
    }

    /** Popup cards: at most chatPopupsMaxShown live ones, 15 s default, fading at the end. */
    private static void chatDrawPopups(avn fr, int sw, int sh, long now) {
        int shown = 0;
        int max = chatClampInt(chatPopupsMaxShown, 1, 10);
        int count = getChatPopupCount();
        for (int i = 0; i < count && shown < max; i++) {
            String title = getChatPopupTitle(i);
            long end = getChatPopupEndMillis(i);
            if (title == null || end <= now) {
                continue;
            }
            int cardW = 180;
            int cardH = chatPopupCardHeight(fr, i);
            float x = chatPopupX(sw);
            float y = chatPopupY(sh, shown, cardH);
            if (y < 0 || y + cardH > sh) {
                shown++;
                continue;
            }
            float fade = end - now >= FADE_OUT_MILLIS
                    ? 1.0f : (end - now) / (float) FADE_OUT_MILLIS;
            fillRect(x, y, cardW, cardH, withAlpha(0xE010141A, fade));
            fillRect(x, y, 2.0f, cardH, withAlpha(ACCENT, fade));
            chatText(fr, fitText(fr, title, cardW - 8), x + 4.0f, y + 4.0f,
                    withAlpha(0xFFFFFFFF, fade), false);
            float ty = y + 4 + fr.a + 1;
            for (int o = 0; o < CHAT_MAX_POPUP_OPTIONS; o++) {
                String option = getChatPopupOption(i, o);
                if (option == null) {
                    continue;
                }
                String key = o == 0 ? "Y" : (o == 1 ? "N" : "X");
                chatText(fr, fitText(fr, "[" + key + "] " + option, cardW - 8), x + 4.0f, ty,
                        withAlpha(TEXT, fade), false);
                ty += fr.a + 1;
            }
            shown++;
        }
    }

    /** Apollo buttons: 320x20 at (2, H-36), stacked upward, red 1 px border. */
    private static void chatDrawButtons(avn fr, int sw, int sh) {
        int w = Math.min(320, sw - 4);
        int count = getChatButtonCount();
        for (int i = 0; i < count; i++) {
            int y = sh - 36 - i * 22;
            if (y < 0) {
                break;
            }
            String label = getChatButtonLabel(i);
            if (label == null) {
                continue;
            }
            fillRect(2.0f, y, w, 20.0f, 0xC010141A);
            hudRoundedOutline(2.0f, y, w, 20.0f, 0.0f, 1.0f, 0xFFFF5555);
            chatText(fr, fitText(fr, label, w - 8), 6.0f, y + 6.0f, 0xFFFFFFFF, false);
        }
    }

    /**
     * Tab strip click: returns the tab index, -1 for a miss, -2/-3 for the overflow arrows,
     * -4 when a player tab's close box was clicked.
     */
    public static int chatTabClick(avn fr, int mouseX, int mouseY, int sw, int sh) {
        if (fr == null || mouseY < sh - 27 || mouseY >= sh - 15) {
            return -1;
        }
        chatTabLayout(fr, sw);
        if (chatTabOverflow) {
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
                if (chatTabKinds[t] == CHAT_TAB_PLAYER && mouseX >= x + w - 8) {
                    removeChatTab(t);
                    return -4;
                }
                chatSelectTab(t);
                return t;
            }
        }
        return -1;
    }

    /** Apollo button click, top-most first; returns the stored {@code action:value} or null. */
    public static String chatButtonClick(int mouseX, int mouseY, int sw, int sh) {
        int w = Math.min(320, sw - 4);
        for (int i = getChatButtonCount() - 1; i >= 0; i--) {
            int y = sh - 36 - i * 22;
            if (y < 0) {
                continue;
            }
            if (mouseX >= 2 && mouseX < 2 + w && mouseY >= y && mouseY < y + 20) {
                return getChatButtonAction(i);
            }
        }
        return null;
    }

    /** Popup option click; removes the popup and returns the option label, or null. */
    public static String chatPopupClick(avn fr, int mouseX, int mouseY, int sw, int sh) {
        if (fr == null) {
            return null;
        }
        long now = System.currentTimeMillis();
        int shown = 0;
        int max = chatClampInt(chatPopupsMaxShown, 1, 10);
        int count = getChatPopupCount();
        for (int i = 0; i < count && shown < max; i++) {
            String title = getChatPopupTitle(i);
            long end = getChatPopupEndMillis(i);
            if (title == null || end <= now) {
                continue;
            }
            int cardW = 180;
            int cardH = chatPopupCardHeight(fr, i);
            float x = chatPopupX(sw);
            float y = chatPopupY(sh, shown, cardH);
            shown++;
            if (mouseX < x || mouseX >= x + cardW || mouseY < y || mouseY >= y + cardH) {
                continue;
            }
            float rowY = y + 4 + fr.a + 1;
            for (int o = 0; o < CHAT_MAX_POPUP_OPTIONS; o++) {
                String option = getChatPopupOption(i, o);
                if (option == null) {
                    continue;
                }
                if (mouseY >= rowY && mouseY < rowY + fr.a + 1) {
                    chatRemovePopupAt(i);
                    return option;
                }
                rowY += fr.a + 1;
            }
            return null;
        }
        return null;
    }

    private static void chatRemovePopupAt(int index) {
        synchronized (CHAT_LOCK) {
            if (index < 0 || index >= chatPopupCount) {
                return;
            }
            for (int i = index; i < chatPopupCount - 1; i++) {
                chatPopupIds[i] = chatPopupIds[i + 1];
                chatPopupTitles[i] = chatPopupTitles[i + 1];
                chatPopupOptions[i] = chatPopupOptions[i + 1];
                chatPopupEnds[i] = chatPopupEnds[i + 1];
            }
            int last = chatPopupCount - 1;
            chatPopupIds[last] = null;
            chatPopupTitles[last] = null;
            chatPopupOptions[last] = null;
            chatPopupEnds[last] = 0L;
            chatPopupCount = last;
        }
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

    // CHAT_SECTION_ANCHOR
}
