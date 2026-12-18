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
    private static final String[] TABS = {"HUD", "Mods", "Cosmetics", "Apollo", "Settings"};
    private static final int TAB_HUD = 0;
    private static final int TAB_MODS = 1;
    private static final int TAB_COSMETICS = 2;
    private static final int TAB_APOLLO = 3;
    private static final int TAB_SETTINGS = 4;

    // ---- colours (ARGB) ------------------------------------------------------------------
    private static final int ACCENT = 0xFF4E96FF;
    private static final int TEXT = 0xFFE8EAED;
    private static final int TEXT_DIM = 0xFF9AA3B2;
    private static final int TEXT_DISABLED = 0xFF606870;
    private static final int BACKDROP = 0xC0101010;
    private static final int PANEL_BG = 0xF012141A;
    private static final int PANEL_BORDER = 0xFF262C38;
    private static final int TAB_BG = 0xFF1A1E27;
    private static final int TAB_BG_SELECTED = 0xFF263041;
    private static final int FIELD_BG = 0xFF0D0F14;
    private static final int ROW_HOVER = 0x14FFFFFF;
    private static final int ROW_SELECTED = 0x224E96FF;
    private static final int TRACK_OFF = 0xFF3A3F4A;
    private static final int CHIP_BG = 0xFF1A1E27;
    private static final int CHIP_BG_ON = 0xFF263041;
    private static final int WARN = 0xFFFF5A5A;
    private static final int OK = 0xFF54C08A;
    private static final int WHITE = 0xFFFFFFFF;
    private static final int KNOB_COLOR = 0xFFF5F7FA;

    private static final int[] BADGE_COLORS = {
        0xFF4E96FF, 0xFF54C08A, 0xFFE0A458, 0xFFCF6BDD,
        0xFF66C7D9, 0xFFE86A6A, 0xFF9AA3B2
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

    // ---- LWJGL key codes as literals ------------------------------------------------------
    // Literals keep the class usable against harness stubs that only define a few KEY_*
    // fields; the values are the stable LWJGL 2 codes.
    private static final int KEY_ESCAPE = 1;
    private static final int KEY_BACK = 14;
    private static final int KEY_TAB = 15;
    private static final int KEY_ENTER = 28;
    private static final int KEY_SPACE = 57;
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
        hoverTest(mouseX, mouseY);

        avp.a(0, 0, this.l, this.m, BACKDROP);
        drawPanel();
        drawHeader();
        drawBody();
        drawFooter();
        drawFocusRing();
    }

    private void drawPanel() {
        avp.a(panelX, panelY, panelX + panelW, panelY + panelH, PANEL_BG);
        avp.a(panelX, panelY, panelX + panelW, panelY + 1, ACCENT);
        avp.a(panelX, panelY + panelH - 1, panelX + panelW, panelY + panelH, PANEL_BORDER);
        avp.a(panelX, panelY, panelX + 1, panelY + panelH, PANEL_BORDER);
        avp.a(panelX + panelW - 1, panelY, panelX + panelW, panelY + panelH, PANEL_BORDER);
        avp.a(panelX, panelY + headerH, panelX + panelW, panelY + headerH + 1, PANEL_BORDER);
        avp.a(panelX, footerY, panelX + panelW, footerY + 1, PANEL_BORDER);
    }

    private void drawHeader() {
        int fh = this.q.a;
        int ty = panelY + (headerH - fh) / 2;
        this.q.a("ojbs", panelX + 10, ty, ACCENT);
        int profileX = panelX + 10 + this.q.a("ojbs") + 5;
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
        avp.a(closeX, closeY, closeX + closeW, closeY + closeH,
                hoverClose ? TAB_BG_SELECTED : TAB_BG);
        String close = "x";
        this.q.a(close, closeX + (closeW - this.q.a(close)) / 2, closeY + 2, hoverClose ? TEXT : TEXT_DIM);
        drawTabs();
    }

    private void drawTabs() {
        int fh = this.q.a;
        for (int i = 0; i < TABS.length; i++) {
            if (tabW[i] < 6) {
                continue;
            }
            boolean selected = i == selectedTab;
            avp.a(tabX[i], tabY, tabX[i] + tabW[i], tabY + tabH, selected ? TAB_BG_SELECTED : TAB_BG);
            if (selected) {
                avp.a(tabX[i], tabY + tabH - 1, tabX[i] + tabW[i], tabY + tabH, ACCENT);
            } else if (i == hoverTab) {
                avp.a(tabX[i], tabY + tabH - 1, tabX[i] + tabW[i], tabY + tabH, PANEL_BORDER);
            }
            String label = fit(TABS[i], tabW[i] - 6);
            this.q.a(label, tabX[i] + (tabW[i] - this.q.a(label)) / 2,
                    tabY + (tabH - fh) / 2 + 1, selected ? WHITE : TEXT_DIM);
        }
    }

    private void drawBody() {
        avp.a(railX, railY, railX + railW, railY + railH, 0x30000000);
        avp.a(railX + railW, railY, railX + railW + 1, railY + railH, PANEL_BORDER);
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
        avp.a(x, y, x + w, y + 1, ACCENT);
        avp.a(x, y + h - 1, x + w, y + h, ACCENT);
        avp.a(x, y, x + 1, y + h, ACCENT);
        avp.a(x + w - 1, y, x + w, y + h, ACCENT);
    }

    // ======================================================================================
    // Rail: search, chips, sort, mod rows
    // ======================================================================================

    private void drawRailMods() {
        int fh = this.q.a;
        boolean searchFocus = focusArea == AREA_SEARCH;
        if (searchY + searchH <= railY + railH) {
            avp.a(searchX, searchY, searchX + searchW, searchY + searchH, FIELD_BG);
            avp.a(searchX, searchY, searchX + searchW, searchY + 1, searchFocus ? ACCENT : PANEL_BORDER);
            avp.a(searchX, searchY + searchH - 1, searchX + searchW, searchY + searchH,
                    searchFocus ? ACCENT : PANEL_BORDER);
            String shown;
            if (searchQuery.length() == 0) {
                shown = "Search...";
            } else {
                shown = searchQuery + ((tick / 10) % 2 == 0 ? "_" : "");
            }
            this.q.a(fit(shown, searchW - 8), searchX + 4, searchY + (searchH - fh) / 2 + 1,
                    searchQuery.length() == 0 ? TEXT_DISABLED : TEXT);
        }

        drawChips();

        if (sortY + sortH <= railY + railH) {
            String sort = "sort: " + SORT_LABELS[sortMode];
            this.q.a(fit(sort, sortW), sortX, sortY, TEXT_DIM);
        }

        drawModRows();
    }

    private void drawChips() {
        for (int i = 0; i < CHIP_COUNT; i++) {
            if (chipY[i] + CHIP_H > railY + railH - PAD) {
                continue;
            }
            boolean on = isChipOn(i);
            avp.a(chipX[i], chipY[i], chipX[i] + chipW[i], chipY[i] + CHIP_H, on ? CHIP_BG_ON : CHIP_BG);
            if (on) {
                avp.a(chipX[i], chipY[i] + CHIP_H - 1, chipX[i] + chipW[i], chipY[i] + CHIP_H, ACCENT);
            } else if (i == hoverChip) {
                avp.a(chipX[i], chipY[i], chipX[i] + chipW[i], chipY[i] + 1, PANEL_BORDER);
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
            this.q.a(fit(empty, rowW), rowX, listTop + 2, TEXT_DISABLED);
            return;
        }
        for (int r = 0; r < listVisibleRows; r++) {
            int vi = listScroll + r;
            if (vi >= visibleCount) {
                break;
            }
            drawModRow(visible[vi], rowY[visible[vi]]);
        }
        drawScrollbar(railX + railW - 3, listTop, 3, listBottom - listTop,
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
        if (hover) {
            avp.a(rowX, y, rowX + rowW, y + h, ROW_HOVER);
        }
        if (selected) {
            avp.a(rowX, y, rowX + rowW, y + h, ROW_SELECTED);
            avp.a(rowX, y, rowX + 2, y + h, ACCENT);
        }
        int textY = y + (h - fh) / 2 + 1;

        int nameX = rowX + 4;
        if (OjbsHelper.settingShowBadges) {
            int by = y + (h - 8) / 2;
            avp.a(rowX + 3, by, rowX + 11, by + 8, badgeColor(modIds[index]));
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
                avp.a(right - kw, ky, right, ky + 9, TAB_BG);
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

    private void drawScrollbar(int x, int y, int w, int h, int content, int view, int offset) {
        if (content <= view || h <= 0 || view <= 0) {
            return;
        }
        avp.a(x, y, x + w, y + h, 0x40000000);
        int thumbH = Math.max(8, h * view / content);
        int max = content - view;
        int thumbY = max <= 0 ? y : y + (h - thumbH) * offset / max;
        avp.a(x, thumbY, x + w, thumbY + thumbH, TEXT_DISABLED);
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
        avp.a(x, y, x + w, y + 20, TAB_BG);
        backX = x + 2;
        backY = y + 6;
        backW = 8;
        backH = 8;
        this.q.a("<", backX, backY, TEXT_DIM);
        int nameX = x + 14;
        if (OjbsHelper.settingShowBadges) {
            avp.a(nameX, y + 5, nameX + 10, y + 15, badgeColor(modIds[selectedMod]));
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
            avp.a(keybindX, keybindY, keybindX + keybindW, keybindY + keybindH, FIELD_BG);
            int border = capturingKey ? ACCENT : (conflictName.length() > 0 ? WARN : PANEL_BORDER);
            avp.a(keybindX, keybindY, keybindX + keybindW, keybindY + 1, border);
            avp.a(keybindX, keybindY + keybindH - 1, keybindX + keybindW, keybindY + keybindH, border);
            avp.a(keybindX, keybindY, keybindX + 1, keybindY + keybindH, border);
            avp.a(keybindX + keybindW - 1, keybindY, keybindX + keybindW, keybindY + keybindH, border);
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
                avp.a(x, y, x + w, y + OPTION_ROW_H - 1, focused ? ROW_SELECTED : ROW_HOVER);
            }
            int labelW = Math.min(160, w * 55 / 100);
            this.q.a(fit(optLabel[i], labelW), x + 6, y + (OPTION_ROW_H - fh) / 2, TEXT);
            int midY = y + (OPTION_ROW_H - fh) / 2;
            if (optType[i] == TYPE_BOOLEAN) {
                boolean on = "true".equals(optValue[i]);
                String state = on ? "ON" : "OFF";
                this.q.a(state, optWidgetX[i] - 4 - this.q.a(state), midY, TEXT_DIM);
                drawToggle(optWidgetX[i], y + (OPTION_ROW_H - TOGGLE_H) / 2, on);
            } else if (optType[i] == TYPE_ENUM) {
                avp.a(optWidgetX[i], y + 6, optWidgetX[i] + optWidgetW[i], y + OPTION_ROW_H - 6, CHIP_BG);
                avp.a(optWidgetX[i], y + OPTION_ROW_H - 7, optWidgetX[i] + optWidgetW[i],
                        y + OPTION_ROW_H - 6, ACCENT);
                this.q.a(fit(optValue[i], optWidgetW[i] - 6), optWidgetX[i] + 3, midY, TEXT);
            } else {
                int ty = y + OPTION_ROW_H / 2;
                avp.a(optWidgetX[i], ty, optWidgetX[i] + optTrackW[i], ty + 2, TRACK_OFF);
                int knob = optWidgetX[i] + valueToTrack(i, optTrackW[i]);
                avp.a(knob - 2, ty - 3, knob + 2, ty + 5, ACCENT);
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
        avp.a(railX + PAD, y, railX + railW - PAD, y + 14, TAB_BG_SELECTED);
        avp.a(railX + PAD, y, railX + PAD + 2, y + 14, ACCENT);
        this.q.a("Appearance", railX + PAD + 5, y + 3, TEXT);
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
                avp.a(railX + PAD, ry, railX + railW - PAD, ry + 14, TAB_BG_SELECTED);
                avp.a(railX + PAD, ry, railX + PAD + 2, ry + 14, ACCENT);
            }
            this.q.a(fit(labels[i], railW - PAD * 2 - 20), railX + PAD + 5, ry + 3,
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
        this.q.a(fit(OjbsHelper.getApolloDebugLine(), w), x, y, ACCENT);
        y += fh + 4;
        avp.a(x, y, x + w, y + 1, PANEL_BORDER);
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
                avp.a(railX + PAD, ry, railX + railW - PAD, ry + 14, TAB_BG_SELECTED);
                avp.a(railX + PAD, ry, railX + PAD + 2, ry + 14, ACCENT);
            }
            this.q.a(fit(OjbsHelper.getSettingLabel(i), railW - PAD * 2 - 6), railX + PAD + 5,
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
        this.q.a("Menu", x, y, ACCENT);
        avp.a(x, y + this.q.a + 4, x + w, y + this.q.a + 5, PANEL_BORDER);
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            int ry = settingRowY(i);
            if (i == hoverSetting) {
                avp.a(x, ry, x + w, ry + 26, ROW_HOVER);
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
    // Small widgets
    // ======================================================================================

    private void drawToggle(int x, int y, boolean on) {
        avp.a(x, y, x + TOGGLE_W, y + TOGGLE_H, on ? ACCENT : TRACK_OFF);
        int knobX = on ? x + TOGGLE_W - KNOB - 1 : x + 1;
        avp.a(knobX, y + 1, knobX + KNOB, y + 1 + KNOB, KNOB_COLOR);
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
            railW = clampInt(panelW * 3 / 10, Math.min(120, panelW / 2), 168);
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

        closeW = 12;
        closeH = 12;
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
            layoutRail();
            layoutLists();
            layoutOptions();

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
