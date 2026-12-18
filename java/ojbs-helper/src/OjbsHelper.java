import org.lwjgl.BufferUtils;
import org.lwjgl.input.Keyboard;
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
        if (!"boolean".equals(type) && !"int".equals(type) && !"float".equals(type)
                && !"enum".equals(type)) {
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
        }
    }

    public static void clearTitle() {
        synchronized (APOLLO_LOCK) {
            titleText = "";
            titleEndMillis = 0L;
            titleScale = 1.0f;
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
        avr sr = new avr(mc);
        int sw = sr.a();
        int sh = sr.b();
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

            drawHudContent(fr, sw, sh);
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

    private static void drawHudContent(avn fr, int sw, int sh) {        long now = System.currentTimeMillis();
        STATS.setLength(0);
        STATS.append(frameCount).append(" | ").append(fps).append(" fps");
        String stats = STATS.toString();
        String brand = "ojbs";

        final int inset = 6;
        final int pad = 4;
        final int bar = 2;
        final int gap = 4;

        int brandW = fr.a(brand);
        int statsW = fr.a(stats);
        int w = bar + pad + brandW + gap + statsW + pad;
        int h = pad + fr.a + pad;
        int x = inset;
        int y = inset;

        // Translucent dark panel + accent bar, both as plain GL_QUADS.
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glColor4f(0.063f, 0.071f, 0.086f, 0.78f);
        GL11.glVertex2f(x, y);
        GL11.glVertex2f(x + w, y);
        GL11.glVertex2f(x + w, y + h);
        GL11.glVertex2f(x, y + h);

        GL11.glColor4f(0.306f, 0.588f, 1.0f, 1.0f);
        GL11.glVertex2f(x, y);
        GL11.glVertex2f(x + bar, y);
        GL11.glVertex2f(x + bar, y + h);
        GL11.glVertex2f(x, y + h);
        GL11.glEnd();

        int tx = x + bar + pad;
        int ty = y + pad;
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        hudText(fr, brand, (float) tx, (float) ty, ACCENT);
        hudText(fr, stats, (float) (tx + brandW + gap), (float) ty, TEXT);
        int nextY = y + h;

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
                int cy = nextY + 3;
                int cw = bar + pad + fr.a(cosmetics) + pad;
                int ch = pad + fr.a + pad;

                GL11.glBegin(GL11.GL_QUADS);
                GL11.glColor4f(0.063f, 0.071f, 0.086f, 0.78f);
                GL11.glVertex2f(x, cy);
                GL11.glVertex2f(x + cw, cy);
                GL11.glVertex2f(x + cw, cy + ch);
                GL11.glVertex2f(x, cy + ch);

                GL11.glColor4f(0.306f, 0.588f, 1.0f, 1.0f);
                GL11.glVertex2f(x, cy);
                GL11.glVertex2f(x + bar, cy);
                GL11.glVertex2f(x + bar, cy + ch);
                GL11.glVertex2f(x, cy + ch);
                GL11.glEnd();

                GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
                hudText(fr, cosmetics, (float) (x + bar + pad), (float) (cy + pad), TEXT);
                nextY = cy + ch;
            }
        }

        // Debug line for the store-only Apollo data (beams/borders/team). Rendered only when
        // something is stored so the normal HUD stays quiet.
        String debug = apolloDebugLineOrNull();
        if (debug != null) {
            hudText(fr, debug, (float) x, (float) (nextY + 3), 0xFF9AA3B2);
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
