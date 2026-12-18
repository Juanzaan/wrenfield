import org.lwjgl.input.Keyboard;
import org.lwjgl.input.Mouse;

/**
 * ojbs mod-menu shell - default package, compiled with {@code --release 8} (major 52).
 *
 * Extends {@code axu} (GuiScreen). Vanilla displays it through {@code ave.a((axu) screen)}:
 * mouse grab is released, gameplay input is suppressed while open, and the screen receives
 * the scaled mouse/keyboard events via the standard axu callbacks.
 *
 * No nested classes: {@code Boot} defines exactly the embedded class bytes, so everything
 * lives in this one source file as top-level-class methods.
 *
 * Layout follows research/13-mod-menu-visual-spec.md: a centred 492x303 panel (falling back
 * to the full screen below 320x180), 32 px header with title/profile/version and five tabs,
 * a left rail (mod list, search, filter chips, sort) and a right detail pane (selected mod,
 * keybind capture, option widgets), plus an 18 px footer with key hints. Every metric is an
 * integer in GUI-scaled units.
 *
 * Visual language mirrors Lunar Client's mod menu (rounded glass panel, header tab strip with
 * an active underline, ~105 px sidebar, badge/toggle/option rows) built only from avp quads and
 * avn text; the palette is sampled from Lunar's GUI textures and documented in the colour block.
 *
 * Menu model: the helper cannot read the Rust registry, so {@link OjbsHelper} carries the
 * pushed mod table, per-mod option specs and the pending edit ring that Rust drains. This
 * screen parses snapshots once per revision and only writes edits back through
 * {@link OjbsHelper#addModEdit(String, String, String)}.
 *
 * Never throws into the game: every draw/update/input entry point catches Throwable; after
 * {@link #MAX_ERRORS} consecutive failures the screen stops drawing (ESC still closes).
 *
 * Verified against 1.8.9.jar:
 *   axu.<init>()V (public no-arg)
 *   axu.j Lave (protected, mc)  axu.q Lavn (protected, fontRenderer)
 *   axu.l I / axu.m I (public width/height, scaled GUI units)
 *   axu.a(Lave;II)V sets j,k,q,l,m then calls b() (initGui)
 *   axu.a(IIF)V drawScreen, axu.b()V initGui, axu.e()V updateScreen,
 *   axu.a(CI)V keyTyped (protected), axu.a(III)V mouseClicked (protected),
 *   axu.b(III)V mouseReleased (protected), axu.a(IIIJ)V mouseClickMove (protected),
 *   axu.k()V handleMouseInput (public), axu.m()V onGuiClosed
 *   avp.a(IIIII)V static drawRect(x1,y1,x2,y2,argb)
 *   avn.a(Ljava/lang/String;FFI)I drawStringWithShadow, avn.a I (fontHeight)
 *   org.lwjgl.input.Mouse.getEventDWheel()I / getEventX()I / getEventY()I
 *   ave.a(Laxu;)V displayGuiScreen, ave.n()V setIngameFocus
 */
public class OjbsScreen extends axu {

    // ---- tabs --------------------------------------------------------------------------
    private static final String[] TABS = {"HUD", "Mods", "Cosmetics", "Emotes", "Apollo", "Settings"};
    private static final int TAB_HUD = 0;
    private static final int TAB_MODS = 1;
    private static final int TAB_COSMETICS = 2;
    private static final int TAB_EMOTES = 3;
    private static final int TAB_APOLLO = 4;
    private static final int TAB_SETTINGS = 5;

    // ---- colours (ARGB) ------------------------------------------------------------------
    // Palette sampled from Lunar's local GUI textures (read-only install):
    //   r_rect-120x60.png, dark card:   fill #99000000  edge #AA404040  outline #D01D1D1D
    //   r_rect-120x60.png, light card:  fill #61FFFFFF  edge #AAFCFCFC  outline #D9575757
    //   r_rect-120x120.png panel glass: #99000000 / #66000000 under #2EFFFFFF / #26FFFFFF
    //   widgets-188x120.png accents:    #DB5788D2  #DB779DD9  #DB516B94  #FFA83A46  #5B959595
    //   checkbox-32x16.png track:       #55535353
    //   ModMenuWidget:                 fill #401E1E1E  outline #601E1E1E  header #36000000
    // Composited for the flat 1.8.9 renderer (no menu-blur shader), then lifted where the
    // source alpha is too low to read as a 1 px line at GUI scale 1.
    private static final int SHADOW = 0x70000000;
    private static final int BACKDROP = 0xC0101014;
    private static final int PANEL_BG = 0xF00D0F15;
    private static final int PANEL_HEADER = 0xF0131620;
    private static final int PANEL_BORDER = 0xFF2A2E38;
    private static final int PANEL_EDGE = 0x26FFFFFF;
    private static final int PANEL_DIVIDER = 0xFF1E222B;
    private static final int ACCENT = 0xFF5788D2;
    private static final int ACCENT_LIGHT = 0xFF779DD9;
    private static final int ACCENT_DARK = 0xFF516B94;
    private static final int TEXT = 0xFFE8EAED;
    private static final int TEXT_DIM = 0xFFA8B4C4;
    private static final int TEXT_DISABLED = 0xFF606870;
    private static final int WHITE = 0xFFFFFFFF;
    private static final int ROW_BG = 0x14FFFFFF;
    private static final int ROW_HOVER = 0x1FFFFFFF;
    private static final int ROW_SELECTED = 0x2E5788D2;
    private static final int FIELD_BG = 0x99000000;
    private static final int TAB_BG = 0x0FFFFFFF;
    private static final int TAB_BG_SELECTED = 0x26FFFFFF;
    private static final int CHIP_BG = 0x14FFFFFF;
    private static final int CHIP_BG_ON = 0x2E5788D2;
    private static final int TRACK_OFF = 0xFF3A3F4A;
    private static final int TRACK_ON = 0xFF5788D2;
    private static final int KNOB_COLOR = 0xFFF5F7FA;
    private static final int WARN = 0xFFE86A6A;
    private static final int OK = 0xFF3DDC84;

    private static final int[] BADGE_COLORS = {
        0xFF5788D2, 0xFF779DD9, 0xFF3DDC84, 0xFFA83A46,
        0xFF5B9595, 0xFFE0A458, 0xFFCF6BDD
    };

    // ---- metrics (GUI-scaled units) -------------------------------------------------------
    private static final int HEADER_H = 32;
    private static final int FOOTER_H = 18;
    private static final int RAIL_W = 105;
    private static final int PAD = 5;
    private static final int ROW_H = 20;
    private static final int ROW_H_COMPACT = 16;
    private static final int OPTION_ROW_H = 24;
    private static final int CHIP_H = 12;
    private static final int SEARCH_H = 16;
    private static final int TAB_H = 16;
    private static final int TOGGLE_W = 12;
    private static final int TOGGLE_H = 6;
    private static final int KNOB = 4;
    private static final int MAX_SEARCH = 32;
    private static final int MAX_ERRORS = 5;
    private static final int MAX_QUERY_WORDS = 8;
    private static final int APOLLO_SECTIONS = 6;

    // ---- emotes --------------------------------------------------------------------------
    /** Maximum emote rows kept from a pushed table. */
    private static final int MAX_EMOTES = 32;
    /** Grid columns and the visible row count per page. */
    private static final int EMOTE_COLS = 5;
    private static final int EMOTE_ROWS = 4;
    /** Radial wheel sectors (matches Lunar's 8-slot emote wheel). */
    private static final int EMOTE_SECTORS = 8;
    private static final int EMOTE_CELL_MIN_H = 14;
    private static final int WHEEL_MAX_RADIUS = 64;
    private static final int WHEEL_DEAD_ZONE = 10;
    private static final int MAX_EMOTE_NAME = 48;
    private static final int MAX_EMOTE_ID = 32;

    // Corner radii, following Lunar's ModMenuWidget radii (4 / 3.25 / 5).
    private static final int RADIUS_PANEL = 5;
    private static final int RADIUS_CARD = 4;
    private static final int RADIUS_ROW = 3;
    private static final int RADIUS_CHIP = 2;

    // ---- LWJGL key codes as literals ------------------------------------------------------
    // Literals keep the class usable against harness stubs that only define a few KEY_*
    // fields; the values are the stable LWJGL 2 codes.
    private static final int KEY_ESCAPE = 1;
    private static final int KEY_BACK = 14;
    private static final int KEY_TAB = 15;
    private static final int KEY_ENTER = 28;
    private static final int KEY_SPACE = 57;
    private static final int KEY_V = 47;
    private static final int KEY_LSHIFT = 42;
    private static final int KEY_RSHIFT = 54;
    private static final int KEY_HOME = 199;
    private static final int KEY_UP = 200;
    private static final int KEY_PAGE_UP = 201;
    private static final int KEY_LEFT = 203;
    private static final int KEY_RIGHT = 205;
    private static final int KEY_END = 207;
    private static final int KEY_DOWN = 208;
    private static final int KEY_PAGE_DOWN = 209;
    private static final int KEY_DELETE = 211;

    // ---- sort / filter / option types ----------------------------------------------------
    private static final int SORT_CUSTOM = 0;
    private static final int SORT_MODIFIED = 1;
    private static final int SORT_ALPHA = 2;
    private static final int SORT_COUNT = 3;
    private static final String[] SORT_LABELS = {"CUSTOM", "LAST MODIFIED", "ALPHABETICAL"};

    private static final int FILTER_ALL = 0;
    private static final int FILTER_ON = 1;
    private static final int FILTER_OFF = 2;
    private static final int CHIP_COUNT = 4;

    private static final int TYPE_BOOLEAN = 0;
    private static final int TYPE_INT = 1;
    private static final int TYPE_FLOAT = 2;
    private static final int TYPE_ENUM = 3;

    private static final int AREA_TABS = 0;
    private static final int AREA_SEARCH = 1;
    private static final int AREA_CHIPS = 2;
    private static final int AREA_LIST = 3;
    private static final int AREA_DETAIL = 4;

    // ---- panel and regions ---------------------------------------------------------------
    private int panelX;
    private int panelY;
    private int panelW;
    private int panelH;
    private int headerH;
    private int footerH;
    private int bodyY;
    private int bodyH;
    private int footerY;
    private int railX;
    private int railY;
    private int railW;
    private int railH;
    private int contentX;
    private int contentY;
    private int contentW;
    private int contentH;
    private int tabY;
    private int tabH;
    private final int[] tabX = new int[TABS.length];
    private final int[] tabW = new int[TABS.length];
    private int tabStartX;
    private int closeX;
    private int closeY;
    private int closeW;
    private int closeH;
    private int selectedTab;

    // ---- rail widgets --------------------------------------------------------------------
    private int searchX;
    private int searchY;
    private int searchW;
    private int searchH;
    private final int[] chipX = new int[CHIP_COUNT];
    private final int[] chipY = new int[CHIP_COUNT];
    private final int[] chipW = new int[CHIP_COUNT];
    private int sortX;
    private int sortY;
    private int sortW;
    private int sortH;
    private int listTop = -1;
    private int listBottom = -1;

    // ---- mod table snapshot --------------------------------------------------------------
    private final String[] modIds = new String[OjbsHelper.MAX_MODS];
    private final String[] modNames = new String[OjbsHelper.MAX_MODS];
    private final boolean[] modEnabled = new boolean[OjbsHelper.MAX_MODS];
    private final String[] modCategories = new String[OjbsHelper.MAX_MODS];
    private final int[] modOptionCounts = new int[OjbsHelper.MAX_MODS];
    private final String[] modKeybinds = new String[OjbsHelper.MAX_MODS];
    private final long[] modTouched = new long[OjbsHelper.MAX_MODS];
    private int modCount;
    private int parsedTableRevision = -1;
    private long touchClock;

    // ---- view state ----------------------------------------------------------------------
    private final int[] visible = new int[OjbsHelper.MAX_MODS];
    private int visibleCount;
    private int sortMode = SORT_CUSTOM;
    private int filterMode = FILTER_ALL;
    private boolean filterHasOptions;
    private String searchQuery = "";
    private final String[] queryWords = new String[MAX_QUERY_WORDS];
    private int queryWordCount;
    private boolean viewDirty = true;
    private int selectedMod = -1;
    private String selectedModId = "";
    private int listScroll;
    private int listVisibleRows;
    private int hoverMod = -1;

    // ---- mod row rects (indexed by table index, -1 when off-screen) ------------------------
    private int rowX;
    private int rowW;
    private final int[] rowY = new int[OjbsHelper.MAX_MODS];
    private final int[] rowToggleX = new int[OjbsHelper.MAX_MODS];
    private final int[] rowToggleY = new int[OjbsHelper.MAX_MODS];
    private final int[] rowKeyX = new int[OjbsHelper.MAX_MODS];
    private final int[] rowKeyW = new int[OjbsHelper.MAX_MODS];

    // ---- detail pane ---------------------------------------------------------------------
    private int backX;
    private int backY;
    private int backW;
    private int backH;
    private int detailToggleX;
    private int detailToggleY;
    private int keybindX;
    private int keybindY;
    private int keybindW;
    private int keybindH;
    private String conflictName = "";
    private boolean capturingKey;

    // ---- option snapshot -----------------------------------------------------------------
    private final String[] optKey = new String[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optType = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final String[] optValue = new String[OjbsHelper.MAX_OPTION_SPECS];
    private final String[] optDefault = new String[OjbsHelper.MAX_OPTION_SPECS];
    private final String[] optMin = new String[OjbsHelper.MAX_OPTION_SPECS];
    private final String[] optMax = new String[OjbsHelper.MAX_OPTION_SPECS];
    private final String[] optLabel = new String[OjbsHelper.MAX_OPTION_SPECS];
    private int optCount;
    private int optCursor;
    private int optScroll;
    private int optVisibleRows;
    private int loadedOptionRevision = -1;
    private String loadedOptionModId = "";
    private int optionTop = -1;
    private int optionBottom = -1;
    private final int[] optRowY = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optWidgetX = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optWidgetW = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optTrackW = new int[OjbsHelper.MAX_OPTION_SPECS];
    private int hoverOption = -1;
    private boolean draggingSlider;
    private int dragOption = -1;

    // ---- settings / apollo ---------------------------------------------------------------
    private int settingCursor;
    private int hoverSetting = -1;
    private int apolloSection;

    // ---- emotes tab / radial wheel -------------------------------------------------------
    private final String[] emoteNames = new String[MAX_EMOTES];
    private final String[] emoteIds = new String[MAX_EMOTES];
    private final String[] emoteDurations = new String[MAX_EMOTES];
    private int emoteCount;
    private int parsedEmoteRevision = -1;
    private int emoteSelected;
    private int emoteFirstRow;
    private int emoteVisibleRows;
    private int emoteHover = -1;
    private boolean hoverPlay;
    private boolean hoverPrevPage;
    private boolean hoverNextPage;
    private int emoteGridTop = -1;
    private int emoteGridBottom = -1;
    private int emoteCellW;
    private int emoteCellH;
    private int emotePrevX;
    private int emotePrevY;
    private int emotePrevW;
    private int emotePrevH;
    private int emoteNextX;
    private int emoteNextY;
    private int emoteNextW;
    private int emoteNextH;
    private int emotePlayX;
    private int emotePlayY;
    private int emotePlayW;
    private int emotePlayH;
    private final int[] emoteCellX = new int[EMOTE_COLS * EMOTE_ROWS];
    private final int[] emoteCellY = new int[EMOTE_COLS * EMOTE_ROWS];
    private final int[] emoteCellIndex = new int[EMOTE_COLS * EMOTE_ROWS];
    private boolean wheelActive;
    private int wheelSector = -1;
    private int wheelCenterX;
    private int wheelCenterY;
    private int wheelRadius;
    private int wheelRowLo;
    private int wheelRowHi;
    private int lastMouseX;
    private int lastMouseY;

    // ---- focus / hover -------------------------------------------------------------------
    private int focusArea;
    private int focusChip;
    private int hoverTab = -1;
    private int hoverChip = -1;
    private boolean hoverClose;

    // ---- fail-safe -----------------------------------------------------------------------
    private int consecutiveErrors;
    private int totalErrors;
    private boolean failed;
    private boolean errorLogged;
    private int tick;

    // ---- key-name table (strings only; no LWJGL in static init) ---------------------------
    private static final String[] KEY_NAMES = new String[256];

    static {
        for (int i = 0; i < KEY_NAMES.length; i++) {
            KEY_NAMES[i] = "KEY" + i;
        }
        KEY_NAMES[1] = "ESC";
        KEY_NAMES[2] = "1";
        KEY_NAMES[3] = "2";
        KEY_NAMES[4] = "3";
        KEY_NAMES[5] = "4";
        KEY_NAMES[6] = "5";
        KEY_NAMES[7] = "6";
        KEY_NAMES[8] = "7";
        KEY_NAMES[9] = "8";
        KEY_NAMES[10] = "9";
        KEY_NAMES[11] = "0";
        KEY_NAMES[12] = "-";
        KEY_NAMES[13] = "=";
        KEY_NAMES[14] = "BACKSPACE";
        KEY_NAMES[15] = "TAB";
        KEY_NAMES[28] = "ENTER";
        KEY_NAMES[29] = "LCTRL";
        KEY_NAMES[42] = "LSHIFT";
        KEY_NAMES[54] = "RSHIFT";
        KEY_NAMES[56] = "LALT";
        KEY_NAMES[57] = "SPACE";
        KEY_NAMES[58] = "CAPS";
        KEY_NAMES[199] = "HOME";
        KEY_NAMES[200] = "UP";
        KEY_NAMES[201] = "PAGEUP";
        KEY_NAMES[203] = "LEFT";
        KEY_NAMES[205] = "RIGHT";
        KEY_NAMES[207] = "END";
        KEY_NAMES[208] = "DOWN";
        KEY_NAMES[209] = "PAGEDOWN";
        KEY_NAMES[210] = "INSERT";
        KEY_NAMES[211] = "DELETE";
        String letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        int[] letterCodes = {
            30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50,
            49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44
        };
        for (int i = 0; i < letterCodes.length && i < letters.length(); i++) {
            KEY_NAMES[letterCodes[i]] = String.valueOf(letters.charAt(i));
        }
        for (int i = 0; i < 12; i++) {
            KEY_NAMES[59 + i] = "F" + (i + 1);
        }
        KEY_NAMES[87] = "F11";
        KEY_NAMES[88] = "F12";
    }

    // ---- emote table ---------------------------------------------------------------------
    // Pushed from the Rust side as strings. The menu helper is off-limits for this tab, so
    // the table lives on the screen itself: rows are {@code name|id|duration}, bounded and
    // never null. The wheel reads the first eight names; the grid reads every row.

    private static final Object EMOTE_LOCK = new Object();
    private static volatile String[] emoteTable = defaultEmoteTable();
    private static volatile int emoteRevision = 1;

    private static String[] defaultEmoteTable() {
        return new String[] {
            "Wave|1|2.0s", "Clap|2|1.5s", "Cheer|3|2.0s", "Dance|4|4.0s",
            "Shrug|5|1.5s", "Salute|6|1.0s", "Facepalm|7|2.0s", "Dab|8|2.5s"
        };
    }

    /**
     * Replaces the emote table. Rows are {@code name|id|duration}; missing fields get
     * defaults, rows are capped at {@link #MAX_EMOTES}, and an empty result restores the
     * built-in 8-emote default. Never throws.
     */
    public static void setEmoteTable(String[] rows) {
        String[] clean = new String[MAX_EMOTES];
        int n = 0;
        if (rows != null) {
            for (int i = 0; i < rows.length && n < MAX_EMOTES; i++) {
                String row = sanitizeEmoteRow(rows[i], n);
                if (row != null) {
                    clean[n++] = row;
                }
            }
        }
        if (n == 0) {
            String[] defaults = defaultEmoteTable();
            for (int i = 0; i < defaults.length && n < MAX_EMOTES; i++) {
                clean[n++] = defaults[i];
            }
        }
        String[] snapshot = new String[n];
        System.arraycopy(clean, 0, snapshot, 0, n);
        synchronized (EMOTE_LOCK) {
            emoteTable = snapshot;
            emoteRevision++;
        }
    }

    /** Copy of the current emote table (never null, never the internal array). */
    public static String[] getEmoteTable() {
        String[] table = emoteTable;
        String[] copy = new String[table.length];
        System.arraycopy(table, 0, copy, 0, table.length);
        return copy;
    }

    /** Bumped on every {@link #setEmoteTable(String[])} so the screen can reparse lazily. */
    public static int getEmoteRevision() {
        return emoteRevision;
    }

    private static String sanitizeEmoteRow(String row, int index) {
        if (row == null) {
            return null;
        }
        String clean = row.replace('\r', ' ').replace('\n', ' ').trim();
        if (clean.length() == 0) {
            return null;
        }
        String[] f = clean.split("\\|", -1);
        String name = truncateText(f.length > 0 ? f[0] : "", MAX_EMOTE_NAME);
        String id = truncateText(f.length > 1 ? f[1] : "", MAX_EMOTE_ID);
        String duration = truncateText(f.length > 2 ? f[2] : "", 16);
        if (name.length() == 0) {
            name = "Emote " + (index + 1);
        }
        if (id.length() == 0) {
            id = String.valueOf(index + 1);
        }
        if (duration.length() == 0) {
            duration = "-";
        }
        return name + "|" + id + "|" + duration;
    }

    private static String truncateText(String value, int max) {
        if (value == null) {
            return "";
        }
        String trimmed = value.trim();
        return trimmed.length() <= max ? trimmed : trimmed.substring(0, max);
    }

    // ======================================================================================
    // Lifecycle
    // ======================================================================================

    @Override
    public void b() {
        try {
            layout();
        } catch (Throwable t) {
            onError("init", t);
        }
    }

    @Override
    public void e() {
        try {
            tick++;
            layout();
            if (failed) {
                return;
            }
            syncMods();
            ensureView();
            syncOptions();
            layoutRail();
            layoutLists();
            layoutOptions();
            syncEmotes();
            layoutEmotes();
            updateEmoteWheel(lastMouseX, lastMouseY);
            clampScroll();
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("update", t);
        }
    }

    @Override
    public void m() {
        capturingKey = false;
        draggingSlider = false;
        dragOption = -1;
        wheelActive = false;
        wheelSector = -1;
    }

    // ======================================================================================
    // Draw
    // ======================================================================================

    @Override
    public void a(int mouseX, int mouseY, float partialTicks) {
        try {
            draw(mouseX, mouseY);
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("draw", t);
        }
    }

    private void draw(int mouseX, int mouseY) {
        if (this.q == null || this.l <= 0 || this.m <= 0) {
            return;
        }
        layout();
        if (failed) {
            avp.a(0, 0, this.l, this.m, BACKDROP);
            this.q.a("menu disabled after repeated errors - ESC closes", 8, 8, WARN);
            return;
        }
        syncMods();
        ensureView();
        syncOptions();
        layoutRail();
        layoutLists();
        layoutOptions();
        syncEmotes();
        layoutEmotes();
        updateEmoteWheel(mouseX, mouseY);
        hoverTest(mouseX, mouseY);

        avp.a(0, 0, this.l, this.m, BACKDROP);
        drawPanel();
        drawHeader();
        drawBody();
        drawFooter();
        drawFocusRing();
        if (wheelActive) {
            drawEmoteWheel();
        }
    }

    private void drawPanel() {
        // Drop shadow, then the 1 px outline, then the glass fill inset by one.
        for (int i = 3; i >= 1; i--) {
            roundRect(panelX - i, panelY - i + 1, panelW + i * 2, panelH + i * 2,
                    RADIUS_PANEL + i, i == 1 ? SHADOW : (i == 2 ? 0x38000000 : 0x24000000));
        }
        roundRect(panelX, panelY, panelW, panelH, RADIUS_PANEL, PANEL_BORDER);
        roundRect(panelX + 1, panelY + 1, panelW - 2, panelH - 2, RADIUS_PANEL - 1, PANEL_BG);
        roundRectTop(panelX + 1, panelY + 1, panelW - 2, headerH, RADIUS_PANEL - 1, PANEL_HEADER);
        fill(panelX + RADIUS_PANEL, panelY + 1, panelW - RADIUS_PANEL * 2, 1, PANEL_EDGE);
        fill(panelX + 1, panelY + headerH, panelW - 2, 1, PANEL_DIVIDER);
        fill(panelX + 1, footerY, panelW - 2, 1, PANEL_DIVIDER);
    }

    private void drawHeader() {
        int fh = this.q.a;
        int ty = panelY + (headerH - fh) / 2;
        this.q.a("ojbs", panelX + 10, ty, ACCENT);
        int profileX = panelX + 10 + this.q.a("ojbs") + 6;
        int profileRight = Math.min(tabStartX - 4, closeX - 4);
        if (profileRight > profileX + 4) {
            String profile = fit(OjbsHelper.getProfileName(), profileRight - profileX);
            this.q.a(profile, profileX, ty, TEXT_DIM);
        }
        String version = "v" + OjbsHelper.VERSION;
        int versionX = closeX - 6 - this.q.a(version);
        if (versionX > tabStartX + tabTotalWidth()) {
            this.q.a(version, versionX, ty, TEXT_DISABLED);
        }
        // Close: rounded button with a pixel X, mirroring Lunar's exit icon at (w-24, +8).
        roundRect(closeX, closeY, closeW, closeH, RADIUS_ROW,
                hoverClose ? TAB_BG_SELECTED : TAB_BG);
        drawCross(closeX + (closeW - 6) / 2, closeY + (closeH - 6) / 2, 6,
                hoverClose ? WHITE : TEXT_DIM);
        drawTabs();
    }

    private void drawTabs() {
        int fh = this.q.a;
        for (int i = 0; i < TABS.length; i++) {
            if (tabW[i] < 6) {
                continue;
            }
            boolean selected = i == selectedTab;
            boolean hover = i == hoverTab;
            if (selected || hover) {
                roundRect(tabX[i], tabY - 2, tabW[i], tabH + 2, RADIUS_ROW,
                        selected ? TAB_BG_SELECTED : TAB_BG);
            }
            if (selected) {
                // Active underline, Lunar's EditableLabelWidget active state.
                roundRect(tabX[i] + 4, tabY + tabH - 2, Math.max(1, tabW[i] - 8), 2, 1, ACCENT);
            }
            String label = fit(TABS[i], tabW[i] - 6);
            this.q.a(label, tabX[i] + (tabW[i] - this.q.a(label)) / 2,
                    tabY + (tabH - fh) / 2 + 1,
                    selected ? WHITE : (hover ? TEXT : TEXT_DIM));
        }
    }

    private void drawBody() {
        // Lunar's left rail is its own rounded card column; content sits on the panel.
        roundRect(railX + 1, railY + 2, railW - 2, Math.max(0, railH - 4), RADIUS_CARD, ROW_BG);
        fill(railX + railW, railY + 2, 1, Math.max(0, railH - 4), PANEL_DIVIDER);
        switch (selectedTab) {
            case TAB_HUD:
            case TAB_MODS:
                drawRailMods();
                drawModDetail();
                break;
            case TAB_COSMETICS:
                drawRailCosmetics();
                drawCosmeticsContent();
                break;
            case TAB_EMOTES:
                drawRailEmotes();
                drawEmotesContent();
                break;
            case TAB_APOLLO:
                drawRailApollo();
                drawApolloContent();
                break;
            case TAB_SETTINGS:
                drawRailSettings();
                drawSettingsContent();
                break;
            default:
                break;
        }
    }

    private void drawFooter() {
        int statusY = footerY + 5;
        String status = fit(editStatus(), Math.max(1, panelW - 10));
        this.q.a(status, panelX + panelW - 8 - this.q.a(status), statusY,
                OjbsHelper.getModEditCount() > 0 ? OK : TEXT_DISABLED);
        if (!OjbsHelper.settingFooterHints) {
            return;
        }
        String left = "RSHIFT close - ESC back - TAB focus";
        this.q.a(fit(left, panelW / 2), panelX + 8, statusY, TEXT_DIM);
    }

    private String editStatus() {
        int n = OjbsHelper.getModEditCount();
        if (n == 0) {
            return "no pending edits";
        }
        return n + (n == 1 ? " edit pending" : " edits pending");
    }

    private void drawFocusRing() {
        if (failed) {
            return;
        }
        if (focusArea == AREA_TABS) {
            ring(tabX[selectedTab], tabY, tabW[selectedTab], tabH);
            return;
        }
        switch (selectedTab) {
            case TAB_HUD:
            case TAB_MODS:
                if (focusArea == AREA_SEARCH) {
                    ring(searchX, searchY, searchW, searchH);
                } else if (focusArea == AREA_CHIPS) {
                    ring(chipX[focusChip], chipY[focusChip], chipW[focusChip], CHIP_H);
                } else if (focusArea == AREA_LIST) {
                    if (selectedMod >= 0 && rowY[selectedMod] >= 0) {
                        ring(rowX, rowY[selectedMod], rowW, rowHeight());
                    } else if (listBottom > listTop) {
                        ring(railX + PAD, listTop, railW - PAD * 2, listBottom - listTop);
                    }
                } else if (focusArea == AREA_DETAIL) {
                    if (optCount > 0 && optRowY[optCursor] >= 0) {
                        ring(contentX, optRowY[optCursor], contentW, OPTION_ROW_H - 1);
                    } else {
                        ring(keybindX, keybindY, keybindW, keybindH);
                    }
                }
                break;
            case TAB_SETTINGS:
                if (focusArea == 1) {
                    ring(contentX, settingRowY(settingCursor), contentW, 26);
                }
                break;
            case TAB_APOLLO:
                if (focusArea == 1) {
                    ring(railX + PAD, apolloRowY(apolloSection), railW - PAD * 2, 14);
                }
                break;
            case TAB_EMOTES:
                if (focusArea == 1) {
                    int slot = emoteSlotFor(emoteSelected);
                    if (slot >= 0 && emoteCellW > 0 && emoteCellH > 0) {
                        ring(emoteCellX[slot], emoteCellY[slot], emoteCellW, emoteCellH);
                    } else if (emoteGridTop >= 0 && emoteGridBottom > emoteGridTop) {
                        ring(contentX, emoteGridTop, contentW, emoteGridBottom - emoteGridTop);
                    }
                }
                break;
            default:
                if (focusArea == 1) {
                    ring(contentX, contentY, contentW, Math.min(contentH, 40));
                }
                break;
        }
    }

    private void ring(int x, int y, int w, int h) {
        int x2 = Math.min(x + w, panelX + panelW);
        int y2 = Math.min(y + h, panelY + panelH);
        if (x < panelX) {
            x = panelX;
        }
        if (y < panelY) {
            y = panelY;
        }
        w = x2 - x;
        h = y2 - y;
        if (w <= 0 || h <= 0) {
            return;
        }
        roundedOutline(x, y, w, h, RADIUS_ROW, ACCENT);
    }

    // ======================================================================================
    // Rail: search, chips, sort, mod rows
    // ======================================================================================

    private void drawRailMods() {
        int fh = this.q.a;
        boolean searchFocus = focusArea == AREA_SEARCH;
        if (searchY + searchH <= railY + railH) {
            roundRect(searchX, searchY, searchW, searchH, RADIUS_CHIP, FIELD_BG);
            roundedOutline(searchX, searchY, searchW, searchH, RADIUS_CHIP,
                    searchFocus ? ACCENT : PANEL_BORDER);
            drawMagnifier(searchX + 4, searchY + (searchH - 7) / 2,
                    searchFocus ? ACCENT_LIGHT : TEXT_DIM);
            String shown;
            if (searchQuery.length() == 0) {
                shown = "search...";
            } else {
                shown = searchQuery + ((tick / 10) % 2 == 0 ? "_" : "");
            }
            this.q.a(fit(shown, searchW - 16), searchX + 13, searchY + (searchH - fh) / 2 + 1,
                    searchQuery.length() == 0 ? TEXT_DISABLED : TEXT);
        }

        drawChips();

        if (sortY + sortH <= railY + railH) {
            drawSortGlyph(sortX, sortY + 2, TEXT_DIM);
            String sort = SORT_LABELS[sortMode].toLowerCase(java.util.Locale.ROOT);
            this.q.a(fit(sort, sortW - 10), sortX + 10, sortY, TEXT_DIM);
        }

        drawModRows();
    }

    private void drawChips() {
        for (int i = 0; i < CHIP_COUNT; i++) {
            if (chipY[i] + CHIP_H > railY + railH - PAD) {
                continue;
            }
            boolean on = isChipOn(i);
            boolean hover = i == hoverChip;
            roundRect(chipX[i], chipY[i], chipW[i], CHIP_H, RADIUS_CHIP,
                    on ? CHIP_BG_ON : (hover ? ROW_HOVER : CHIP_BG));
            if (on) {
                roundedOutline(chipX[i], chipY[i], chipW[i], CHIP_H, RADIUS_CHIP, ACCENT_DARK);
                fill(chipX[i] + 3, chipY[i] + CHIP_H - 2, Math.max(1, chipW[i] - 6), 1, ACCENT);
            }
            this.q.a(fit(chipLabel(i), chipW[i] - 8), chipX[i] + 4, chipY[i] + 2,
                    on ? WHITE : TEXT_DIM);
        }
    }

    private void drawModRows() {
        if (listTop < 0 || listBottom <= listTop) {
            return;
        }
        if (visibleCount == 0) {
            String empty = searchQuery.length() > 0 ? "No matches" : "No mods";
            this.q.a(fit(empty, rowW), rowX + 2, listTop + 4, TEXT_DISABLED);
            return;
        }
        for (int r = 0; r < listVisibleRows; r++) {
            int vi = listScroll + r;
            if (vi >= visibleCount) {
                break;
            }
            drawModRow(visible[vi], rowY[visible[vi]]);
        }
        drawScrollbar(railX + railW - 4, listTop, 3, listBottom - listTop,
                visibleCount, listVisibleRows, listScroll);
    }

    private void drawModRow(int index, int y) {
        int h = rowHeight() - 2;
        if (y < 0) {
            return;
        }
        int fh = this.q.a;
        boolean selected = index == selectedMod;
        boolean hover = index == hoverMod;
        drawRowChrome(y, h, selected, hover);
        int textY = y + (h - fh) / 2 + 1;

        int nameX = rowX + 4;
        if (OjbsHelper.settingShowBadges) {
            int by = y + (h - 8) / 2;
            roundRect(rowX + 3, by, 8, 8, 2, badgeColor(modIds[index]));
            String letter = modNames[index].length() > 0
                    ? modNames[index].substring(0, 1).toUpperCase(java.util.Locale.ROOT) : "?";
            this.q.a(letter, rowX + 3 + (8 - this.q.a(letter)) / 2, by, 0xFF10141A);
            nameX = rowX + 14;
        }

        int toggleX = rowX + rowW - TOGGLE_W - 1;
        int toggleY = y + (h - TOGGLE_H) / 2;
        int right = toggleX - 3;
        if (OjbsHelper.settingShowCounts && modOptionCounts[index] > 0) {
            String count = String.valueOf(modOptionCounts[index]);
            int cw = this.q.a(count);
            this.q.a(count, right - cw, textY, TEXT_DISABLED);
            right -= cw + 3;
        }

        rowKeyW[index] = 0;
        rowKeyX[index] = 0;
        if (modKeybinds[index].length() > 0) {
            String kb = fit(modKeybinds[index], 32);
            int kw = this.q.a(kb) + 4;
            if (right - kw > nameX + 8) {
                int ky = y + (h - 9) / 2;
                roundRect(right - kw, ky, kw, 9, RADIUS_CHIP, 0x26FFFFFF);
                this.q.a(kb, right - kw + 2, ky + 1, TEXT_DIM);
                rowKeyX[index] = right - kw;
                rowKeyW[index] = kw;
                right -= kw + 3;
            }
        }

        drawToggle(toggleX, toggleY, modEnabled[index]);
        rowToggleX[index] = toggleX - 2;
        rowToggleY[index] = toggleY - 3;

        String name = fit(modNames[index], right - nameX);
        this.q.a(name, nameX, textY, modEnabled[index] ? TEXT : TEXT_DISABLED);
    }

    /** Row chrome: hover fill, selected fill and the 2 px accent bar at the left edge. */
    private void drawRowChrome(int y, int h, boolean selected, boolean hover) {
        if (h <= 0) {
            return;
        }
        if (hover || selected) {
            roundRect(rowX, y, rowW, h, RADIUS_ROW, selected ? ROW_SELECTED : ROW_HOVER);
        }
        if (selected) {
            roundRect(rowX, y, 2, h, 1, ACCENT);
        }
    }

    private void drawScrollbar(int x, int y, int w, int h, int content, int view, int offset) {
        if (content <= view || h <= 0 || view <= 0) {
            return;
        }
        roundRect(x, y, w, h, w / 2, 0x40000000);
        int thumbH = Math.max(8, h * view / content);
        int max = content - view;
        int thumbY = max <= 0 ? y : y + (h - thumbH) * offset / max;
        roundRect(x, thumbY, w, thumbH, w / 2, TEXT_DISABLED);
    }

    // ======================================================================================
    // Detail pane
    // ======================================================================================

    private void drawModDetail() {
        int fh = this.q.a;
        int x = contentX;
        int y = contentY;
        int w = contentW;
        if (selectedMod < 0 || selectedMod >= modCount) {
            this.q.a("Select a mod", x + 6, y + 6, TEXT_DIM);
            return;
        }
        if (w < 48 || contentH < 24) {
            this.q.a(fit(modNames[selectedMod], Math.max(1, w)), x + 2, y + 2, TEXT);
            return;
        }
        roundRect(x, y, w, 20, RADIUS_CARD, TAB_BG);
        backX = x + 3;
        backY = y + 6;
        backW = 8;
        backH = 8;
        this.q.a("<", backX, backY, TEXT_DIM);
        int nameX = x + 14;
        if (OjbsHelper.settingShowBadges) {
            roundRect(nameX, y + 5, 10, 10, 2, badgeColor(modIds[selectedMod]));
            String letter = modNames[selectedMod].length() > 0
                    ? modNames[selectedMod].substring(0, 1).toUpperCase(java.util.Locale.ROOT) : "?";
            this.q.a(letter, nameX + (10 - this.q.a(letter)) / 2, y + 6, 0xFF10141A);
            nameX += 14;
        }
        detailToggleX = x + w - TOGGLE_W - 6;
        detailToggleY = y + 7;
        drawToggle(detailToggleX, detailToggleY, modEnabled[selectedMod]);
        this.q.a(fit(modNames[selectedMod], detailToggleX - nameX - 4), nameX, y + 6, TEXT);

        y += 22;
        String meta = modOptionCounts[selectedMod] + " options - " + modCategories[selectedMod];
        this.q.a(fit(meta, w), x + 2, y, TEXT_DIM);

        y += 11;
        this.q.a("Keybind", x + 2, y + 4, TEXT_DIM);
        String kb;
        if (capturingKey) {
            kb = "Press a key...";
        } else if (modKeybinds[selectedMod].length() == 0) {
            kb = "None";
        } else {
            kb = modKeybinds[selectedMod];
        }
        keybindW = Math.max(0, Math.min(110, Math.min(this.q.a(kb) + 10, w - 6)));
        keybindH = 12;
        keybindX = x + w - keybindW - 2;
        keybindY = y;
        if (keybindW >= 8) {
            roundRect(keybindX, keybindY, keybindW, keybindH, RADIUS_CHIP, FIELD_BG);
            int border = capturingKey ? ACCENT : (conflictName.length() > 0 ? WARN : PANEL_BORDER);
            roundedOutline(keybindX, keybindY, keybindW, keybindH, RADIUS_CHIP, border);
            this.q.a(fit(kb, keybindW - 6), keybindX + 3, keybindY + 2, capturingKey ? ACCENT : TEXT);
        }
        if (conflictName.length() > 0) {
            this.q.a(fit("Clashes with: " + conflictName, w), x + 2, y + 14, WARN);
        }

        drawOptions(x, optionTop, w, optionBottom);
    }

    private void drawOptions(int x, int top, int w, int bottom) {
        int fh = this.q.a;
        if (optCount == 0) {
            this.q.a("No options", x + 6, top + 2, TEXT_DIM);
            return;
        }
        for (int r = 0; r < optVisibleRows; r++) {
            int i = optScroll + r;
            if (i >= optCount) {
                break;
            }
            int y = optRowY[i];
            if (y < 0) {
                continue;
            }
            boolean focused = focusArea == AREA_DETAIL && i == optCursor;
            if (i == hoverOption || focused) {
                roundRect(x, y, w, OPTION_ROW_H - 1, RADIUS_ROW, focused ? ROW_SELECTED : ROW_HOVER);
                if (focused) {
                    roundRect(x, y, 2, OPTION_ROW_H - 1, 1, ACCENT);
                }
            }
            int labelW = Math.min(160, w * 55 / 100);
            this.q.a(fit(optLabel[i], labelW), x + 6, y + (OPTION_ROW_H - fh) / 2, TEXT);
            int midY = y + (OPTION_ROW_H - fh) / 2;
            if (optType[i] == TYPE_BOOLEAN) {
                boolean on = "true".equals(optValue[i]);
                String state = on ? "ON" : "OFF";
                this.q.a(state, optWidgetX[i] - 4 - this.q.a(state), midY,
                        on ? OK : TEXT_DIM);
                drawToggle(optWidgetX[i], y + (OPTION_ROW_H - TOGGLE_H) / 2, on);
            } else if (optType[i] == TYPE_ENUM) {
                roundRect(optWidgetX[i], y + 6, optWidgetW[i], OPTION_ROW_H - 12,
                        RADIUS_CHIP, CHIP_BG);
                roundedOutline(optWidgetX[i], y + 6, optWidgetW[i], OPTION_ROW_H - 12,
                        RADIUS_CHIP, ACCENT_DARK);
                this.q.a(fit(optValue[i], optWidgetW[i] - 6), optWidgetX[i] + 3, midY, TEXT);
            } else {
                int ty = y + OPTION_ROW_H / 2;
                int filled = valueToTrack(i, optTrackW[i]);
                roundRect(optWidgetX[i], ty - 1, optTrackW[i], 3, 1, TRACK_OFF);
                if (filled > 0) {
                    roundRect(optWidgetX[i], ty - 1, filled, 3, 1, ACCENT);
                }
                roundRect(optWidgetX[i] + filled - 2, ty - 4, 4, 8, 2, KNOB_COLOR);
                String value = formatOptionValue(i);
                this.q.a(value, optWidgetX[i] + optTrackW[i] + 6, midY, TEXT);
            }
        }
        drawScrollbar(x + w - 3, top, 3, bottom - top, optCount, optVisibleRows, optScroll);
    }

    // ======================================================================================
    // Cosmetics tab
    // ======================================================================================

    private void drawRailCosmetics() {
        int y = railY + PAD;
        this.q.a("Sections", railX + PAD, y, TEXT_DIM);
        y += 14;
        roundRect(railX + PAD, y, railW - PAD * 2, 14, RADIUS_ROW, TAB_BG_SELECTED);
        roundRect(railX + PAD, y, 2, 14, 1, ACCENT);
        this.q.a("Appearance", railX + PAD + 6, y + 3, TEXT);
        y += 18;
        this.q.a(fit("pushed by Rust", railW - PAD * 2), railX + PAD, y, TEXT_DISABLED);
    }

    private void drawCosmeticsContent() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int bottom = contentY + contentH;
        String raw = OjbsHelper.getCosmeticsPanel();
        if (raw == null || raw.trim().isEmpty()) {
            this.q.a(fit("No appearance data yet (run with cosmetics=on)", w), x, y, TEXT_DIM);
            return;
        }
        String[] lines = raw.split("\n", -1);
        int lineH = this.q.a + 2;
        int maxLines = Math.max(1, (bottom - y) / lineH + 1);
        int total = lines.length;
        boolean overflow = total > maxLines;
        int shown = overflow ? Math.max(1, maxLines - 1) : total;
        for (int i = 0; i < shown; i++) {
            String line = lines[i] == null ? "" : lines[i];
            this.q.a(fit(line, w), x, y, i == 0 ? TEXT : TEXT_DIM);
            y += lineH;
        }
        if (overflow) {
            String more = "... (+" + (total - shown) + " more)";
            this.q.a(fit(more, w), x, y, TEXT_DIM);
        }
    }

    // ======================================================================================
    // Apollo tab
    // ======================================================================================

    private void drawRailApollo() {
        int y = railY + PAD;
        this.q.a("Stores", railX + PAD, y, TEXT_DIM);
        String[] labels = {"Summary", "Cooldowns", "Notifications", "Beams", "Borders", "Team"};
        for (int i = 0; i < APOLLO_SECTIONS; i++) {
            int ry = apolloRowY(i);
            boolean selected = i == apolloSection;
            if (selected) {
                roundRect(railX + PAD, ry, railW - PAD * 2, 14, RADIUS_ROW, TAB_BG_SELECTED);
                roundRect(railX + PAD, ry, 2, 14, 1, ACCENT);
            }
            this.q.a(fit(labels[i], railW - PAD * 2 - 20), railX + PAD + 6, ry + 3,
                    selected ? TEXT : TEXT_DIM);
            String count = String.valueOf(apolloCount(i));
            this.q.a(count, railX + railW - PAD - 4 - this.q.a(count), ry + 3, TEXT_DISABLED);
        }
    }

    private int apolloRowY(int index) {
        return railY + PAD + 14 + index * 14;
    }

    private int apolloCount(int section) {
        switch (section) {
            case 0:
                return OjbsHelper.getCooldownCount() + OjbsHelper.getNotificationCount()
                        + OjbsHelper.getBeamCount() + OjbsHelper.getBorderCount()
                        + OjbsHelper.getTeamMemberCount();
            case 1:
                return OjbsHelper.getCooldownCount();
            case 2:
                return OjbsHelper.getNotificationCount();
            case 3:
                return OjbsHelper.getBeamCount();
            case 4:
                return OjbsHelper.getBorderCount();
            case 5:
                return OjbsHelper.getTeamMemberCount();
            default:
                return 0;
        }
    }

    private String apolloSectionName(int section) {
        switch (section) {
            case 1: return "Cooldowns";
            case 2: return "Notifications";
            case 3: return "Beams";
            case 4: return "Borders";
            case 5: return "Team";
            default: return "Summary";
        }
    }

    private void drawApolloContent() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int fh = this.q.a;
        roundRect(x, y - 2, w, fh + 4, RADIUS_CHIP, 0x1A5788D2);
        this.q.a(fit(OjbsHelper.getApolloDebugLine(), w - 6), x + 3, y, ACCENT_LIGHT);
        y += fh + 4;
        fill(x, y, w, 1, PANEL_DIVIDER);
        y += 6;
        if (apolloSection == 0) {
            for (int i = 1; i < APOLLO_SECTIONS; i++) {
                String label = apolloSectionName(i);
                int count = apolloCount(i);
                this.q.a(label, x + 4, y, TEXT_DIM);
                String value = String.valueOf(count);
                this.q.a(value, x + w - 8 - this.q.a(value), y, count > 0 ? TEXT : TEXT_DISABLED);
                y += 14;
            }
        } else {
            int count = apolloCount(apolloSection);
            int shown = Math.min(8, count);
            for (int i = 0; i < shown; i++) {
                String value = apolloValue(apolloSection, i);
                this.q.a(fit(value, w - 8), x + 4, y, TEXT_DIM);
                y += 11;
            }
            if (count == 0) {
                this.q.a("empty", x + 4, y, TEXT_DISABLED);
            } else if (count > shown) {
                this.q.a("... (+" + (count - shown) + " more)", x + 4, y, TEXT_DISABLED);
            }
        }
        this.q.a("read-only stores", x, contentY + contentH - 10, TEXT_DISABLED);
    }

    private String apolloValue(int section, int index) {
        String value = null;
        switch (section) {
            case 1: value = OjbsHelper.getCooldownName(index); break;
            case 2: value = OjbsHelper.getNotificationTitle(index); break;
            case 3: value = OjbsHelper.getBeamId(index); break;
            case 4: value = OjbsHelper.getBorderId(index); break;
            case 5: value = OjbsHelper.getTeamMember(index); break;
            default: break;
        }
        return value == null ? "-" : value;
    }

    // ======================================================================================
    // Settings tab
    // ======================================================================================

    private void drawRailSettings() {
        int y = railY + PAD;
        this.q.a("Settings", railX + PAD, y, TEXT_DIM);
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            int ry = settingRailRowY(i);
            boolean selected = i == settingCursor;
            if (selected) {
                roundRect(railX + PAD, ry, railW - PAD * 2, 14, RADIUS_ROW, TAB_BG_SELECTED);
                roundRect(railX + PAD, ry, 2, 14, 1, ACCENT);
            }
            this.q.a(fit(OjbsHelper.getSettingLabel(i), railW - PAD * 2 - 6), railX + PAD + 6,
                    ry + 3, selected ? TEXT : TEXT_DIM);
        }
    }

    private int settingRailRowY(int index) {
        return railY + PAD + 14 + index * 14;
    }

    private void drawSettingsContent() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        roundRect(x, y - 2, Math.min(w, this.q.a("Menu") + 12), this.q.a + 4, RADIUS_CHIP, 0x1A5788D2);
        this.q.a("Menu", x + 4, y, ACCENT_LIGHT);
        fill(x, y + this.q.a + 4, w, 1, PANEL_DIVIDER);
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            int ry = settingRowY(i);
            if (i == hoverSetting) {
                roundRect(x, ry, w, 26, RADIUS_ROW, ROW_HOVER);
            }
            if (i == settingCursor) {
                roundedOutline(x, ry, w, 26, RADIUS_ROW, 0x2E5788D2);
            }
            this.q.a(fit(OjbsHelper.getSettingLabel(i), w - 60), x + 6, ry + 5, TEXT);
            this.q.a(fit(OjbsHelper.getSettingHint(i), w - 20), x + 6, ry + 15, TEXT_DIM);
            drawToggle(x + w - 6 - TOGGLE_W, ry + 10, OjbsHelper.getSetting(i));
        }
        this.q.a("Session-only until Rust persists them.",
                x, settingRowY(OjbsHelper.SETTING_COUNT) + 6, TEXT_DISABLED);
    }

    private int settingRowY(int index) {
        return contentY + 22 + index * 28;
    }

    // ======================================================================================
    // Emotes tab and radial wheel
    // ======================================================================================

    private void drawRailEmotes() {
        int y = railY + PAD;
        this.q.a("Emotes", railX + PAD, y, TEXT_DIM);
        y += 14;
        roundRect(railX + PAD, y, railW - PAD * 2, 14, RADIUS_ROW, TAB_BG_SELECTED);
        roundRect(railX + PAD, y, 2, 14, 1, ACCENT);
        this.q.a("Clips", railX + PAD + 6, y + 3, TEXT);
        y += 18;
        this.q.a(fit(emoteCount + " available", railW - PAD * 2), railX + PAD, y, TEXT_DIM);
        y += 11;
        this.q.a(fit("Page " + (emotePage() + 1) + "/" + emotePageCount(), railW - PAD * 2),
                railX + PAD, y, TEXT_DIM);
        y += 11;
        String selected = emoteCount > 0 && emoteNames[emoteSelected] != null
                ? emoteNames[emoteSelected] : "-";
        this.q.a(fit(selected, railW - PAD * 2), railX + PAD, y, TEXT);
        y += 14;
        this.q.a(fit("Hold V: wheel", railW - PAD * 2), railX + PAD, y, TEXT_DISABLED);
        y += 9;
        this.q.a(fit("Wheel: scroll", railW - PAD * 2), railX + PAD, y, TEXT_DISABLED);
        y += 9;
        this.q.a(fit("Enter: play", railW - PAD * 2), railX + PAD, y, TEXT_DISABLED);
    }

    private void drawEmotesContent() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int headerW = Math.min(w, this.q.a("Emotes") + 12);
        roundRect(x, y - 2, headerW, this.q.a + 4, RADIUS_CHIP, 0x1A5788D2);
        this.q.a("Emotes", x + 4, y, ACCENT_LIGHT);
        fill(x, y + this.q.a + 4, w, 1, PANEL_DIVIDER);
        if (emoteCount == 0) {
            this.q.a(fit("No emotes pushed", w), x,
                    emoteGridTop >= 0 ? emoteGridTop : y + 14, TEXT_DIM);
            return;
        }
        drawEmoteGrid();
        drawEmoteFooterBar();
    }

    private void drawEmoteGrid() {
        if (emoteGridTop < 0 || emoteCellW <= 0 || emoteCellH <= 0 || emoteVisibleRows <= 0) {
            return;
        }
        for (int slot = 0; slot < emoteCellIndex.length; slot++) {
            int index = emoteCellIndex[slot];
            if (index >= 0 && index < emoteCount) {
                drawEmoteCell(emoteCellX[slot], emoteCellY[slot], index);
            }
        }
        drawScrollbar(contentX + contentW - 3, emoteGridTop, 3,
                Math.max(0, emoteGridBottom - emoteGridTop), emoteRowCount(),
                Math.max(1, emoteVisibleRows), emoteFirstRow);
    }

    private void drawEmoteCell(int x, int y, int index) {
        boolean selected = index == emoteSelected;
        boolean hover = index == emoteHover;
        roundRect(x, y, emoteCellW, emoteCellH, RADIUS_CARD,
                selected ? ROW_SELECTED : (hover ? ROW_HOVER : ROW_BG));
        if (selected) {
            roundedOutline(x, y, emoteCellW, emoteCellH, RADIUS_CARD, ACCENT);
        }
        if (emoteCellW < 12 || emoteCellH < 10) {
            return;
        }
        int fh = this.q.a;
        int tx = x + 3;
        int tw = emoteCellW - 6;
        int ty = y + 2;
        String name = emoteNames[index] == null ? "-" : emoteNames[index];
        String id = emoteIds[index] == null ? "-" : emoteIds[index];
        String duration = emoteDurations[index] == null ? "-" : emoteDurations[index];
        this.q.a(fit(name, tw), tx, ty, selected ? WHITE : TEXT);
        if (emoteCellH >= fh * 2 + 4) {
            this.q.a(fit("#" + id, tw), tx, ty + fh, TEXT_DIM);
        }
        if (emoteCellH >= fh * 3 + 5) {
            this.q.a(fit(duration, tw), tx, ty + fh * 2, TEXT_DISABLED);
        }
    }

    private void drawEmoteFooterBar() {
        if (emotePlayH <= 0 || emotePlayY + emotePlayH > contentY + contentH + 2) {
            return;
        }
        int page = emotePage();
        int pages = emotePageCount();
        drawArrowButton(emotePrevX, emotePrevY, emotePrevW, emotePrevH, "<",
                page > 0, hoverPrevPage);
        String label = "Page " + (page + 1) + "/" + pages;
        this.q.a(fit(label, Math.max(1, emoteNextX - emotePrevX - emotePrevW - 4)),
                emotePrevX + emotePrevW + 2, emotePrevY + 1, TEXT_DIM);
        drawArrowButton(emoteNextX, emoteNextY, emoteNextW, emoteNextH, ">",
                page + 1 < pages, hoverNextPage);
        boolean enabled = emoteCount > 0;
        roundRect(emotePlayX, emotePlayY, emotePlayW, emotePlayH, RADIUS_CHIP,
                enabled ? (hoverPlay ? ACCENT : ACCENT_DARK) : TAB_BG);
        if (enabled) {
            roundedOutline(emotePlayX, emotePlayY, emotePlayW, emotePlayH, RADIUS_CHIP, ACCENT_LIGHT);
        }
        this.q.a("Play", emotePlayX + (emotePlayW - this.q.a("Play")) / 2,
                emotePlayY + 2, enabled ? WHITE : TEXT_DISABLED);
    }

    private void drawArrowButton(int x, int y, int w, int h, String glyph,
            boolean enabled, boolean hover) {
        if (w <= 0 || h <= 0) {
            return;
        }
        roundRect(x, y, w, h, RADIUS_CHIP, enabled ? (hover ? ROW_HOVER : TAB_BG) : 0x08FFFFFF);
        this.q.a(glyph, x + (w - this.q.a(glyph)) / 2, y + 1,
                enabled ? (hover ? WHITE : TEXT_DIM) : TEXT_DISABLED);
    }

    /**
     * Radial emote wheel. Drawn on top of the menu while V is held: an annulus built row by
     * row from avp runs (integer maths only), eight separators, per-sector names and the
     * selected name in the hub. The selected wedge is filled by clipping each ring run to
     * the sector's angular interval.
     */
    private void drawEmoteWheel() {
        if (this.q == null) {
            return;
        }
        int cx = wheelCenterX;
        int cy = wheelCenterY;
        int r = wheelRadius;
        if (r < 8) {
            return;
        }
        fill(0, 0, this.l, this.m, 0x99101418);
        int ri = Math.max(6, r * 55 / 100);
        int base = 0xE0181C24;
        int selectedFill = 0xC05788D2;
        for (int dy = -r; dy <= r; dy++) {
            int wo = isqrt(r * r - dy * dy);
            int wi = 0;
            if (dy >= -ri && dy <= ri) {
                wi = isqrt(ri * ri - dy * dy);
            }
            if (wo <= wi) {
                continue;
            }
            fill(cx - wo, cy + dy, wo - wi, 1, base);
            fill(cx + wi, cy + dy, wo - wi, 1, base);
            if (wheelSector >= 0 && wheelSector < EMOTE_SECTORS) {
                computeWheelRow(wheelSector, dy);
                if (wheelRowHi > wheelRowLo) {
                    int a = Math.max(cx - wo, wheelRowLo);
                    int b = Math.min(cx - wi, wheelRowHi);
                    if (b > a) {
                        fill(a, cy + dy, b - a, 1, selectedFill);
                    }
                    a = Math.max(cx + wi, wheelRowLo);
                    b = Math.min(cx + wo, wheelRowHi);
                    if (b > a) {
                        fill(a, cy + dy, b - a, 1, selectedFill);
                    }
                }
            }
        }
        for (int k = 0; k < EMOTE_SECTORS; k++) {
            double phi = Math.toRadians(k * 45.0 - 112.5);
            double cos = Math.cos(phi);
            double sin = Math.sin(phi);
            for (int t = ri; t <= r; t++) {
                fill(cx + (int) Math.round(t * cos), cy + (int) Math.round(t * sin),
                        1, 1, 0xFF2A2E38);
            }
        }
        int fh = this.q.a;
        for (int k = 0; k < EMOTE_SECTORS; k++) {
            double phi = Math.toRadians(k * 45.0 - 90.0);
            int rr = (ri + r) / 2;
            int lx = cx + (int) Math.round(rr * Math.cos(phi));
            int ly = cy + (int) Math.round(rr * Math.sin(phi));
            String name = k < emoteCount && emoteNames[k] != null ? emoteNames[k] : "-";
            int maxLabel = Math.max(8, (int) (Math.toRadians(45.0) * rr) - 2);
            String label = fit(name, maxLabel);
            this.q.a(label, lx - this.q.a(label) / 2, ly - fh / 2,
                    k == wheelSector ? WHITE : TEXT_DIM);
        }
        String hub = wheelSector >= 0 && wheelSector < emoteCount && emoteNames[wheelSector] != null
                ? emoteNames[wheelSector] : "Hold V";
        String hubFit = fit(hub, Math.max(8, ri * 2 - 8));
        this.q.a(hubFit, cx - this.q.a(hubFit) / 2, cy - fh / 2,
                wheelSector >= 0 ? TEXT : TEXT_DISABLED);
    }

    /**
     * Angular clipping for one wheel row: intersects the sector wedge with the horizontal
     * band {@code dy}. The wedge is the intersection of two half-planes through the centre,
     * so the result is one x interval written to {@link #wheelRowLo}/{@link #wheelRowHi}.
     */
    private void computeWheelRow(int sector, int dy) {
        double lo = -wheelRadius;
        double hi = wheelRadius;
        double mid = Math.toRadians(sector * 45.0 - 90.0);
        double midX = Math.cos(mid);
        double midY = Math.sin(mid);
        for (int edge = 0; edge < 2; edge++) {
            double phi = Math.toRadians(sector * 45.0 - 112.5 + edge * 45.0);
            double ex = Math.cos(phi);
            double ey = Math.sin(phi);
            double side = ex * midY - ey * midX;
            if (side == 0.0) {
                continue;
            }
            if (ey == 0.0) {
                if (side * ex * dy < 0.0) {
                    wheelRowLo = 1;
                    wheelRowHi = 0;
                    return;
                }
                continue;
            }
            double xb = ex * dy / ey;
            if (ey * side > 0.0) {
                hi = Math.min(hi, xb);
            } else {
                lo = Math.max(lo, xb);
            }
        }
        wheelRowLo = (int) Math.ceil(lo);
        wheelRowHi = (int) Math.floor(hi);
    }

    /** Integer square root; never negative, saturates at 0 for non-positive input. */
    private static int isqrt(int value) {
        if (value <= 0) {
            return 0;
        }
        int root = (int) Math.sqrt(value);
        while (root > 0 && root * root > value) {
            root--;
        }
        while ((root + 1) * (root + 1) <= value) {
            root++;
        }
        return root;
    }

    private void updateEmoteWheel(int mouseX, int mouseY) {
        lastMouseX = mouseX;
        lastMouseY = mouseY;
        boolean searchFocused = focusArea == AREA_SEARCH
                && (selectedTab == TAB_MODS || selectedTab == TAB_HUD);
        boolean canHold = !failed && !capturingKey && !searchFocused;
        boolean held = canHold && Keyboard.isKeyDown(KEY_V);
        if (held) {
            if (!wheelActive) {
                wheelActive = true;
                wheelSector = -1;
            }
            wheelSector = wheelSectorAt(mouseX, mouseY);
        } else if (wheelActive) {
            int sector = wheelSector;
            wheelActive = false;
            wheelSector = -1;
            if (sector >= 0 && sector < emoteCount && emoteIds[sector] != null) {
                OjbsHelper.addModEdit("emote", "wheel", emoteIds[sector]);
            }
        }
    }

    /** Sector under the mouse: 0 is up, then clockwise; -1 inside the dead zone. */
    private int wheelSectorAt(int mouseX, int mouseY) {
        if (wheelRadius <= 0) {
            return -1;
        }
        int dx = mouseX - wheelCenterX;
        int dy = mouseY - wheelCenterY;
        if ((long) dx * dx + (long) dy * dy
                < (long) WHEEL_DEAD_ZONE * WHEEL_DEAD_ZONE) {
            return -1;
        }
        double deg = Math.toDegrees(Math.atan2(dy, dx));
        double fromTop = ((deg + 90.0) % 360.0 + 360.0) % 360.0;
        int sector = (int) Math.floor((fromTop + 22.5) / 45.0) % EMOTE_SECTORS;
        return sector < 0 ? 0 : sector;
    }

    // ======================================================================================
    // Small widgets
    // ======================================================================================

    private void drawToggle(int x, int y, boolean on) {
        roundRect(x, y, TOGGLE_W, TOGGLE_H, TOGGLE_H / 2, on ? TRACK_ON : TRACK_OFF);
        int knobX = on ? x + TOGGLE_W - KNOB - 1 : x + 1;
        roundRect(knobX, y + 1, KNOB, KNOB, KNOB / 2, KNOB_COLOR);
    }

    // ======================================================================================
    // Draw primitives: rounded panels from plain avp rects (no new GL state)
    // ======================================================================================

    /** Draws one clamped rect; never emits an empty or off-screen quad. */
    private void fill(int x, int y, int w, int h, int argb) {
        if (w <= 0 || h <= 0) {
            return;
        }
        int x1 = Math.max(0, x);
        int y1 = Math.max(0, y);
        int x2 = Math.min(this.l, x + w);
        int y2 = Math.min(this.m, y + h);
        if (x2 <= x1 || y2 <= y1) {
            return;
        }
        avp.a(x1, y1, x2, y2, argb);
    }

    /**
     * Rounded rect built from a centre cross plus per-row corner insets. The inset is the
     * integer circle approximation {@code (d*d + d) / (2r)} with {@code d = r - dy}, which
     * gives the familiar pixel stair for r = 2..5 without any float maths.
     */
    private void roundRect(int x, int y, int w, int h, int radius, int argb) {
        if (w <= 0 || h <= 0) {
            return;
        }
        int r = Math.min(radius, Math.min(w / 2, h / 2));
        if (r <= 0) {
            fill(x, y, w, h, argb);
            return;
        }
        fill(x + r, y, w - r * 2, h, argb);
        fill(x, y + r, r, h - r * 2, argb);
        fill(x + w - r, y + r, r, h - r * 2, argb);
        for (int dy = 0; dy < r; dy++) {
            int inset = cornerInset(r, dy);
            fill(x + inset, y + dy, w - inset * 2, 1, argb);
            fill(x + inset, y + h - 1 - dy, w - inset * 2, 1, argb);
        }
    }

    /** Rounded on the top corners only; used for the header wash inside the panel. */
    private void roundRectTop(int x, int y, int w, int h, int radius, int argb) {
        if (w <= 0 || h <= 0) {
            return;
        }
        int r = Math.min(radius, Math.min(w / 2, h));
        if (r <= 0) {
            fill(x, y, w, h, argb);
            return;
        }
        fill(x, y + r, w, h - r, argb);
        for (int dy = 0; dy < r; dy++) {
            int inset = cornerInset(r, dy);
            fill(x + inset, y + dy, w - inset * 2, 1, argb);
        }
    }

    /** 1 px rounded outline; the middle rows draw only their side pixels. */
    private void roundedOutline(int x, int y, int w, int h, int radius, int argb) {
        if (w <= 0 || h <= 0) {
            return;
        }
        int r = Math.min(radius, Math.min(w / 2, h / 2));
        if (r <= 0) {
            fill(x, y, w, 1, argb);
            fill(x, y + h - 1, w, 1, argb);
            fill(x, y + 1, 1, h - 2, argb);
            fill(x + w - 1, y + 1, 1, h - 2, argb);
            return;
        }
        for (int dy = 0; dy < h; dy++) {
            if (dy < r) {
                int inset = cornerInset(r, dy);
                fill(x + inset, y + dy, w - inset * 2, 1, argb);
            } else if (dy >= h - r) {
                int inset = cornerInset(r, h - 1 - dy);
                fill(x + inset, y + dy, w - inset * 2, 1, argb);
            } else {
                fill(x, y + dy, 1, 1, argb);
                fill(x + w - 1, y + dy, 1, 1, argb);
            }
        }
    }

    private static int cornerInset(int radius, int dy) {
        int d = radius - dy;
        return (d * d + d) / (2 * radius);
    }

    private void drawCross(int x, int y, int size, int argb) {
        for (int i = 0; i < size; i++) {
            fill(x + i, y + i, 1, 1, argb);
            fill(x + size - 1 - i, y + i, 1, 1, argb);
        }
    }

    private void drawMagnifier(int x, int y, int argb) {
        fill(x + 1, y, 3, 1, argb);
        fill(x, y + 1, 1, 2, argb);
        fill(x + 4, y + 1, 1, 2, argb);
        fill(x + 1, y + 3, 3, 1, argb);
        fill(x + 4, y + 4, 1, 1, argb);
        fill(x + 5, y + 5, 1, 1, argb);
    }

    private void drawSortGlyph(int x, int y, int argb) {
        fill(x, y, 7, 1, argb);
        fill(x + 1, y + 2, 5, 1, argb);
        fill(x + 2, y + 4, 3, 1, argb);
    }

    private int badgeColor(String id) {
        int hash = 0;
        if (id != null) {
            for (int i = 0; i < id.length(); i++) {
                hash = hash * 31 + id.charAt(i);
            }
        }
        int index = (hash & 0x7FFFFFFF) % BADGE_COLORS.length;
        return BADGE_COLORS[index];
    }

    private int rowHeight() {
        return OjbsHelper.settingCompactRows ? ROW_H_COMPACT : ROW_H;
    }

    private int rowPitch() {
        return OjbsHelper.settingCompactRows ? ROW_H_COMPACT : ROW_H;
    }

    // ======================================================================================
    // Layout
    // ======================================================================================

    private void layout() {
        int screenW = this.l;
        int screenH = this.m;
        int pw = Math.min(492, screenW - 16);
        int ph = Math.min(303, screenH - 16);
        if (pw < 320 || ph < 180) {
            pw = screenW;
            ph = screenH;
        }
        panelW = Math.max(40, pw);
        panelH = Math.max(40, ph);
        panelX = (screenW - panelW) / 2;
        panelY = (screenH - panelH) / 2;

        headerH = Math.min(HEADER_H, Math.max(10, panelH / 3));
        footerH = Math.min(FOOTER_H, Math.max(8, panelH / 5));
        bodyY = panelY + headerH + 1;
        bodyH = Math.max(0, panelH - headerH - footerH - 1);
        footerY = panelY + panelH - footerH;

        int railMin = Math.min(RAIL_W, Math.max(40, panelW / 2));
        railW = Math.min(railMin, panelW / 3 + 10);
        if (selectedTab == TAB_MODS || selectedTab == TAB_HUD) {
            // Lunar's sidebar is 105 wide at the 492 reference; clamped on small screens.
            railW = clampInt(panelW * 21 / 100, Math.min(90, panelW / 2), RAIL_W);
        }
        railW = Math.max(1, Math.min(railW, panelW - 20));
        railX = panelX;
        railY = bodyY;
        railH = bodyH;
        contentX = railX + railW + PAD;
        contentY = panelY + headerH + 10;
        contentW = Math.max(1, panelX + panelW - PAD - contentX);
        contentH = Math.max(0, footerY - 4 - contentY);

        tabH = Math.min(TAB_H, Math.max(8, headerH - 4));
        tabY = panelY + (headerH - tabH) / 2;

        int total = 0;
        for (int i = 0; i < TABS.length; i++) {
            tabW[i] = this.q != null ? this.q.a(TABS[i]) + 16 : 30;
            total += tabW[i] + 8;
        }
        total -= 8;
        int available = Math.max(40, panelW - 100);
        if (total > available) {
            for (int i = 0; i < TABS.length; i++) {
                tabW[i] = Math.max(12, tabW[i] * available / total);
            }
            total = 0;
            for (int i = 0; i < TABS.length; i++) {
                total += tabW[i] + 8;
            }
            total -= 8;
        }
        tabStartX = panelX + (panelW - total) / 2;
        if (tabStartX < panelX + 8) {
            tabStartX = panelX + 8;
        }
        int tx = tabStartX;
        int tabLimit = panelX + panelW - 4;
        for (int i = 0; i < TABS.length; i++) {
            tabX[i] = tx;
            if (tabX[i] + tabW[i] > tabLimit) {
                tabW[i] = Math.max(0, tabLimit - tabX[i]);
            }
            tx += tabW[i] + 8;
        }

        closeW = 14;
        closeH = 14;
        closeX = panelX + panelW - 8 - closeW;
        closeY = panelY + (headerH - closeH) / 2;
    }

    private int tabTotalWidth() {
        int total = 0;
        for (int i = 0; i < TABS.length; i++) {
            total += tabW[i] + 8;
        }
        return Math.max(0, total - 8);
    }

    private void layoutRail() {
        if (this.q == null) {
            return;
        }
        int x = railX + PAD;
        int w = Math.max(1, railW - PAD * 2);
        int y = railY + PAD;
        searchX = x;
        searchY = y;
        searchW = w;
        searchH = SEARCH_H;
        y += SEARCH_H + 3;

        int cx = x;
        int cy = y;
        for (int i = 0; i < CHIP_COUNT; i++) {
            int cw = Math.min(w, this.q.a(chipLabel(i)) + 8);
            if (cx + cw > x + w && cx > x) {
                cx = x;
                cy += CHIP_H + 2;
            }
            chipX[i] = cx;
            chipY[i] = cy;
            chipW[i] = cw;
            cx += cw + 4;
        }
        y = cy + CHIP_H + 3;

        sortX = x;
        sortY = y;
        sortW = w;
        sortH = 10;
        y += sortH + 3;

        listTop = y;
        listBottom = railY + railH - PAD;

        rowX = railX + 3;
        rowW = Math.max(1, railW - 6);
    }

    private void layoutLists() {
        if (this.q == null || listTop < 0 || listBottom < listTop) {
            listVisibleRows = 0;
            return;
        }
        listVisibleRows = Math.max(0, (listBottom - listTop) / rowPitch());
        int max = Math.max(0, visibleCount - listVisibleRows);
        if (listScroll > max) {
            listScroll = max;
        }
        if (listScroll < 0) {
            listScroll = 0;
        }
        for (int i = 0; i < modCount; i++) {
            rowY[i] = -1;
        }
        for (int r = 0; r < listVisibleRows; r++) {
            int i = listScroll + r;
            if (i >= visibleCount) {
                break;
            }
            rowY[visible[i]] = listTop + r * rowPitch();
        }
    }

    private void layoutOptions() {
        optionTop = contentY + 58;
        optionBottom = contentY + contentH;
        optVisibleRows = Math.max(0, (optionBottom - optionTop) / OPTION_ROW_H);
        int max = Math.max(0, optCount - optVisibleRows);
        if (optScroll > max) {
            optScroll = max;
        }
        if (optScroll < 0) {
            optScroll = 0;
        }
        if (optCursor >= optCount) {
            optCursor = Math.max(0, optCount - 1);
        }
        for (int i = 0; i < optCount; i++) {
            optRowY[i] = -1;
        }
        for (int r = 0; r < optVisibleRows; r++) {
            int i = optScroll + r;
            if (i >= optCount) {
                break;
            }
            int y = optionTop + r * OPTION_ROW_H;
            optRowY[i] = y;
            layoutOptionWidget(i, contentX, y, contentW);
        }
    }

    private void layoutEmotes() {
        if (this.q == null) {
            emoteGridTop = -1;
            emoteVisibleRows = 0;
            emoteCellW = 0;
            emoteCellH = 0;
            return;
        }
        int fh = this.q.a;
        int gap = 2;
        emoteGridTop = contentY + fh + 8;
        emoteGridBottom = contentY + contentH - Math.max(8, fh) - 6;
        if (emoteGridBottom < emoteGridTop) {
            emoteGridBottom = emoteGridTop;
        }
        emoteCellW = Math.max(1, (contentW - gap * (EMOTE_COLS - 1)) / EMOTE_COLS);
        int available = emoteGridBottom - emoteGridTop;
        emoteVisibleRows = Math.min(EMOTE_ROWS,
                Math.max(0, (available + gap) / (EMOTE_CELL_MIN_H + gap)));
        if (emoteVisibleRows <= 0) {
            emoteCellH = 0;
        } else {
            emoteCellH = Math.max(EMOTE_CELL_MIN_H,
                    (available - gap * (emoteVisibleRows - 1)) / emoteVisibleRows);
        }

        int barH = Math.max(8, fh);
        int barY = contentY + contentH - barH - 3;
        emotePrevW = 10;
        emotePrevH = barH;
        emotePrevX = contentX;
        emotePrevY = barY;
        String pageLabel = "Page " + (emotePage() + 1) + "/" + emotePageCount();
        emoteNextW = 10;
        emoteNextH = barH;
        emoteNextY = barY;
        emoteNextX = emotePrevX + emotePrevW + 3 + this.q.a(pageLabel) + 3;
        emotePlayW = Math.min(Math.max(16, this.q.a("Play") + 12), Math.max(1, contentW / 3));
        emotePlayH = barH;
        emotePlayX = Math.max(contentX, contentX + contentW - emotePlayW);
        emotePlayY = barY;
        if (emoteNextX + emoteNextW > emotePlayX - 4) {
            emoteNextX = Math.max(emotePrevX + emotePrevW, emotePlayX - 4 - emoteNextW);
        }

        emoteClamp();
        // Cell rects live here, not in draw, so clicks work before the first frame.
        for (int slot = 0; slot < emoteCellIndex.length; slot++) {
            emoteCellIndex[slot] = -1;
        }
        for (int r = 0; r < emoteVisibleRows; r++) {
            for (int c = 0; c < EMOTE_COLS; c++) {
                int slot = r * EMOTE_COLS + c;
                int index = (emoteFirstRow + r) * EMOTE_COLS + c;
                if (index >= emoteCount || slot >= emoteCellIndex.length) {
                    continue;
                }
                emoteCellX[slot] = contentX + c * (emoteCellW + gap);
                emoteCellY[slot] = emoteGridTop + r * (emoteCellH + gap);
                emoteCellIndex[slot] = index;
            }
        }

        wheelCenterX = panelX + panelW / 2;
        wheelCenterY = panelY + panelH / 2;
        int span = Math.min(panelW, panelH);
        wheelRadius = Math.min(WHEEL_MAX_RADIUS, Math.max(8, span / 5));
        int limit = Math.max(0, span / 2 - 4);
        if (wheelRadius > limit) {
            wheelRadius = limit;
        }
    }

    private void layoutOptionWidget(int i, int x, int y, int w) {
        if (w < 48) {
            optWidgetX[i] = x + Math.max(0, w - 1);
            optWidgetW[i] = 0;
            optTrackW[i] = 0;
            return;
        }
        int right = x + w - 6;
        int labelW = Math.min(160, w * 55 / 100);
        if (optType[i] == TYPE_BOOLEAN) {
            optWidgetX[i] = right - TOGGLE_W;
            optWidgetW[i] = TOGGLE_W;
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_ENUM) {
            int bw = Math.min(this.q.a(optValue[i]) + 10, Math.max(12, w / 2));
            optWidgetX[i] = right - bw;
            optWidgetW[i] = bw;
            optTrackW[i] = 0;
        } else {
            int valueW = this.q.a(formatOptionValue(i));
            int trackRight = right - valueW - 6;
            int trackW = Math.min(100, Math.max(20, trackRight - (x + 6 + labelW + 8)));
            optTrackW[i] = trackW;
            optWidgetX[i] = trackRight - trackW;
            optWidgetW[i] = trackW;
        }
    }

    private void clampScroll() {
        int listMax = Math.max(0, visibleCount - listVisibleRows);
        if (listScroll > listMax) {
            listScroll = listMax;
        }
        if (listScroll < 0) {
            listScroll = 0;
        }
        int optMax = Math.max(0, optCount - optVisibleRows);
        if (optScroll > optMax) {
            optScroll = optMax;
        }
        if (optScroll < 0) {
            optScroll = 0;
        }
    }

    private void hoverTest(int mouseX, int mouseY) {
        hoverTab = -1;
        for (int i = 0; i < TABS.length; i++) {
            if (inRect(mouseX, mouseY, tabX[i], tabY, tabW[i], tabH)) {
                hoverTab = i;
            }
        }
        hoverClose = inRect(mouseX, mouseY, closeX, closeY, closeW, closeH);
        hoverChip = -1;
        for (int i = 0; i < CHIP_COUNT; i++) {
            if (inRect(mouseX, mouseY, chipX[i], chipY[i], chipW[i], CHIP_H)) {
                hoverChip = i;
            }
        }
        hoverMod = -1;
        for (int i = 0; i < modCount; i++) {
            if (rowY[i] >= 0 && inRect(mouseX, mouseY, rowX, rowY[i], rowW, rowHeight() - 2)) {
                hoverMod = i;
            }
        }
        hoverOption = -1;
        for (int i = 0; i < optCount; i++) {
            if (optRowY[i] >= 0 && inRect(mouseX, mouseY, contentX, optRowY[i], contentW, OPTION_ROW_H)) {
                hoverOption = i;
            }
        }
        hoverSetting = -1;
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            if (inRect(mouseX, mouseY, contentX, settingRowY(i), contentW, 26)) {
                hoverSetting = i;
            }
        }
        emoteHover = -1;
        hoverPlay = false;
        hoverPrevPage = false;
        hoverNextPage = false;
        if (selectedTab == TAB_EMOTES) {
            for (int slot = 0; slot < emoteCellIndex.length; slot++) {
                int index = emoteCellIndex[slot];
                if (index >= 0 && inRect(mouseX, mouseY, emoteCellX[slot], emoteCellY[slot],
                        emoteCellW, emoteCellH)) {
                    emoteHover = index;
                }
            }
            hoverPlay = inRect(mouseX, mouseY, emotePlayX, emotePlayY, emotePlayW, emotePlayH);
            hoverPrevPage = inRect(mouseX, mouseY, emotePrevX, emotePrevY, emotePrevW, emotePrevH);
            hoverNextPage = inRect(mouseX, mouseY, emoteNextX, emoteNextY, emoteNextW, emoteNextH);
        }
    }

    // ======================================================================================
    // Model sync
    // ======================================================================================

    private void syncMods() {
        int revision = OjbsHelper.getModTableRevision();
        if (revision == parsedTableRevision) {
            return;
        }
        parsedTableRevision = revision;
        String[] table = OjbsHelper.getModTable();
        modCount = Math.min(table.length, OjbsHelper.MAX_MODS);
        for (int i = 0; i < modCount; i++) {
            String[] f = table[i].split("\\|", -1);
            modIds[i] = field(f, 0, "mod" + i);
            modNames[i] = field(f, 1, modIds[i]);
            modEnabled[i] = "true".equalsIgnoreCase(field(f, 2, "false"));
            modCategories[i] = field(f, 3, "Misc");
            int count = parseInt(field(f, 4, "0"), 0);
            if (count < 0) {
                count = 0;
            } else if (count > OjbsHelper.MAX_OPTION_SPECS) {
                count = OjbsHelper.MAX_OPTION_SPECS;
            }
            modOptionCounts[i] = count;
            modKeybinds[i] = field(f, 5, "");
        }
        for (int i = modCount; i < OjbsHelper.MAX_MODS; i++) {
            modIds[i] = null;
            modNames[i] = null;
            modEnabled[i] = false;
            modCategories[i] = null;
            modOptionCounts[i] = 0;
            modKeybinds[i] = null;
        }
        selectedMod = indexOfModId(selectedModId);
        if (selectedMod < 0) {
            selectedMod = modCount > 0 ? 0 : -1;
            selectedModId = selectedMod >= 0 ? modIds[selectedMod] : "";
        }
        conflictName = selectedMod >= 0 ? findConflict(selectedMod, modKeybinds[selectedMod]) : "";
        viewDirty = true;
    }

    private void ensureView() {
        if (viewDirty) {
            rebuildView();
        }
    }

    private void rebuildView() {
        viewDirty = false;
        rebuildQueryWords();
        boolean hudOnly = selectedTab == TAB_HUD;
        visibleCount = 0;
        for (int i = 0; i < modCount; i++) {
            if (hudOnly && !"HUD".equalsIgnoreCase(modCategories[i])) {
                continue;
            }
            if (filterMode == FILTER_ON && !modEnabled[i]) {
                continue;
            }
            if (filterMode == FILTER_OFF && modEnabled[i]) {
                continue;
            }
            if (filterHasOptions && modOptionCounts[i] <= 0) {
                continue;
            }
            if (!matchesQuery(i)) {
                continue;
            }
            visible[visibleCount++] = i;
        }
        sortVisible();
        selectedMod = indexOfModId(selectedModId);
        if (selectedMod < 0) {
            selectedMod = visibleCount > 0 ? visible[0] : (modCount > 0 ? 0 : -1);
            selectedModId = selectedMod >= 0 ? modIds[selectedMod] : "";
        }
        clampScroll();
    }

    private void rebuildQueryWords() {
        queryWordCount = 0;
        String query = searchQuery.trim().toLowerCase(java.util.Locale.ROOT);
        if (query.length() == 0) {
            return;
        }
        int start = 0;
        int length = query.length();
        while (start < length && queryWordCount < MAX_QUERY_WORDS) {
            int space = query.indexOf(' ', start);
            String word = space < 0 ? query.substring(start) : query.substring(start, space);
            if (word.length() > 0) {
                queryWords[queryWordCount++] = word;
            }
            if (space < 0) {
                break;
            }
            start = space + 1;
        }
    }

    private boolean matchesQuery(int index) {
        for (int w = 0; w < queryWordCount; w++) {
            if (!containsIgnoreCase(modNames[index], queryWords[w])
                    && !containsIgnoreCase(modIds[index], queryWords[w])) {
                return false;
            }
        }
        return true;
    }

    private static boolean containsIgnoreCase(String haystack, String needle) {
        if (haystack == null || needle == null) {
            return false;
        }
        if (needle.length() == 0) {
            return true;
        }
        int max = haystack.length() - needle.length();
        for (int i = 0; i <= max; i++) {
            if (haystack.regionMatches(true, i, needle, 0, needle.length())) {
                return true;
            }
        }
        return false;
    }

    private void sortVisible() {
        for (int i = 1; i < visibleCount; i++) {
            int key = visible[i];
            int j = i - 1;
            while (j >= 0 && compareMods(visible[j], key) > 0) {
                visible[j + 1] = visible[j];
                j--;
            }
            visible[j + 1] = key;
        }
    }

    private int compareMods(int a, int b) {
        switch (sortMode) {
            case SORT_ALPHA: {
                int c = modNames[a].compareToIgnoreCase(modNames[b]);
                return c != 0 ? c : modIds[a].compareToIgnoreCase(modIds[b]);
            }
            case SORT_MODIFIED: {
                if (modTouched[a] != modTouched[b]) {
                    return modTouched[a] > modTouched[b] ? -1 : 1;
                }
                int c = modNames[a].compareToIgnoreCase(modNames[b]);
                return c != 0 ? c : modIds[a].compareToIgnoreCase(modIds[b]);
            }
            default:
                return a - b;
        }
    }

    private int indexOfModId(String id) {
        if (id == null || id.length() == 0) {
            return -1;
        }
        for (int i = 0; i < modCount; i++) {
            if (id.equals(modIds[i])) {
                return i;
            }
        }
        return -1;
    }

    private void syncOptions() {
        String id = selectedModId == null ? "" : selectedModId;
        int revision = OjbsHelper.getOptionRevision();
        if (revision == loadedOptionRevision && id.equals(loadedOptionModId)) {
            return;
        }
        loadedOptionRevision = revision;
        loadedOptionModId = id;
        String[] specs = OjbsHelper.getOptionSpec(id);
        optCount = Math.min(specs.length, OjbsHelper.MAX_OPTION_SPECS);
        for (int i = 0; i < optCount; i++) {
            String[] f = specs[i].split("\\|", -1);
            optKey[i] = field(f, 0, "opt" + i);
            String type = field(f, 1, "boolean").toLowerCase(java.util.Locale.ROOT);
            if ("int".equals(type)) {
                optType[i] = TYPE_INT;
            } else if ("float".equals(type)) {
                optType[i] = TYPE_FLOAT;
            } else if ("enum".equals(type)) {
                optType[i] = TYPE_ENUM;
            } else {
                optType[i] = TYPE_BOOLEAN;
            }
            optValue[i] = field(f, 2, "0");
            optDefault[i] = field(f, 3, optValue[i]);
            optMin[i] = field(f, 4, "0");
            optMax[i] = field(f, 5, "1");
            optLabel[i] = field(f, 6, optKey[i]);
            normalizeOption(i);
        }
        optCursor = 0;
        optScroll = 0;
    }

    /** Reparses the pushed emote table once per revision; bounded and null-safe. */
    private void syncEmotes() {
        int revision = getEmoteRevision();
        if (revision == parsedEmoteRevision) {
            return;
        }
        parsedEmoteRevision = revision;
        String[] table = getEmoteTable();
        emoteCount = Math.min(table.length, MAX_EMOTES);
        for (int i = 0; i < emoteCount; i++) {
            String row = table[i] == null ? "" : table[i];
            String[] f = row.split("\\|", -1);
            emoteNames[i] = field(f, 0, "Emote " + (i + 1));
            emoteIds[i] = field(f, 1, String.valueOf(i + 1));
            emoteDurations[i] = field(f, 2, "-");
        }
        for (int i = emoteCount; i < MAX_EMOTES; i++) {
            emoteNames[i] = null;
            emoteIds[i] = null;
            emoteDurations[i] = null;
        }
        emoteClamp();
    }

    private void normalizeOption(int i) {
        if (optType[i] == TYPE_BOOLEAN) {
            if (!"true".equalsIgnoreCase(optValue[i]) && !"false".equalsIgnoreCase(optValue[i])) {
                optValue[i] = "true";
            }
        } else if (optType[i] == TYPE_INT || optType[i] == TYPE_FLOAT) {
            double min = parseDouble(optMin[i], 0.0);
            double max = parseDouble(optMax[i], 1.0);
            if (max < min) {
                double t = min;
                min = max;
                max = t;
            }
            double value = parseDouble(optValue[i], min);
            if (value < min) {
                value = min;
            } else if (value > max) {
                value = max;
            }
            optValue[i] = optType[i] == TYPE_INT
                    ? String.valueOf((long) Math.round(value)) : formatFloat(value);
        } else if (optType[i] == TYPE_ENUM) {
            String[] choices = optDefault[i].split(",");
            boolean found = false;
            for (int k = 0; k < choices.length; k++) {
                if (choices[k].trim().equals(optValue[i])) {
                    found = true;
                    break;
                }
            }
            if (!found) {
                optValue[i] = choices.length > 0 ? choices[0].trim() : "Normal";
            }
        }
    }

    // ======================================================================================
    // Actions
    // ======================================================================================

    private void selectMod(int index) {
        if (index < 0 || index >= modCount) {
            return;
        }
        if (index != selectedMod) {
            selectedMod = index;
            selectedModId = modIds[index];
            conflictName = findConflict(index, modKeybinds[index]);
            capturingKey = false;
            draggingSlider = false;
            optCursor = 0;
            optScroll = 0;
        }
    }

    private void toggleMod(int index) {
        if (index < 0 || index >= modCount) {
            return;
        }
        modEnabled[index] = !modEnabled[index];
        modTouched[index] = ++touchClock;
        OjbsHelper.addModEdit(modIds[index], "enabled", String.valueOf(modEnabled[index]));
        viewDirty = true;
    }

    private void moveSelection(int delta) {
        if (visibleCount == 0) {
            return;
        }
        int position = 0;
        for (int i = 0; i < visibleCount; i++) {
            if (visible[i] == selectedMod) {
                position = i;
                break;
            }
        }
        position += delta;
        if (position < 0) {
            position = 0;
        }
        if (position >= visibleCount) {
            position = visibleCount - 1;
        }
        selectMod(visible[position]);
        scrollSelectionIntoView(position);
    }

    private void scrollSelectionIntoView(int position) {
        if (position < listScroll) {
            listScroll = position;
        }
        if (position >= listScroll + listVisibleRows) {
            listScroll = position - listVisibleRows + 1;
        }
        clampScroll();
    }

    private void cycleSort() {
        sortMode = (sortMode + 1) % SORT_COUNT;
        viewDirty = true;
    }

    private String chipLabel(int index) {
        switch (index) {
            case 0: return "All";
            case 1: return "Enabled";
            case 2: return "Disabled";
            case 3: return "Options";
            default: return "";
        }
    }

    private boolean isChipOn(int index) {
        switch (index) {
            case 0: return filterMode == FILTER_ALL;
            case 1: return filterMode == FILTER_ON;
            case 2: return filterMode == FILTER_OFF;
            case 3: return filterHasOptions;
            default: return false;
        }
    }

    private void activateChip(int index) {
        switch (index) {
            case 0: filterMode = FILTER_ALL; break;
            case 1: filterMode = filterMode == FILTER_ON ? FILTER_ALL : FILTER_ON; break;
            case 2: filterMode = filterMode == FILTER_OFF ? FILTER_ALL : FILTER_OFF; break;
            case 3: filterHasOptions = !filterHasOptions; break;
            default: break;
        }
        viewDirty = true;
    }

    private void handleOptionClick(int index, int mouseX, int button) {
        optCursor = index;
        focusArea = AREA_DETAIL;
        if (button != 0) {
            resetOption(index);
            return;
        }
        if (optType[index] == TYPE_BOOLEAN) {
            setOptionValue(index, "true".equals(optValue[index]) ? "false" : "true");
        } else if (optType[index] == TYPE_ENUM) {
            cycleEnum(index, 1);
        } else {
            draggingSlider = true;
            dragOption = index;
            updateSlider(index, mouseX);
        }
    }

    private void resetOption(int index) {
        if (index < 0 || index >= optCount) {
            return;
        }
        setOptionValue(index, optDefault[index]);
    }

    private void updateSlider(int index, int mouseX) {
        int trackX = optWidgetX[index];
        int trackW = optTrackW[index];
        if (trackW <= 0) {
            return;
        }
        double min = parseDouble(optMin[index], 0.0);
        double max = parseDouble(optMax[index], 1.0);
        if (max < min) {
            double t = min;
            min = max;
            max = t;
        }
        double fraction = (mouseX - trackX) / (double) trackW;
        if (fraction < 0.0) {
            fraction = 0.0;
        } else if (fraction > 1.0) {
            fraction = 1.0;
        }
        double value = min + fraction * (max - min);
        if (optType[index] == TYPE_INT) {
            long rounded = Math.round(value);
            if (rounded < (long) min) {
                rounded = (long) min;
            }
            if (rounded > (long) max) {
                rounded = (long) max;
            }
            setOptionValue(index, String.valueOf(rounded));
        } else {
            double step = (max - min) / 100.0;
            if (step < 0.01) {
                step = 0.01;
            }
            double rounded = Math.round(value / step) * step;
            if (rounded < min) {
                rounded = min;
            }
            if (rounded > max) {
                rounded = max;
            }
            setOptionValue(index, formatFloat(rounded));
        }
    }

    private void nudgeNumber(int index, int direction) {
        double min = parseDouble(optMin[index], 0.0);
        double max = parseDouble(optMax[index], 1.0);
        if (max < min) {
            double t = min;
            min = max;
            max = t;
        }
        double value = parseDouble(optValue[index], min);
        double step;
        if (optType[index] == TYPE_INT) {
            step = 1.0;
        } else {
            step = (max - min) / 100.0;
            if (step < 0.01) {
                step = 0.01;
            }
        }
        value += direction * step;
        if (value < min) {
            value = min;
        } else if (value > max) {
            value = max;
        }
        setOptionValue(index, optType[index] == TYPE_INT
                ? String.valueOf((long) Math.round(value)) : formatFloat(value));
    }

    private void cycleEnum(int index, int direction) {
        String[] choices = optDefault[index].split(",");
        int n = choices.length;
        if (n == 0) {
            return;
        }
        int current = -1;
        for (int k = 0; k < n; k++) {
            if (choices[k].trim().equals(optValue[index])) {
                current = k;
                break;
            }
        }
        if (current < 0) {
            current = 0;
        }
        current = (current + direction + n) % n;
        setOptionValue(index, choices[current].trim());
    }

    private void setOptionValue(int index, String value) {
        optValue[index] = value;
        if (selectedMod >= 0 && selectedMod < modCount) {
            modTouched[selectedMod] = ++touchClock;
            OjbsHelper.addModEdit(modIds[selectedMod], optKey[index], value);
        }
    }

    private void assignKeybind(String name) {
        if (selectedMod < 0 || selectedMod >= modCount) {
            return;
        }
        String value = name == null ? "" : name;
        modKeybinds[selectedMod] = value;
        modTouched[selectedMod] = ++touchClock;
        OjbsHelper.addModEdit(modIds[selectedMod], "keybind", value);
        conflictName = findConflict(selectedMod, value);
    }

    private String findConflict(int self, String keybind) {
        if (keybind == null || keybind.length() == 0) {
            return "";
        }
        for (int i = 0; i < modCount; i++) {
            if (i == self) {
                continue;
            }
            if (keybind.equalsIgnoreCase(modKeybinds[i])) {
                return modNames[i];
            }
        }
        return "";
    }

    private void moveOptionCursor(int delta) {
        if (optCount == 0) {
            return;
        }
        optCursor += delta;
        if (optCursor < 0) {
            optCursor = 0;
        }
        if (optCursor >= optCount) {
            optCursor = optCount - 1;
        }
        if (optCursor < optScroll) {
            optScroll = optCursor;
        }
        if (optCursor >= optScroll + optVisibleRows) {
            optScroll = optCursor - optVisibleRows + 1;
        }
        clampScroll();
    }

    private void adjustCursorOption(int direction) {
        if (optCount == 0) {
            return;
        }
        int i = optCursor;
        if (optType[i] == TYPE_BOOLEAN) {
            setOptionValue(i, "true".equals(optValue[i]) ? "false" : "true");
        } else if (optType[i] == TYPE_ENUM) {
            cycleEnum(i, direction);
        } else {
            nudgeNumber(i, direction);
        }
    }

    private void activateCursorOption() {
        if (optCount == 0) {
            return;
        }
        int i = optCursor;
        if (optType[i] == TYPE_BOOLEAN) {
            setOptionValue(i, "true".equals(optValue[i]) ? "false" : "true");
        } else if (optType[i] == TYPE_ENUM) {
            cycleEnum(i, 1);
        }
    }

    // ---- Emotes --------------------------------------------------------------------------

    /** Records the selected emote into the shared edit ring as {@code emote|play|id}. */
    private void playSelectedEmote() {
        if (emoteSelected < 0 || emoteSelected >= emoteCount) {
            return;
        }
        String id = emoteIds[emoteSelected];
        if (id == null || id.length() == 0) {
            return;
        }
        OjbsHelper.addModEdit("emote", "play", id);
    }

    private void moveEmoteSelection(int delta) {
        if (emoteCount <= 0) {
            return;
        }
        emoteSelected = clampInt(emoteSelected + delta, 0, emoteCount - 1);
        emoteEnsureVisible();
    }

    private void emotePageStep(int direction) {
        int rows = Math.max(1, emoteVisibleRows);
        emoteFirstRow = clampInt(emoteFirstRow + direction * rows, 0, emoteMaxFirstRow());
        emoteSelected = clampInt(emoteFirstRow * EMOTE_COLS, 0, Math.max(0, emoteCount - 1));
        emoteEnsureVisible();
    }

    private void emoteEnsureVisible() {
        if (emoteCount <= 0) {
            emoteSelected = 0;
            emoteFirstRow = 0;
            return;
        }
        int rows = Math.max(1, emoteVisibleRows);
        int row = emoteSelected / EMOTE_COLS;
        if (row < emoteFirstRow) {
            emoteFirstRow = row;
        } else if (row >= emoteFirstRow + rows) {
            emoteFirstRow = row - rows + 1;
        }
        emoteClamp();
    }

    private void emoteClamp() {
        if (emoteCount <= 0) {
            emoteSelected = 0;
            emoteFirstRow = 0;
            return;
        }
        emoteSelected = clampInt(emoteSelected, 0, emoteCount - 1);
        emoteFirstRow = clampInt(emoteFirstRow, 0, emoteMaxFirstRow());
    }

    private int emoteRowCount() {
        return (emoteCount + EMOTE_COLS - 1) / EMOTE_COLS;
    }

    private int emoteMaxFirstRow() {
        return Math.max(0, emoteRowCount() - Math.max(1, emoteVisibleRows));
    }

    private int emotePage() {
        return emoteFirstRow / Math.max(1, emoteVisibleRows);
    }

    private int emotePageCount() {
        int rows = Math.max(1, emoteVisibleRows);
        return Math.max(1, (emoteRowCount() + rows - 1) / rows);
    }

    private int emoteSlotFor(int index) {
        for (int slot = 0; slot < emoteCellIndex.length; slot++) {
            if (emoteCellIndex[slot] == index) {
                return slot;
            }
        }
        return -1;
    }

    // ======================================================================================
    // Input: keyboard
    // ======================================================================================

    @Override
    protected void a(char typedChar, int keyCode) {
        try {
            keyInput(typedChar, keyCode);
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("key", t);
        }
    }

    private void keyInput(char typedChar, int keyCode) {
        layout();
        syncMods();
        ensureView();
        syncOptions();
        layoutRail();
        layoutLists();
        layoutOptions();
        layoutEmotes();

        if (capturingKey) {
            if (keyCode == KEY_ESCAPE) {
                capturingKey = false;
            } else if (keyCode == KEY_DELETE || keyCode == KEY_BACK) {
                assignKeybind("");
                capturingKey = false;
            } else if (keyCode != 0) {
                assignKeybind(keyName(keyCode));
                capturingKey = false;
            }
            return;
        }
        if (keyCode == KEY_ESCAPE) {
            handleEscape();
            return;
        }
        boolean shift = Keyboard.isKeyDown(KEY_LSHIFT) || Keyboard.isKeyDown(KEY_RSHIFT);
        if (keyCode == KEY_TAB) {
            cycleFocus(shift ? -1 : 1);
            return;
        }
        if (focusArea == AREA_TABS) {
            if (keyCode == KEY_LEFT) {
                switchTab((selectedTab + TABS.length - 1) % TABS.length);
            } else if (keyCode == KEY_RIGHT) {
                switchTab((selectedTab + 1) % TABS.length);
            } else if (keyCode == KEY_ENTER && areaCount() > 1) {
                focusArea = 1;
            }
            return;
        }
        switch (selectedTab) {
            case TAB_MODS:
            case TAB_HUD:
                keyMods(typedChar, keyCode);
                break;
            case TAB_EMOTES:
                keyEmotes(keyCode);
                break;
            case TAB_SETTINGS:
                keySettings(keyCode);
                break;
            default:
                break;
        }
        if (viewDirty) {
            rebuildView();
        }
    }

    private void keyMods(char typedChar, int keyCode) {
        if (focusArea == AREA_SEARCH) {
            if (keyCode == KEY_BACK) {
                if (searchQuery.length() > 0) {
                    searchQuery = searchQuery.substring(0, searchQuery.length() - 1);
                    viewDirty = true;
                }
            } else if (keyCode == KEY_ENTER) {
                focusArea = AREA_LIST;
            } else if (typedChar >= 32 && typedChar != 127 && searchQuery.length() < MAX_SEARCH) {
                searchQuery += typedChar;
                viewDirty = true;
            }
            return;
        }
        if (focusArea == AREA_CHIPS) {
            if (keyCode == KEY_LEFT) {
                focusChip = (focusChip + CHIP_COUNT - 1) % CHIP_COUNT;
            } else if (keyCode == KEY_RIGHT) {
                focusChip = (focusChip + 1) % CHIP_COUNT;
            } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                activateChip(focusChip);
            }
            return;
        }
        if (focusArea == AREA_LIST) {
            if (keyCode == KEY_UP) {
                moveSelection(-1);
            } else if (keyCode == KEY_DOWN) {
                moveSelection(1);
            } else if (keyCode == KEY_PAGE_UP) {
                moveSelection(-Math.max(1, listVisibleRows));
            } else if (keyCode == KEY_PAGE_DOWN) {
                moveSelection(Math.max(1, listVisibleRows));
            } else if (keyCode == KEY_HOME) {
                moveSelection(-modCount);
            } else if (keyCode == KEY_END) {
                moveSelection(modCount);
            } else if (keyCode == KEY_ENTER || keyCode == KEY_RIGHT) {
                focusArea = AREA_DETAIL;
            }
            return;
        }
        if (focusArea == AREA_DETAIL) {
            if (keyCode == KEY_UP) {
                moveOptionCursor(-1);
            } else if (keyCode == KEY_DOWN) {
                moveOptionCursor(1);
            } else if (keyCode == KEY_LEFT) {
                adjustCursorOption(-1);
            } else if (keyCode == KEY_RIGHT) {
                adjustCursorOption(1);
            } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                activateCursorOption();
            }
        }
    }

    private void keySettings(int keyCode) {
        if (keyCode == KEY_UP) {
            settingCursor = (settingCursor + OjbsHelper.SETTING_COUNT - 1) % OjbsHelper.SETTING_COUNT;
        } else if (keyCode == KEY_DOWN) {
            settingCursor = (settingCursor + 1) % OjbsHelper.SETTING_COUNT;
        } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
            OjbsHelper.setSetting(settingCursor, !OjbsHelper.getSetting(settingCursor));
        }
    }

    private void keyEmotes(int keyCode) {
        if (emoteCount <= 0) {
            return;
        }
        if (keyCode == KEY_LEFT) {
            moveEmoteSelection(-1);
        } else if (keyCode == KEY_RIGHT) {
            moveEmoteSelection(1);
        } else if (keyCode == KEY_UP) {
            moveEmoteSelection(-EMOTE_COLS);
        } else if (keyCode == KEY_DOWN) {
            moveEmoteSelection(EMOTE_COLS);
        } else if (keyCode == KEY_PAGE_UP) {
            emotePageStep(-1);
        } else if (keyCode == KEY_PAGE_DOWN) {
            emotePageStep(1);
        } else if (keyCode == KEY_HOME) {
            emoteSelected = 0;
            emoteEnsureVisible();
        } else if (keyCode == KEY_END) {
            emoteSelected = emoteCount - 1;
            emoteEnsureVisible();
        } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
            playSelectedEmote();
        }
    }

    private void cycleFocus(int direction) {
        int count = areaCount();
        if (count <= 0) {
            return;
        }
        focusArea = (focusArea + direction + count) % count;
        if (focusArea == AREA_CHIPS) {
            if (focusChip < 0 || focusChip >= CHIP_COUNT) {
                focusChip = 0;
            }
        }
    }

    private int areaCount() {
        switch (selectedTab) {
            case TAB_MODS:
            case TAB_HUD:
                return 5;
            case TAB_SETTINGS:
                return 2;
            default:
                return 2;
        }
    }

    private void switchTab(int index) {
        if (index < 0 || index >= TABS.length || index == selectedTab) {
            return;
        }
        selectedTab = index;
        focusArea = AREA_TABS;
        capturingKey = false;
        draggingSlider = false;
        dragOption = -1;
        optScroll = 0;
        optCursor = 0;
        layout();
        viewDirty = true;
        rebuildView();
        if (this.q != null) {
            layoutRail();
            layoutLists();
            layoutEmotes();
        }
    }

    private void handleEscape() {
        if (capturingKey) {
            capturingKey = false;
            return;
        }
        if (searchQuery.length() > 0) {
            searchQuery = "";
            viewDirty = true;
            rebuildView();
            return;
        }
        if (focusArea == AREA_DETAIL) {
            focusArea = AREA_LIST;
            return;
        }
        if (focusArea != AREA_TABS) {
            focusArea = AREA_TABS;
            return;
        }
        closeScreen();
    }

    private void closeScreen() {
        if (this.j == null) {
            return;
        }
        this.j.a((axu) null);
        if (this.j.m == null) {
            this.j.n();
        }
    }

    // ======================================================================================
    // Input: mouse
    // ======================================================================================

    @Override
    protected void a(int mouseX, int mouseY, int mouseButton) {
        try {
            mouseClick(mouseX, mouseY, mouseButton);
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("mouse", t);
        }
    }

    private void mouseClick(int mouseX, int mouseY, int mouseButton) {
        layout();
        syncMods();
        ensureView();
        syncOptions();
        layoutRail();
        layoutLists();
        layoutOptions();
        layoutEmotes();

        if (capturingKey) {
            if (mouseButton == 0) {
                assignKeybind("MOUSE0");
            } else if (mouseButton == 1) {
                assignKeybind("MOUSE1");
            } else {
                assignKeybind("");
            }
            capturingKey = false;
            return;
        }
        if (inRect(mouseX, mouseY, closeX, closeY, closeW, closeH)) {
            closeScreen();
            return;
        }
        for (int i = 0; i < TABS.length; i++) {
            if (inRect(mouseX, mouseY, tabX[i], tabY, tabW[i], tabH)) {
                switchTab(i);
                return;
            }
        }
        switch (selectedTab) {
            case TAB_MODS:
            case TAB_HUD:
                mouseMods(mouseX, mouseY, mouseButton);
                break;
            case TAB_EMOTES:
                mouseEmotes(mouseX, mouseY);
                break;
            case TAB_SETTINGS:
                mouseSettings(mouseX, mouseY);
                break;
            case TAB_APOLLO:
                for (int i = 0; i < APOLLO_SECTIONS; i++) {
                    if (inRect(mouseX, mouseY, railX + PAD, apolloRowY(i), railW - PAD * 2, 14)) {
                        apolloSection = i;
                        focusArea = 1;
                        return;
                    }
                }
                break;
            default:
                break;
        }
        if (viewDirty) {
            rebuildView();
        }
    }

    private void mouseMods(int mouseX, int mouseY, int mouseButton) {
        if (inRect(mouseX, mouseY, searchX, searchY, searchW, searchH)) {
            focusArea = AREA_SEARCH;
            return;
        }
        for (int i = 0; i < CHIP_COUNT; i++) {
            if (inRect(mouseX, mouseY, chipX[i], chipY[i], chipW[i], CHIP_H)) {
                focusArea = AREA_CHIPS;
                focusChip = i;
                activateChip(i);
                return;
            }
        }
        if (inRect(mouseX, mouseY, sortX, sortY, sortW, sortH)) {
            cycleSort();
            return;
        }
        for (int i = 0; i < modCount; i++) {
            if (rowY[i] < 0) {
                continue;
            }
            if (inRect(mouseX, mouseY, rowToggleX[i], rowToggleY[i], TOGGLE_W + 4, 12)) {
                toggleMod(i);
                return;
            }
            if (inRect(mouseX, mouseY, rowX, rowY[i], rowW, rowHeight() - 2)) {
                selectMod(i);
                focusArea = AREA_LIST;
                return;
            }
        }
        if (selectedMod >= 0 && selectedMod < modCount) {
            if (inRect(mouseX, mouseY, backX - 2, backY - 2, backW + 4, backH + 4)) {
                focusArea = AREA_LIST;
                return;
            }
            if (inRect(mouseX, mouseY, detailToggleX - 2, detailToggleY - 2,
                    TOGGLE_W + 4, TOGGLE_H + 4)) {
                toggleMod(selectedMod);
                return;
            }
            if (inRect(mouseX, mouseY, keybindX, keybindY, keybindW, keybindH)) {
                if (mouseButton == 0) {
                    capturingKey = true;
                    focusArea = AREA_DETAIL;
                } else {
                    assignKeybind("");
                }
                return;
            }
            for (int i = 0; i < optCount; i++) {
                if (optRowY[i] < 0) {
                    continue;
                }
                if (mouseY < optRowY[i] || mouseY >= optRowY[i] + OPTION_ROW_H) {
                    continue;
                }
                boolean overWidget = mouseX >= optWidgetX[i] - 4
                        && mouseX < optWidgetX[i] + optWidgetW[i] + 4;
                if (optType[i] == TYPE_BOOLEAN) {
                    if (mouseButton == 0) {
                        handleOptionClick(i, mouseX, 0);
                    }
                    focusArea = AREA_DETAIL;
                    return;
                }
                if (overWidget) {
                    handleOptionClick(i, mouseX, mouseButton);
                    return;
                }
            }
        }
        focusArea = mouseX < railX + railW ? AREA_LIST : AREA_DETAIL;
    }

    private void mouseSettings(int mouseX, int mouseY) {
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            if (inRect(mouseX, mouseY, contentX, settingRowY(i), contentW, 26)) {
                settingCursor = i;
                OjbsHelper.setSetting(i, !OjbsHelper.getSetting(i));
                focusArea = 1;
                return;
            }
        }
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            if (inRect(mouseX, mouseY, railX + PAD, settingRailRowY(i), railW - PAD * 2, 14)) {
                settingCursor = i;
                focusArea = 1;
                return;
            }
        }
    }

    private void mouseEmotes(int mouseX, int mouseY) {
        focusArea = 1;
        for (int slot = 0; slot < emoteCellIndex.length; slot++) {
            int index = emoteCellIndex[slot];
            if (index < 0) {
                continue;
            }
            if (inRect(mouseX, mouseY, emoteCellX[slot], emoteCellY[slot], emoteCellW, emoteCellH)) {
                emoteSelected = index;
                return;
            }
        }
        if (inRect(mouseX, mouseY, emotePlayX, emotePlayY, emotePlayW, emotePlayH)) {
            playSelectedEmote();
            return;
        }
        if (inRect(mouseX, mouseY, emotePrevX, emotePrevY, emotePrevW, emotePrevH)) {
            emotePageStep(-1);
            return;
        }
        if (inRect(mouseX, mouseY, emoteNextX, emoteNextY, emoteNextW, emoteNextH)) {
            emotePageStep(1);
        }
    }

    @Override
    protected void b(int mouseX, int mouseY, int mouseButton) {
        try {
            draggingSlider = false;
            dragOption = -1;
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("mouse", t);
        }
    }

    @Override
    protected void a(int mouseX, int mouseY, int mouseButton, long timeSinceLastClick) {
        try {
            if (!draggingSlider || dragOption < 0 || dragOption >= optCount) {
                return;
            }
            layout();
            syncOptions();
            layoutOptions();
            updateSlider(dragOption, mouseX);
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("mouse", t);
        }
    }

    @Override
    public void k() {
        try {
            super.k();
            int wheel = Mouse.getEventDWheel();
            if (wheel == 0 || this.j == null) {
                return;
            }
            layout();
            syncMods();
            ensureView();
            syncOptions();
            syncEmotes();
            layoutRail();
            layoutLists();
            layoutOptions();
            layoutEmotes();

            int mouseX = Mouse.getEventX() * this.l / Math.max(1, this.j.d);
            int mouseY = this.m - Mouse.getEventY() * this.m / Math.max(1, this.j.e) - 1;
            int step = wheel > 0 ? -3 : 3;
            if (selectedTab == TAB_MODS || selectedTab == TAB_HUD) {
                if (inRect(mouseX, mouseY, railX, listTop, railW, listBottom - listTop)) {
                    listScroll = clampInt(listScroll + step, 0,
                            Math.max(0, visibleCount - listVisibleRows));
                } else if (inRect(mouseX, mouseY, contentX, optionTop, contentW,
                        optionBottom - optionTop)) {
                    optScroll = clampInt(optScroll + step, 0,
                            Math.max(0, optCount - optVisibleRows));
                } else if (focusArea == AREA_LIST) {
                    listScroll = clampInt(listScroll + step, 0,
                            Math.max(0, visibleCount - listVisibleRows));
                } else if (focusArea == AREA_DETAIL) {
                    optScroll = clampInt(optScroll + step, 0,
                            Math.max(0, optCount - optVisibleRows));
                }
            }
            if (selectedTab == TAB_EMOTES && !wheelActive && emoteGridTop >= 0
                    && inRect(mouseX, mouseY, contentX, emoteGridTop, contentW,
                            Math.max(0, emoteGridBottom - emoteGridTop))) {
                emoteFirstRow = clampInt(emoteFirstRow + (wheel > 0 ? -1 : 1), 0,
                        emoteMaxFirstRow());
            }
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("mouse", t);
        }
    }

    // ======================================================================================
    // Helpers
    // ======================================================================================

    private String fit(String text, int maxWidth) {
        if (this.q == null || text == null) {
            return "";
        }
        if (maxWidth <= 0) {
            return "";
        }
        if (this.q.a(text) <= maxWidth) {
            return text;
        }
        String ellipsis = "...";
        int ellipsisW = this.q.a(ellipsis);
        if (ellipsisW >= maxWidth) {
            return ellipsis;
        }
        int lo = 0;
        int hi = text.length();
        while (lo < hi) {
            int mid = (lo + hi + 1) >>> 1;
            if (this.q.a(text.substring(0, mid)) + ellipsisW <= maxWidth) {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        return text.substring(0, lo) + ellipsis;
    }

    private int valueToTrack(int index, int trackW) {
        double min = parseDouble(optMin[index], 0.0);
        double max = parseDouble(optMax[index], 1.0);
        if (max <= min) {
            return 0;
        }
        double value = parseDouble(optValue[index], min);
        double fraction = (value - min) / (max - min);
        if (fraction < 0.0) {
            fraction = 0.0;
        } else if (fraction > 1.0) {
            fraction = 1.0;
        }
        return (int) Math.round(fraction * trackW);
    }

    private String formatOptionValue(int index) {
        if (optType[index] == TYPE_INT) {
            return String.valueOf((long) parseDouble(optValue[index], 0.0));
        }
        if (optType[index] == TYPE_FLOAT) {
            return formatFloat(parseDouble(optValue[index], 0.0));
        }
        return optValue[index];
    }

    private static String formatFloat(double value) {
        long scaled = Math.round(value * 100.0);
        long whole = scaled / 100;
        long fraction = Math.abs(scaled % 100);
        String sign = (value < 0.0 && whole == 0) ? "-" : "";
        if (fraction == 0) {
            return sign + whole;
        }
        if (fraction % 10 == 0) {
            return sign + whole + "." + (fraction / 10);
        }
        return sign + whole + "." + (fraction < 10 ? "0" + fraction : String.valueOf(fraction));
    }

    private static String keyName(int key) {
        return key >= 0 && key < KEY_NAMES.length ? KEY_NAMES[key] : "KEY" + key;
    }

    private static String field(String[] fields, int index, String fallback) {
        if (fields == null || index < 0 || index >= fields.length) {
            return fallback;
        }
        String value = fields[index];
        return value == null || value.length() == 0 ? fallback : value;
    }

    private static int parseInt(String value, int fallback) {
        try {
            return Integer.parseInt(value.trim());
        } catch (Exception ignored) {
            return fallback;
        }
    }

    private static double parseDouble(String value, double fallback) {
        try {
            double parsed = Double.parseDouble(value.trim());
            return Double.isNaN(parsed) || Double.isInfinite(parsed) ? fallback : parsed;
        } catch (Exception ignored) {
            return fallback;
        }
    }

    private static boolean inRect(int x, int y, int rx, int ry, int rw, int rh) {
        return rw > 0 && rh > 0 && x >= rx && x < rx + rw && y >= ry && y < ry + rh;
    }

    private static int clampInt(int value, int min, int max) {
        if (max < min) {
            return min;
        }
        if (value < min) {
            return min;
        }
        if (value > max) {
            return max;
        }
        return value;
    }

    private void onError(String where, Throwable t) {
        consecutiveErrors++;
        totalErrors++;
        if (!errorLogged) {
            errorLogged = true;
            System.err.println("[ojbs] OjbsScreen." + where + " failed: " + t);
        }
        if (consecutiveErrors >= MAX_ERRORS) {
            failed = true;
        }
    }
}
