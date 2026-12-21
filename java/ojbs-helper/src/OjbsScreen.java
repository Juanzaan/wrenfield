import org.lwjgl.input.Keyboard;
import org.lwjgl.input.Mouse;

import ojbs.ingame.Boot;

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
 * Layout follows Lunar's mod menu (research/52 section 3): a centred 492x303 panel (falling
 * back to the full screen below 320x180), a 32 px header with the moon glyph, the LUNAR
 * CLIENT wordmark and Lunar's root tab strip (outlined 11 px boxes for MODS / SETTINGS /
 * WAYPOINTS, every other page under the overflow box) plus a 16x16 close at (w-28, 8), a
 * 105 px profile rail on the left of the Lunar root pages (full-width neutral rows, three
 * stacked footer buttons), and the content region at (x+110, y+42, w-115, h-48). The mods
 * page is a 3-column 115x120 card grid (115x22 compact) with one row of five colour-coded
 * chips, layout/sort icons and a right-aligned search field, opening into a detail pane
 * with a 25 px header, 2-column half options and a 15 px indent. Settings is
 * Lunar's three-chip shell (GENERAL / PERFORMANCE / CONTROLS, research/87): a nested card with
 * a 32 px header, 16 px tabs at y+8 with 8 px gaps, a close at (w-24, 8), two-column option
 * rows fed from the pushed option table (general.json / performance.json / controls.json
 * equivalents), and the keybind editor with capture, modifier-aware display, clash badges and
 * per-row reset. Waypoints is a placeholder page with a real path into the matching mod's
 * options; the Waypoints page (research/68) is a full manager: group rail, waypoint list
 * with colour swatch and coords, detail editor and .lcwaypoint transfer pane; Staff is the staff page (research/102): XRAY/BHOP/NAMETAGS cards with
 * unlocked/enabled/armed chips, rank and equipped badge, nametag/tab display toggles and the
 * badge grid, all fed by optional helper getters and written through the edit ring. HUD, cosmetics, emotes and Apollo keep their rail+content layout and the
 * 18 px footer with key hints. Every metric is an integer in GUI-scaled units.
 *
 * Editor parity (research/52 section 3-4, research/58 section 3, research/12):
 * colour options open the full 338 px HSV picker inline (112 px chroma panel with the
 * chroma/speed/type children, 114x60 SV square, hue/alpha columns, header hex, default +
 * recent + saved swatches); enum rows cycle with arrows or open a searchable popup with
 * checkmarked rows and a scrollbar; keybind capture builds a modifier chord and marks
 * clashes with red text plus a tooltip; sliders snap to their ends, round to a declared
 * step and draw notches; option rows are searchable with the per-mod query; the HUD tab
 * has a layout editor using Lunar's 10 anchors (5 px centre / 2 px edge, element and
 * screen snapping), Ctrl multi-select, grouped undo/redo (50 steps), RMB
 * reset-to-closest-anchor, per-element reset/hide, a 5x5 scale handle, a numeric inspector,
 * eight local profiles and an edit-ring import/export.
 * Every widget is plain avp quads: no textures, no GL state, no new
 * classes.
 *
 * Visual language mirrors Lunar Client's mod menu (rounded glass panel, header strip of
 * outlined tab boxes, ~105 px sidebar, glyph/status card rows with an always-visible OPTIONS
 * strip) built only from avp quads and avn text; the palette is sampled from Lunar's GUI
 * textures and documented in the colour block. Text stays on the Minecraft pixel font:
 * Lunar's geometric sans is a TTF and this helper has no runtime font loader (no new
 * classes allowed by the Boot contract), so tracking + uppercase carry the weight instead.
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
    // Lunar's root order is mods, settings, waypoints and staff (only while a staff mod is
    // enabled); HUD, cosmetics, emotes and Apollo are this client's own pages, and Web UI
    // controls the hosted Lunar HTML UI (research/131-134) with ROUTES / SHARE / SKINS
    // sub-pages (research/147: LCPS codes, share hash, import, saved-skin favourite ring).
    private static final String[] TABS = {
        "HUD", "Mods", "Cosmetics", "Emotes", "Apollo", "Settings", "Waypoints", "Staff",
        "Web UI"
    };
    private static final int TAB_HUD = 0;
    private static final int TAB_MODS = 1;
    private static final int TAB_COSMETICS = 2;
    private static final int TAB_EMOTES = 3;
    private static final int TAB_APOLLO = 4;
    private static final int TAB_SETTINGS = 5;
    private static final int TAB_WAYPOINTS = 6;
    private static final int TAB_STAFF = 7;
    private static final int TAB_WEBUI = 8;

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
    private static final int SHADOW = 0x30000000;
    // 128 gallery 02-mod-menu.png: the world and HUD stay at full brightness around the
    // panel - Lunar does not dim the backdrop for the root menu.
    private static final int BACKDROP = 0x40101014;
    // Panel glass: Lunar's 0x601E1E1E / 0x401E1E1E doubled so it still reads on a 1.8.9
    // frame with no menu-blur shader, and the 1 px light hairline measured on the panel edge
    // in 02-mod-menu.png (125 section 1).
    private static final int PANEL_BG = 0x901E1E1E;
    private static final int PANEL_HEADER = 0xE8333538;
    private static final int PANEL_BORDER = 0x40FFFFFF;
    private static final int PANEL_EDGE = 0x20FFFFFF;
    private static final int PANEL_DIVIDER = 0xFF2A2828;
    // Lunar shell palette, exact ARGB from ModMenuWidget (research/87 section 5.3):
    // 0x601E1E1E outer, 0x401E1E1E inner, 0xB21A1818 border, 0x36000000 header. The root panel
    // keeps the lifted values above so it reads on a 1.8.9 frame without the menu-blur shader;
    // the nested settings shell and the keybind chips use these exact values.
    private static final int LUNAR_SHELL_OUTER = 0x601E1E1E;
    private static final int LUNAR_SHELL_INNER = 0x401E1E1E;
    private static final int LUNAR_SHELL_BORDER = 0xB21A1818;
    private static final int LUNAR_SHELL_HEADER = 0x36000000;
    private static final int LUNAR_HAIRLINE = 0x20FFFFFF;
    private static final int LUNAR_OPTION_LABEL = 0xFFC1C0BE;
    private static final int LUNAR_KEY_TEXT = 0xFFBEC3BD;
    private static final int LUNAR_KEY_CLASH = 0xFFD94242;
    private static final int LUNAR_TOOLTIP_FILL = 0x90000000;
    private static final int ACCENT = 0xFF4F94FC;
    private static final int ACCENT_LIGHT = 0xFF8FBCFF;
    private static final int ACCENT_DARK = 0xFF2E5FA8;
    private static final int TEXT = 0xFFE8EAED;
    private static final int TEXT_DIM = 0xFFA8A8A8;
    private static final int TEXT_DISABLED = 0xFF606060;
    private static final int WHITE = 0xFFFFFFFF;
    private static final int ROW_BG = 0x14FFFFFF;
    private static final int ROW_HOVER = 0x1FFFFFFF;
    private static final int ROW_SELECTED = 0x2E4F94FC;
    private static final int FIELD_BG = 0x99000000;
    // Search field, measured in 128 gallery 02-toolbar.png: lighter fill and a 1 px
    // #4A4C50 border (125 section 4).
    private static final int SEARCH_FILL = 0xB033353A;
    private static final int SEARCH_BORDER = 0xFF4A4C50;
    private static final int TAB_BG = 0x0FFFFFFF;
    private static final int TAB_BG_SELECTED = 0x26FFFFFF;
    // Category chips: exact Lunar fills (research/52 section 3.3).
    private static final int CHIP_BG = 0x20A2A2A2;
    private static final int CHIP_BG_ON = 0x60A2A2A2;
    private static final int TRACK_OFF = 0xFF3A3F4A;
    private static final int TRACK_ON = 0xFF5788D2;
    private static final int KNOB_COLOR = 0xFFF5F7FA;
    private static final int WARN = 0xFFE86A6A;
    private static final int OK = 0xFF3DDC84;
    // Option widget palette, exact ARGB from the Lunar option widgets (research/108 2.1).
    private static final int OPTION_LABEL = 0xFFC1C0BE;
    private static final int OPTION_VALUE_DIM = 0xAFC1C0BE;
    private static final int SWITCH_ON = 0xAF29D67A;
    private static final int SWITCH_OFF = 0xAFDE2152;
    private static final int SWITCH_INNER = 0x35FFFFFF;
    private static final int SWITCH_TRACK_HOVER = 0x40E2E2E2;
    private static final int SWITCH_TRACK_IDLE = 0x20E2E2E2;
    private static final int TRI_MIDDLE = 0xAF8E8E8E;
    private static final int SLIDER_TRACK = 0xFF1A1B1B;
    private static final int SLIDER_HANDLE = 0xFF4F94FC;
    private static final int SLIDER_NOTCH_RGB = 0x00383840;
    private static final int SCROLL_TRACK = 0x203D3D3D;
    // 128 gallery 02-mod-menu.png: the thin thumb is clearly visible against the panel.
    private static final int SCROLL_THUMB = 0x44E2E2E2;
    private static final int SCROLL_THUMB_HOVER = 0x70E2E2E2;
    private static final int KEYBIND_CHIP_FILL = 0x40252525;
    private static final int KEYBIND_CHIP_BORDER = 0x20FFFFFF;
    private static final int KEYBIND_CHIP_BORDER_ON = 0x45FFFFFF;
    private static final int FIELD_TEXT = 0x90FFFFFF;
    private static final int FIELD_PLACEHOLDER = 0x30FFFFFF;
    private static final int FIELD_SELECTION = 0xFF0000FF;
    private static final int LIST_ROW_FILL = 0xCF1F1F1F;
    private static final int LIST_ROW_BORDER = 0xCF1D1D1D;
    private static final int LIST_ROW_HOVER = 0x10FFFFFF;
    private static final int LIST_ROW_SELECTED = 0x18FFFFFF;
    private static final int OPTION_TOOLTIP_FILL = 0xB4000000;
    private static final int CARD_FILL_TOP = 0x20575757;
    private static final int CARD_FILL_BOTTOM = 0x50676767;
    private static final int CARD_OVERLAY = 0x20E2E2E2;
    private static final int CARD_HOVER = 0x28FFFFFF;
    private static final int CARD_SELECTED = 0x3E4F94FC;
    // 125 P1/P2 pass: Lunar's chip fills (ALL = accent, NEW = green, categories = steel blue),
    // the card status bar green/crimson, and the card's 1 px light border over glass.
    private static final int CHIP_ALL = 0xFF4F94FC;
    private static final int CHIP_NEW = 0xFF476A22;
    private static final int[] CHIP_CATEGORY = {0xFF445A7D, 0xFF4F678D, 0xFF4B648B};
    private static final int STATUS_ENABLED = 0xFF30A86A;
    private static final int STATUS_DISABLED = 0xFFB53455;
    private static final int CARD_BORDER = 0x38FFFFFF;
    private static final int CARD_OPTIONS_FILL = 0x24FFFFFF;
    private static final int RAIL_BUTTON_ACCENT = 0xFF5788D2;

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
    private static final int OPTION_ROW_H = 14;
    private static final int CHIP_H = 14;
    private static final int SEARCH_H = 14;
    /** Lunar's tab boxes are 22 px tall = 11 GUI units (research/125 section 2). */
    private static final int TAB_H = 11;
    private static final int TOGGLE_W = 12;
    private static final int TOGGLE_H = 6;
    private static final int KNOB = 4;
    // Lunar option toggle (HoverInfoOptionWidget): 30x10 track, 20x10 knob, 100 ms slide.
    private static final int OPT_TOGGLE_W = 30;
    private static final int OPT_TOGGLE_H = 10;
    private static final int OPT_TOGGLE_KNOB = 20;
    private static final int TOGGLE_ANIM_MS = 100;
    /** Expandable header chevron: 8x8, 0..90 degrees over 200 ms. */
    private static final int CHEVRON_ANIM_MS = 200;
    /** Expanded children sit 7 px below the child list (ExpandableListOptionWidget). */
    private static final int EXPAND_CHILD_PAD = 7;
    private static final int MAX_SEARCH = 32;
    private static final int MAX_ERRORS = 5;
    private static final int MAX_QUERY_WORDS = 8;
    private static final int APOLLO_SECTIONS = 8;

    // ---- Lunar root geometry (research/52 section 3.2) -----------------------------------
    /** Reference panel; the screen falls back to the full screen below 320x180. */
    private static final int PANEL_W_REF = 492;
    private static final int PANEL_H_REF = 303;
    /** Tab strip: 11 high, width font(text)+16, centred.
     *  Tab box gap; 128 gallery 02-header.png measures ~12 GUI units between boxes. */
    private static final int TAB_GAP = 12;
    /** Chip gap; 02-toolbar.png measures ~4.5 GUI units between chips. */
    private static final int CHIP_GAP = 5;
    private static final int TAB_PAD_X = 16;
    /** Close button 16x16, right edge ~12 GUI units inside the panel, top 8. */
    private static final int CLOSE_SIZE = 16;
    /** Measured in 02-close.png: the box's right edge sits ~12 GUI units inside the panel. */
    private static final int CLOSE_RIGHT = 28;
    private static final int CLOSE_TOP = 8;
    /** Content region passed to the active tab: (x+110, y+42.5, w-115, h-48). */
    private static final int CONTENT_X_OFF = 110;
    private static final int CONTENT_Y_OFF = 42;
    private static final int CONTENT_W_OFF = 115;
    private static final int CONTENT_H_OFF = 48;
    /** Profile rail: list panel (0, y+42, 105, h-70), radius 8. */
    private static final int PROFILE_TOP = 42;
    private static final int PROFILE_LIST_H_OFF = 70;
    private static final int PROFILE_ROW_START = 43;
    private static final int PROFILE_PITCH = 16;
    private static final int PROFILE_ROW_H = 14;
    private static final int PROFILE_MAX = 8;
    private static final int PROFILE_BTN_H = 12;
    /** Pencil icon sits at x+95 with a hit box out to x+104 (both click and hover). */
    private static final int PROFILE_PENCIL_X = 95;
    /** Mods tab cards (research/52 section 3.3): 115x112, 115x22 compact, 8 px gaps. */
    private static final int CARD_COLS = 3;
    private static final int CARD_W = 115;
    /** Lunar's card is 240 px = 120 GUI units tall (research/125 section 5). */
    private static final int CARD_H = 120;
    private static final int CARD_H_COMPACT = 22;
    private static final int CARD_GAP = 8;
    /** Detail pane (research/52 section 3.4): 25 px header, 15 px indent, 2-column halves. */
    private static final int DETAIL_HEADER_H = 25;
    private static final int DETAIL_INDENT = 15;
    private static final int DETAIL_ICON = 14;
    private static final int OPT_SEARCH_W = 100;
    private static final int OPT_SEARCH_H = 14;
    /** Toast lifetime in ticks (20 per second from the update pass). */
    private static final int TOAST_TICKS = 60;

    // ---- colour picker (research/108 section 5) ------------------------------------------
    /** Collapsed header 14, expanded 80; SV square 114x60; hue and alpha columns 9 wide. */
    private static final int PICKER_COLLAPSED_H = 14;
    private static final int PICKER_EXPANDED_H = 80;
    private static final int PICKER_SV_W = 114;
    private static final int PICKER_SV_H = 60;
    private static final int PICKER_COL_W = 9;
    /** Left chroma panel width (x..x+112). */
    private static final int PICKER_PANEL_W = 112;
    /** Full grid width: 2 saved swatch columns end at x+336, so the row is at least 338. */
    private static final int PICKER_MIN_W = 338;
    /** Block size of the SV square. No dynamic texture path exists here, so the gradient
     *  is dithered in 3 px cells (38x20 quads) instead of per-pixel uploads. */
    private static final int PICKER_CELL = 3;
    private static final int PICKER_SWATCH = 8;
    private static final int PICKER_SWATCH_PITCH = 10;
    private static final int PICKER_DEFAULT_SWATCHES = 12;
    private static final int PICKER_RECENT_CAP = 6;
    private static final int PICKER_SAVED_CAP = 12;
    private static final int PICKER_MAX_HEX = 8;
    private static final int PICKER_HEX_W = 45;
    private static final int PICKER_HEX_H = 10;
    private static final int CHROMA_SPEED_MIN = 1;
    private static final int CHROMA_SPEED_MAX = 100;
    private static final int CHROMA_SPEED_DEFAULT = 40;
    private static final int CHROMA_WAVE = 0;
    private static final int CHROMA_SHIFT = 1;
    private static final String[] CHROMA_TYPE_LABELS = {"WAVE", "SHIFT"};
    /** Lunar's default swatch ints ({@code cumghsodvcumng}); the grid shows the first 12. */
    private static final int[] PICKER_DEFAULTS = {
        0xFFAA0000, 0xFF5555FF, 0xFF55AA00, 0xFFFFFF55, 0xFF00AAAA, 0xFF555555,
        0xFF5555AA, 0xFF55FF55, 0xFF00FFFF, 0xFF555500, 0xFFFFFF00, 0xFFAA5555,
        0xFFFFFFFF, 0xFFAAAAAA
    };

    // ---- slider behaviour (research/108 section 4.3) -------------------------------------
    /** Integer/precision notches cap at 20; the alpha fades 40 per tick. */
    private static final int SLIDER_NOTCH_MAX = 20;
    private static final int SLIDER_NOTCH_FADE = 40;
    private static final int SLIDER_NOTCH_SKIP = 50;
    /** Shift precision: 10^floor(log10(range) + 0.001) / 10. */
    private static final double SLIDER_STEP_DEFAULT = 0.01;

    // ---- HUD layout editor (research/52 section 4, research/58 section 3) ----------------
    /**
     * Lunar's ten anchors, in the helper enum order ({@code OjbsHelper.HUD_ANCHOR_*}).
     * The old table carried an 11th plain {@code bottomCenter}; Lunar has no such anchor and
     * the extra entry shifted every index after {@code bottomCenterLeft}.
     */
    private static final int ANCHOR_COUNT = 10;
    private static final String[] ANCHOR_IDS = {
        "topLeft", "topCenter", "topRight",
        "middleLeft", "middleCenter", "middleRight",
        "bottomLeft", "bottomCenterLeft", "bottomCenterRight", "bottomRight"
    };
    private static final String[] ANCHOR_LABELS = {
        "Top Left", "Top Center", "Top Right",
        "Middle Left", "Middle Center", "Middle Right",
        "Bottom Left", "Bottom Center L", "Bottom Center R", "Bottom Right"
    };
    /** Legacy id written by the old 11-anchor table; folded into the nearest Lunar anchor. */
    private static final String LEGACY_ANCHOR_BOTTOM_CENTER = "bottomCenter";
    // ---- HUD editor palette and motion (research/90 sections 4-5) ------------------------
    // The editor is its own surface: darker and more opaque than the in-game HUD glass, one
    // bright accent, semantic red/amber/green. The in-game HUD chrome stays Lunar's; only the
    // layout editor reads these tokens, and every alpha variant is derived from the same int
    // so a colour has exactly one literal in this file.
    private static final int ED_SURFACE = 0xEE0E0C10;
    private static final int ED_SURFACE_RAISED = 0xFF15171B;
    private static final int ED_BORDER = 0x33FFFFFF;
    private static final int ED_TEXT = 0xFFDCE1E9;
    private static final int ED_TEXT_DIM = 0xFF8E98A8;
    private static final int ED_ACCENT = 0xFF8942DA;
    private static final int ED_GUIDE = 0xFFD93CFF;
    private static final int ED_DANGER = 0xFFC42B2B;
    private static final int ED_WARNING = 0xFFEFBF04;
    private static final int ED_SUCCESS = 0xFF4DAC68;
    private static final int ED_ON_ACCENT = 0xFF11111B;
    /** Lunar's scale-handle aqua, kept exact and part of the same editor palette. */
    private static final int ED_SCALE = 0xFF7FFFD4;
    /** Grid lines at 7 % of the editor text tone (OneConfig's grid alpha). */
    private static final int ED_GRID = (ED_TEXT & 0x00FFFFFF) | 0x12000000;
    /** Motion tokens: 120 ms micro, 150 ms standard, cubic ease-out (research/90 5.1). */
    private static final int MOTION_FAST_MS = 120;
    private static final int MOTION_STD_MS = 150;
    /** Snap pool (OneConfig HudSnapping): screen padding, gap touch and float epsilon. */
    private static final int HUD_SNAP_PAD = 4;
    private static final int HUD_MERGE_TOUCH = 2;
    private static final float HUD_ALIGN_EPSILON = 0.01f;
    /** Measurement overlay (OneConfig HudMeasure): dash 3/3, 16 px badge, 5 pad, radius 3. */
    private static final int HUD_MEASURE_DASH = 3;
    private static final int HUD_MEASURE_GAP = 3;
    private static final int HUD_BADGE_H = 16;
    private static final int HUD_BADGE_PAD = 5;
    private static final int HUD_BADGE_RADIUS = 3;
    /** 3x3 anchor zones (LiquidBounce): 8 px idle dot, 14 px active, 120 ms grow. */
    private static final int HUD_ZONE_DOT = 8;
    private static final int HUD_ZONE_DOT_ACTIVE = 14;
    /** Scale-handle dead zone in pixels before the drag changes scale. */
    private static final float HUD_SCALE_DEAD = 0.5f;
    /** Editor action bar: primary row 14 high, profile strip 11, stacked on the canvas edge. */
    private static final int HUD_ACTION_H = 14;
    private static final int HUD_PROFILE_H = 11;
    private static final String[] HUD_ACTION_LABELS = {"RESET", "ADD", "DONE", "?"};
    /** Burst kinds: a nudge never folds into a scale step of the same selection. */
    private static final int HUD_STEP_NUDGE = 1;
    private static final int HUD_STEP_SCALE = 2;

    /** Lunar's HUD pad and the bottom-centre hotbar reach, in GUI pixels. */
    private static final int HUD_PAD = 2;
    private static final int HUD_BOTTOM_CENTER_REACH = 30;
    /** Lunar keeps 50 grouped undo steps; each gesture is one snapshot. */
    private static final int HUD_UNDO_CAP = 50;
    private static final int HUD_SELECT_CAP = 64;
    private static final int HUD_PROFILE_CAP = 8;
    private static final int HUD_DRAG_THRESHOLD = 3;
    private static final int HUD_SNAP_CENTER = 5;
    private static final int HUD_SNAP_EDGE = 2;
    private static final int HUD_HIT_PAD = 8;
    private static final int HUD_HANDLE = 8;
    /** Lunar's 5x5 aqua scale handle. */
    private static final int HUD_SCALE_HANDLE = 5;
    private static final float HUD_SCALE_MIN = 0.25f;
    private static final float HUD_SCALE_MAX = 5.0f;
    private static final float HUD_SCALE_STEP = 0.01f;
    /** Lunar's snap-guide colour, from the editor palette (the old editor used 0x80FF7799). */
    private static final int HUD_ANCHOR_GUIDE_COLOR = ED_GUIDE;
    private static final int HUD_BOX_H = 12;
    private static final int HUD_BOX_MIN_W = 24;
    private static final int HUD_GRID = 8;
    /** Repeated arrow nudges inside this window fold into one undo step. */
    private static final long HUD_NUDGE_BURST_MS = 700L;
    private static final int HUD_RMB_RESET_MS = 250;
    /**
     * The edit ring caps values at 64 chars, so a profile export travels in chunks. The ring
     * holds {@code OjbsHelper.MAX_MOD_EDITS} entries; two are kept for the count and other
     * pending edits, so the whole layout can travel instead of the first 832 chars.
     */
    private static final int HUD_EXPORT_CHUNKS = OjbsHelper.MAX_MOD_EDITS - 2;
    private static final int HUD_EXPORT_CHUNK = 52;
    /** Coarse arrow step; Shift is the fine 1 px step. */
    private static final int HUD_NUDGE = 5;
    private static final String[] HUD_PRESET_NAMES = {"Default", "Arena PvP", "Hypixel Skyblock", "UHC"};

    // ---- emotes --------------------------------------------------------------------------
    /** Maximum emote rows kept from a pushed table. */
    private static final int MAX_EMOTES = 32;
    /** Grid columns and the visible row count per page. */
    private static final int EMOTE_COLS = 5;
    private static final int EMOTE_ROWS = 4;
    /** Radial wheel sectors (matches Lunar's 8-slot emote wheel). */
    private static final int EMOTE_SECTORS = 8;
    private static final int EMOTE_CELL_MIN_H = 14;
    /**
     * Wheel design constants from research/78 section 5 (wheel.js): the reference wheel is
     * 480x480 with outer radius 240, hole radius 97, 8 segments of 45 degrees starting at
     * -112.5 degrees (0 degrees points right, positive turns clockwise on screen).
     */
    private static final int WHEEL_DESIGN_SIZE = 480;
    private static final int WHEEL_DESIGN_OUTER = 240;
    private static final int WHEEL_DESIGN_HOLE = 97;
    /** Number label radius (210), emote preview centre radius (75) of the reference. */
    private static final int WHEEL_LABEL_RADIUS = 210;
    private static final int WHEEL_PREVIEW_RADIUS = 75;
    private static final int WHEEL_SLOTS = 8;
    private static final int MAX_EMOTE_NAME = 48;
    private static final int MAX_EMOTE_ID = 32;

    // ---- cosmetics tab (research/78) -----------------------------------------------------
    // Data source: this tab parses the pushed appearance panel
    // (OjbsHelper.getCosmeticsPanel()) and folds in the optional getter rows when the
    // bridge exposes them (probed by reflection, same contract as the staff page). The
    // producer grammar
    // (crates/ojbs-agent/src/appearance_display.rs) is:
    //   #<id> <Name> [<category>] <kind> asset=ok|missing
    // Optional trailing key=value fields are accepted when a future producer adds them:
    //   owned=0|1 fav=0|1 equipped=0|1 new=0|1 animated=0|1 scalable=0|1
    //   colors=<a,b> tags=<x,y> acquired=<epoch-ms>
    // Outfits: "outfit <id> <name> [fav=0|1]". Every other line is a user header and only
    // reaches the Raw sub-tab.
    //
    // Optional helper getters, consumed when present (the bridge lives in OjbsHelper.java,
    // which this file does not own):
    //   OjbsHelper.getCosmeticCatalogue() -> String[] rows
    //       "id|name|category|kind|asset|animated|scalable|colors|tags"
    //   OjbsHelper.getCosmeticState()     -> String[] rows "id|owned|equipped|favorite|new"
    //   OjbsHelper.getOutfitTable()       -> String[] rows "id|name|favorite"
    // Equip / favourite / outfit actions have a live path: the edit ring
    // (OjbsHelper.addModEdit("cosmetics" or "outfits", <key>, <id>)). The preview pane draws
    // the agent-built 3D rows (Boot.setPreviewQuads -> OjbsWorld, projected here) and keeps
    // the 2D bust/pedestal stand-in as the fallback when no rows match the selection; it
    // carries Lunar's camera interaction (drag rotate, wheel zoom, 14 preset names) and
    // queues every change as "preview|request|<id>;<preset>;<yaw>;<pitch>;<zoom>" (the ring
    // folds '|' inside values, so the request fields are ';'-separated).
    private static final int COS_MAX_ITEMS = 256;
    private static final int COS_MAX_LINES = 1024;
    private static final int COS_MAX_CELLS = 64;
    private static final int COS_MAX_CATEGORIES = 32;
    private static final int COS_MAX_RAIL = COS_MAX_CATEGORIES * 2;
    private static final int COS_MAX_TAGS = 44;
    private static final int COS_MAX_COLOURS = 14;
    private static final int COS_MAX_OUTFITS = 32;
    private static final int COS_MAX_TOKENS = 8;
    /** Virtual list flush budget: Lunar pushes at most 8 items per animation frame. */
    private static final int COS_ITEMS_PER_FRAME = 8;
    private static final int COS_OVERSCAN_ROWS = 2;
    /** Lunar's Locker cell proportions (185x225, gap 10, 16 px scrollbar reserve). */
    private static final int COS_CELL_W = 185;
    private static final int COS_CELL_H = 225;
    private static final int COS_CELL_GAP = 10;
    private static final int COS_SCROLLBAR_RESERVE = 16;
    private static final int COS_MODE_OWNED = 0;
    private static final int COS_MODE_FILTER = 1;
    private static final int COS_MODE_SEARCH = 2;
    private static final String[] COS_MODE_LABELS = {"OWNED", "FILTER", "SEARCH"};
    private static final int COS_SUB_ITEMS = 0;
    private static final int COS_SUB_OUTFITS = 1;
    private static final int COS_SUB_WARDROBE = 2;
    private static final int COS_SUB_RAW = 3;
    private static final String[] COS_SUB_LABELS = {"Items", "Outfits", "Wardrobe", "Raw"};
    /**
     * Lunar's 14 {@code HologramCameraPresetLegacy} names (research/78 section 3.6), in the
     * enum order. The preview cycles these; the category only picks the starting one.
     */
    private static final String[] COS_CAMERA_PRESETS = {
        "FRONT", "BACK", "DEFAULT", "SUITS", "HAT", "CLOAK", "WING",
        "SHOES", "BELT", "NECK", "BUST", "DUMMY", "WRIST", "ITEM"
    };
    private static final int COS_PRESET_COUNT = COS_CAMERA_PRESETS.length;
    /** Drag sensitivity (degrees per GUI pixel) and the zoom range of the 2D preview. */
    private static final float COS_ROTATE_STEP = 1.15f;
    private static final float COS_ZOOM_MIN = 0.5f;
    private static final float COS_ZOOM_MAX = 2.5f;
    private static final float COS_ZOOM_STEP = 0.1f;
    private static final int COS_PITCH_LIMIT = 60;
    /**
     * Optional helper getters (the bridge lives in OjbsHelper.java, which this file does not
     * own). Same probe contract as the staff page: reflection, re-probed every
     * {@link #COS_PROBE_TICKS} ticks, absent methods leave the panel path in charge.
     */
    private static final int COS_GETTERS = 3;
    private static final int COS_GETTER_CATALOGUE = 0;
    private static final int COS_GETTER_STATE = 1;
    private static final int COS_GETTER_OUTFITS = 2;
    private static final String[] COS_GETTER_NAMES = {
        "getCosmeticCatalogue", "getCosmeticState", "getOutfitTable"
    };
    private static final int COS_PROBE_TICKS = 200;
    /** Wardrobe row height and the outfit-detail split. */
    private static final int COS_WARD_ROW_H = 16;
    private static final int COS_WARD_BTN_H = 13;
    private static final int COS_SORT_COUNT = 6;
    private static final String[] COS_SORT_LABELS = {
        "Equipped first", "New first", "A-Z", "Z-A", "Acquired (recent)", "Acquired (oldest)"
    };
    /** Lunar's 9 top-level cosmetic tabs (research/78 section 3.1). */
    private static final String[] COS_TOP_LEVEL = {
        "CLOAK", "HEADWEAR", "PET", "COMPANION", "BODYWEAR_UI", "AURAS", "SUITS", "ITEM",
        "DEV_COSMETICS"
    };
    private static final String[] COS_HEADWEAR_CHILDREN = {"hat", "bandana", "glasses", "mask"};
    private static final String[] COS_BODYWEAR_CHILDREN = {
        "backpack", "bodywear", "neckwear", "wings", "belts", "shoes", "wristwear", "shields"
    };
    private static final String[] COS_ITEM_CHILDREN = {
        "sword", "pickaxe", "axe", "shovel", "hoe", "hand"
    };

    // Corner radii, following Lunar's ModMenuWidget radii (research/52 section 3.7).
    private static final int RADIUS_PANEL = 4;
    private static final int RADIUS_CARD = 6;
    private static final int RADIUS_ROW = 5;
    private static final int RADIUS_CHIP = 4;
    private static final int RADIUS_RAIL = 8;

    // ---- LWJGL key codes as literals ------------------------------------------------------
    // Literals keep the class usable against harness stubs that only define a few KEY_*
    // fields; the values are the stable LWJGL 2 codes.
    private static final int KEY_ESCAPE = 1;
    private static final int KEY_BACK = 14;
    private static final int KEY_TAB = 15;
    private static final int KEY_ENTER = 28;
    private static final int KEY_MINUS = 12;
    private static final int KEY_EQUALS = 13;
    private static final int KEY_LBRACKET = 26;
    private static final int KEY_RBRACKET = 27;
    private static final int KEY_LCTRL = 29;
    private static final int KEY_SPACE = 57;
    private static final int KEY_A = 30;
    private static final int KEY_S = 31;
    private static final int KEY_D = 32;
    private static final int KEY_G = 34;
    private static final int KEY_H = 35;
    private static final int KEY_L = 38;
    private static final int KEY_R = 19;
    private static final int KEY_X = 45;
    private static final int KEY_C = 46;
    private static final int KEY_V = 47;
    private static final int KEY_Z = 44;
    private static final int KEY_Y = 21;
    private static final int KEY_LSHIFT = 42;
    private static final int KEY_RSHIFT = 54;
    private static final int KEY_LALT = 56;
    private static final int KEY_RALT = 184;
    private static final int KEY_RCTRL = 157;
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
    /** One chip per category in the pushed table plus "All"; the HUD rail uses the first 4. */
    private static final int CHIP_COUNT = 8;
    /** Lunar's mods chip row: ALL, NEW and three category chips, one row (125 section 4). */
    private static final int MOD_CHIP_COUNT = 5;
    /**
     * Settings page chips (research/87 section 2.3): Lunar's global settings rail is three
     * containers - GENERAL / PERFORMANCE / CONTROLS - not the 26-value SettingsPage enum,
     * which is the shared section taxonomy behind mods and per-mod pages.
     */
    private static final String[] SETTINGS_CATS = {"GENERAL", "PERFORMANCE", "CONTROLS", "CHAT"};
    /**
     * Option source ids per page. Lunar persists each page as its own file
     * ({@code general.json}, {@code performance.json}, {@code controls.json}); the agent
     * pushes the equivalent options under mod ids, so the screen matches an exact id first,
     * then {@code settings-<id>} / {@code <prefix>/<id>}, then the display name.
     * The CHAT page is the exception: it is this screen's own table over the helper's chat
     * getters/setters (research/65 section 1.7, research/95 section 5), never a pushed table.
     */
    private static final String[] SETTINGS_PAGE_IDS = {"general", "performance", "controls", "chat"};
    private static final int SETTINGS_CHAT = 3;
    /** Nested settings shell: 32 px header, tabs 16 high at y+8, close 16x16 at (w-24, 8). */
    private static final int SETTINGS_HEADER_H = 32;
    private static final int SETTINGS_TAB_TOP = 8;
    private static final int SETTINGS_TITLE_H = 14;
    /** Maximum vanilla KeyBinding rows read by reflection (read-only display). */
    private static final int MAX_VANILLA_BINDS = 64;
    /**
     * Lunar's keybind press/hold split ({@code AbstractKeybindOption.holdThreshold}, 200 ms).
     * The menu uses it twice: a modifier held this long commits as a lone value key during
     * capture (a shorter press is only a chord prefix), and holding a keybind reset glyph
     * this long restores the whole page instead of one row.
     */
    private static final int HOLD_THRESHOLD_MS = 200;
    /** Keybind chip geometry (research/87 section 5.1): chip 70x12, reset 8x8, row 14. */
    private static final int KEYBIND_CHIP_W = 70;
    private static final int KEYBIND_CHIP_H = 12;
    private static final int KEYBIND_RESET_SIZE = 8;
    /** Bounded keybind text length (Lunar's ids are far shorter). */
    private static final int MAX_BIND_LENGTH = 32;
    /** One chord holds at most this many value keys (a multi-key chord like CTRL+K+L). */
    private static final int MAX_CHORD_KEYS = 3;

    // ---- CHAT settings page (research/65 section 1.7, research/95 section 5) -------------
    // The page is this screen's own option table over the helper's chat getters/setters.
    // Row grammar: {@code key|type|min|max|label|choices|default}
    //   '#'  first field -> section header row (label = field 1)
    //   '!'  key prefix -> inert row (Lunar option with no helper path yet)
    // Types are the shared widget types plus "action" (a clickable chip, no value).
    private static final int CHAT_PAGE_OPTIONS = 0;
    private static final int CHAT_PAGE_TABS = 1;
    private static final int CHAT_SUB_COUNT = 2;
    private static final String[] CHAT_SUB_LABELS = {"OPTIONS", "TABS"};
    /** Tab-editor row height and the action bar under it. */
    private static final int CHAT_TAB_ROW_H = 22;
    private static final int CHAT_TAB_BAR_H = 14;
    private static final int CHAT_TAB_BTN_COUNT = 7;
    private static final String[] CHAT_TAB_BTN_LABELS = {
        "Add", "Rename", "Kind", "Up", "Down", "Select", "Delete"
    };
    /** Editable per-tab fields, in click order. */
    private static final int CHAT_TAB_FIELD_NAME = 0;
    private static final int CHAT_TAB_FIELD_PREFIX = 1;
    private static final int CHAT_TAB_FIELD_PATTERNS = 2;
    private static final int CHAT_TAB_NAME_MAX = 24;
    private static final int CHAT_TAB_PREFIX_MAX = 48;
    private static final int CHAT_TAB_PATTERNS_MAX = 128;
    private static final String[] CHAT_TAB_KIND_LABELS = {"ALL", "PM", "PLAYER", "CUSTOM"};

    /**
     * Every chat option, in Lunar's page order. Live values come from
     * {@link #chatOptionValue(String)} and writes go through
     * {@link #applyChatOption(int, String, String)}; {@code '!'} rows are the Lunar options
     * the helper exposes no path for yet and draw disabled.
     */
    private static final String[] CHAT_PAGE_ROWS = {
        "#|General",
        "overlay|boolean|0|1|Chat Overlay||true",
        "persist|boolean|0|1|Persist Chat Options||true",
        "unlimitedChat|boolean|0|1|Unlimited Chat||true",
        "modernChatLengthHypixel|boolean|0|1|Modern Length (Hypixel)||false",
        "longChatSingleplayer|boolean|0|1|Long Chat (Singleplayer)||false",
        "stackMessages|boolean|0|1|Stack Messages||false",
        "stackMessagesTimeBased|boolean|0|1|Time-Based Stacking||true",
        "stackWindow|int|1|60|Stack Window (s)||10",
        "chatStackIgnoreBlank|boolean|0|1|Ignore Blank Lines||false",
        "chatStackIgnoreBreak|boolean|0|1|Ignore Separators||false",
        "chatHeight|boolean|0|1|Lift Chat 12 px||false",
        "chatShadow|boolean|0|1|Text Shadow||true",
        "disableChat|boolean|0|1|Disable Incoming Chat||false",
        "noCloseMyChat|boolean|0|1|Keep Chat On Clear||true",
        "chatPingSound|boolean|0|1|Mention Sound||true",
        "chatPingExactMatch|boolean|0|1|Exact Mention Match||false",
        "chatHeads|boolean|0|1|Chat Heads||false",
        "chatHeadsFetchUnknown|boolean|0|1|Fetch Unknown Heads||false",
        "smoothChat|boolean|0|1|Smooth Chat||true",
        "smoothChatSpeed|int|1|10|Smooth Speed||3",
        "previewLine|action|0|0|Preview chat line|Send|",
        "clearChat|action|0|0|Clear chat|Clear|",

        "#|visibilityOptions",
        "chatVisibility|boolean|0|1|Chat Visibility||true",
        "chatPeek|boolean|0|1|Peek Held||false",
        "chatBackgroundOpacity|float|0|1|Background Opacity||1",
        "inputFieldOpacity|int|0|10|Input Opacity||5",
        "chatOpacity|float|0|1|Chat Opacity||1",
        "chatScale|float|0.25|2|Chat Scale||1",
        "chatWidth|float|0|1|Chat Width||1",
        "chatHeightFocused|float|0|1|Height Focused||1",
        "chatHeightUnfocused|float|0|1|Height Unfocused||0.5",
        "chatMaxLines|int|0|64|Max Lines (0=auto)||0",

        "#|nameHighlightingOptions",
        "chatNameColor|color|0|0|Name Colour||#FFFFFFFF",
        "chatNameBold|boolean|0|1|Bold||false",
        "chatNameItalic|boolean|0|1|Italic||false",
        "chatNameUnderline|boolean|0|1|Underline||false",
        "chatNameStrikethrough|boolean|0|1|Strikethrough||false",
        "chatNameObfuscated|boolean|0|1|Obfuscated||false",

        "#|timestampOptions",
        "chatTimestamps|boolean|0|1|Timestamps||false",
        "timestampColor|color|0|0|Timestamp Colour||#FFAAAAAA",
        "showBrackets|boolean|0|1|Show Brackets||true",
        "bracketsColor|color|0|0|Brackets Colour||#FFAAAAAA",
        "twelveHourClock|boolean|0|1|12-Hour Clock||true",
        "showAmPm|boolean|0|1|Show AM/PM||false",
        "showSeconds|boolean|0|1|Show Seconds||false",
        "timestampItalics|boolean|0|1|Italics||true",
        "timestampBold|boolean|0|1|Bold||false",

        "#|filterOptions",
        "profanity|enum|0|3|Profanity|OFF,NORMAL,HIGH,CUSTOM|OFF",
        "stopProfane|boolean|0|1|Stop Profane Messages||false",
        "filterAdd|text|0|0|Add filter word||",
        "filterClear|action|0|0|Custom filter|Clear|",
        "!openFilter|action|0|0|Open filter file|Open|",
        "!reloadFilter|action|0|0|Reload filter|Reload|",

        "#|Channels",
        "channel0|boolean|0|1|Short channel names||false",
        "channel1|boolean|0|1|Remove lobby statuses||false",
        "channel2|boolean|0|1|Hide team chat||false",
        "channel3|boolean|0|1|Hide guild chat||false",
        "channel4|boolean|0|1|Hide party chat||false",
        "channel5|boolean|0|1|Hide shout||false",
        "channel6|boolean|0|1|Hide spectator chat||false",
        "channel7|boolean|0|1|Hide join messages||false",
        "channel8|boolean|0|1|Hide leave messages||false",
        "channel9|boolean|0|1|Hide private messages||false",

        "#|copyOptions",
        "copyChat|boolean|0|1|Copy Chat||false",
        "copyChatRightClick|boolean|0|1|Right-Click Cancels||true",
        "!copyChatBind|text|0|0|Copy Keybind|LCTRL|",
        "!copyChatDebugBind|text|0|0|Debug Keybind|NONE|",

        "#|imageOptions",
        "hoverImagePreview|boolean|0|1|Hover Image Preview||false",
        "!fullscreenImage|boolean|0|1|Fullscreen Image||true",
        "!minImageSize|int|0|100|Min Image Size||0",
        "!maxImageSize|int|0|100|Max Image Size||30",
        "!customWhitelistedDomains|text|0|0|Whitelisted Domains||",

        "#|Tabs",
        "tabsActive|boolean|0|1|Chat Tabs||true",
        "showTabOutsideChat|boolean|0|1|Show Outside Chat||true",
        "tabsRemember|boolean|0|1|Remember Tab||true",
        "tabCloseOnSwitch|boolean|0|1|Close On Switch||false",
        "tabLockRecipient|boolean|0|1|Lock Recipient||true",
        "!tabsSwitchKeybind|text|0|0|Switch Keybind|TAB|",
        "!tabsSwitchOutsideChat|boolean|0|1|Switch Outside Chat||true",
        "!tabsSwitchOnCommand|boolean|0|1|Switch On Command||true",
        "manageTabs|action|0|0|Chat tabs|Manage|",

        "#|Popups",
        "popupsPosition|enum|0|4|Popup Position|topCenter,topLeft,topRight,bottomLeft,bottomRight|topCenter",
        "popupsMaxShown|int|1|10|Popups Shown||5",
        "popupsOverrideDuration|boolean|0|1|Override Duration||true",
        "popupsDuration|int|5|60|Popup Seconds||15",
        "!popupsHideMessage|boolean|0|1|Hide Message||false",
        "!popupsSound|text|0|0|Popup Sound|orb|",
        "!popupsKeybinds|text|0|0|Option Keys|Y / N / NONE|",

        "#|Emoji",
        "chatEmoji|boolean|0|1|Emoji||true",
        "chatEmojiUnicodeOnly|boolean|0|1|Unicode Only||false",
        "chatEmojiConvertShortcodes|boolean|0|1|Convert Shortcodes||true",
        "!chatEmojiSendShortcodes|boolean|0|1|Send Shortcodes||false",
        "!chatEmojiPickerButton|boolean|0|1|Picker Button||true",
        "!chatEmojiPickerSide|enum|0|1|Picker Side|LEFT,RIGHT|RIGHT",
        "!chatEmojiPickerAutoOpen|boolean|0|1|Picker Auto-Open||false"
    };

    private static final int TYPE_BOOLEAN = 0;
    private static final int TYPE_INT = 1;
    private static final int TYPE_FLOAT = 2;
    private static final int TYPE_ENUM = 3;
    private static final int TYPE_COLOR = 4;
    /** Recovered soft types: the fixed bridge coerces string/keybind specs to boolean, but
     *  the value survives, so the widget is chosen from the value's shape. */
    private static final int TYPE_TEXT = 5;
    private static final int TYPE_KEYBIND = 6;
    /** A clickable chip row with no value: actions like "Manage tabs" or "Clear chat". */
    private static final int TYPE_ACTION = 7;
    /** Lunar 3-way toggle group: FALSE / DEFAULT / TRUE in a 40x10 track. */
    private static final int TYPE_TRI_STATE = 8;
    /** N numeric values, one 16x12 text field each. */
    private static final int TYPE_MULTI_NUMBER = 9;
    /** Device-select / named-dropdown arrow cycler (a "dropdown" that is not a popup). */
    private static final int TYPE_DROPDOWN = 10;
    /** Searchable multi-select list (CrosshairEditorWidget): itemSelect and multiSelect. */
    private static final int TYPE_MULTI_SELECT = 11;
    /** Search + removable rows (MultiSelectWidget). */
    private static final int TYPE_LIST = 12;
    /** Reorderable rows, no search (ScrollListWidget). */
    private static final int TYPE_SCROLL_LIST = 13;
    /** Auto-text hotkey: key chip, command field, deny and lock icons. */
    private static final int TYPE_AUTOTEXT = 14;
    /** Sound picker: 14 px row, current id, cycles the helper catalog when reachable. */
    private static final int TYPE_SOUND = 15;
    /** SetOption: member rows in the MultiSelectWidget shape (search + removable). */
    private static final int TYPE_SET = 16;
    /** MapOption: key/value rows in the ScrollListWidget shape (no search). */
    private static final int TYPE_MAP = 17;
    /** Deepest dotted-key nesting the tree draws; each level indents 15 px. */
    private static final int MAX_OPTION_DEPTH = 8;
    /** Collection/list widget metrics (CrosshairEditorWidget, MultiSelectWidget, ScrollList). */
    private static final int LIST_CHOICE_CAP = 64;
    private static final int LIST_MAX_H = 140;
    private static final int LIST_ROW_H = 12;
    private static final int LIST_SEARCH_H = 13;
    private static final int LIST_BAR_W = 4;
    private static final int LIST_THUMB_MIN = 16;
    /** Enum popup: 13 px search field, 12 px rows, 8 visible rows, 4 px scrollbar. */
    private static final int DD_SEARCH_H = 13;
    private static final int DD_ROW_H = 12;
    private static final int DD_MAX_ROWS = 8;
    private static final int DD_MIN_W = 120;
    private static final int DD_PAD = 2;
    /** SoundOption volume default (wire.rs DEFAULT_SOUND_VOLUME, 0..100). */
    private static final int SOUND_VOLUME_DEFAULT = 25;
    /** Multi-number row: N 16x12 fields, 4 px apart. */
    private static final int MULTI_FIELD_MAX = 8;
    private static final int MULTI_FIELD_W = 16;
    private static final int MULTI_FIELD_H = 12;
    private static final int MULTI_FIELD_GAP = 4;
    /** Default text field cap; a spec's max field overrides it when positive. */
    private static final int TEXT_MAX_DEFAULT = 256;
    /** Tri-state group: 40x10 track, three 13.333 segments, 100 ms hover. */
    private static final int TRI_W = 40;
    private static final int TRI_H = 10;
    private static final float TRI_SEG = TRI_W / 3.0f;
    private static final int TRI_ANIM_MS = 100;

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
    /** Tabs in the strip are Lunar's root three; the rest live under the overflow box. */
    private boolean tabTracked = true;
    private int tabOverflowX;
    private int tabOverflowW;
    private boolean overflowOpen;
    private int overflowHoverTab = -1;
    private int overflowPanelW;
    private int overflowPanelY;
    private int overflowPanelH;
    private final int[] overflowRowY = new int[TABS.length];
    private static final int TAB_OVERFLOW_ROW = 12;
    private int closeX;
    private int closeY;
    private int closeW;
    private int closeH;
    private int selectedTab = TAB_MODS;
    /** Mouse position of the current draw pass; hover in the Web UI page reads it. */
    private int webPointerX = -1;
    private int webPointerY = -1;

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
    /** Staff tab only exists while a staff mod is enabled (research/52 3.2, research/102). */
    private boolean staffTabVisible;

    // ---- Staff tab (research/102) --------------------------------------------------------
    // Staff state, rank/badge and display settings are read from the optional helper
    // getters below by reflection, so this file keeps compiling (and the tab keeps working
    // off the mod table) until the OjbsHelper bridge adds them:
    //   OjbsHelper.getStaffState()      -> String[] "mod|unlocked|enabled|armed"
    //   OjbsHelper.getStaffDisplay()    -> String[] "rank|id|name|colorHex",
    //                                      "badge|equippedId|name", "display|key|true|false"
    //   OjbsHelper.getBadgeCatalogue()  -> String[] "id|name|owned|equipped"
    // Every write goes through the existing edit ring:
    //   staff|<mod>|true|false, staff|display-<key>|true|false,
    //   badge|equip|<id>, badge|clear|true.
    private static final int STAFF_MOD_COUNT = 3;
    private static final String[] STAFF_MOD_KEYS = {"xray", "bhop", "nametags"};
    private static final String[] STAFF_MOD_LABELS = {"XRAY", "BHOP", "NAMETAGS"};
    private static final int STAFF_DISPLAY_COUNT = 6;
    private static final String[] STAFF_DISPLAY_KEYS = {
        "nametag_logo", "nametag_plus", "nametag_badge", "tab_logo", "tab_plus", "tab_badge"
    };
    private static final String[] STAFF_DISPLAY_LABELS = {
        "NT Logo", "NT Plus", "NT Badge", "TAB Logo", "TAB Plus", "TAB Badge"
    };
    private static final int STAFF_BADGE_MAX = 64;
    private static final int STAFF_GETTERS = 3;
    private static final int STAFF_GETTER_STATE = 0;
    private static final int STAFF_GETTER_DISPLAY = 1;
    private static final int STAFF_GETTER_BADGES = 2;
    private static final String[] STAFF_GETTER_NAMES = {
        "getStaffState", "getStaffDisplay", "getBadgeCatalogue"
    };
    /** Re-probe a missing getter every this many ticks (10 s at 20 tps). */
    private static final int STAFF_PROBE_TICKS = 200;
    /** Space kept below the staff card grid for rank, display settings and badges. */
    private static final int STAFF_INFO_RESERVE = 96;
    private final int[] staffModIndex = new int[STAFF_MOD_COUNT];
    private final boolean[] staffUnlocked = new boolean[STAFF_MOD_COUNT];
    private final boolean[] staffEnabled = new boolean[STAFF_MOD_COUNT];
    private final boolean[] staffArmed = new boolean[STAFF_MOD_COUNT];
    private final boolean[] staffStatePushed = new boolean[STAFF_MOD_COUNT];
    /** Optimistic toggle value kept for 100 ticks after a click writes to the ring. */
    private final boolean[] staffOverrideOn = new boolean[STAFF_MOD_COUNT];
    private final int[] staffOverrideUntil = new int[STAFF_MOD_COUNT];
    private String staffRankId = "";
    private String staffRankName = "";
    private int staffRankColor = TEXT_DIM;
    private int staffBadgeId = -1;
    private String staffBadgeName = "";
    private final boolean[] staffDisplayOn = new boolean[STAFF_DISPLAY_COUNT];
    private final boolean[] staffDisplayPushed = new boolean[STAFF_DISPLAY_COUNT];
    private final String[] staffBadgeIds = new String[STAFF_BADGE_MAX];
    private final String[] staffBadgeNames = new String[STAFF_BADGE_MAX];
    private final boolean[] staffBadgeOwned = new boolean[STAFF_BADGE_MAX];
    private final boolean[] staffBadgeEquipped = new boolean[STAFF_BADGE_MAX];
    private int staffBadgeCount;
    private final java.lang.reflect.Method[] staffGetters =
            new java.lang.reflect.Method[STAFF_GETTERS];
    private boolean staffGettersProbed;
    private int staffGettersRevision = -1;
    private int staffGettersTick = -STAFF_PROBE_TICKS;
    private final int[] staffCardX = new int[STAFF_MOD_COUNT];
    private final int[] staffCardY = new int[STAFF_MOD_COUNT];
    private int staffCardW = CARD_W;
    private int staffCardH = CARD_H;
    private int staffInfoY;
    private int staffDisplayY;
    private int staffBadgeTop;
    private int staffBadgeBottom;
    private final int[] staffBadgeCellX = new int[STAFF_BADGE_MAX];
    private final int[] staffBadgeCellY = new int[STAFF_BADGE_MAX];
    private int staffBadgeCellW;
    private int staffBadgeCellH;
    private int staffClearX;
    private int staffClearY;
    private int staffClearW;
    private int staffClearH;

    // ---- Waypoints tab (research/68) -----------------------------------------------------
    // Optional helper getter, probed by reflection like the staff page:
    //   OjbsHelper.getWaypointTable() -> String[] rows:
    //     group|<id>|<name>|<server>|<visible>|<default>
    //     waypoint|<id>|<name>|<x>|<y>|<z>|<dimension>|<colorHex>|<serverHandled>|<forced>|<visible>|<groupId>|<server>|<world>|<sortIndex>
    // Without it the tab keeps its own model, replayed from the edit ring on open:
    //   waypoint|wpn-<id>|<name>
    //   waypoint|wpb-<id>|<x>;<y>;<z>;<dim>;<colorHex>
    //   waypoint|wpm-<id>|<groupId>;<serverHandled>;<forced>;<visible>
    //   waypoint|wpw-<id>|<server>;<world>
    //   waypoint|wpd-<id>|true
    //   waypoint|gnew-<id>|<name>  /  waypoint|grp-<id>|<name>
    //   waypoint|gmeta-<id>|<server>;<visible>;<default>
    //   waypoint|gdel-<id>|<deleteMembers>
    //   waypoint|sort|<custom|name|recent>
    //   waypoint|export-<n>|<n>:<chunk> + export-count (.lcwaypoint text, 48-char chunks)
    private static final int WP_MAX_GROUPS = 24;
    private static final int WP_MAX_WAYPOINTS = 96;
    private static final int WP_GETTERS = 1;
    private static final String[] WP_GETTER_NAMES = {"getWaypointTable"};
    /** Re-probe a missing getter every this many ticks (10 s at 20 tps). */
    private static final int WP_PROBE_TICKS = 200;
    private static final int WP_TRANSFER_CHUNK = 48;
    private static final int WP_TRANSFER_CHUNKS = 62;
    private static final int WP_TRANSFER_MAX = WP_TRANSFER_CHUNK * WP_TRANSFER_CHUNKS;
    private static final int WP_SORT_CUSTOM = 0;
    private static final int WP_SORT_NAME = 1;
    private static final int WP_SORT_RECENT = 2;
    private static final String[] WP_SORT_LABELS = {"Custom", "Name", "Recent"};
    private static final String[] WP_SORT_KEYS = {"custom", "name", "recent"};
    private static final int WP_FIELD_NAME = 0;
    private static final int WP_FIELD_X = 1;
    private static final int WP_FIELD_Y = 2;
    private static final int WP_FIELD_Z = 3;
    private static final int WP_FIELD_DIM = 4;
    private static final int WP_FIELD_COLOR = 5;
    private static final int WP_FIELD_GROUP_NAME = 6;
    private static final int WP_FIELD_GROUP_SERVER = 7;
    private static final int WP_FIELD_TRANSFER = 8;
    private static final int WP_PANE_WAYPOINT = 1;
    private static final int WP_PANE_GROUP_EDIT = 2;
    private static final int WP_PANE_GROUP_DELETE = 3;
    private static final int WP_PANE_TRANSFER = 4;
    private static final int WP_GROUP_ROW_H = 20;
    private static final int WP_WAYPOINT_ROW_H = 22;
    private static final int WP_GROUP_MAX_FIELD = 32;
    private static final int WP_KEY_N = 49;
    private static final double WP_COORD_LIMIT = 30000000.0;
    private static final int WP_DIM_MIN = -999;
    private static final int WP_DIM_MAX = 4096;
    private final String[] wpGroupId = new String[WP_MAX_GROUPS];
    private final String[] wpGroupName = new String[WP_MAX_GROUPS];
    private final String[] wpGroupServer = new String[WP_MAX_GROUPS];
    private final boolean[] wpGroupVisible = new boolean[WP_MAX_GROUPS];
    private final boolean[] wpGroupDefault = new boolean[WP_MAX_GROUPS];
    private int wpGroupCount;
    private final String[] wpId = new String[WP_MAX_WAYPOINTS];
    private final String[] wpName = new String[WP_MAX_WAYPOINTS];
    private final double[] wpX = new double[WP_MAX_WAYPOINTS];
    private final double[] wpY = new double[WP_MAX_WAYPOINTS];
    private final double[] wpZ = new double[WP_MAX_WAYPOINTS];
    private final int[] wpDim = new int[WP_MAX_WAYPOINTS];
    private final int[] wpColor = new int[WP_MAX_WAYPOINTS];
    private final boolean[] wpServerHandled = new boolean[WP_MAX_WAYPOINTS];
    private final boolean[] wpForced = new boolean[WP_MAX_WAYPOINTS];
    private final boolean[] wpVisible = new boolean[WP_MAX_WAYPOINTS];
    private final String[] wpGroup = new String[WP_MAX_WAYPOINTS];
    private final String[] wpServer = new String[WP_MAX_WAYPOINTS];
    private final String[] wpWorld = new String[WP_MAX_WAYPOINTS];
    private final int[] wpSortIndex = new int[WP_MAX_WAYPOINTS];
    private final long[] wpAddedAt = new long[WP_MAX_WAYPOINTS];
    private int wpCount;
    private int wpIdClock;
    private int wpGroupIdClock;
    private final int[] wpOrder = new int[WP_MAX_WAYPOINTS];
    private int wpOrderCount;
    private int wpSortMode = WP_SORT_CUSTOM;
    private String wpSelectedGroupId = "";
    private String wpSelectedId = "";
    private int wpSelected = -1;
    private int wpPane = WP_PANE_WAYPOINT;
    private int wpField = -1;
    private String wpEditBuffer = "";
    private int wpGroupEditMode;
    private int wpGroupEditIndex = -1;
    private String wpGroupDraftName = "";
    private String wpGroupDraftServer = "";
    private boolean wpGroupDraftVisible = true;
    private boolean wpGroupDraftDefault;
    private String wpTransferText = "";
    private final java.lang.reflect.Method[] wpGetters =
            new java.lang.reflect.Method[WP_GETTERS];
    private boolean wpGettersProbed;
    private int wpGettersRevision = -1;
    private int wpGettersTick = -WP_PROBE_TICKS;
    private boolean wpModelInit;
    private boolean wpRingReplayed;
    private int wpSuppressPushUntil;
    private String wpJson = "";
    private int wpJsonPos;
    private int wpJsonDepth;
    private int wpJsonAdded;
    private int wpNewX;
    private int wpNewY;
    private int wpNewW;
    private int wpNewH;
    private int wpSortX;
    private int wpSortY;
    private int wpSortW;
    private int wpSortH;
    private int wpTransferBtnX;
    private int wpTransferBtnY;
    private int wpTransferBtnW;
    private int wpTransferBtnH;
    private int wpRailX;
    private int wpRailY;
    private int wpRailW;
    private int wpRailH;
    private int wpGroupListTop;
    private int wpGroupListBottom;
    private int wpGroupNewX;
    private int wpGroupNewY;
    private int wpGroupNewW;
    private int wpGroupNewH;
    private int wpGroupRenX;
    private int wpGroupRenY;
    private int wpGroupRenW;
    private int wpGroupRenH;
    private int wpGroupDelX;
    private int wpGroupDelY;
    private int wpGroupDelW;
    private int wpGroupDelH;
    private int wpListX;
    private int wpListY;
    private int wpListW;
    private int wpListH;
    private int wpListScroll;
    private int wpListVisibleRows;
    private int wpGroupScroll;
    private int wpGroupVisibleRows;
    private int wpPaneX;
    private int wpPaneY;
    private int wpPaneW;
    private int wpPaneH;
    private final int[] wpFieldX = new int[WP_FIELD_COLOR + 1];
    private final int[] wpFieldY = new int[WP_FIELD_COLOR + 1];
    private final int[] wpFieldW = new int[WP_FIELD_COLOR + 1];
    private final int[] wpFieldH = new int[WP_FIELD_COLOR + 1];
    private int wpSaveX;
    private int wpSaveY;
    private int wpSaveW;
    private int wpSaveH;
    private int wpDeleteX;
    private int wpDeleteY;
    private int wpDeleteW;
    private int wpDeleteH;
    private int wpVisX;
    private int wpVisY;
    private int wpVisW;
    private int wpVisH;
    private int wpAssignX;
    private int wpAssignY;
    private int wpAssignW;
    private int wpAssignH;
    private int wpGroupNameX;
    private int wpGroupNameY;
    private int wpGroupNameW;
    private int wpGroupNameH;
    private int wpGroupServerX;
    private int wpGroupServerY;
    private int wpGroupServerW;
    private int wpGroupServerH;
    private int wpGroupVisBtnX;
    private int wpGroupVisBtnY;
    private int wpGroupVisBtnW;
    private int wpGroupVisBtnH;
    private int wpGroupDefBtnX;
    private int wpGroupDefBtnY;
    private int wpGroupDefBtnW;
    private int wpGroupDefBtnH;
    private int wpGroupSaveX;
    private int wpGroupSaveY;
    private int wpGroupSaveW;
    private int wpGroupSaveH;
    private int wpGroupCancelX;
    private int wpGroupCancelY;
    private int wpGroupCancelW;
    private int wpGroupCancelH;
    private int wpDelWithX;
    private int wpDelWithY;
    private int wpDelWithW;
    private int wpDelWithH;
    private int wpDelKeepX;
    private int wpDelKeepY;
    private int wpDelKeepW;
    private int wpDelKeepH;
    private int wpDelCancelX;
    private int wpDelCancelY;
    private int wpDelCancelW;
    private int wpDelCancelH;
    private int wpTransferFieldX;
    private int wpTransferFieldY;
    private int wpTransferFieldW;
    private int wpTransferFieldH;
    private int wpTrImportX;
    private int wpTrImportY;
    private int wpTrImportW;
    private int wpTrImportH;
    private int wpTrExportX;
    private int wpTrExportY;
    private int wpTrExportW;
    private int wpTrExportH;
    private int wpTrBackX;
    private int wpTrBackY;
    private int wpTrBackW;
    private int wpTrBackH;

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
    private final int[] optCellX = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optCellW = new int[OjbsHelper.MAX_OPTION_SPECS];
    /** Row height: 14 for a leaf, 80 for an open colour, up to 140 for an open list. */
    private final int[] optRowH = new int[OjbsHelper.MAX_OPTION_SPECS];
    /** Numeric width of the option: 0 byte, 1 short, 2 int, 3 long, 4 float, 5 double. */
    private final int[] optNumKind = new int[OjbsHelper.MAX_OPTION_SPECS];
    /** Toggle slide: start millis and the position it started from (0..1). */
    private final long[] optAnimStart = new long[OjbsHelper.MAX_OPTION_SPECS];
    private final float[] optAnimFrom = new float[OjbsHelper.MAX_OPTION_SPECS];
    /** An open collection widget (colour uses pickerOption instead). */
    private final boolean[] optExpand = new boolean[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optListScroll = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optListPx = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optListWheel = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final String[] optSearchText = new String[OjbsHelper.MAX_OPTION_SPECS];
    /** Colour children the helper has no option path for: kept per row for this session. */
    private final boolean[] chromaOn = new boolean[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] chromaType = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] chromaSpeed = new int[OjbsHelper.MAX_OPTION_SPECS];
    /** Option key the chroma triple belongs to; a table reload of the same row keeps it. */
    private final String[] chromaKey = new String[OjbsHelper.MAX_OPTION_SPECS];
    /**
     * Option tree derived from dotted keys: the wire keeps a child under its parent as a
     * key prefix ({@code hud.x} under {@code hud}), so parent and depth come from the key.
     */
    private final int[] optParent = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optDepth = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optChildCount = new int[OjbsHelper.MAX_OPTION_SPECS];
    /** Expandable toggle state, collapsed by default, and its 90-degree chevron. */
    private final boolean[] optTreeOpen = new boolean[OjbsHelper.MAX_OPTION_SPECS];
    private final long[] chevronStart = new long[OjbsHelper.MAX_OPTION_SPECS];
    private final float[] chevronFrom = new float[OjbsHelper.MAX_OPTION_SPECS];
    /** Sound picker: per-row volume (from the wire {@code volume} flag) and the catalog. */
    private final int[] optVolume = new int[OjbsHelper.MAX_OPTION_SPECS];
    private String[] soundCatalog;
    private boolean soundCatalogProbed;
    private int hoverOption = -1;
    /** Last hovered row and when the hover moved, for the 100 ms tri-state hover lerp. */
    private int lastHoverOption = -1;
    private long hoverChangeAt;
    /** Row scratch for a list option (ids and selected flags), refilled on demand. */
    private final String[] listRowIds = new String[LIST_CHOICE_CAP];
    private final boolean[] listRowSel = new boolean[LIST_CHOICE_CAP];
    private boolean draggingSlider;
    private int dragOption = -1;
    /** Slider whose notches are fading: pressed at {@code sliderNotchAt}, faded after release. */
    private int sliderNotchOption = -1;
    private long sliderNotchAt;
    private int optMaxScroll;

    // ---- colour picker state -------------------------------------------------------------
    private int pickerOption = -1;
    private int pickerDrag;                       // 0 none, 1 SV, 2 hue, 3 alpha
    private int pickerHue;                        // 0..359
    private int pickerSat;                        // 0..255
    private int pickerBri;                        // 0..255
    private int pickerAlpha = 255;
    private final int[] pickerHsv = new int[3];
    private final int[] scratchHsv = new int[3];
    private final int[] pickerRecent = new int[PICKER_RECENT_CAP];
    private int pickerRecentCount;
    private final int[] pickerSaved = new int[PICKER_SAVED_CAP];
    private int pickerSavedCount;
    private String pickerHex = "";
    private boolean pickerHexEditing;
    private int pickerX;
    private int pickerY;
    private int pickerW;
    private int pickerH;
    private int pickerSvX;
    private int pickerSvY;
    private int pickerHueX;
    private int pickerHueY;
    private int pickerAlphaX;
    private int pickerAlphaY;
    private int pickerColH;
    private int pickerHexX;
    private int pickerHexY;
    private int pickerHexW;
    private int pickerSwX;
    private int pickerSwY;
    private int pickerSwCols;
    private int pickerSwRows;
    /** Left chroma panel and its three child controls. */
    private int pickerPanelX;
    private int pickerPanelY;
    private int pickerChromaBoxX;
    private int pickerChromaBoxY;
    private int pickerChromaSliderX;
    private int pickerChromaSliderY;
    private int pickerChromaSliderW;
    private int pickerChromaTypeX;
    private int pickerChromaTypeY;
    private int pickerChromaTypeW;
    /** Cached SV cell colours for the hue they were generated at (no texture path here). */
    private final int[] pickerSvCells = new int[
            ((PICKER_SV_W + PICKER_CELL - 1) / PICKER_CELL)
            * ((PICKER_SV_H + PICKER_CELL - 1) / PICKER_CELL)];
    private int pickerSvHue = -1;

    // ---- option search -------------------------------------------------------------------
    private String optionQuery = "";
    private boolean optionSearchFocused;
    private final int[] optFilter = new int[OjbsHelper.MAX_OPTION_SPECS];
    private int optFilterCount;
    private boolean optFilterDirty = true;
    private int optSearchX;
    private int optSearchY;
    private int optSearchW;
    private int optSearchH;

    // ---- settings / apollo ---------------------------------------------------------------
    private int settingCursor;
    private int hoverSetting = -1;
    private int apolloSection;
    /** Packed cell of each Settings row for the active category; -1 when off-category. */
    private final int[] settingX = new int[OjbsHelper.SETTING_COUNT];
    private final int[] settingY = new int[OjbsHelper.SETTING_COUNT];
    private final int[] settingW = new int[OjbsHelper.SETTING_COUNT];
    /** Source mod id backing the active settings page; empty when the page is inert. */
    private String settingsSourceModId = "";
    private boolean settingsPagePushed;
    /** Option viewport inside the nested settings shell. */
    private int settingsOptionsTop = -1;
    private int settingsOptionsBottom = -1;
    private int settingsMenuTop = -1;
    private int settingsResolvedRevision = -1;
    private int settingsResolvedPage = -1;

    // ---- CHAT settings page state -------------------------------------------------------
    // chatPage 0 is the option table (CHAT_PAGE_ROWS), 1 is the tab editor. The tab editor
    // works through the helper's tab API only (add/remove/select); rename and reorder are a
    // bounded rebuild: read every tab, remove 1..n-1 from the top down, re-add in order.
    private int chatPage;
    private int hoverChatSub = -1;
    private final int[] chatSubX = new int[CHAT_SUB_COUNT];
    private final int[] chatSubW = new int[CHAT_SUB_COUNT];
    private int chatSubY;
    private final boolean[] optHeader = new boolean[OjbsHelper.MAX_OPTION_SPECS];
    private final boolean[] optKeep = new boolean[OjbsHelper.MAX_OPTION_SPECS];
    private int chatTabSel;
    private int chatTabEditField = -1;
    private String chatTabEditBuffer = "";
    private final String[] chatTabScratchNames = new String[OjbsHelper.CHAT_MAX_TABS];
    private final int[] chatTabScratchKinds = new int[OjbsHelper.CHAT_MAX_TABS];
    private final String[] chatTabScratchPrefix = new String[OjbsHelper.CHAT_MAX_TABS];
    private final String[] chatTabScratchPatterns = new String[OjbsHelper.CHAT_MAX_TABS];
    private final int[] chatTabRowY = new int[OjbsHelper.CHAT_MAX_TABS];
    private int chatTabScroll;
    private int chatTabHover = -1;
    private int chatTabListTop = -1;
    private int chatTabListBottom = -1;
    private int chatTabBarY;
    private int chatTabBarX;
    private final int[] chatTabBtnX = new int[CHAT_TAB_BTN_COUNT];
    private final int[] chatTabBtnW = new int[CHAT_TAB_BTN_COUNT];
    /** Option rows recovered as inert reference rows (no pushed table behind them). */
    private final boolean[] optInert = new boolean[OjbsHelper.MAX_OPTION_SPECS];
    /** Option rows whose keybind clashes with another keybind. */
    private final boolean[] optClash = new boolean[OjbsHelper.MAX_OPTION_SPECS];
    private final String[] optClashWith = new String[OjbsHelper.MAX_OPTION_SPECS];
    /** Per-mod keybind clash flags and the opposing display names, recomputed on sync. */
    private final boolean[] modClash = new boolean[OjbsHelper.MAX_MODS];
    private final String[] modClashWith = new String[OjbsHelper.MAX_MODS];
    private int hoverConflictMod = -1;
    /** Vanilla KeyBinding table, read once by reflection (read-only; never written). */
    private final int[] vanillaKeyCodes = new int[MAX_VANILLA_BINDS];
    private final String[] vanillaKeyNames = new String[MAX_VANILLA_BINDS];
    private int vanillaBindCount;
    private boolean vanillaProbed;
    private boolean vanillaAvailable;
    /** Capture state: the last modifier key pressed, committed if held past 200 ms. */
    private int capturePendingKey = -1;
    private long capturePendingSince;
    /** Hold-to-restore-all on a keybind reset glyph (Lunar's 200 ms press/hold split). */
    private int resetHoldOption = -1;
    private long resetHoldStart;
    private boolean resetHoldFired;

    // ---- HUD layout editor ---------------------------------------------------------------
    // Placement is keyed by mod id so a mod-table refresh never scrambles it. Every entry
    // is local to the screen until it is flushed through the existing edit ring as
    // {@code <modId>|anchor|dx|dy|hidden}; Rust drains it like any other option edit.
    private boolean hudEditMode;
    private final String[] hudEntryIds = new String[OjbsHelper.MAX_MODS];
    private final int[] hudEntryAnchor = new int[OjbsHelper.MAX_MODS];
    private final int[] hudEntryDx = new int[OjbsHelper.MAX_MODS];
    private final int[] hudEntryDy = new int[OjbsHelper.MAX_MODS];
    private final boolean[] hudEntryHidden = new boolean[OjbsHelper.MAX_MODS];
    private final float[] hudEntryScale = new float[OjbsHelper.MAX_MODS];
    /** Set when a local gesture changed an entry; the flush only pushes dirty rows. */
    private final boolean[] hudEntryDirty = new boolean[OjbsHelper.MAX_MODS];
    private int hudEntryCount;
    private final String[] hudSelectedIds = new String[HUD_SELECT_CAP];
    private int hudSelectCount;
    private int hudHoverMod = -1;
    private int hudPrimary = -1;
    private int hudCanvasX;
    private int hudCanvasY;
    private int hudCanvasW;
    private int hudCanvasH;
    private int hudAreaX;
    private int hudAreaY;
    private int hudAreaW;
    private int hudAreaH;
    private int hudBarY;
    private int hudGearX;
    private int hudGearY;
    private int hudHideX;
    private int hudHideY;
    private final int[] hudBoxX = new int[OjbsHelper.MAX_MODS];
    private final int[] hudBoxY = new int[OjbsHelper.MAX_MODS];
    private final int[] hudBoxW = new int[OjbsHelper.MAX_MODS];
    private final int[] hudBoxH = new int[OjbsHelper.MAX_MODS];
    private final int[] hudDragStartDx = new int[HUD_SELECT_CAP];
    private final int[] hudDragStartDy = new int[HUD_SELECT_CAP];
    private boolean hudDragging;
    private boolean hudDragArmed;
    private int hudDragMod = -1;
    private int hudGuideX = -1;
    private int hudGuideY = -1;
    private boolean hudSnapEnabled = true;
    private boolean hudGridVisible = true;
    /** 5x5 scale handle on the primary box: drag scales, 0.01 steps, 0.25..5.0. */
    private int hudScaleX = -1;
    private int hudScaleY;
    private boolean hudScaleDrag;
    private int hudScaleMod = -1;
    private float hudScaleStart;
    private int hudScalePressX;
    private int hudInspectorY;
    private int hudPressMod = -1;
    private int hudPressX;
    private int hudPressY;
    private long hudPressMillis;
    private final String[] hudUndo = new String[HUD_UNDO_CAP];
    private int hudUndoCount;
    private final String[] hudRedo = new String[HUD_UNDO_CAP];
    private int hudRedoCount;
    private long hudLastStepMillis;
    private boolean hudLastStepBurst;
    /** Gesture identity for burst folding: same selection keeps folding, a new one pushes. */
    private String hudLastStepKey = "";
    private final String[] hudProfileNames = new String[HUD_PROFILE_CAP];
    private final String[] hudProfileData = new String[HUD_PROFILE_CAP];
    private int hudProfileCount;
    private int hudProfileIndex;
    private int hudPresetIndex;
    private int hudBarBtnX;
    private int hudBarBtnW;
    private int hudProfileRowY;
    private int hudProfileBtnW;
    private int hudBarGap;
    /** Help plate: shown on first open, then only while the ? button is on. */
    private boolean hudHelpVisible = true;
    private boolean hudHelpSeen;
    private long hudHelpSince;
    /** Active 3x3 anchor zone during a drag, -1 when none; the dot grows over 120 ms. */
    private int hudZoneActive = -1;
    private long hudZoneSince;
    /** Scale drag pivots on the box corner captured at press (Lunar's origin - edgeRate*scale). */
    private int hudScalePivotX;
    private int hudScalePivotY;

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
    private int wheelHoleRadius;
    private int wheelRowLo;
    private int wheelRowHi;
    /**
     * Equipped wheel slots, keyed by emote id so a re-pushed table never scrambles them.
     * Page 0 of the wheel shows these eight; pages 1..n browse the table 8 at a time.
     * There is no helper-side equipped model, so the slots live with this screen and every
     * change is also queued as {@code emote|slot<N>|id} for Rust to drain.
     */
    private final String[] wheelSlotIds = new String[WHEEL_SLOTS];
    private boolean wheelSlotsSeeded;
    private int wheelPage;
    private int wheelDragFrom = -1;
    private int wheelDragTo = -1;
    private boolean wheelClicked;
    private int lastMouseX;
    private int lastMouseY;

    // ---- cosmetics tab (research/78) -----------------------------------------------------
    // Parsed once per pushed panel; the getter returns the same String instance until the
    // agent replaces it, so an identity compare is the cheap revision check.
    private final String[] cosIds = new String[COS_MAX_ITEMS];
    private final String[] cosNames = new String[COS_MAX_ITEMS];
    private final String[] cosCategories = new String[COS_MAX_ITEMS];
    private final String[] cosKinds = new String[COS_MAX_ITEMS];
    private final String[] cosColors = new String[COS_MAX_ITEMS];
    private final String[] cosTags = new String[COS_MAX_ITEMS];
    private final boolean[] cosAssetOk = new boolean[COS_MAX_ITEMS];
    private final boolean[] cosOwned = new boolean[COS_MAX_ITEMS];
    private final boolean[] cosFavourite = new boolean[COS_MAX_ITEMS];
    private final boolean[] cosEquipped = new boolean[COS_MAX_ITEMS];
    private final boolean[] cosIsNew = new boolean[COS_MAX_ITEMS];
    private final boolean[] cosAnimated = new boolean[COS_MAX_ITEMS];
    private final boolean[] cosScalable = new boolean[COS_MAX_ITEMS];
    private final long[] cosAcquired = new long[COS_MAX_ITEMS];
    private int cosItemCount;
    private String cosParsedRaw;
    private boolean cosParsed;

    private final int[] cosView = new int[COS_MAX_ITEMS];
    private int cosViewCount;
    private boolean cosViewDirty = true;
    private int cosMode;
    private int cosSort;
    private int cosSubTab;
    private String cosQuery = "";
    private final String[] cosTokens = new String[COS_MAX_TOKENS];
    private int cosTokenCount;
    private boolean cosAnimatedOnly;
    private boolean cosScalableOnly;
    private String cosCategoryFilter = "";
    private int cosColourFilter = -1;
    private int cosTagFilter = -1;
    private final String[] cosColourNames = new String[COS_MAX_COLOURS];
    private int cosColourCount;
    private final String[] cosTagNames = new String[COS_MAX_TAGS];
    private int cosTagCount;
    private int cosSelected = -1;
    private int cosHover = -1;

    private final String[] cosCatNames = new String[COS_MAX_CATEGORIES];
    private int cosCatCount;
    private final String[] cosRailLabels = new String[COS_MAX_RAIL];
    private final String[] cosRailFilters = new String[COS_MAX_RAIL];
    private final int[] cosRailDepth = new int[COS_MAX_RAIL];
    private final int[] cosRailCount = new int[COS_MAX_RAIL];
    private final int[] cosRailY = new int[COS_MAX_RAIL];
    private int cosRailRows;
    private int cosRailScroll;
    private int cosRailTop = -1;
    private int cosRailBottom = -1;
    private int cosRailRowH = 12;

    private int cosGridX;
    private int cosGridY;
    private int cosGridW;
    private int cosGridH;
    private int cosCellW;
    private int cosCellH;
    private int cosCols = 1;
    private int cosRowsVisible;
    private int cosRowCount;
    private int cosGridScroll;
    private final int[] cosCellIndex = new int[COS_MAX_CELLS];
    private final int[] cosCellX = new int[COS_MAX_CELLS];
    private final int[] cosCellY = new int[COS_MAX_CELLS];
    private int cosCellCursor;
    private int cosCellScroll = -1;
    private int cosCellCols = -1;

    private int cosDetailX;
    private int cosDetailY;
    private int cosDetailW;
    private int cosDetailH;
    private int cosPreviewX;
    private int cosPreviewY;
    private int cosPreviewW;
    private int cosPreviewH;
    private int cosEquipX;
    private int cosEquipY;
    private int cosEquipW;
    private int cosEquipH;
    private int cosFavX;
    private int cosFavY;
    private int cosFavW;
    private int cosFavH;

    private final int[] cosSubX = new int[COS_SUB_LABELS.length];
    private final int[] cosSubW = new int[COS_SUB_LABELS.length];
    private int cosSubY;
    private final int[] cosModeX = new int[3];
    private final int[] cosModeW = new int[3];
    private int cosModeY;
    private int cosSearchX;
    private int cosSearchY;
    private int cosSearchW;
    private int cosSearchH;
    private int cosSortX;
    private int cosSortY;
    private int cosSortW;
    private int cosSortH;
    private final int[] cosFilterX = new int[4];
    private final int[] cosFilterW = new int[4];
    private int cosFilterY;
    private int cosToolbarBottom;

    private final String[] cosOutfitIds = new String[COS_MAX_OUTFITS];
    private final String[] cosOutfitNames = new String[COS_MAX_OUTFITS];
    private final boolean[] cosOutfitFav = new boolean[COS_MAX_OUTFITS];
    private int cosOutfitCount;
    private int cosOutfitSelected;
    private int cosOutfitScroll;
    private int cosOutfitTop;
    private int cosOutfitRowsVisible;
    private int cosOutfitApplyX;
    private int cosOutfitApplyY;
    private int cosOutfitApplyW;
    private int cosOutfitApplyH;
    private int cosOutfitSaveX;
    private int cosOutfitFavX;
    private int cosOutfitBtnW;

    // ---- Locker: optional getters, optimistic state, preview camera, wardrobe -------------
    // The getter bridge is probed exactly like the staff page: reflection against
    // OjbsHelper.class, cached per mod-table revision for COS_PROBE_TICKS ticks.
    private final java.lang.reflect.Method[] cosGetters =
            new java.lang.reflect.Method[COS_GETTERS];
    private boolean cosGettersProbed;
    private int cosGettersRevision = -1;
    private int cosGettersTick = -COS_PROBE_TICKS;
    private int cosParsedGetterStamp = -1;
    /**
     * Optimistic equip/favourite state written through the edit ring. An override is valid
     * only while {@link #cosRevision} is unchanged: the next catalogue revision invalidates
     * every stamp, so the freshly pushed state wins instead of snapping back mid-frame.
     */
    private int cosRevision;
    private final boolean[] cosEquipOverride = new boolean[COS_MAX_ITEMS];
    private final boolean[] cosFavOverride = new boolean[COS_MAX_ITEMS];
    private final int[] cosOverrideRevision = new int[COS_MAX_ITEMS];
    private final boolean[] cosOutfitFavOverride = new boolean[COS_MAX_OUTFITS];
    private final int[] cosOutfitOverrideRevision = new int[COS_MAX_OUTFITS];
    /** 2D preview camera: yaw/pitch in degrees, zoom multiplier, preset -1 = category. */
    private int cosPreset = -1;
    private float cosYaw;
    private float cosPitch;
    private float cosZoom = 1.0f;
    private boolean cosPreviewDrag;
    private int cosPreviewDragX;
    private int cosPreviewDragY;
    /**
     * 3D preview rows pushed by the agent (Boot.getPreviewQuads), cached per revision. Rows
     * are only used while {@link #cosPreviewBuiltFor} still names the selected item.
     */
    private String[] cosPreviewRows;
    private int cosPreviewRowsRevision = -1;
    private String cosPreviewBuiltFor;
    private String cosPreviewRequestedId;
    private String cosPreviewLastRequest;
    private long cosPreviewRequestMs;
    /** Fields in one preview row: p|order|part|kind|depth + 4 xyz + 4 uv. */
    private static final int COS_PREVIEW_ROW_FIELDS = 25;
    /** Minimum gap between drag/zoom driven preview rebuilds (the ring keeps one request). */
    private static final long COS_PREVIEW_THROTTLE_MS = 120L;
    /** Projected corner scratch buffers (one quad at a time). */
    private final int[] cosProjX = new int[4];
    private final int[] cosProjY = new int[4];
    private final int[] cosProjCross = new int[4];
    private int cosPresetPrevX;
    private int cosPresetPrevY;
    private int cosPresetPrevW;
    private int cosPresetPrevH;
    private int cosPresetNextX;
    private int cosPresetNextY;
    private int cosPresetNextW;
    private int cosPresetNextH;
    private int cosPresetBarY;
    // Wardrobe sub-tab: its own row hit rects so the Outfits page keeps its full-width list.
    private final int[] cosWardRowY = new int[COS_MAX_OUTFITS];
    private int cosWardListX;
    private int cosWardListW;
    private int cosWardRows;
    private int cosWardDetailX;
    private int cosWardDetailW;
    private int cosWardApplyX;
    private int cosWardApplyY;
    private int cosWardApplyW;
    private int cosWardSaveX;
    private int cosWardFavX;

    // ---- focus / hover -------------------------------------------------------------------
    private int focusArea;
    private int focusChip;
    private int hoverTab = -1;
    private int hoverChip = -1;
    private boolean hoverClose;

    // ---- Lunar root: profile rail (research/52 section 3.2) ------------------------------
    private final String[] profileNames = new String[PROFILE_MAX];
    private int profileCount;
    private int profileIndex;
    private int hoverProfile = -1;
    private int hoverPencil = -1;
    private boolean profileEditing;
    private int profileEditIndex = -1;
    private String profileEditText = "";
    private int profileListX;
    private int profileListY;
    private int profileListW;
    private int profileListH;
    private int profileBtnX;
    private int profileBtnSaveY;
    private int profileBtnShareY;
    private int hudEditBtnY;
    private int hudEditBtnW;
    private String toastText = "";
    private int toastUntil;

    // ---- Mods tab: card grid (research/52 section 3.3) -----------------------------------
    private boolean cardCompact;
    private int cardAreaX;
    private int cardAreaY;
    private int cardAreaW;
    private int cardAreaH;
    private int cardScroll;
    private int cardVisibleRows;
    private int cardRowCount;
    private int cardCols = CARD_COLS;
    /** Live card width: 115 at the reference panel, shrunk to keep 3 columns on small ones. */
    private int cardW = CARD_W;
    private final int[] cardX = new int[OjbsHelper.MAX_MODS];
    private final int[] cardY = new int[OjbsHelper.MAX_MODS];
    private final boolean[] modFavourite = new boolean[OjbsHelper.MAX_MODS];
    /** Optional "new" flag from the mod table (7th field); the pill draws only when sent. */
    private final boolean[] modNew = new boolean[OjbsHelper.MAX_MODS];
    private int hoverCard = -1;
    private int hoverCardPill = -1;
    private int hoverCardStar = -1;
    private int hoverCardGear = -1;
    private boolean detailOpen;
    private int layoutBtnX;
    private int layoutBtnY;
    private int layoutBtnW;
    private int layoutBtnH;
    private int categoryFilter;
    private final String[] chipLabels = new String[CHIP_COUNT];
    /** Chip role on the mods toolbar: 0 = all, 1 = new, 2 = category filter. */
    private final int[] chipKind = new int[CHIP_COUNT];
    /** Letter tracking on the mods chips, dropped when the row has to fit a narrow panel. */
    private boolean chipTracked = true;
    private int chipActiveCount = 4;

    // ---- Detail pane packing (research/52 section 3.4) -----------------------------------
    private final int[] optCol = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optRowIndex = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optPackRowA = new int[OjbsHelper.MAX_OPTION_SPECS];
    private final int[] optPackRowB = new int[OjbsHelper.MAX_OPTION_SPECS];
    private int optPackRowCount;
    private int optDescHeight;
    private final String[] wrapScratch = new String[6];
    private int categoryChipCount;

    // ---- Option widgets: dropdown, text edit, keybind capture ----------------------------
    private int dropdownOption = -1;
    private int dropdownX;
    private int dropdownY;
    private int dropdownW;
    private int dropdownH;
    private int dropdownHover = -1;
    private int dropdownScroll;
    /** Search query of the enum popup and the row geometry resolved at draw time. */
    private String dropdownQuery = "";
    private int dropdownSearchY;
    private int dropdownRowTop;
    private int dropdownRows;
    private final String[] dropdownChoices = new String[LIST_CHOICE_CAP];
    private int dropdownChoiceCount;
    private int textOption = -1;
    private String textOptionBuffer = "";
    /** Caret, selection anchor and first visible char of the active text field. */
    private int textCaret;
    private int textAnchor;
    private int textScroll;
    /** Value when editing began, restored on Esc (Lunar's cancel consumer). */
    private String textOriginal = "";
    /** 0 = the option value itself, 1 = the command half of an auto-text row. */
    private int textPart;
    /** Multi-number field being edited and its buffer (index of the active field). */
    private int multiFieldOption = -1;
    private int multiFieldIndex;
    private String multiFieldBuffer = "";
    private final String[] multiScratch = new String[MULTI_FIELD_MAX];
    private int captureOption = -1;
    /** Chord being captured: accumulated modifier flags and value keys (press order). */
    private int captureMods;
    private final int[] captureKeyCodes = new int[MAX_CHORD_KEYS];
    private int captureKeyCount;
    private int resetBtnX;
    private int resetBtnY;
    private int keyIconX;
    private int keyIconY;
    private int posIconX = -1;
    private int posIconY;

    // ---- Settings tab chips (research/52 section 3.5) ------------------------------------
    private int settingsChip;
    private int hoverSettingsChip = -1;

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
        KEY_NAMES[157] = "RCTRL";
        KEY_NAMES[42] = "LSHIFT";
        KEY_NAMES[54] = "RSHIFT";
        KEY_NAMES[56] = "LALT";
        KEY_NAMES[184] = "RALT";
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
            updateHoldState();
            clampScroll();
            consecutiveErrors = 0;
        } catch (Throwable t) {
            onError("update", t);
        }
    }

    @Override
    public void m() {
        if (hudEditMode) {
            hudApplyEntriesToHelper();
            hudApplyRingToHelper();
        }
        capturingKey = false;
        captureOption = -1;
        capturePendingKey = -1;
        resetHoldOption = -1;
        resetHoldFired = false;
        draggingSlider = false;
        dragOption = -1;
        wheelActive = false;
        wheelSector = -1;
        pickerDrag = 0;
        pickerHexEditing = false;
        optionSearchFocused = false;
        dropdownOption = -1;
        textOption = -1;
        profileEditing = false;
        profileEditIndex = -1;
        chatTabEditField = -1;
        OjbsHelper.setChatPeekHeld(false);
        hudDragging = false;
        hudDragArmed = false;
        hudPressMod = -1;
        cosPreviewDrag = false;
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
        webPointerX = mouseX;
        webPointerY = mouseY;

        avp.a(0, 0, this.l, this.m, BACKDROP);
        drawPanel();
        drawHeader();
        drawBody();
        drawFooter();
        drawFocusRing();
        drawToast();
        if (wheelActive) {
            drawEmoteWheel();
        }
    }

    private void drawPanel() {
        // Drop shadow, then the 1 px outline, then the glass fill inset by one.
        for (int i = 3; i >= 1; i--) {
            roundRect(panelX - i, panelY - i + 1, panelW + i * 2, panelH + i * 2,
                    RADIUS_PANEL + i, i == 1 ? SHADOW : (i == 2 ? 0x18000000 : 0x0C000000));
        }
        roundRect(panelX, panelY, panelW, panelH, RADIUS_PANEL, PANEL_BORDER);
        roundRect(panelX + 1, panelY + 1, panelW - 2, panelH - 2, RADIUS_PANEL - 1, PANEL_BG);
        roundRectTop(panelX + 1, panelY + 1, panelW - 2, headerH, RADIUS_PANEL - 1, PANEL_HEADER);
        fill(panelX + RADIUS_PANEL, panelY + 1, panelW - RADIUS_PANEL * 2, 1, PANEL_EDGE);
        fill(panelX + 1, panelY + headerH, panelW - 2, 1, PANEL_DIVIDER);
        if (footerH > 0) {
            fill(panelX + 1, footerY, panelW - 2, 1, PANEL_DIVIDER);
        }
    }

    private void drawHeader() {
        // Lunar's header is the moon glyph plus the LUNAR CLIENT wordmark; the version moved
        // to the profile-rail footer (research/125 section 2).
        int moonSize = Math.max(7, Math.min(9, headerH - 6));
        drawMoonGlyph(panelX + 6, panelY + (headerH - moonSize) / 2, moonSize, WHITE);
        String mark = "LUNAR CLIENT";
        if (tabStartX - (panelX + 20) > this.q.a(mark) + 6) {
            this.q.a(mark, panelX + 20, tabY + (tabH - this.q.a) / 2 + 1, WHITE);
        }
        drawTabs();
        // Close: 16x16 at the header's right, Lunar's exit icon.
        drawCloseBox(closeX, closeY, closeW, hoverClose);
    }

    /**
     * Lunar's close control (128 gallery 02-close.png): a 1 px outlined rounded box with a
     * faint fill and an 8 px X - not a solid chip.
     */
    private void drawCloseBox(int x, int y, int size, boolean hover) {
        roundRect(x, y, size, size, RADIUS_CHIP, hover ? 0x2EFFFFFF : 0x14FFFFFF);
        roundedOutline(x, y, size, size, RADIUS_CHIP, hover ? 0x80FFFFFF : 0x45FFFFFF);
        int cross = Math.max(4, size / 2);
        drawCross(x + (size - cross) / 2, y + (size - cross) / 2, cross,
                hover ? WHITE : 0xFFB8B8B8);
    }

    /**
     * Lunar's mark (128 gallery 02-header.png, official-pvp-mods-modmenu.png): a peaked
     * hexagon outline around the crescent, with a small star in the open corner.
     */
    private void drawMoonGlyph(int x, int y, int size, int argb) {
        int s = Math.max(7, size);
        int roof = Math.max(2, s / 3);
        for (int dy = 0; dy < s; dy++) {
            int inset = dy < roof ? roof - dy : 0;
            fill(x + inset, y + dy, 1, 1, argb);
            fill(x + s - 1 - inset, y + dy, 1, 1, argb);
        }
        fill(x + 1, y + s - 1, s - 2, 1, argb);
        // Crescent: disc rows, with the upper-right edge bitten away.
        int inner = s - 4;
        int r = Math.max(1, inner / 2);
        for (int dy = 0; dy < inner; dy++) {
            int d = Math.abs(dy - r);
            int inset = (d * d + d) / (2 * r);
            int w = inner - inset * 2;
            int cut = dy <= r ? r - dy + 1 : 0;
            fill(x + 2 + inset, y + 2 + dy, Math.max(1, w - cut), 1, argb);
        }
        fill(x + s - 3, y + 2, 1, 1, argb);
        fill(x + s - 4, y + 3, 3, 1, argb);
        fill(x + s - 3, y + 4, 1, 1, argb);
    }

    private void drawTabs() {
        int fh = this.q.a;
        for (int i = 0; i < TABS.length; i++) {
            if (!tabInStrip(i) || !tabVisible(i) || tabW[i] < 4) {
                continue;
            }
            boolean selected = i == selectedTab;
            boolean hover = i == hoverTab;
            // 125: outlined boxes only - no solid pill, no active underline.
            if (hover || selected) {
                roundRect(tabX[i], tabY, tabW[i], tabH, RADIUS_CHIP, selected ? 0x18FFFFFF : 0x0CFFFFFF);
            }
            roundedOutline(tabX[i], tabY, tabW[i], tabH, RADIUS_CHIP,
                    selected ? 0x90FFFFFF : (hover ? 0x60FFFFFF : 0x38FFFFFF));
            String label = fit(tabLabel(i), tabW[i] - 4);
            this.q.a(label, tabX[i] + (tabW[i] - this.q.a(label)) / 2,
                    tabY + (tabH - fh) / 2 + 1,
                    selected ? WHITE : (hover ? TEXT : 0xFF9A9A9A));
        }
        drawTabOverflow();
    }

    /** Overflow box plus its dropdown: HUD, cosmetics, emotes, Apollo and staff live here. */
    private void drawTabOverflow() {
        if (tabOverflowW < 4) {
            return;
        }
        boolean active = !tabInStrip(selectedTab);
        boolean hover = inRect(lastMouseX, lastMouseY, tabOverflowX, tabY, tabOverflowW, tabH);
        if (overflowOpen || hover) {
            roundRect(tabOverflowX, tabY, tabOverflowW, tabH, RADIUS_CHIP,
                    overflowOpen ? 0x18FFFFFF : 0x0CFFFFFF);
        }
        roundedOutline(tabOverflowX, tabY, tabOverflowW, tabH, RADIUS_CHIP,
                overflowOpen ? 0x90FFFFFF : (hover ? 0x60FFFFFF : 0x38FFFFFF));
        String dots = "...";
        this.q.a(dots, tabOverflowX + (tabOverflowW - this.q.a(dots)) / 2,
                tabY + (tabH - this.q.a) / 2 + 1,
                active || overflowOpen ? WHITE : 0xFF9A9A9A);
        if (active) {
            fill(tabOverflowX + tabOverflowW - 5, tabY + tabH - 4, 2, 2, ACCENT);
        }
        if (!overflowOpen || overflowPanelH <= 4) {
            return;
        }
        roundRect(tabOverflowX, overflowPanelY, overflowPanelW, overflowPanelH, RADIUS_CHIP, 0xF01A1818);
        roundedOutline(tabOverflowX, overflowPanelY, overflowPanelW, overflowPanelH,
                RADIUS_CHIP, 0x60FFFFFF);
        for (int i = 0; i < TABS.length; i++) {
            if (overflowRowY[i] < 0) {
                continue;
            }
            boolean sel = i == selectedTab;
            boolean hov = i == overflowHoverTab;
            if (sel || hov) {
                roundRect(tabOverflowX + 1, overflowRowY[i], overflowPanelW - 2,
                        TAB_OVERFLOW_ROW, 2, sel ? 0x2E4F94FC : ROW_HOVER);
            }
            this.q.a(fit(letterSpace(TABS[i].toUpperCase(java.util.Locale.ROOT)), overflowPanelW - 12),
                    tabOverflowX + 6, overflowRowY[i] + 2, sel ? WHITE : TEXT_DIM);
        }
    }

    private void drawBody() {
        if (usesProfileRail()) {
            drawProfileRail();
            switch (selectedTab) {
                case TAB_MODS:
                    drawModsTab();
                    break;
                case TAB_SETTINGS:
                    drawSettingsTab();
                    break;
                case TAB_WAYPOINTS:
                    drawWaypointsTab();
                    break;
                case TAB_STAFF:
                    drawStaffTab();
                    break;
                default:
                    break;
            }
            return;
        }
        // 128 gallery 04-cosmetics-lunarplus.png (Locker): the rail is not a card - its rows
        // sit on the panel, separated from the content by one vertical hairline.
        fill(railX + railW, railY, 1, Math.max(0, railH), LUNAR_HAIRLINE);
        switch (selectedTab) {
            case TAB_HUD:
                drawRailMods();
                if (hudEditMode) {
                    drawHudEditor();
                } else {
                    drawModDetail();
                }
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
            case TAB_WEBUI:
                drawRailWebUi();
                drawWebUiContent();
                break;
            default:
                break;
        }
    }

    private void drawFooter() {
        if (usesProfileRail()) {
            return;
        }
        int statusY = footerY + 5;
        String status = fit(editStatus(), Math.max(1, panelW - 10));
        this.q.a(status, panelX + panelW - 8 - this.q.a(status), statusY,
                OjbsHelper.getModEditCount() > 0 ? OK : TEXT_DISABLED);
        if (!OjbsHelper.settingFooterHints) {
            return;
        }
        String left;
        if (selectedTab == TAB_HUD && hudEditMode) {
            left = "Ctrl+Z/Y undo - R reset - Del hide - L close layout";
        } else if (selectedTab == TAB_HUD || selectedTab == TAB_MODS) {
            left = "L layout - / filter options - TAB focus";
        } else if (selectedTab == TAB_WEBUI && webSubTab == WEB_SUB_SHARE) {
            left = "click the code field - type LCPS - ENTER preview";
        } else if (selectedTab == TAB_WEBUI && webSubTab == WEB_SUB_SKINS) {
            left = "UP/DOWN select - ENTER apply - DEL delete";
        } else {
            left = "RSHIFT close - ESC back - TAB focus";
        }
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
            if (tabW[selectedTab] > 0) {
                ring(tabX[selectedTab], tabY, tabW[selectedTab], tabH);
            } else {
                ring(tabOverflowX, tabY, tabOverflowW, tabH);
            }
            return;
        }
        switch (selectedTab) {
            case TAB_MODS:
                if (focusArea == AREA_SEARCH) {
                    ring(searchX, searchY, searchW, searchH);
                } else if (focusArea == AREA_CHIPS) {
                    ring(chipX[focusChip], chipY[focusChip], chipW[focusChip], CHIP_H);
                } else if (focusArea == AREA_LIST) {
                    int ry = profileListY + 1 + profileIndex * PROFILE_PITCH;
                    ring(profileListX + 1, ry, profileListW - 2, PROFILE_ROW_H);
                } else if (focusArea == AREA_DETAIL) {
                    if (detailOpen) {
                        if (optCount > 0 && optCursor >= 0 && optCursor < optCount && optRowY[optCursor] >= 0) {
                            ring(optCellX[optCursor], optRowY[optCursor], optCellW[optCursor],
                                    OPTION_ROW_H - 1);
                        } else {
                            ring(keyIconX, keyIconY, DETAIL_ICON, DETAIL_ICON);
                        }
                    } else if (selectedMod >= 0 && cardX[selectedMod] >= 0) {
                        int ch = cardCompact ? CARD_H_COMPACT : CARD_H;
                        ring(cardX[selectedMod], cardY[selectedMod], cardW, ch);
                    }
                }
                break;
            case TAB_HUD:
                if (hudEditMode) {
                    if (focusArea == AREA_SEARCH) {
                        ring(searchX, searchY, searchW, searchH);
                    } else if (focusArea == AREA_DETAIL) {
                        ring(hudCanvasX, hudCanvasY, hudCanvasW, hudCanvasH);
                    }
                    break;
                }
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
                    if (optCount > 0 && optCursor >= 0 && optCursor < optCount && optRowY[optCursor] >= 0) {
                        ring(optCellX[optCursor], optRowY[optCursor], optCellW[optCursor],
                                OPTION_ROW_H - 1);
                    } else {
                        ring(keyIconX, keyIconY, DETAIL_ICON, DETAIL_ICON);
                    }
                }
                break;
            case TAB_SETTINGS:
                if (focusArea == AREA_CHIPS) {
                    ring(chipX[focusChip], chipY[focusChip], chipW[focusChip], CHIP_H);
                } else if (focusArea == AREA_LIST) {
                    int ry = profileListY + 1 + profileIndex * PROFILE_PITCH;
                    ring(profileListX + 1, ry, profileListW - 2, PROFILE_ROW_H);
                } else if (focusArea == AREA_SEARCH) {
                    ring(optSearchX, optSearchY, optSearchW, optSearchH);
                } else if (optCursor >= 0 && optCursor < optCount && optRowY[optCursor] >= 0
                        && !optInert[optCursor]) {
                    ring(optCellX[optCursor], optRowY[optCursor], optCellW[optCursor],
                            OPTION_ROW_H - 1);
                } else if (settingCursor >= 0 && settingCursor < OjbsHelper.SETTING_COUNT
                        && settingX[settingCursor] >= 0 && settingsChip == 0) {
                    ring(settingX[settingCursor], settingY[settingCursor],
                            settingW[settingCursor], OPTION_ROW_H - 1);
                }
                break;
            case TAB_WAYPOINTS:
                if (focusArea == AREA_LIST) {
                    int rowPos = -1;
                    for (int i = 0; i < wpOrderCount; i++) {
                        if (wpOrder[i] == wpSelected) {
                            rowPos = i;
                            break;
                        }
                    }
                    int view = Math.max(1, wpListVisibleRows);
                    if (rowPos >= wpListScroll && rowPos < wpListScroll + view) {
                        int ry = wpListY + (rowPos - wpListScroll) * WP_WAYPOINT_ROW_H;
                        ring(wpListX, ry, Math.max(1, wpListW - 4), WP_WAYPOINT_ROW_H - 2);
                    }
                } else if (focusArea == AREA_DETAIL && wpPane == WP_PANE_WAYPOINT
                        && wpField >= WP_FIELD_NAME && wpField <= WP_FIELD_COLOR) {
                    ring(wpFieldX[wpField], wpFieldY[wpField],
                            wpFieldW[wpField], wpFieldH[wpField]);
                }
                break;
            case TAB_STAFF:
                if (focusArea == AREA_LIST) {
                    int ry = profileListY + 1 + profileIndex * PROFILE_PITCH;
                    ring(profileListX + 1, ry, profileListW - 2, PROFILE_ROW_H);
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
            case TAB_COSMETICS:
                if (focusArea == AREA_SEARCH) {
                    ring(cosSearchX, cosSearchY, cosSearchW, cosSearchH);
                } else if (focusArea == AREA_DETAIL && cosDetailW > 0) {
                    ring(cosDetailX, cosDetailY, cosDetailW, cosDetailH);
                } else if (cosCellW > 0) {
                    boolean ringed = false;
                    for (int slot = 0; slot < COS_MAX_CELLS; slot++) {
                        if (cosCellIndex[slot] == cosSelected) {
                            ring(cosCellX[slot], cosCellY[slot], cosCellW, cosCellH);
                            ringed = true;
                            break;
                        }
                    }
                    if (!ringed) {
                        ring(cosGridX, cosGridY, cosGridW, cosGridH);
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
    // Profile rail (Lunar root, research/52 section 3.2)
    // ======================================================================================

    private void drawProfileRail() {
        int panelBottom = panelY + panelH;
        int railWClamped = Math.min(RAIL_W, panelW);
        // 128 gallery 02-rail.png: no card behind the rows - full-bleed bands with a hairline
        // under each, and one vertical hairline on the rail's right edge down the body.
        fill(profileListX + profileListW, bodyY, 1,
                Math.max(0, panelY + panelH - bodyY), LUNAR_HAIRLINE);
        for (int i = 0; i < profileCount; i++) {
            int ry = profileListY + 1 + i * PROFILE_PITCH;
            if (ry + PROFILE_ROW_H > profileListY + profileListH) {
                break;
            }
            boolean selected = i == profileIndex;
            boolean hover = i == hoverProfile;
            // 125: full-bleed band, neutral selected fill (Lunar #4F5154), hairline under it.
            if (selected || hover) {
                fill(profileListX, ry, profileListW, PROFILE_ROW_H,
                        selected ? 0x5C4F5154 : ROW_HOVER);
            }
            fill(profileListX, ry + PROFILE_ROW_H, profileListW, 1, LUNAR_HAIRLINE);
            drawProfileGlyph(i, profileListX + 3, ry + 3, selected ? WHITE : TEXT_DIM);
            int pencilX = profileListX + PROFILE_PENCIL_X;
            int labelX = profileListX + 13;
            int labelW = Math.max(1, pencilX - labelX - 2);
            if (profileEditing && i == profileEditIndex) {
                String shown = profileEditText + ((tick / 10) % 2 == 0 ? "_" : "");
                this.q.a(fit(shown, labelW), labelX, ry + 3, WHITE);
            } else {
                this.q.a(fit(letterSpace(profileNames[i]), labelW), labelX, ry + 3,
                        selected ? WHITE : TEXT_DIM);
            }
            drawPencil(pencilX, ry + 3, hoverPencil == i ? WHITE : TEXT_DISABLED);
        }

        // Footer: three stacked full-rail-width buttons directly on the rail (no extra card):
        // PROFILE SHARING and SAVE AS NEW PROFILE outlined, EDIT HUD LAYOUT filled blue.
        drawRailButton(profileBtnShareY, "PROFILE SHARING", 0, 0x40FFFFFF, TEXT_DIM);
        drawRailButton(profileBtnSaveY, "SAVE AS NEW PROFILE", 0, 0x40FFFFFF, TEXT_DIM);
        drawRailButton(hudEditBtnY, "EDIT HUD LAYOUT", RAIL_BUTTON_ACCENT, 0, WHITE);

        // Pending edits and the version line (moved out of the header) above the buttons.
        String status = fit(editStatus(), railWClamped - 6);
        this.q.a(status, panelX + 3, panelBottom - 58,
                OjbsHelper.getModEditCount() > 0 ? OK : TEXT_DISABLED);
        String version = "v" + OjbsHelper.VERSION;
        this.q.a(version, panelX + Math.max(3, railWClamped - 3 - this.q.a(version)),
                panelBottom - 68, TEXT_DISABLED);
    }

    /** One full-rail-width button; {@code fillArgb} 0 keeps it outlined. */
    private void drawRailButton(int y, String label, int fillArgb, int outlineArgb, int textArgb) {
        int x = profileBtnX;
        int w = hudEditBtnW;
        int h = PROFILE_BTN_H;
        boolean hover = inRect(lastMouseX, lastMouseY, x, y, w, h);
        roundRect(x, y, w, h, RADIUS_CHIP,
                fillArgb != 0 ? fillArgb : (hover ? 0x26FFFFFF : 0x0FFFFFFF));
        roundedOutline(x, y, w, h, RADIUS_CHIP, hover ? 0x80FFFFFF : outlineArgb);
        String text = letterSpace(label);
        if (this.q.a(text) > w - 4) {
            text = label;
        }
        text = fit(text, w - 4);
        this.q.a(text, x + (w - this.q.a(text)) / 2, y + 2, hover ? WHITE : textArgb);
    }

    /** 8x8 monochrome leading glyph per profile row: head, swords, star, then a diamond. */
    private void drawProfileGlyph(int index, int x, int y, int argb) {
        int kind = index == 0 ? 0 : (index % 3);
        switch (kind) {
            case 0:
                fill(x + 2, y, 4, 4, argb);
                fill(x + 1, y + 5, 6, 2, argb);
                break;
            case 1:
                for (int i = 0; i < 6; i++) {
                    fill(x + i, y + 5 - i, 1, 1, argb);
                    fill(x + 5 - i, y + 5 - i, 1, 1, argb);
                }
                fill(x, y + 6, 2, 1, argb);
                fill(x + 6, y + 6, 2, 1, argb);
                break;
            case 2:
                drawStar(x + 1, y + 1, 6, argb);
                break;
            default:
                fill(x + 3, y + 1, 2, 6, argb);
                fill(x + 1, y + 3, 6, 2, argb);
                break;
        }
    }

    /** Small 8x8 pencil glyph for the profile rows. */
    private void drawPencil(int x, int y, int argb) {
        for (int i = 0; i < 6; i++) {
            fill(x + i, y + 6 - i, 1, 1, argb);
            fill(x + i + 1, y + 6 - i, 1, 1, argb);
        }
        fill(x + 6, y, 2, 2, argb);
    }

    /** Lunar draws profile labels letter-spaced ("A B C"); the font here has no tracking. */
    private String letterSpace(String text) {
        if (text == null || text.length() <= 1) {
            return text == null ? "" : text;
        }
        StringBuilder sb = new StringBuilder(text.length() * 2);
        for (int i = 0; i < text.length(); i++) {
            if (i > 0) {
                sb.append(' ');
            }
            sb.append(text.charAt(i));
        }
        return sb.toString();
    }

    private void toast(String message) {
        toastText = message == null ? "" : message;
        toastUntil = tick + TOAST_TICKS;
    }

    private void drawToast() {
        if (toastText.length() == 0 || tick > toastUntil) {
            return;
        }
        int w = this.q.a(toastText) + 12;
        int x = panelX + (panelW - w) / 2;
        int y = panelY + panelH - 24;
        roundRect(x, y, w, 14, RADIUS_CHIP, 0xE01A1818);
        roundedOutline(x, y, w, 14, RADIUS_CHIP, 0x40FFFFFF);
        this.q.a(toastText, x + 6, y + 3, TEXT);
    }

    private void profileNew() {
        if (profileCount >= PROFILE_MAX) {
            toast("Profile list full");
            return;
        }
        profileNames[profileCount] = "Profile " + (profileCount + 1);
        profileCount++;
        profileIndex = profileCount - 1;
        OjbsHelper.setProfileName(profileNames[profileIndex]);
    }

    private void profileSwitch(int index) {
        if (index < 0 || index >= profileCount) {
            return;
        }
        profileIndex = index;
        OjbsHelper.setProfileName(profileNames[index]);
        profileEditing = false;
        profileEditIndex = -1;
    }

    private void profileBeginRename(int index) {
        if (index < 0 || index >= profileCount) {
            return;
        }
        profileEditing = true;
        profileEditIndex = index;
        profileEditText = profileNames[index] == null ? "" : profileNames[index];
    }

    private void profileCommitRename() {
        if (!profileEditing || profileEditIndex < 0 || profileEditIndex >= profileCount) {
            profileEditing = false;
            profileEditIndex = -1;
            return;
        }
        String name = profileEditText == null ? "" : profileEditText.trim();
        if (name.length() == 0) {
            name = "Profile " + (profileEditIndex + 1);
        }
        profileNames[profileEditIndex] = name;
        if (profileEditIndex == profileIndex) {
            OjbsHelper.setProfileName(name);
        }
        profileEditing = false;
        profileEditIndex = -1;
    }

    private boolean profileRailClick(int mouseX, int mouseY, int mouseButton) {
        for (int i = 0; i < profileCount; i++) {
            int ry = profileListY + 1 + i * PROFILE_PITCH;
            if (inRect(mouseX, mouseY, profileListX + PROFILE_PENCIL_X, ry, 10, PROFILE_ROW_H)) {
                profileBeginRename(i);
                focusArea = AREA_LIST;
                return true;
            }
            if (inRect(mouseX, mouseY, profileListX, ry, profileListW, PROFILE_ROW_H)) {
                if (profileEditing) {
                    profileCommitRename();
                }
                profileSwitch(i);
                focusArea = AREA_LIST;
                return true;
            }
        }
        if (profileRailButtonClick(mouseX, mouseY, profileBtnShareY)) {
            openSharePage();
            return true;
        }
        if (profileRailButtonClick(mouseX, mouseY, profileBtnSaveY)) {
            profileNew();
            return true;
        }
        if (profileRailButtonClick(mouseX, mouseY, hudEditBtnY)) {
            switchTab(TAB_HUD);
            hudOpenEditor();
            return true;
        }
        if (inRect(mouseX, mouseY, profileListX, profileListY, profileListW, profileListH)
                || inRect(mouseX, mouseY, panelX, panelY + panelH - 70, Math.min(RAIL_W, panelW), 56)) {
            focusArea = AREA_LIST;
            return true;
        }
        return false;
    }

    private boolean profileRailButtonClick(int mouseX, int mouseY, int buttonY) {
        return inRect(mouseX, mouseY, profileBtnX, buttonY, hudEditBtnW, PROFILE_BTN_H);
    }

    // ======================================================================================
    // Rail: search, chips, sort, mod rows
    // ======================================================================================

    private void drawRailMods() {
        int fh = this.q.a;
        boolean searchFocus = focusArea == AREA_SEARCH;
        if (searchY + searchH <= railY + railH) {
            roundRect(searchX, searchY, searchW, searchH, RADIUS_CHIP, SEARCH_FILL);
            roundedOutline(searchX, searchY, searchW, searchH, RADIUS_CHIP,
                    searchFocus ? ACCENT : SEARCH_BORDER);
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
        for (int i = 0; i < chipActiveCount; i++) {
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
            this.q.a(fit(chipLabel(i), chipW[i] - 8), chipX[i] + 4, chipY[i] + 3,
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
        if (hoverConflictMod >= 0 && hoverConflictMod < modCount
                && modClashWith[hoverConflictMod] != null
                && modClashWith[hoverConflictMod].length() > 0) {
            drawTooltip("clashes with " + modClashWith[hoverConflictMod], lastMouseX, lastMouseY);
        }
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
            int icon = Math.min(14, Math.max(8, h - 2));
            int by = y + (h - icon) / 2;
            roundRect(rowX + 3, by, icon, icon, 2, badgeColor(modIds[index]));
            String letter = modNames[index].length() > 0
                    ? modNames[index].substring(0, 1).toUpperCase(java.util.Locale.ROOT) : "?";
            this.q.a(letter, rowX + 3 + (icon - this.q.a(letter)) / 2,
                    by + (icon - this.q.a) / 2, 0xFF10141A);
            nameX = rowX + 3 + icon + 3;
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

        if (modNew[index] && right - 18 > nameX + 8) {
            int ny = y + (h - 9) / 2;
            roundRect(right - 18, ny, 18, 9, 4, withAlpha(ACCENT, 0xC0));
            this.q.a("NEW", right - 16, ny + 1, WHITE);
            right -= 21;
        }

        rowKeyW[index] = 0;
        rowKeyX[index] = 0;
        if (modKeybinds[index] != null && modKeybinds[index].length() > 0) {
            String kb = fit(bindDisplay(modKeybinds[index]), 40);
            int kw = this.q.a(kb) + 4;
            if (right - kw > nameX + 8) {
                int ky = y + (h - 12) / 2;
                boolean clash = modClash[index];
                roundRect(right - kw, ky, kw, 12, RADIUS_CHIP, clash ? 0x30D94242 : 0x26FFFFFF);
                this.q.a(kb, right - kw + 2, ky + (12 - this.q.a) / 2,
                        clash ? LUNAR_KEY_CLASH : LUNAR_KEY_TEXT);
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
        if (modClash[index] && modClashWith[index] != null
                && modClashWith[index].length() > 0 && rowKeyW[index] > 0
                && inRect(lastMouseX, lastMouseY,
                rowKeyX[index], y + (h - 12) / 2, rowKeyW[index], 12)) {
            drawKeybindTooltip("Used by " + modClashWith[index], lastMouseX, lastMouseY);
        }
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
        roundRect(x, y, w, h, w / 2, SCROLL_TRACK);
        int thumbH = Math.max(8, h * view / content);
        int max = content - view;
        int thumbY = max <= 0 ? y : y + (h - thumbH) * offset / max;
        roundRect(x, thumbY, w, thumbH, w / 2,
                inRect(lastMouseX, lastMouseY, x, thumbY, w, thumbH) ? SCROLL_THUMB_HOVER : SCROLL_THUMB);
    }

    // ======================================================================================
    // Mods tab: toolbar + card grid (research/52 section 3.3)
    // ======================================================================================

    private void drawModsTab() {
        if (detailOpen && (selectedMod < 0 || selectedMod >= modCount)) {
            detailOpen = false;
        }
        if (detailOpen) {
            drawModDetail();
            return;
        }
        drawModToolbar();
        drawCards();
    }

    private void drawModToolbar() {
        int fh = this.q.a;
        for (int i = 0; i < chipActiveCount; i++) {
            boolean on = isChipOn(i);
            boolean hover = i == hoverChip;
            int base = chipColor(i) & 0x00FFFFFF;
            // 128 gallery 02-toolbar.png: every chip keeps its category colour readable -
            // selection adds the outline instead of dimming the rest to a third.
            roundRect(chipX[i], chipY[i], chipW[i], CHIP_H, RADIUS_CHIP,
                    base | (on ? 0xC8000000 : (hover ? 0xA8000000 : 0x90000000)));
            if (on) {
                roundedOutline(chipX[i], chipY[i], chipW[i], CHIP_H, RADIUS_CHIP, 0x40FFFFFF);
            }
            String label = fit(chipDisplayLabel(i), chipW[i] - 6);
            this.q.a(label, chipX[i] + (chipW[i] - this.q.a(label)) / 2,
                    chipY[i] + (CHIP_H - fh) / 2 + 1, on ? WHITE : 0xB0FFFFFF);
        }
        // 125: Lunar's order, no boxes - nine-dot layout first, then the sort arrows.
        boolean layoutHover = inRect(lastMouseX, lastMouseY, layoutBtnX, layoutBtnY,
                layoutBtnW, layoutBtnH);
        drawLayoutGlyph(layoutBtnX + 3, layoutBtnY + 3, cardCompact, layoutHover ? WHITE : TEXT_DIM);
        boolean sortHover = inRect(lastMouseX, lastMouseY, sortX, sortY, sortW, sortH);
        drawSortArrows(sortX + 3, sortY + 2, sortHover ? WHITE : TEXT_DIM);

        if (searchW > 8) {
            // Lunar's search sits right-aligned in the same row with a lighter fill/border.
            roundRect(searchX, searchY, searchW, searchH, RADIUS_CHIP, SEARCH_FILL);
            roundedOutline(searchX, searchY, searchW, searchH, RADIUS_CHIP,
                    focusArea == AREA_SEARCH ? ACCENT : SEARCH_BORDER);
            drawMagnifier(searchX + 4, searchY + (searchH - 7) / 2,
                    focusArea == AREA_SEARCH ? ACCENT_LIGHT : TEXT_DIM);
            String shown = searchQuery.length() == 0
                    ? "search..." : searchQuery + ((tick / 10) % 2 == 0 ? "_" : "");
            this.q.a(fit(shown, searchW - 15), searchX + 13,
                    searchY + (searchH - this.q.a) / 2 + 1,
                    searchQuery.length() == 0 ? TEXT_DISABLED : TEXT);
        }
    }

    /** Up/down arrows for the sort control (Lunar's order control, research/125 section 4). */
    private void drawSortArrows(int x, int y, int argb) {
        fill(x + 2, y, 1, 1, argb);
        fill(x + 1, y + 1, 3, 1, argb);
        fill(x, y + 2, 5, 1, argb);
        fill(x, y + 5, 5, 1, argb);
        fill(x + 1, y + 6, 3, 1, argb);
        fill(x + 2, y + 7, 1, 1, argb);
    }

    /** The mods chip fill: ALL accent, NEW green, categories steel blue (125 section 4). */
    private int chipColor(int index) {
        if (index <= 0 || chipKind[index] == 0) {
            return CHIP_ALL;
        }
        if (chipKind[index] == 1) {
            return CHIP_NEW;
        }
        return CHIP_CATEGORY[Math.max(0, index - 2) % CHIP_CATEGORY.length];
    }

    private String chipDisplayLabel(int index) {
        String text = chipLabel(index).toUpperCase(java.util.Locale.ROOT);
        return chipTracked ? letterSpace(text) : text;
    }

    /** Nine-dot glyph for the compact-mode button (Lunar's nine-dot menu icon). */
    private void drawLayoutGlyph(int x, int y, boolean compact, int argb) {
        for (int r = 0; r < 3; r++) {
            for (int c = 0; c < 3; c++) {
                fill(x + c * 3, y + r * 3, 2, 2, argb);
            }
        }
    }

    private void drawCards() {
        if (cardAreaH <= 0 || cardAreaW <= 0) {
            return;
        }
        if (visibleCount == 0) {
            this.q.a(fit(searchQuery.length() > 0 ? "No matches" : "No mods", cardAreaW),
                    cardAreaX, cardAreaY + 4, TEXT_DISABLED);
            return;
        }
        for (int r = 0; r < cardVisibleRows; r++) {
            for (int c = 0; c < cardCols; c++) {
                int vi = (cardScroll + r) * cardCols + c;
                if (vi >= visibleCount) {
                    break;
                }
                int index = visible[vi];
                if (cardX[index] >= 0) {
                    drawCard(index);
                }
            }
        }
        drawScrollbar(cardAreaX + cardAreaW - 4, cardAreaY, 4, cardAreaH,
                cardRowCount, cardVisibleRows, cardScroll);
    }

    private void drawCard(int index) {
        int x = cardX[index];
        int y = cardY[index];
        int w = cardW;
        boolean selected = index == selectedMod;
        boolean hover = index == hoverCard;
        if (cardCompact) {
            roundRect(x, y, w, CARD_H_COMPACT, 3, hover ? CARD_HOVER : CARD_FILL_BOTTOM);
            roundedOutline(x, y, w, CARD_H_COMPACT, 3, CARD_BORDER);
            if (selected) {
                roundedOutline(x, y, w, CARD_H_COMPACT, 3, ACCENT);
            }
            drawModGlyph(index, x + 9, y + 11, 10, 0xFFFFFFFF);
            this.q.a(fit(modNames[index], w - 46), x + 20,
                    y + (CARD_H_COMPACT - this.q.a) / 2 + 1,
                    modEnabled[index] ? 0xFFB5B5B5 : TEXT_DISABLED);
            drawCardToggle(x + w - 23, y + 7, modEnabled[index]);
            return;
        }
        // Glass: gradient, overlay wash, hover, then the 1 px light border (125 section 6).
        roundRectGradient(x, y, w, CARD_H, 6, CARD_FILL_TOP, CARD_FILL_BOTTOM);
        roundRect(x, y, w, CARD_H, 6, CARD_OVERLAY);
        if (hover) {
            roundRect(x, y, w, CARD_H, 6, CARD_HOVER);
        }
        roundedOutline(x, y, w, CARD_H, 6, CARD_BORDER);
        if (selected) {
            roundedOutline(x, y, w, CARD_H, 6, 0x804F94FC);
        }
        // Favourite star 11x11 at (x+3, y+3); visible on hover or when set.
        if (hover || modFavourite[index]) {
            drawStar(x + 3, y + 3, 11, modFavourite[index] ? 0xFFFFD24A : TEXT_DISABLED);
        }
        // White vector glyph, no plate (Lunar's 44 px icon at 2 px/unit).
        drawModGlyph(index, x + w / 2, y + 21, 24, 0xFFFFFFFF);
        // Name centred under the glyph.
        String name = fit(modNames[index], w - 8);
        this.q.a(name, x + (w - this.q.a(name)) / 2, y + 55,
                modEnabled[index] ? 0xFFB0B0B0 : TEXT_DIM);
        // OPTIONS strip: always visible, uppercase, divider, gear at the right.
        int optY = y + CARD_H - 40;
        fill(x + 1, optY, w - 2, 20, CARD_OPTIONS_FILL);
        fill(x + 1, optY, w - 2, 1, LUNAR_HAIRLINE);
        String opts = letterSpace("OPTIONS");
        if (this.q.a(opts) > w - 22) {
            opts = "OPTIONS";
        }
        this.q.a(fit(opts, w - 22), x + 5, optY + 6, TEXT_DIM);
        fill(x + w - 16, optY + 4, 1, 12, LUNAR_HAIRLINE);
        drawGearRing(x + w - 13, optY + 6, hoverCardGear == index ? WHITE : TEXT_DIM);
        // Status bar: full width, bottom corners only, uppercase tracked.
        int barY = y + CARD_H - 20;
        int barCol = modEnabled[index] ? STATUS_ENABLED : STATUS_DISABLED;
        roundRect(x, barY, w, 20, 5, barCol);
        fill(x, barY, w, 5, barCol);
        String pill = letterSpace(modEnabled[index] ? "ENABLED" : "DISABLED");
        if (this.q.a(pill) > w - 6) {
            pill = modEnabled[index] ? "ENABLED" : "DISABLED";
        }
        pill = fit(pill, w - 6);
        this.q.a(pill, x + (w - this.q.a(pill)) / 2, barY + 6, WHITE);
        if (hoverCardPill == index) {
            roundedOutline(x, barY, w, 20, 5, 0x60FFFFFF);
        }
    }

    /**
     * White monochrome vector glyph for a mod card (125 section 6: Lunar draws a large glyph,
     * no plate). Shapes are plain quads; the set is bounded and keyed by the mod's name
     * first, then its category, with a wireframe cube as the fallback.
     */
    private void drawModGlyph(int index, int cx, int cy, int size, int argb) {
        int s = Math.max(8, size);
        int x = cx - s / 2;
        int y = cy - s / 2;
        String n = modNames[index] == null ? "" : modNames[index].toLowerCase(java.util.Locale.ROOT);
        String c = modCategories[index] == null ? "" : modCategories[index].toLowerCase(java.util.Locale.ROOT);
        if (n.contains("fps") || n.contains("ping") || n.contains("clock") || n.contains("timer")) {
            drawGlyphGauge(x, y, s, argb);
        } else if (n.contains("cps") || n.contains("click") || n.contains("keystroke")) {
            drawGlyphCursor(x, y, s, argb);
        } else if (n.contains("crosshair") || n.contains("combo") || n.contains("reach")
                || n.contains("hitbox") || c.contains("combat")) {
            drawGlyphCrosshair(x, y, s, argb);
        } else if (n.contains("zoom") || n.contains("gamma") || n.contains("bright")
                || n.contains("fov") || c.contains("render")) {
            drawGlyphEye(x, y, s, argb);
        } else if (n.contains("armor") || n.contains("durability") || n.contains("health")
                || n.contains("shield")) {
            drawGlyphShield(x, y, s, argb);
        } else if (n.contains("potion") || n.contains("effect")) {
            drawGlyphFlask(x, y, s, argb);
        } else if (n.contains("chat") || n.contains("copy")) {
            drawGlyphChat(x, y, s, argb);
        } else if (n.contains("coord") || n.contains("waypoint") || n.contains("spawn")) {
            drawGlyphPin(x, y, s, argb);
        } else if (n.contains("sprint") || n.contains("toggle") || n.contains("sneak")
                || n.contains("speed")) {
            drawGlyphBolt(x, y, s, argb);
        } else if (n.contains("scoreboard") || n.contains("tab") || n.contains("nametag")
                || n.contains("list")) {
            drawGlyphList(x, y, s, argb);
        } else if (n.contains("freelook") || n.contains("camera") || n.contains("perspective")) {
            drawGlyphCamera(x, y, s, argb);
        } else if (c.contains("hud")) {
            drawGlyphBars(x, y, s, argb);
        } else {
            drawGlyphCube(x, y, s, argb);
        }
    }

    private void drawGlyphGauge(int x, int y, int s, int argb) {
        fill(x + s / 4, y + s / 4, s / 2, 1, argb);
        fill(x + s / 4 - 1, y + s / 4 + 1, 1, s / 4, argb);
        fill(x + s / 4 + s / 2, y + s / 4 + 1, 1, s / 4, argb);
        fill(x + s / 2, y + s / 4 + 1, 1, s / 4, argb);
        fill(x + s / 4, y + s / 2 + s / 6, s / 2, 1, argb);
        fill(x + s / 8, y + s / 2 + s / 6 - 1, 1, 1, argb);
        fill(x + s - s / 8 - 1, y + s / 2 + s / 6 - 1, 1, 1, argb);
    }

    private void drawGlyphCursor(int x, int y, int s, int argb) {
        int h = Math.max(5, s * 3 / 4);
        for (int i = 0; i < h; i++) {
            fill(x + s / 4 + i / 2, y + i, 1, 1, argb);
        }
        fill(x + s / 4, y + h, s / 3, 1, argb);
        fill(x + s / 4 + s / 3, y + h - 1, 1, 2, argb);
    }

    private void drawGlyphCrosshair(int x, int y, int s, int argb) {
        int m = s / 2;
        fill(x + m, y, 1, s / 3, argb);
        fill(x + m, y + s - s / 3, 1, s / 3, argb);
        fill(x, y + m, s / 3, 1, argb);
        fill(x + s - s / 3, y + m, s / 3, 1, argb);
        fill(x + m - 1, y + m - 1, 2, 2, argb);
    }

    private void drawGlyphEye(int x, int y, int s, int argb) {
        int m = s / 2;
        fill(x + s / 4, y + m - 2, s / 2, 1, argb);
        fill(x + s / 4, y + m + 1, s / 2, 1, argb);
        fill(x + s / 4 - 1, y + m - 1, 1, 2, argb);
        fill(x + s / 4 + s / 2, y + m - 1, 1, 2, argb);
        fill(x + m - 1, y + m - 1, 2, 2, argb);
    }

    private void drawGlyphShield(int x, int y, int s, int argb) {
        fill(x + s / 4, y + s / 5, s / 2, 1, argb);
        fill(x + s / 4, y + s / 5, 1, s / 2, argb);
        fill(x + s / 4 + s / 2 - 1, y + s / 5, 1, s / 2, argb);
        fill(x + s / 4 + 1, y + s / 5 + s / 2, s / 2 - 2, 1, argb);
        fill(x + s / 4 + 2, y + s / 5 + s / 2 + 1, s / 2 - 4, 1, argb);
        fill(x + s / 2 - 1, y + s / 5 + 2, 2, s / 3, argb);
    }

    private void drawGlyphFlask(int x, int y, int s, int argb) {
        fill(x + s / 2 - 1, y + s / 5, 2, s / 4, argb);
        fill(x + s / 2 - 3, y + s / 5 + s / 4, 6, 1, argb);
        fill(x + s / 2 - 4, y + s / 5 + s / 4 + 1, 1, s / 3, argb);
        fill(x + s / 2 + 3, y + s / 5 + s / 4 + 1, 1, s / 3, argb);
        fill(x + s / 2 - 3, y + s / 5 + s / 4 + s / 3, 6, 1, argb);
        fill(x + s / 2 - 2, y + s / 5 + s / 4 + 3, 4, 2, argb);
    }

    private void drawGlyphChat(int x, int y, int s, int argb) {
        fill(x + s / 4, y + s / 4, s / 2, 1, argb);
        fill(x + s / 4, y + s / 4 + s / 3 - 1, s / 2, 1, argb);
        fill(x + s / 4, y + s / 4, 1, s / 3, argb);
        fill(x + s / 4 + s / 2 - 1, y + s / 4, 1, s / 3, argb);
        fill(x + s / 4 + 1, y + s / 4 + s / 3, 2, 2, argb);
        fill(x + s / 4 + 2, y + s / 4 + 2, s / 2 - 4, 1, argb);
    }

    private void drawGlyphPin(int x, int y, int s, int argb) {
        int m = s / 2;
        roundRect(x + m - 2, y + s / 5, 4, 4, 2, argb);
        fill(x + m - 1, y + s / 5 + 4, 2, s / 3, argb);
        fill(x + m - 3, y + s / 5 + s / 3 + 3, 6, 1, argb);
    }

    private void drawGlyphBolt(int x, int y, int s, int argb) {
        int m = s / 2;
        fill(x + m, y + s / 5, s / 3, 2, argb);
        fill(x + m - 3, y + s / 5 + 2, s / 3, 2, argb);
        fill(x + m - 5, y + s / 5 + 4, s / 3, 2, argb);
        fill(x + m - 1, y + s / 5 + 6, 2, s / 4, argb);
    }

    private void drawGlyphList(int x, int y, int s, int argb) {
        for (int r = 0; r < 3; r++) {
            fill(x + s / 5, y + s / 4 + r * 3, 2, 2, argb);
            fill(x + s / 5 + 4, y + s / 4 + r * 3 + 1, s / 2, 1, argb);
        }
    }

    private void drawGlyphCamera(int x, int y, int s, int argb) {
        int w = s * 2 / 3;
        fill(x + s / 6, y + s / 3, w, 1, argb);
        fill(x + s / 6, y + s / 3 + s / 3 - 1, w, 1, argb);
        fill(x + s / 6, y + s / 3, 1, s / 3, argb);
        fill(x + s / 6 + w - 1, y + s / 3, 1, s / 3, argb);
        fill(x + s / 3, y + s / 4, s / 4, 2, argb);
        fill(x + s / 2 - 1, y + s / 2, 2, 2, argb);
    }

    private void drawGlyphBars(int x, int y, int s, int argb) {
        fill(x + s / 4, y + s / 2, 2, s / 4, argb);
        fill(x + s / 2 - 1, y + s / 3, 2, s / 3, argb);
        fill(x + s - s / 4 - 2, y + s / 5, 2, s - s / 5 - s / 4, argb);
    }

    private void drawGlyphCube(int x, int y, int s, int argb) {
        int m = s / 2;
        int top = y + s / 5;
        int mid = top + s / 5;
        int bot = mid + s / 4;
        fill(x + m - 1, top, 2, 1, argb);
        fill(x + m - s / 4, mid, s / 4, 1, argb);
        fill(x + m + 1, mid, s / 4, 1, argb);
        fill(x + m - s / 4, mid, 1, bot - mid, argb);
        fill(x + m + s / 4 - 1, mid, 1, bot - mid, argb);
        fill(x + m, mid, 1, bot - mid + 1, argb);
        fill(x + m - s / 4, bot, s / 2, 1, argb);
    }

    /** 8x8 gear ring for the card OPTIONS strip (the 4x4 detail gear is too small there). */
    private void drawGearRing(int x, int y, int argb) {
        fill(x + 2, y, 4, 1, argb);
        fill(x + 2, y + 7, 4, 1, argb);
        fill(x, y + 2, 1, 4, argb);
        fill(x + 7, y + 2, 1, 4, argb);
        fill(x + 1, y + 1, 2, 1, argb);
        fill(x + 5, y + 1, 2, 1, argb);
        fill(x + 1, y + 6, 2, 1, argb);
        fill(x + 5, y + 6, 2, 1, argb);
        fill(x + 1, y + 2, 1, 4, argb);
        fill(x + 6, y + 2, 1, 4, argb);
    }

    /** 14 px tall switch used by the option rows and compact cards. */
    private void drawSwitch(int x, int y, boolean on) {
        roundRect(x, y, 16, 8, 4, on ? SWITCH_ON : SWITCH_OFF);
        roundRect(on ? x + 9 : x + 1, y + 1, 6, 6, 3, KNOB_COLOR);
    }

    private void drawCardToggle(int x, int y, boolean on) {
        roundRect(x, y, 14, 8, 4, on ? SWITCH_ON : SWITCH_OFF);
        roundRect(on ? x + 7 : x + 1, y + 1, 6, 6, 3, KNOB_COLOR);
    }

    private void drawStar(int x, int y, int size, int argb) {
        int mid = size / 2;
        fill(x + mid, y, 1, size, argb);
        fill(x, y + mid, size, 1, argb);
        for (int i = 0; i < mid; i++) {
            fill(x + mid - i, y + mid - i, 1, 1, argb);
            fill(x + mid + i, y + mid - i, 1, 1, argb);
            fill(x + mid - i, y + mid + i, 1, 1, argb);
            fill(x + mid + i, y + mid + i, 1, 1, argb);
        }
    }

    /** Row-by-row rounded gradient; two rows per quad keeps the quad count sane. */
    private void roundRectGradient(int x, int y, int w, int h, int radius, int top, int bottom) {
        if (w <= 0 || h <= 0) {
            return;
        }
        int r = Math.min(radius, Math.min(w / 2, h / 2));
        for (int dy = 0; dy < h; dy += 2) {
            int inset = 0;
            if (dy < r) {
                inset = cornerInset(r, dy);
            } else if (dy >= h - r) {
                inset = cornerInset(r, h - 1 - dy);
            }
            fill(x + inset, y + dy, w - inset * 2, Math.min(2, h - dy),
                    lerpArgb(top, bottom, dy, Math.max(1, h - 1)));
        }
    }

    private static int lerpArgb(int from, int to, int step, int steps) {
        int a = lerpChannel((from >>> 24) & 0xFF, (to >>> 24) & 0xFF, step, steps);
        int r = lerpChannel((from >>> 16) & 0xFF, (to >>> 16) & 0xFF, step, steps);
        int g = lerpChannel((from >>> 8) & 0xFF, (to >>> 8) & 0xFF, step, steps);
        int b = lerpChannel(from & 0xFF, to & 0xFF, step, steps);
        return (a << 24) | (r << 16) | (g << 8) | b;
    }

    private static int lerpChannel(int from, int to, int step, int steps) {
        return from + (to - from) * step / Math.max(1, steps);
    }

    // ======================================================================================
    // Detail pane
    // ======================================================================================

    private void drawModDetail() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int h = contentH;
        if (selectedMod < 0 || selectedMod >= modCount) {
            this.q.a("Select a mod", x + 6, y + 6, TEXT_DIM);
            return;
        }
        if (w < 60 || h < 40) {
            this.q.a(fit(modNames[selectedMod], Math.max(1, w)), x + 2, y + 2, TEXT);
            return;
        }
        // Header 25 high (radius 8 top), body radius 12 bottom, divider at y+24.
        roundRect(x, y, w, h, RADIUS_RAIL, 0x40000000);
        roundRectTop(x, y, w, DETAIL_HEADER_H, RADIUS_RAIL, 0x30FFFFFF);
        fill(x + 1, y + DETAIL_HEADER_H - 1, w - 2, 1, PANEL_DIVIDER);

        // Back chevron 8x8 at (x+7, y+4); hit box y+3..y+21 for x <= 25.
        backX = x + 7;
        backY = y + 4;
        backW = 8;
        backH = 8;
        drawChevron(backX, backY, TEXT_DIM);

        // Right icon row at y+6: reset defaults 14x14 at x+w-22, reset position (HUD only),
        // keybind, then the option search to their left (research/52 3.4).
        resetBtnX = x + w - 22;
        resetBtnY = y + 6;
        keyIconY = y + 6;
        if (selectedTab == TAB_HUD) {
            posIconX = resetBtnX - 18;
            posIconY = y + 6;
            keyIconX = resetBtnX - 36;
        } else {
            posIconX = -1;
            keyIconX = resetBtnX - 18;
        }
        int searchRight = keyIconX - 4;
        optSearchW = Math.min(OPT_SEARCH_W, Math.max(20, searchRight - (x + 34)));
        optSearchX = searchRight - optSearchW;
        optSearchY = y + 6;
        optSearchH = OPT_SEARCH_H;
        drawResetGlyph(resetBtnX, resetBtnY);
        if (posIconX >= 0) {
            drawCrosshairGlyph(posIconX, posIconY);
        }
        drawKeyGlyph(keyIconX, keyIconY,
                capturingKey ? ACCENT : (conflictName.length() > 0 ? WARN : TEXT_DIM));
        drawOptionSearch();

        // Title at (x+30, y+7), upper-cased and letter-spaced.
        String title = letterSpace(modNames[selectedMod].toUpperCase(java.util.Locale.ROOT));
        this.q.a(fit(title, Math.max(1, optSearchX - (x + 32))), x + 30, y + 7, TEXT);

        // Description block wrapped at width-12, 8 px pitch from y+28, divider under it.
        int descLines = wrapInto(detailMeta(), w - 12, wrapScratch);
        int descY = y + 28;
        for (int i = 0; i < descLines; i++) {
            this.q.a(wrapScratch[i], x + 6, descY, TEXT_DIM);
            descY += 8;
        }
        optDescHeight = descLines * 8 + 4;
        fill(x + 4, y + 27 + descLines * 8, w - 8, 1, PANEL_DIVIDER);

        drawOptions(x, optionTop, w, optionBottom);
        drawDropdown();
        if (inRect(lastMouseX, lastMouseY, resetBtnX, resetBtnY, DETAIL_ICON, DETAIL_ICON)) {
            drawTooltip("reset defaults", lastMouseX, lastMouseY);
        } else if (posIconX >= 0 && inRect(lastMouseX, lastMouseY, posIconX, posIconY,
                DETAIL_ICON, DETAIL_ICON)) {
            drawTooltip("reset position", lastMouseX, lastMouseY);
        } else if (inRect(lastMouseX, lastMouseY, keyIconX, keyIconY, DETAIL_ICON, DETAIL_ICON)) {
            String hint = capturingKey ? "press a key"
                    : (conflictName.length() > 0 ? "clashes with " + conflictName
                            : "change keybind (RMB reset)");
            drawTooltip(hint, lastMouseX, lastMouseY);
        }
    }

    private String detailMeta() {
        String meta = modOptionCounts[selectedMod] + " options - " + modCategories[selectedMod];
        if (capturingKey) {
            meta += " - press a key";
        } else if (modKeybinds[selectedMod] != null && modKeybinds[selectedMod].length() > 0) {
            meta += " - bind " + bindDisplay(modKeybinds[selectedMod]) + " (RMB reset)";
        }
        if (conflictName.length() > 0) {
            meta += " - clashes with " + conflictName;
        }
        return meta;
    }

    /** Greedy word wrap into the shared scratch; returns the line count. */
    private int wrapInto(String text, int maxWidth, String[] out) {
        if (text == null || maxWidth <= 0 || out.length == 0) {
            return 0;
        }
        int n = 0;
        String rest = text.trim();
        while (rest.length() > 0 && n < out.length) {
            if (this.q.a(rest) <= maxWidth) {
                out[n++] = rest;
                break;
            }
            int cut = rest.length();
            while (cut > 1 && this.q.a(rest.substring(0, cut)) > maxWidth) {
                cut--;
            }
            int space = rest.lastIndexOf(' ', cut);
            if (space > 0) {
                cut = space;
            }
            out[n++] = rest.substring(0, cut);
            rest = rest.substring(cut).trim();
        }
        return n;
    }

    private void drawChevron(int x, int y, int argb) {
        for (int i = 0; i < 4; i++) {
            fill(x + i, y + 3 - i, 1, 1, argb);
            fill(x + i, y + 4 + i, 1, 1, argb);
        }
    }

    private void drawChevronDown(int x, int y, int argb) {
        fill(x, y, 5, 1, argb);
        fill(x + 1, y + 1, 3, 1, argb);
        fill(x + 2, y + 2, 1, 1, argb);
    }

    private void drawChevronUp(int x, int y, int argb) {
        fill(x + 2, y, 1, 1, argb);
        fill(x + 1, y + 1, 3, 1, argb);
        fill(x, y + 2, 5, 1, argb);
    }

    /** Circular-arrow reset glyph in the 14x14 header slot. */
    private void drawResetGlyph(int x, int y) {
        int cx = x + 7;
        int cy = y + 7;
        int r = 5;
        for (int deg = 40; deg <= 320; deg += 14) {
            double rad = Math.toRadians(deg);
            fill(cx + (int) Math.round(r * Math.cos(rad)),
                    cy + (int) Math.round(r * Math.sin(rad)), 1, 1, TEXT_DIM);
        }
        fill(cx + 3, cy - 5, 4, 1, TEXT_DIM);
        fill(cx + 5, cy - 4, 2, 2, TEXT_DIM);
    }

    /** 8x8 circular-arrow reset for keybind chips (the header glyph is 14x14). */
    private void drawKeyResetGlyph(int x, int y) {
        int cx = x + 4;
        int cy = y + 5;
        int r = 3;
        for (int deg = 45; deg <= 315; deg += 15) {
            double rad = Math.toRadians(deg);
            fill(cx + (int) Math.round(r * Math.cos(rad)),
                    cy + (int) Math.round(r * Math.sin(rad)), 1, 1, TEXT_DIM);
        }
        fill(cx + 1, cy - 4, 3, 1, TEXT_DIM);
        fill(cx + 3, cy - 3, 1, 2, TEXT_DIM);
    }

    /** Small key glyph: ring plus shaft, in the 14x14 header slot. */
    private void drawKeyGlyph(int x, int y, int argb) {
        roundedOutline(x + 1, y + 4, 7, 7, 3, argb);
        fill(x + 8, y + 6, 5, 1, argb);
        fill(x + 11, y + 7, 1, 2, argb);
        fill(x + 9, y + 7, 1, 1, argb);
    }

    /** Position-reset glyph: four ticks around a centre dot. */
    private void drawCrosshairGlyph(int x, int y) {
        int cx = x + 6;
        int cy = y + 6;
        fill(cx, cy, 2, 2, TEXT_DIM);
        fill(cx, cy - 5, 2, 3, TEXT_DIM);
        fill(cx, cy + 4, 2, 3, TEXT_DIM);
        fill(cx - 5, cy, 3, 2, TEXT_DIM);
        fill(cx + 4, cy, 3, 2, TEXT_DIM);
    }

    /** Per-mod option filter field, in the detail header (Lunar's 100x14 search). */
    private void drawOptionSearch() {
        if (optSearchW <= 8) {
            return;
        }
        roundRect(optSearchX, optSearchY, optSearchW, optSearchH, RADIUS_CHIP, SEARCH_FILL);
        roundedOutline(optSearchX, optSearchY, optSearchW, optSearchH, RADIUS_CHIP,
                optionSearchFocused ? ACCENT : SEARCH_BORDER);
        drawMagnifier(optSearchX + 4, optSearchY + (optSearchH - 7) / 2,
                optionSearchFocused ? ACCENT_LIGHT : TEXT_DISABLED);
        String shown;
        if (optionQuery.length() == 0) {
            shown = "search options";
        } else {
            shown = optionQuery + (optionSearchFocused && (tick / 10) % 2 == 0 ? "_" : "");
        }
        this.q.a(fit(shown, optSearchW - 16), optSearchX + 13,
                optSearchY + (optSearchH - this.q.a) / 2 + 1,
                optionQuery.length() == 0 ? TEXT_DISABLED : TEXT);
    }

    private void drawOptions(int x, int top, int w, int bottom) {
        ensureOptFilter();
        if (optCount == 0) {
            this.q.a(selectedTab == TAB_SETTINGS ? "No options pushed for this page" : "No options",
                    x + DETAIL_INDENT, top + 2, TEXT_DIM);
            return;
        }
        if (optFilterCount == 0) {
            this.q.a(fit("No options match \"" + optionQuery + "\"", w), x + DETAIL_INDENT,
                    top + 2, TEXT_DIM);
            return;
        }
        for (int r = 0; r < optVisibleRows; r++) {
            int row = optScroll + r;
            if (row >= optPackRowCount) {
                break;
            }
            int a = optPackRowA[row];
            int b = optPackRowB[row];
            if (a >= 0) {
                drawOptionCell(a);
            }
            if (b >= 0) {
                drawOptionCell(b);
            }
        }
        drawScrollbar(x + w - 6, top, 4, Math.max(0, bottom - top),
                optPackRowCount, optVisibleRows, optScroll);
    }

    /** One packed option: 15 px indent, Lunar label colour, widget on the right of the cell. */
    private void drawOptionCell(int i) {
        int y = optRowY[i];
        if (y < 0) {
            return;
        }
        int x = optCellX[i];
        int w = optCellW[i];
        if (optHeader[i]) {
            // Section header: letter-spaced accent label with a hairline running to the edge.
            int midY = y + (OPTION_ROW_H - this.q.a) / 2;
            String label = letterSpace(optLabel[i].toUpperCase(java.util.Locale.ROOT));
            String shown = fit(label, Math.max(1, w - DETAIL_INDENT * 2));
            this.q.a(shown, x + DETAIL_INDENT, midY, ACCENT_LIGHT);
            int lineX = x + DETAIL_INDENT + this.q.a(shown) + 6;
            if (lineX < x + w - 8) {
                fill(lineX, y + OPTION_ROW_H / 2, x + w - 8 - lineX, 1, 0x30FFFFFF);
            }
            return;
        }
        boolean inert = optInert[i];
        boolean focused = !inert && focusArea == AREA_DETAIL && i == optCursor;
        int headH = Math.min(OPTION_ROW_H, optRowH[i]);
        if (!inert && (i == hoverOption || focused)) {
            roundRect(x + 1, y, w - 2, headH - 1, RADIUS_ROW,
                    focused ? ROW_SELECTED : ROW_HOVER);
            if (focused) {
                roundRect(x + 1, y, 2, headH - 1, 1, ACCENT);
            }
        }
        int midY = y + (OPTION_ROW_H - this.q.a) / 2;
        if (optDepth[i] > 0) {
            // Indent guide: one faint hairline per ancestor level, left of the cell.
            for (int level = optDepth[i]; level > 0; level--) {
                fill(x - DETAIL_INDENT / 2 - 1 - (level - 1) * DETAIL_INDENT, y, 1,
                        OPTION_ROW_H, 0x18FFFFFF);
            }
        }
        int labelX = x + DETAIL_INDENT;
        int labelRight = optWidgetX[i] - 4;
        boolean selfLabel = optType[i] == TYPE_BOOLEAN || optType[i] == TYPE_TRI_STATE
                || optType[i] == TYPE_INT || optType[i] == TYPE_FLOAT
                || optType[i] == TYPE_AUTOTEXT || optType[i] == TYPE_SOUND
                || isCollectionType(i);
        if (!selfLabel) {
            this.q.a(fit(optLabel[i], Math.max(1, labelRight - labelX)), labelX, midY,
                    inert ? TEXT_DISABLED : LUNAR_OPTION_LABEL);
        }
        if (optWidgetW[i] <= 0 && optType[i] != TYPE_COLOR) {
            return;
        }

        if (optType[i] == TYPE_BOOLEAN) {
            drawOptionToggle(i, optWidgetX[i], y + 2, i == hoverOption);
            int chevronRoom = isExpandableToggle(i) ? 14 : 0;
            this.q.a(fit(optLabel[i],
                            Math.max(1, x + w - 4 - chevronRoom - (optWidgetX[i] + 36))),
                    optWidgetX[i] + 36, y + 3, inert ? TEXT_DISABLED : LUNAR_OPTION_LABEL);
            if (isExpandableToggle(i)) {
                drawTreeChevron(i, x + w - 11, y + 7);
            }
        } else if (optType[i] == TYPE_TRI_STATE) {
            drawTriGroup(i, x, y);
        } else if (optType[i] == TYPE_ENUM || optType[i] == TYPE_DROPDOWN) {
            drawCycler(i, x, y, w, inert);
        } else if (optType[i] == TYPE_COLOR) {
            drawColorHeader(i, x, y, w);
            if (pickerOption == i) {
                drawColorBody(i, x, y);
            }
        } else if (optType[i] == TYPE_KEYBIND) {
            drawKeyChip(i, x, y, w);
        } else if (optType[i] == TYPE_TEXT) {
            drawTextField(i, y);
        } else if (optType[i] == TYPE_ACTION) {
            drawActionChip(i, y);
        } else if (optType[i] == TYPE_MULTI_NUMBER) {
            drawMultiNumber(i, y);
        } else if (optType[i] == TYPE_AUTOTEXT) {
            drawAutoText(i, x, y, w);
        } else if (optType[i] == TYPE_SOUND) {
            drawSoundRow(i, x, y, w, inert);
        } else if (isCollectionType(i)) {
            drawCollection(i, x, y, w);
        } else {
            drawNumberRow(i, x, y, w);
        }
        if (inert && !isCollectionType(i)) {
            roundedOutline(optWidgetX[i], y + 4, optWidgetW[i], headH - 8, RADIUS_CHIP,
                    0x20FFFFFF);
        }
    }

    // ---- option widget drawing (research/108) -------------------------------------------

    private float togglePosition(int i, boolean on) {
        float target = on ? 1.0f : 0.0f;
        long start = optAnimStart[i];
        if (start <= 0L) {
            return target;
        }
        long elapsed = System.currentTimeMillis() - start;
        if (elapsed >= TOGGLE_ANIM_MS) {
            return target;
        }
        float u = Math.max(0.0f, elapsed / (float) TOGGLE_ANIM_MS);
        float eased = 1.0f - (1.0f - u) * (1.0f - u) * (1.0f - u);
        return optAnimFrom[i] + (target - optAnimFrom[i]) * eased;
    }

    private void drawOptionToggle(int i, int x, int y, boolean hovered) {
        boolean on = "true".equals(optValue[i]);
        float t = togglePosition(i, on);
        roundRect(x, y, OPT_TOGGLE_W, OPT_TOGGLE_H, OPT_TOGGLE_H / 2,
                hovered ? SWITCH_TRACK_HOVER : SWITCH_TRACK_IDLE);
        roundRect(x + 1, y + 1, OPT_TOGGLE_W - 2, OPT_TOGGLE_H - 2, 2, SWITCH_INNER);
        int knobX = x + Math.round((OPT_TOGGLE_W - OPT_TOGGLE_KNOB) * t);
        roundRect(knobX, y, OPT_TOGGLE_KNOB, OPT_TOGGLE_H, OPT_TOGGLE_H / 2,
                on ? SWITCH_ON : SWITCH_OFF);
        roundRect(knobX + 1, y + 1, OPT_TOGGLE_KNOB - 2, OPT_TOGGLE_H - 2, 2, SWITCH_INNER);
        String cap = on ? "on" : "off";
        this.q.a(cap, knobX + OPT_TOGGLE_KNOB / 2 - this.q.a(cap) / 2, y + 1, WHITE);
    }

    private int triSegment(int i) {
        String v = optValue[i] == null ? "" : optValue[i].toLowerCase(java.util.Locale.ROOT);
        if ("true".equals(v) || "on".equals(v) || "1".equals(v)) {
            return 2;
        }
        if ("false".equals(v) || "off".equals(v) || "0".equals(v)) {
            return 0;
        }
        return 1;
    }

    private void drawTriGroup(int i, int x, int y) {
        int tx = x + DETAIL_INDENT;
        int ty = y + 2;
        long now = System.currentTimeMillis();
        float hoverT = lastHoverOption == i
                ? Math.min(1.0f, (now - hoverChangeAt) / (float) TRI_ANIM_MS) : 0.0f;
        int track = lerpArgb(SWITCH_TRACK_IDLE, SWITCH_TRACK_HOVER,
                Math.round(hoverT * 100), 100);
        roundRect(tx, ty, TRI_W, TRI_H, 5, track);
        roundRect(tx + 1, ty + 1, TRI_W - 2, TRI_H - 2, 2, SWITCH_INNER);
        int seg = triSegment(i);
        int knobX = tx + Math.round(seg * TRI_SEG);
        int knobW = Math.round(TRI_SEG);
        int fillColor = seg == 0 ? SWITCH_OFF : (seg == 1 ? TRI_MIDDLE : SWITCH_ON);
        roundRect(knobX, ty, knobW, TRI_H, 5, fillColor);
        roundRect(knobX + 1, ty + 1, knobW - 2, TRI_H - 2, 2, SWITCH_INNER);
        String[] caps = {"off", "/", "on"};
        for (int k = 0; k < 3; k++) {
            String cap = caps[k];
            int cx = tx + Math.round(k * TRI_SEG + (TRI_SEG - this.q.a(cap)) / 2);
            this.q.a(cap, cx, ty + 1, k == seg ? WHITE : 0x50FFFFFF);
        }
        int w = optCellW[i];
        this.q.a(fit(optLabel[i], Math.max(1, x + w - 4 - (tx + 46))), tx + 46, y + 1,
                optInert[i] ? TEXT_DISABLED : LUNAR_OPTION_LABEL);
    }

    private void drawCyclerArrow(int x, int y, boolean right) {
        int cx = x + 6;
        int cy = y + 6;
        for (int k = 0; k < 4; k++) {
            int px = right ? cx - 2 + k : cx + 2 - k;
            fill(px, cy - 3 + k, 1, 1, TEXT_DIM);
            fill(px, cy + 3 - k, 1, 1, TEXT_DIM);
        }
    }

    private void drawCycler(int i, int x, int y, int w, boolean inert) {
        int leftX = x + w - 115;
        int rightX = x + w - 30;
        drawCyclerArrow(leftX, y + 2, false);
        drawCyclerArrow(rightX, y + 2, true);
        String value = formatOptionValue(i);
        int valueX = x + w - 64;
        int maxW = Math.max(8, rightX - 4 - valueX);
        this.q.a(fit(value, maxW), valueX, y + 3, inert ? TEXT_DISABLED : OPTION_VALUE_DIM);
        if (!inert && optValue[i] != null && !optValue[i].equals(optDefault[i])) {
            drawSmallReset(x + w - 9, y + 3, KEYBIND_RESET_SIZE, TEXT_DIM);
        }
    }

    private void drawSmallReset(int x, int y, int size, int argb) {
        int cx = x + size / 2;
        int cy = y + size / 2;
        int r = Math.max(2, size / 2 - 1);
        for (int deg = 40; deg <= 320; deg += 14) {
            double rad = Math.toRadians(deg);
            fill(cx + (int) Math.round(r * Math.cos(rad)),
                    cy + (int) Math.round(r * Math.sin(rad)), 1, 1, argb);
        }
        fill(cx + 1, cy - r - 1, 2, 1, argb);
        fill(cx + 2, cy - r, 1, 1, argb);
    }

    /** 8x8 chevron turning from right (0) to down (90 degrees) over 200 ms. */
    private void drawTreeChevron(int i, int px, int py) {
        float turn = chevronPosition(i) * (float) (Math.PI / 2.0);
        float cos = (float) Math.cos(turn);
        float sin = (float) Math.sin(turn);
        drawRotatedArm(px, py, -2, -3, 2, 0, cos, sin);
        drawRotatedArm(px, py, 2, 0, -2, 3, cos, sin);
    }

    private void drawRotatedArm(int px, int py, int x0, int y0, int x1, int y1,
            float cos, float sin) {
        int steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0)) * 2;
        for (int k = 0; k <= steps; k++) {
            float u = steps == 0 ? 0.0f : k / (float) steps;
            float x = x0 + (x1 - x0) * u;
            float y = y0 + (y1 - y0) * u;
            fill(px + Math.round(x * cos - y * sin), py + Math.round(x * sin + y * cos),
                    1, 1, TEXT_DIM);
        }
    }

    /**
     * SoundListOptionWidget header (research/108 section 11): 14 px row, current id, reset
     * when non-default. With a reachable catalog the value cycles; without one it is the
     * shared 90x12 text editor, so a sound id is never guessed.
     */
    private void drawSoundRow(int i, int x, int y, int w, boolean inert) {
        String[] ids = soundCatalog();
        boolean editing = textOption == i;
        int vx = optWidgetX[i];
        int vw = optWidgetW[i];
        String shown = optValue[i] == null ? "" : optValue[i];
        if (ids.length > 0) {
            String name = shown.length() == 0 ? "none" : shown;
            if (optVolume[i] != SOUND_VOLUME_DEFAULT) {
                name = name + " \u00b7 " + optVolume[i] + "%";
            }
            this.q.a(fit(name, vw), vx, y + 3, inert ? TEXT_DISABLED : OPTION_VALUE_DIM);
        } else {
            roundRect(vx, y + 1, vw, 12, RADIUS_CHIP, FIELD_BG);
            roundedOutline(vx, y + 1, vw, 12, RADIUS_CHIP, editing ? ACCENT : PANEL_BORDER);
            String text = editing ? textOptionBuffer : shown;
            if (text.length() == 0 && !editing) {
                this.q.a("sound id", vx + 3, y + 3, FIELD_PLACEHOLDER);
            } else {
                this.q.a(fit(text + (editing && (tick / 6) % 2 == 0 ? "_" : ""), vw - 6),
                        vx + 3, y + 3, FIELD_TEXT);
            }
        }
        if (!inert && shown.length() > 0 && !shown.equals(optDefault[i])) {
            drawSmallReset(x + w - 19, y + 4, 6, TEXT_DIM);
        }
        drawChevronDown(x + w - 9, y + 4, TEXT_DIM);
        this.q.a(fit(optLabel[i], Math.max(1, vx - 8 - (x + DETAIL_INDENT))),
                x + DETAIL_INDENT, y + 3, inert ? TEXT_DISABLED : LUNAR_OPTION_LABEL);
    }

    /**
     * The helper's registered sound ids, probed once by reflection. OjbsHelper does not
     * publish a catalog today (the ids live in ojbs-core), so this stays empty and the
     * row falls back to the text editor instead of inventing a list.
     */
    private String[] soundCatalog() {
        if (soundCatalogProbed) {
            return soundCatalog;
        }
        soundCatalogProbed = true;
        String[] found = new String[0];
        String[] names = {"getSoundCatalog", "getSoundIds", "getRegisteredSounds", "getSounds"};
        for (int n = 0; n < names.length && found.length == 0; n++) {
            try {
                java.lang.reflect.Method m = OjbsHelper.class.getMethod(names[n]);
                found = toSoundIds(m.invoke(null));
            } catch (Throwable ignored) {
                // no such getter: try the next name
            }
        }
        soundCatalog = found;
        return soundCatalog;
    }

    /** Bounded id list from whatever a catalog getter returns; 256 ids at most. */
    private static String[] toSoundIds(Object source) {
        java.util.ArrayList<String> ids = new java.util.ArrayList<String>();
        if (source instanceof String[]) {
            String[] rows = (String[]) source;
            for (int k = 0; k < rows.length && ids.size() < 256; k++) {
                if (rows[k] != null && rows[k].trim().length() > 0) {
                    ids.add(rows[k].trim());
                }
            }
        } else if (source instanceof String) {
            String[] rows = ((String) source).split("[,;\\s]+");
            for (int k = 0; k < rows.length && ids.size() < 256; k++) {
                if (rows[k].trim().length() > 0) {
                    ids.add(rows[k].trim());
                }
            }
        } else if (source instanceof Iterable) {
            for (Object item : (Iterable<?>) source) {
                if (item != null && ids.size() < 256) {
                    ids.add(String.valueOf(item));
                }
            }
        }
        return ids.toArray(new String[0]);
    }

    /** Next/previous registered sound, previewed; a no-op without a catalog. */
    private void cycleSound(int i, int direction) {
        String[] ids = soundCatalog();
        if (ids.length == 0) {
            return;
        }
        int at = -1;
        for (int k = 0; k < ids.length; k++) {
            if (ids[k].equalsIgnoreCase(optValue[i])) {
                at = k;
                break;
            }
        }
        at = at < 0 ? (direction > 0 ? 0 : ids.length - 1)
                : ((at + direction) % ids.length + ids.length) % ids.length;
        setOptionValue(i, ids[at]);
        OjbsHelper.playSound(ids[at], 1.0f, 1.0f);
    }

    private void drawNumberRow(int i, int x, int y, int w) {
        boolean inert = optInert[i];
        boolean reset = !inert && optValue[i] != null && !optValue[i].equals(optDefault[i]);
        int trackX = sliderTrackX(i);
        int trackW = optTrackW[i];
        int cy = y + OPTION_ROW_H / 2;
        int trackH = Math.max(1, OPTION_ROW_H / 4);
        String value = formatOptionValue(i);
        int valueX = trackX - 8 - this.q.a(value);
        int labelRight = Math.max(x + DETAIL_INDENT + 4, valueX - 4);
        this.q.a(fit(optLabel[i], labelRight - (x + DETAIL_INDENT)), x + DETAIL_INDENT, y + 3,
                inert ? TEXT_DISABLED : LUNAR_OPTION_LABEL);
        roundRect(trackX, cy - trackH / 2, trackW, trackH, 1, SLIDER_TRACK);
        drawSliderNotches(i, trackX, cy, trackW);
        int t = valueToTrack(i, trackW);
        int handle = Math.max(3, OPTION_ROW_H / 3);
        roundRect(trackX + t - handle / 2, cy - handle / 2, handle, handle,
                handle / 2, SLIDER_HANDLE);
        roundRect(trackX + t - handle / 2 + 1, cy - handle / 2 + 1,
                Math.max(1, handle - 2), Math.max(1, handle - 2),
                Math.max(1, handle / 2 - 1), 0x60FFFFFF);
        if (textOption == i && textPart == 0) {
            int fieldW = clampInt(this.q.a(textOptionBuffer) + 8, 16, 60);
            int fieldX = Math.max(x + DETAIL_INDENT, valueX - 2);
            roundRect(fieldX, y + 1, fieldW, 12, 2, FIELD_BG);
            roundedOutline(fieldX, y + 1, fieldW, 12, 2, ACCENT);
            String shown = fit(textOptionBuffer + ((tick / 6) % 2 == 0 ? "_" : ""), fieldW - 4);
            this.q.a(shown, fieldX + 2, y + 3, FIELD_TEXT);
        } else {
            this.q.a(value, valueX, y + 3, inert ? TEXT_DISABLED : FIELD_TEXT);
        }
        if (reset) {
            drawSmallReset(x + w - 9, y + 3, KEYBIND_RESET_SIZE, TEXT_DIM);
        }
    }

    private void drawKeyChip(int i, int x, int y, int w) {
        boolean active = capturingKey && captureOption == i;
        boolean clash = !optInert[i] && optClash[i];
        int cx = optWidgetX[i];
        int cy = y + 1;
        roundRect(cx, cy, optWidgetW[i], KEYBIND_CHIP_H, RADIUS_CHIP, KEYBIND_CHIP_FILL);
        roundedOutline(cx, cy, optWidgetW[i], KEYBIND_CHIP_H, RADIUS_CHIP,
                active ? KEYBIND_CHIP_BORDER_ON : KEYBIND_CHIP_BORDER);
        String kb;
        if (active) {
            String partial = capturePreview();
            kb = partial.length() == 0 ? "?" : partial + "_";
        } else {
            kb = optValue[i] == null || optValue[i].length() == 0
                    ? "NONE" : bindDisplay(optValue[i]);
        }
        int textW = Math.min(this.q.a(kb), optWidgetW[i] - 4);
        this.q.a(fit(kb, optWidgetW[i] - 4), cx + (optWidgetW[i] - textW) / 2, cy + 2,
                optInert[i] ? TEXT_DISABLED : (clash ? LUNAR_KEY_CLASH : LUNAR_KEY_TEXT));
        if (!optInert[i] && optValue[i] != null && !optValue[i].equals(optDefault[i])) {
            drawSmallReset(x + w - 9, cy + 2, KEYBIND_RESET_SIZE, TEXT_DIM);
        }
        if (clash && optClashWith[i] != null && optClashWith[i].length() > 0
                && hoverOption == i && inRect(lastMouseX, lastMouseY, cx, cy,
                optWidgetW[i], KEYBIND_CHIP_H)) {
            drawKeybindTooltip("Used by " + optClashWith[i], lastMouseX, lastMouseY);
        } else if (!active && hoverOption == i && optValue[i] != null
                && inRect(lastMouseX, lastMouseY, cx, cy, optWidgetW[i], KEYBIND_CHIP_H)) {
            String full = bindDisplay(optValue[i]);
            if (this.q.a(full) > optWidgetW[i] - 4) {
                drawKeybindTooltip(full, lastMouseX, lastMouseY);
            }
        }
    }

    /** Clash tooltip: 14 high, radius 4, 0x90000000, white at +12.5/+9. */
    private void drawKeybindTooltip(String text, int mouseX, int mouseY) {
        if (text == null || text.length() == 0 || this.q == null) {
            return;
        }
        String shown = fit(text, Math.max(20, panelW - 20));
        int tw = this.q.a(shown);
        int bx = Math.min(mouseX + 12, panelX + panelW - tw - 12);
        int by = Math.min(mouseY + 9, panelY + panelH - 16);
        roundRect(bx, by, tw + 10, 14, 4, LUNAR_TOOLTIP_FILL);
        this.q.a(shown, bx + 5, by + 4, WHITE);
    }

    private void drawTextField(int i, int y) {
        boolean editing = textOption == i && textPart == 0;
        int fx = optWidgetX[i];
        int fw = optWidgetW[i];
        int fy = y + 1;
        roundRect(fx, fy, fw, 12, RADIUS_CHIP, FIELD_BG);
        roundedOutline(fx, fy, fw, 12, RADIUS_CHIP, editing ? ACCENT : PANEL_BORDER);
        String text = editing ? textOptionBuffer : (optValue[i] == null ? "" : optValue[i]);
        int pad = 4;
        int scroll = editing ? textScroll : 0;
        int caret = editing ? textCaret : -1;
        if (editing && textAnchor != textCaret) {
            int a = Math.min(textAnchor, textCaret);
            int b = Math.max(textAnchor, textCaret);
            int sx1 = fx + pad + this.q.a(text.substring(0, a))
                    - this.q.a(text.substring(0, Math.min(scroll, text.length())));
            int sx2 = fx + pad + this.q.a(text.substring(0, b))
                    - this.q.a(text.substring(0, Math.min(scroll, text.length())));
            int clip1 = clampInt(sx1, fx + pad, fx + fw - pad);
            int clip2 = clampInt(sx2, fx + pad, fx + fw - pad);
            fill(clip1, fy + 1, Math.max(0, clip2 - clip1), 10, FIELD_SELECTION);
        }
        String visible = text.length() > scroll ? text.substring(Math.min(scroll, text.length())) : "";
        int room = Math.max(1, fw - pad * 2);
        int used = 0;
        int chars = 0;
        while (chars < visible.length()
                && used + this.q.a(String.valueOf(visible.charAt(chars))) <= room) {
            used += this.q.a(String.valueOf(visible.charAt(chars)));
            chars++;
        }
        this.q.a(visible.substring(0, chars), fx + pad, fy + 2,
                text.length() == 0 && !editing ? FIELD_PLACEHOLDER : FIELD_TEXT);
        if (text.length() == 0 && !editing) {
            this.q.a("empty", fx + pad, fy + 2, FIELD_PLACEHOLDER);
        }
        if (editing && (tick / 6) % 2 == 0) {
            int cx = fx + pad + this.q.a(text.substring(0, caret))
                    - this.q.a(text.substring(0, Math.min(scroll, text.length())));
            cx = clampInt(cx, fx + pad, fx + fw - pad - 1);
            if (caret >= text.length() && text.length() < textMaxLength(i)) {
                this.q.a("_", cx, fy + 2, FIELD_TEXT);
            } else {
                fill(cx, fy + 2, 1, 8, FIELD_TEXT);
            }
        }
    }

    private void drawActionChip(int i, int y) {
        int bw = optWidgetW[i];
        String caption = fit(optValue[i] == null ? "" : optValue[i], Math.max(1, bw - 8));
        roundRect(optWidgetX[i], y + 1, bw, 12, RADIUS_CHIP, KEYBIND_CHIP_FILL);
        roundedOutline(optWidgetX[i], y + 1, bw, 12, RADIUS_CHIP, KEYBIND_CHIP_BORDER);
        this.q.a(caption, optWidgetX[i] + (bw - this.q.a(caption)) / 2, y + 4,
                optInert[i] ? TEXT_DISABLED : LUNAR_KEY_TEXT);
    }

    private void drawMultiNumber(int i, int y) {
        String[] vals = splitCsv(optValue[i]);
        int n = Math.min(vals.length, MULTI_FIELD_MAX);
        for (int k = 0; k < n; k++) {
            int fx = optWidgetX[i] + k * (MULTI_FIELD_W + MULTI_FIELD_GAP);
            int fy = y + 1;
            boolean active = multiFieldOption == i && multiFieldIndex == k;
            if (active) {
                roundRect(fx, fy, MULTI_FIELD_W, MULTI_FIELD_H, 2, FIELD_BG);
                roundedOutline(fx, fy, MULTI_FIELD_W, MULTI_FIELD_H, 2, ACCENT);
                String shown = multiFieldBuffer.length() > 3
                        ? multiFieldBuffer.substring(multiFieldBuffer.length() - 3) : multiFieldBuffer;
                this.q.a(shown, fx + 2, fy + 2, FIELD_TEXT);
                if ((tick / 6) % 2 == 0) {
                    fill(fx + 2 + this.q.a(shown), fy + 2, 1, 8, FIELD_TEXT);
                }
            } else {
                this.q.a(fit(vals[k], MULTI_FIELD_W), fx, y + 3, FIELD_TEXT);
            }
        }
    }

    private void drawAutoText(int i, int x, int y, int w) {
        int chipX = Math.max(x + 40, x + w - 90);
        int cmdW = Math.min(140, Math.max(20, chipX - (x + DETAIL_INDENT) - 4));
        int cmdX = chipX - 4 - cmdW;
        int fy = y + 1;
        boolean cmdEditing = textOption == i && textPart == 1;
        roundRect(cmdX, fy, cmdW, 12, RADIUS_CHIP, FIELD_BG);
        roundedOutline(cmdX, fy, cmdW, 12, RADIUS_CHIP, cmdEditing ? ACCENT : PANEL_BORDER);
        String cmd = cmdEditing ? textOptionBuffer : autoTextCommand(i);
        this.q.a(fit(cmd.length() == 0 ? "command" : cmd, cmdW - 6), cmdX + 3, fy + 2,
                cmd.length() == 0 ? FIELD_PLACEHOLDER : FIELD_TEXT);
        boolean active = capturingKey && captureOption == i;
        roundRect(chipX, fy, optWidgetW[i], 12, RADIUS_CHIP, KEYBIND_CHIP_FILL);
        roundedOutline(chipX, fy, optWidgetW[i], 12, RADIUS_CHIP,
                active ? KEYBIND_CHIP_BORDER_ON : KEYBIND_CHIP_BORDER);
        String key = active ? (capturePreview().length() == 0 ? "?"
                : capturePreview() + "_") : autoTextKey(i);
        if (key.length() == 0) {
            key = "NONE";
        }
        int keyW = Math.min(this.q.a(key), optWidgetW[i] - 4);
        this.q.a(fit(key, optWidgetW[i] - 4), chipX + (optWidgetW[i] - keyW) / 2, fy + 2,
                optClash[i] ? LUNAR_KEY_CLASH : LUNAR_KEY_TEXT);
        drawDenyIcon(x + w - 15, fy + 3, TEXT_DIM);
        drawLockIcon(x + w - 8, fy + 3, TEXT_DIM);
        this.q.a(fit(optLabel[i], Math.max(1, cmdX - (x + DETAIL_INDENT) - 4)),
                x + DETAIL_INDENT, y + 3, optInert[i] ? TEXT_DISABLED : LUNAR_OPTION_LABEL);
        if (optClash[i] && optClashWith[i] != null && optClashWith[i].length() > 0
                && hoverOption == i && inRect(lastMouseX, lastMouseY, chipX, fy,
                optWidgetW[i], 12)) {
            drawKeybindTooltip("Used by " + optClashWith[i], lastMouseX, lastMouseY);
        }
    }

    private String autoTextKey(int i) {
        String v = optValue[i] == null ? "" : optValue[i];
        int semi = v.indexOf(';');
        return semi < 0 ? v : v.substring(0, semi);
    }

    private String autoTextCommand(int i) {
        String v = optValue[i] == null ? "" : optValue[i];
        int semi = v.indexOf(';');
        return semi < 0 ? "" : v.substring(semi + 1);
    }

    private void drawDenyIcon(int x, int y, int argb) {
        for (int k = 0; k < 4; k++) {
            fill(x + k, y + k, 1, 1, argb);
            fill(x + 3 - k, y + k, 1, 1, argb);
        }
    }

    private void drawLockIcon(int x, int y, int argb) {
        fill(x, y + 3, 5, 4, argb);
        fill(x + 1, y + 1, 1, 2, argb);
        fill(x + 3, y + 1, 1, 2, argb);
        fill(x + 1, y, 3, 1, argb);
    }

    private void drawCollection(int i, int x, int y, int w) {
        int h = optRowH[i];
        if (!optExpand[i]) {
            this.q.a(fit(optLabel[i], Math.max(1, w / 2)), x + DETAIL_INDENT, y + 3,
                    optInert[i] ? TEXT_DISABLED : LUNAR_OPTION_LABEL);
            this.q.a(fit(collectionSummary(i), Math.max(1, w / 2 - 20)), x + w / 2, y + 3,
                    OPTION_VALUE_DIM);
            drawChevronDown(x + w - 10, y + 4, TEXT_DIM);
            return;
        }
        int top;
        int bottom = y + h - 2;
        if (!isScrollStyleCollection(i)) {
            roundRect(x, y + 2, Math.max(10, w - 8), LIST_SEARCH_H, RADIUS_CHIP, FIELD_BG);
            roundedOutline(x, y + 2, Math.max(10, w - 8), LIST_SEARCH_H, RADIUS_CHIP, PANEL_BORDER);
            drawMagnifier(x + 4, y + 5, TEXT_DIM);
            String query = optSearchText[i] == null ? "" : optSearchText[i];
            this.q.a(fit(query.length() == 0 ? "search" : query, Math.max(1, w - 24)),
                    x + 13, y + 5, query.length() == 0 ? FIELD_PLACEHOLDER : FIELD_TEXT);
            drawChevronUp(x + w - 12, y + 5, TEXT_DIM);
            top = y + 17;
        } else {
            top = y + 2;
            if (optValue[i] != null && !optValue[i].equals(optDefault[i])) {
                drawSmallReset(x + w - 8, y + 3, 6, TEXT_DIM);
            }
        }
        int barX = isScrollStyleCollection(i) ? x + w - 14 : x + w - 4;
        int barH = Math.max(0, bottom - top - (isScrollStyleCollection(i) ? 2 : 4));
        int rows = Math.max(1, (bottom - top) / LIST_ROW_H);
        int count = collectListRows(i);
        int maxScroll = Math.max(0, count - rows);
        int px = clampInt(optListPx[i], 0, maxScroll * LIST_ROW_H);
        optListPx[i] = px;
        int scroll = px / LIST_ROW_H;
        optListScroll[i] = scroll;
        for (int r = 0; r < rows; r++) {
            int index = scroll + r;
            if (index >= count) {
                break;
            }
            int ry = top + r * LIST_ROW_H;
            boolean selected = listRowSel[index];
            boolean hover = inRect(lastMouseX, lastMouseY, x, ry, Math.max(1, w - 8), LIST_ROW_H);
            if (selected) {
                roundRect(x, ry, Math.max(1, w - 8), LIST_ROW_H, 3, LIST_ROW_SELECTED);
            } else if (hover) {
                roundRect(x, ry, Math.max(1, w - 8), LIST_ROW_H, 3, LIST_ROW_HOVER);
            }
            if (optType[i] == TYPE_SCROLL_LIST) {
                drawUpDownArrows(x + 2, ry, index > 0, index < count - 1);
                this.q.a(fit(listRowIds[index], Math.max(1, w - 30)), x + 14, ry + 2, TEXT);
            } else if (optType[i] == TYPE_MAP) {
                // MapOption rows are key = value; there is no add/remove choice list.
                this.q.a(fit(listRowIds[index], Math.max(1, w - 16)), x + 6, ry + 2, TEXT_DIM);
            } else {
                if (selected) {
                    drawAcceptIcon(x + 4, ry + 4, OK);
                } else {
                    drawDenyIcon(x + 4, ry + 4, TEXT_DISABLED);
                }
                this.q.a(fit(listRowIds[index], Math.max(1, w - 20)), x + 12, ry + 2,
                        selected ? TEXT : TEXT_DIM);
            }
        }
        drawLunarScrollbar(barX, top, LIST_BAR_W, barH, count * LIST_ROW_H, rows * LIST_ROW_H,
                scroll * LIST_ROW_H);
    }

    private String collectionSummary(int i) {
        if (optType[i] == TYPE_MULTI_SELECT) {
            return csvCount(optValue[i]) + " selected";
        }
        if (optType[i] == TYPE_SET) {
            return csvCount(optValue[i]) + " values";
        }
        if (optType[i] == TYPE_MAP) {
            return mapEntryCount(optValue[i]) + " entries";
        }
        return csvCount(optValue[i]) + " items";
    }

    /** True for the no-search collection shape (ScrollListWidget): map and scroll list. */
    private boolean isScrollStyleCollection(int i) {
        return optType[i] == TYPE_SCROLL_LIST || optType[i] == TYPE_MAP;
    }

    /**
     * Fills the row scratch for one list option; returns the row count.
     * multiSelect/itemSelect: choices from the default column, selected from the value.
     * set: current members, all selected (a click removes, search+Enter adds).
     * map: {@code key = value} pairs read from the tagged payload.
     * list/scrollList: the value rows.
     */
    private int collectListRows(int i) {
        int n = 0;
        String query = (optSearchText[i] == null ? "" : optSearchText[i])
                .toLowerCase(java.util.Locale.ROOT);
        if (optType[i] == TYPE_MAP) {
            return collectMapRows(i, query);
        }
        if (optType[i] == TYPE_MULTI_SELECT || optType[i] == TYPE_SET) {
            String source = optType[i] == TYPE_SET ? optValue[i] : optDefault[i];
            String[] choices = source == null ? new String[0] : source.split(",");
            for (int k = 0; k < choices.length && n < LIST_CHOICE_CAP; k++) {
                String id = choices[k].trim();
                if (id.length() == 0) {
                    continue;
                }
                if (query.length() > 0
                        && id.toLowerCase(java.util.Locale.ROOT).indexOf(query) < 0) {
                    continue;
                }
                listRowIds[n] = id;
                listRowSel[n] = csvContains(optValue[i], id);
                n++;
            }
            // Lunar sorts selected first, then by display text; insertion sort, bounded.
            for (int a = 1; a < n; a++) {
                String id = listRowIds[a];
                boolean sel = listRowSel[a];
                int b = a - 1;
                while (b >= 0 && (sel && !listRowSel[b]
                        || sel == listRowSel[b] && id.compareToIgnoreCase(listRowIds[b]) < 0)) {
                    listRowIds[b + 1] = listRowIds[b];
                    listRowSel[b + 1] = listRowSel[b];
                    b--;
                }
                listRowIds[b + 1] = id;
                listRowSel[b + 1] = sel;
            }
        } else {
            String[] vals = optValue[i] == null ? new String[0] : optValue[i].split(",");
            for (int k = 0; k < vals.length && n < LIST_CHOICE_CAP; k++) {
                String id = vals[k].trim();
                if (id.length() == 0) {
                    continue;
                }
                if (optType[i] != TYPE_SCROLL_LIST && query.length() > 0
                        && id.toLowerCase(java.util.Locale.ROOT).indexOf(query) < 0) {
                    continue;
                }
                listRowIds[n] = id;
                listRowSel[n] = false;
                n++;
            }
        }
        return n;
    }

    /** Reads the {@code {"map":[[k,v],...]}} payload into the row scratch. */
    private int collectMapRows(int i, String query) {
        String s = optValue[i];
        if (s == null || s.length() == 0) {
            return 0;
        }
        int at = s.indexOf('[');
        if (at < 0) {
            return 0;
        }
        int n = 0;
        int[] next = new int[1];
        at++;
        while (at < s.length() && n < LIST_CHOICE_CAP) {
            while (at < s.length()
                    && (Character.isWhitespace(s.charAt(at)) || s.charAt(at) == ',')) {
                at++;
            }
            if (at >= s.length() || s.charAt(at) == ']') {
                break;
            }
            if (s.charAt(at) != '[') {
                at++;
                continue;
            }
            at++;
            String key = jsonReadValue(s, at, next, 0);
            at = next[0];
            while (at < s.length()
                    && (Character.isWhitespace(s.charAt(at)) || s.charAt(at) == ',')) {
                at++;
            }
            String value = jsonReadValue(s, at, next, 0);
            at = next[0];
            while (at < s.length() && s.charAt(at) != ']') {
                at++;
            }
            if (at < s.length()) {
                at++;
            }
            String row = key + " = " + value;
            if (query.length() == 0
                    || row.toLowerCase(java.util.Locale.ROOT).indexOf(query) >= 0) {
                listRowIds[n] = row;
                listRowSel[n] = false;
                n++;
            }
        }
        return n;
    }

    /** Entry count of a map payload without materialising it. */
    private static int mapEntryCount(String s) {
        if (s == null) {
            return 0;
        }
        int count = 0;
        int depth = 0;
        for (int k = 0; k < s.length(); k++) {
            char c = s.charAt(k);
            if (c == '[') {
                depth++;
                if (depth == 2) {
                    count++;
                }
            } else if (c == ']') {
                depth--;
            }
        }
        return count;
    }

    private static boolean csvContains(String csv, String id) {
        if (csv == null) {
            return false;
        }
        String[] parts = csv.split(",");
        for (int k = 0; k < parts.length; k++) {
            if (parts[k].trim().equals(id)) {
                return true;
            }
        }
        return false;
    }

    private static String[] splitCsv(String csv) {
        if (csv == null || csv.length() == 0) {
            return new String[0];
        }
        String[] parts = csv.split(",");
        int n = 0;
        for (int k = 0; k < parts.length; k++) {
            if (parts[k].trim().length() > 0) {
                parts[n++] = parts[k].trim();
            }
        }
        if (n == parts.length) {
            return parts;
        }
        String[] out = new String[n];
        System.arraycopy(parts, 0, out, 0, n);
        return out;
    }

    private void drawAcceptIcon(int x, int y, int argb) {
        fill(x, y + 2, 1, 1, argb);
        fill(x + 1, y + 3, 1, 1, argb);
        fill(x + 2, y + 2, 1, 1, argb);
        fill(x + 3, y + 1, 1, 1, argb);
        fill(x + 3, y, 1, 1, argb);
    }

    private void drawUpDownArrows(int x, int y, boolean up, boolean down) {
        for (int k = 0; k < 3; k++) {
            if (up) {
                fill(x + 2 - k, y + 1 + k, 1, 1, TEXT_DIM);
                fill(x + 2 + k, y + 1 + k, 1, 1, TEXT_DIM);
            }
            if (down) {
                fill(x + 2 - k, y + 7 - k, 1, 1, TEXT_DIM);
                fill(x + 2 + k, y + 7 - k, 1, 1, TEXT_DIM);
            }
        }
    }

    /** Lunar scroll viewport: 4 px bar, thumb max(min(h*h/content,h), min(16,h/2)). */
    private void drawLunarScrollbar(int x, int y, int w, int h, int content, int view, int offset) {
        if (content <= view || h <= 0 || view <= 0) {
            return;
        }
        roundRect(x, y, w, h, w / 2, SCROLL_TRACK);
        int thumbH = Math.max(Math.min(h * h / content, h), Math.min(LIST_THUMB_MIN, h / 2));
        int max = content - view;
        int thumbY = max <= 0 ? y : y + (h - thumbH) * offset / max;
        roundRect(x, thumbY, w, thumbH, w / 2,
                inRect(lastMouseX, lastMouseY, x, thumbY, w, thumbH)
                        ? SCROLL_THUMB_HOVER : SCROLL_THUMB);
    }

    /** Enum choices of one option, comma-separated in its default field. */
    private String[] optChoices(int i) {
        String raw = optDefault[i] == null ? "" : optDefault[i];
        String[] parts = raw.split(",");
        int n = 0;
        for (int k = 0; k < parts.length; k++) {
            if (parts[k].trim().length() > 0) {
                parts[n++] = parts[k].trim();
            }
        }
        if (n == parts.length) {
            return parts;
        }
        String[] out = new String[n];
        System.arraycopy(parts, 0, out, 0, n);
        return out;
    }

    /**
     * Places the enum popup under its row (above when the pane runs out): a 13 px search
     * field over up to {@link #DD_MAX_ROWS} 12 px rows, never narrower than
     * {@link #DD_MIN_W} and always inside the content region.
     */
    private void positionDropdown(int i) {
        if (i < 0 || i >= optCount || optRowY[i] < 0) {
            dropdownOption = -1;
            return;
        }
        dropdownFiltered();
        dropdownRows = Math.max(1, Math.min(dropdownChoiceCount, DD_MAX_ROWS));
        dropdownW = Math.max(DD_MIN_W, Math.min(optCellW[i], PICKER_MIN_W));
        dropdownW = Math.min(dropdownW, Math.max(40, contentW - 8));
        dropdownH = DD_SEARCH_H + dropdownRows * DD_ROW_H + DD_PAD;
        dropdownX = optWidgetX[i] + optWidgetW[i] - dropdownW;
        if (dropdownX < contentX) {
            dropdownX = contentX;
        }
        if (dropdownX + dropdownW > contentX + contentW - 6) {
            dropdownX = contentX + contentW - 6 - dropdownW;
        }
        dropdownY = optRowY[i] + Math.max(OPTION_ROW_H, optRowH[i]);
        if (dropdownY + dropdownH > contentY + contentH) {
            dropdownY = optRowY[i] - dropdownH;
        }
        if (dropdownY < contentY) {
            dropdownY = contentY;
        }
        dropdownSearchY = dropdownY + 1;
        dropdownRowTop = dropdownY + DD_SEARCH_H + DD_PAD;
        clampDropdownScroll();
    }

    /** Fills the popup scratch with the choices matching its query; returns the count. */
    private int dropdownFiltered() {
        if (dropdownOption < 0 || dropdownOption >= optCount) {
            dropdownChoiceCount = 0;
            return 0;
        }
        String[] all = optChoices(dropdownOption);
        String query = dropdownQuery.toLowerCase(java.util.Locale.ROOT);
        int n = 0;
        for (int k = 0; k < all.length && n < dropdownChoices.length; k++) {
            if (query.length() == 0
                    || all[k].toLowerCase(java.util.Locale.ROOT).indexOf(query) >= 0) {
                dropdownChoices[n++] = all[k];
            }
        }
        dropdownChoiceCount = n;
        return n;
    }

    private void clampDropdownScroll() {
        dropdownScroll = clampInt(dropdownScroll, 0,
                Math.max(0, dropdownChoiceCount - dropdownRows));
        if (dropdownChoiceCount == 0) {
            dropdownHover = -1;
        } else {
            dropdownHover = clampInt(dropdownHover, 0, dropdownChoiceCount - 1);
        }
    }

    /** Moves the popup selection by delta rows, keeping it inside the visible window. */
    private void dropdownMove(int delta) {
        dropdownFiltered();
        if (dropdownChoiceCount == 0) {
            dropdownHover = -1;
            return;
        }
        int at = dropdownHover < 0 ? 0 : dropdownHover;
        at = clampInt(at + delta, 0, dropdownChoiceCount - 1);
        dropdownHover = at;
        if (at < dropdownScroll) {
            dropdownScroll = at;
        } else if (at >= dropdownScroll + dropdownRows) {
            dropdownScroll = at - dropdownRows + 1;
        }
        clampDropdownScroll();
    }

    /** The real enum popup: search field, 12 px rows, checkmark on the value, 4 px scroll. */
    private void drawDropdown() {
        if (dropdownOption < 0 || dropdownOption >= optCount) {
            return;
        }
        dropdownFiltered();
        roundRect(dropdownX, dropdownY, dropdownW, dropdownH, RADIUS_CHIP, 0xF01A1818);
        roundedOutline(dropdownX, dropdownY, dropdownW, dropdownH, RADIUS_CHIP, 0x60FFFFFF);
        int sx = dropdownX + 3;
        int sy = dropdownSearchY;
        int sw = Math.max(10, dropdownW - 8);
        int sh = DD_SEARCH_H - 2;
        roundRect(sx, sy, sw, sh, 3, 0x60000000);
        roundedOutline(sx, sy, sw, sh, 3, 0x30FFFFFF);
        drawMagnifier(sx + 3, sy + 2, TEXT_DISABLED);
        String query = dropdownQuery.length() == 0
                ? "search" : dropdownQuery + ((tick / 6) % 2 == 0 ? "_" : "");
        this.q.a(fit(query, sw - 14), sx + 11, sy + 2,
                dropdownQuery.length() == 0 ? FIELD_PLACEHOLDER : FIELD_TEXT);
        String selected = optValue[dropdownOption];
        int mouseRow = inRect(lastMouseX, lastMouseY, dropdownX, dropdownRowTop, dropdownW,
                dropdownRows * DD_ROW_H)
                ? (lastMouseY - dropdownRowTop) / DD_ROW_H : -1;
        for (int k = 0; k < dropdownRows; k++) {
            int index = dropdownScroll + k;
            if (index >= dropdownChoiceCount) {
                break;
            }
            int ry = dropdownRowTop + k * DD_ROW_H;
            if (index == dropdownHover || k == mouseRow) {
                fill(dropdownX + 1, ry, dropdownW - 2, DD_ROW_H, ROW_HOVER);
            }
            boolean chosen = dropdownChoices[index].equals(selected);
            if (chosen) {
                drawAcceptIcon(dropdownX + 4, ry + 3, OK);
            }
            this.q.a(fit(dropdownChoices[index], dropdownW - 24), dropdownX + 14, ry + 2,
                    chosen ? TEXT : TEXT_DIM);
        }
        drawLunarScrollbar(dropdownX + dropdownW - 6, dropdownRowTop, LIST_BAR_W,
                dropdownRows * DD_ROW_H, dropdownChoiceCount * DD_ROW_H,
                dropdownRows * DD_ROW_H, dropdownScroll * DD_ROW_H);
    }

    /**
     * Lunar notches: major ticks only when the range is a whole number of hundredths and the
     * rule displays integers; capped at 20 (a cap hit draws just the two endpoints). Alpha
     * fades 40 per tick while dragging and is skipped below 50.
     */
    private void drawSliderNotches(int index, int trackX, int centerY, int trackW) {
        if (trackW <= 6 || sliderNotchOption != index) {
            return;
        }
        long elapsed = System.currentTimeMillis() - sliderNotchAt;
        int alpha;
        if (draggingSlider && dragOption == index) {
            alpha = (int) Math.min(255, elapsed * 800L / 1000L);
        } else {
            alpha = (int) Math.max(0, 255 - elapsed * 800L / 1000L);
        }
        if (alpha <= SLIDER_NOTCH_SKIP) {
            return;
        }
        double min = parseDouble(optMin[index], 0.0);
        double max = parseDouble(optMax[index], 1.0);
        double range = Math.abs(max - min);
        if (range <= 0.0) {
            return;
        }
        int major = 1;
        if (Math.abs(range * 100.0 - Math.round(range * 100.0)) < 1e-6
                && (optType[index] == TYPE_INT)) {
            major = (int) Math.round(range);
        }
        if (major > SLIDER_NOTCH_MAX || major < 1) {
            major = 1;
        }
        int majorH = OPTION_ROW_H / 4 + 2;
        int ink = (alpha << 24) | SLIDER_NOTCH_RGB;
        for (int k = 0; k <= major; k++) {
            int nx = trackX + trackW * k / major;
            fill(nx, centerY - majorH / 2, 1, majorH, ink);
        }
    }

    // ======================================================================================
    // HSV colour picker (research/52 section 3.8)
    // ======================================================================================

    /**
     * Places the expanded picker under its option row, or above it when the detail pane
     * runs out of height. Geometry follows Lunar: a 114x60 SV square, 9 px hue and alpha
     * columns, then the hex field and the swatch grid.
     */
    /**
     * Geometry of the inline picker: the 14 px header is the option row itself and the
     * 80-high widget draws below it. Lunar's columns: 112 chroma panel, 114 SV square,
     * 9 hue, 9 alpha, separators at +266/+295/+314, swatches from +271.5.
     */
    private void layoutColorPicker(int index) {
        int x = optCellX[index];
        int y = optRowY[index];
        int w = optCellW[index];
        pickerX = x;
        pickerY = y;
        pickerW = w;
        pickerH = PICKER_EXPANDED_H;
        pickerPanelX = x;
        pickerPanelY = y + 14;
        pickerSvX = x + 118;
        pickerSvY = y + 14;
        pickerColH = PICKER_SV_H;
        pickerHueX = x + 238;
        pickerHueY = y + 14;
        pickerAlphaX = x + 252;
        pickerAlphaY = y + 14;
        pickerHexW = PICKER_HEX_W;
        pickerHexX = x + w - 68;
        pickerHexY = y + 2;
        pickerSwX = x + 271;
        pickerSwY = y + 15;
        pickerSwCols = 2;
        pickerSwRows = 6;
        pickerChromaBoxX = x + 7;
        pickerChromaBoxY = y + 17;
        pickerChromaSliderX = x + 61;
        pickerChromaSliderY = y + 30;
        pickerChromaSliderW = 43;
        pickerChromaTypeX = x + 7;
        pickerChromaTypeY = y + 43;
        pickerChromaTypeW = 110;
    }

    private int pickerArgb() {
        return hsvToArgb(pickerHue, pickerSat, pickerBri, pickerAlpha);
    }

    /**
     * Wire text for a colour row: plain {@code #AARRGGBB} while the three chroma children
     * sit at their defaults, otherwise the object form the Rust colour parser reads
     * ({@code {value, chroma, chromaSpeed, chromaType}}). The display always recovers the
     * ARGB through {@link #parseColor}.
     */
    private String colorWireValue(int i, int argb) {
        if (!chromaOn[i] && chromaSpeed[i] == CHROMA_SPEED_DEFAULT
                && chromaType[i] == CHROMA_WAVE) {
            return formatColorHex(argb);
        }
        return colorObjectText(argb, chromaOn[i], chromaSpeed[i], chromaType[i]);
    }

    private static String colorObjectText(int argb, boolean chroma, int speed, int type) {
        return "{\"value\":" + argb
                + ",\"chroma\":" + (chroma ? "true" : "false")
                + ",\"chromaSpeed\":" + clampInt(speed, CHROMA_SPEED_MIN, CHROMA_SPEED_MAX)
                + ",\"chromaType\":\"" + (type == CHROMA_SHIFT ? "shift" : "wave") + "\"}";
    }

    /** Persists the chroma children of one row through the normal edit ring. */
    private void pushChromaEdit(int i) {
        if (i < 0 || i >= optCount) {
            return;
        }
        int argb = parseColor(optValue[i], 0xFFFFFFFF);
        setOptionValue(i, colorWireValue(i, argb));
    }

    private void openColorPicker(int index) {
        pickerOption = index;
        pickerDrag = 0;
        pickerHexEditing = false;
        dropdownOption = -1;
        textOption = -1;
        int argb = parseColor(optValue[index], 0xFFFFFFFF);
        hsvFromArgb(argb, pickerHsv);
        pickerHue = pickerHsv[0];
        pickerSat = pickerHsv[1];
        pickerBri = pickerHsv[2];
        pickerAlpha = (argb >>> 24) & 0xFF;
        pickerHex = hexValue(argb);
        focusArea = AREA_DETAIL;
        optCursor = index;
    }

    /** Collapsed colour header: swatch, hex field, favourite and reset, inside the 14 px row. */
    private void drawColorHeader(int i, int x, int y, int w) {
        int argb = parseColor(optValue[i], 0xFFFFFFFF);
        int preview = chromaOn[i]
                ? chromaArgb(argb, chromaSpeed[i], chromaType[i], x + w) : argb;
        int sx = x + w - 84;
        roundRect(sx, y + 2, 10, 10, 8, 0x35000000);
        roundRect(sx + 1, y + 3, 8, 8, 3, preview);
        roundedOutline(sx + 1, y + 3, 8, 8, 3, 0xAFFFFFFF);
        int hx = x + w - 68;
        boolean hexEditing = pickerOption == i && pickerHexEditing;
        roundRect(hx, y + 2, PICKER_HEX_W, PICKER_HEX_H, 2, hexEditing ? 0x60000000 : 0x30000000);
        if (hexEditing) {
            roundedOutline(hx, y + 2, PICKER_HEX_W, PICKER_HEX_H, 2, ACCENT);
        }
        String hex = hexEditing
                ? pickerHex + ((tick / 6) % 2 == 0 ? "_" : "") : hexValue(argb);
        int textX = hx + 2;
        int room = PICKER_HEX_W - 4;
        if (this.q.a("#" + hex) <= room) {
            this.q.a("#", textX, y + 3, 0x80C1C0BE);
            this.q.a(hex, textX + this.q.a("#"), y + 3, 0x80C1C0BE);
        } else {
            this.q.a(fit(hex, room), textX, y + 3, 0x80C1C0BE);
        }
        boolean favHover = inRect(lastMouseX, lastMouseY, x + w - 20, y + 2, 10, 10);
        drawStar(x + w - 18, y + 4, 6, favHover ? 0xCCFFE066 : 0x80FFE066);
        if (optValue[i] != null && !optValue[i].equals(optDefault[i])) {
            drawSmallReset(x + w - 8, y + 4, 6, TEXT_DIM);
        }
    }

    /** Expanded colour body, 80 high: chroma panel, SV square, hue/alpha columns, swatches. */
    private void drawColorBody(int i, int x, int y) {
        roundRect(pickerPanelX, pickerPanelY, PICKER_PANEL_W, 60, 4, 0x20000000);
        // Chroma children: 110x12 checkbox, 43x12 speed slider, 110 wide type cycler.
        int cbx = pickerChromaBoxX;
        int cby = pickerChromaBoxY;
        roundRect(cbx, cby + 2, 8, 8, 2, chromaOn[i] ? ACCENT : 0x40FFFFFF);
        if (chromaOn[i]) {
            fill(cbx + 2, cby + 4, 4, 4, WHITE);
        }
        this.q.a("Chroma", cbx + 12, cby + 2, 0xFFC1C0BE);
        this.q.a("Speed", pickerPanelX + 7, pickerChromaSliderY + 1, 0xAFC1C0BE);
        String speedText = String.valueOf(chromaSpeed[i]);
        this.q.a(speedText, pickerPanelX + 59 - this.q.a(speedText),
                pickerChromaSliderY + 1, 0xAFC1C0BE);
        int sty = pickerChromaSliderY + 6;
        roundRect(pickerChromaSliderX, sty - 1, pickerChromaSliderW, 3, 1, SLIDER_TRACK);
        int spos = (chromaSpeed[i] - CHROMA_SPEED_MIN) * (pickerChromaSliderW - 4)
                / Math.max(1, CHROMA_SPEED_MAX - CHROMA_SPEED_MIN);
        roundRect(pickerChromaSliderX + spos, sty - 2, 4, 4, 2, SLIDER_HANDLE);
        String typeLabel = CHROMA_TYPE_LABELS[chromaType[i] % CHROMA_TYPE_LABELS.length];
        drawCyclerArrow(pickerChromaTypeX, pickerChromaTypeY, false);
        drawCyclerArrow(pickerChromaTypeX + pickerChromaTypeW - 13, pickerChromaTypeY, true);
        this.q.a(typeLabel, pickerChromaTypeX + (pickerChromaTypeW - this.q.a(typeLabel)) / 2,
                pickerChromaTypeY + 2, 0xAFC1C0BE);

        // SV square: dithered in 3 px cells because the helper has no texture upload path.
        // The cell colours depend only on the hue, so they are regenerated when it changes
        // (Lunar's dynamic_hue_image_<optionId> equivalent).
        int svHue = chromaOn[i]
                ? chromaHue(chromaSpeed[i], chromaType[i], pickerSvX) : pickerHue;
        int svCols = (PICKER_SV_W + PICKER_CELL - 1) / PICKER_CELL;
        int svRows = (PICKER_SV_H + PICKER_CELL - 1) / PICKER_CELL;
        if (svHue != pickerSvHue) {
            pickerSvHue = svHue;
            for (int row = 0; row < svRows; row++) {
                int vy = row * PICKER_CELL;
                int v = 255 - vy * 255 / (PICKER_SV_H - 1);
                for (int col = 0; col < svCols; col++) {
                    int ux = col * PICKER_CELL;
                    int s = ux * 255 / (PICKER_SV_W - 1);
                    pickerSvCells[row * svCols + col] = hsvToArgb(svHue, s, v, 255);
                }
            }
        }
        for (int vy = 0; vy < PICKER_SV_H; vy += PICKER_CELL) {
            int row = vy / PICKER_CELL;
            int cellH = Math.min(PICKER_CELL, PICKER_SV_H - vy);
            for (int ux = 0; ux < PICKER_SV_W; ux += PICKER_CELL) {
                int col = ux / PICKER_CELL;
                int cellW = Math.min(PICKER_CELL, PICKER_SV_W - ux);
                fill(pickerSvX + ux, pickerSvY + vy, cellW, cellH,
                        pickerSvCells[row * svCols + col]);
            }
        }
        roundedOutline(pickerSvX - 1, pickerSvY - 1, PICKER_SV_W + 2, PICKER_SV_H + 2, 1, 0x40FFFFFF);
        int markerX = pickerSvX + pickerSat * (PICKER_SV_W - 1) / 255;
        int markerY = pickerSvY + (255 - pickerBri) * (PICKER_SV_H - 1) / 255;
        roundedOutline(markerX - 2, markerY - 2, 5, 5, 2, 0xFFFFFFFF);
        roundedOutline(markerX - 1, markerY - 1, 3, 3, 1, 0xFF000000);

        // Hue column.
        for (int k = 0; k < pickerColH; k++) {
            fill(pickerHueX, pickerHueY + k, PICKER_COL_W, 1,
                    hsvToArgb(k * 360 / pickerColH, 255, 255, 255));
        }
        int hueMarker = pickerHue * pickerColH / 360;
        fill(pickerHueX - 1, pickerHueY + hueMarker, PICKER_COL_W + 2, 1, 0xFFFFFFFF);

        // Alpha column: checkerboard under a colour ramp.
        for (int k = 0; k < pickerColH; k += 2) {
            fill(pickerAlphaX, pickerAlphaY + k, PICKER_COL_W, Math.min(2, pickerColH - k),
                    ((k / 2) % 2 == 0) ? 0xFF9A9A9A : 0xFF6A6A6A);
        }
        int rgb = hsvToArgb(pickerHue, pickerSat, pickerBri, 255) & 0x00FFFFFF;
        for (int k = 0; k < pickerColH; k++) {
            int a = 255 - k * 255 / Math.max(1, pickerColH - 1);
            fill(pickerAlphaX, pickerAlphaY + k, PICKER_COL_W, 1, (a << 24) | rgb);
        }
        int alphaMarker = (255 - pickerAlpha) * pickerColH / 255;
        fill(pickerAlphaX - 1, pickerAlphaY + alphaMarker, PICKER_COL_W + 2, 1, 0xFFFFFFFF);

        // Column separators, 0x20A2A2A2.
        fill(x + 266, y + 14, 1, 60, 0x20A2A2A2);
        fill(x + 295, y + 14, 1, 60, 0x20A2A2A2);
        fill(x + 314, y + 14, 1, 60, 0x20A2A2A2);

        // Swatches: 12 defaults (2 cols), up to 6 recent (1 col), up to 12 saved (2 cols).
        for (int row = 0; row < 6; row++) {
            int sy = pickerSwY + row * PICKER_SWATCH_PITCH;
            for (int col = 0; col < 2; col++) {
                int k = row * 2 + col;
                if (k < PICKER_DEFAULT_SWATCHES) {
                    drawSwatch(pickerSwX + col * PICKER_SWATCH_PITCH, sy, PICKER_DEFAULTS[k]);
                }
            }
            if (row < pickerRecentCount) {
                drawSwatch(x + 301, sy, pickerRecent[row]);
            }
            for (int col = 0; col < 2; col++) {
                int k = row * 2 + col;
                if (k < pickerSavedCount) {
                    drawSwatch(x + 318 + col * PICKER_SWATCH_PITCH, sy, pickerSaved[k]);
                }
            }
        }
    }

    private void drawSwatch(int x, int y, int argb) {
        roundRect(x, y, PICKER_SWATCH, PICKER_SWATCH, 4, 0x35000000);
        roundRect(x, y, PICKER_SWATCH, PICKER_SWATCH, 4, argb);
    }

    /**
     * Picker body hit test. Returns false for the 14 px header so the option row keeps its
     * own header zones (reset, favourite, hex, expand).
     */
    private boolean pickerClick(int mouseX, int mouseY) {
        if (pickerOption < 0 || pickerOption >= optCount) {
            return false;
        }
        int i = pickerOption;
        if (optRowY[i] < 0 || mouseY < optRowY[i] + OPTION_ROW_H) {
            return false;
        }
        if (!inRect(mouseX, mouseY, pickerX, pickerY + OPTION_ROW_H, pickerW,
                PICKER_EXPANDED_H - OPTION_ROW_H)) {
            // Outside the expanded body: let the row below take the click.
            return false;
        }
        if (inRect(mouseX, mouseY, pickerSvX, pickerSvY, PICKER_SV_W, PICKER_SV_H)) {
            pickerDrag = 1;
            pickerDragAt(mouseX, mouseY);
            return true;
        }
        if (inRect(mouseX, mouseY, pickerHueX, pickerHueY, PICKER_COL_W, pickerColH)) {
            pickerDrag = 2;
            pickerDragAt(mouseX, mouseY);
            return true;
        }
        if (inRect(mouseX, mouseY, pickerAlphaX, pickerAlphaY, PICKER_COL_W, pickerColH)) {
            pickerDrag = 3;
            pickerDragAt(mouseX, mouseY);
            return true;
        }
        if (inRect(mouseX, mouseY, pickerChromaBoxX, pickerChromaBoxY, 110, 12)) {
            chromaOn[i] = !chromaOn[i];
            pushChromaEdit(i);
            return true;
        }
        if (inRect(mouseX, mouseY, pickerChromaSliderX, pickerChromaSliderY,
                pickerChromaSliderW, 12)) {
            pickerDrag = 4;
            pickerDragAt(mouseX, mouseY);
            return true;
        }
        if (inRect(mouseX, mouseY, pickerChromaTypeX, pickerChromaTypeY,
                pickerChromaTypeW, 12)) {
            boolean back = mouseX < pickerChromaTypeX + 13;
            chromaType[i] = (chromaType[i] + (back ? CHROMA_TYPE_LABELS.length - 1 : 1))
                    % CHROMA_TYPE_LABELS.length;
            pushChromaEdit(i);
            return true;
        }
        int swatch = pickerSwatchAt(mouseX, mouseY);
        if (swatch >= 0) {
            applyPickerSwatch(swatch);
            return true;
        }
        return true;
    }

    /** Swatch slot under the mouse: 0-11 defaults, 12-17 recent, 18-29 saved, else -1. */
    private int pickerSwatchAt(int mouseX, int mouseY) {
        if (pickerOption < 0) {
            return -1;
        }
        int x = optCellX[pickerOption];
        for (int row = 0; row < 6; row++) {
            int sy = pickerSwY + row * PICKER_SWATCH_PITCH;
            for (int col = 0; col < 2; col++) {
                if (row * 2 + col < PICKER_DEFAULT_SWATCHES
                        && inRect(mouseX, mouseY, pickerSwX + col * PICKER_SWATCH_PITCH, sy,
                                PICKER_SWATCH, PICKER_SWATCH)) {
                    return row * 2 + col;
                }
                if (row * 2 + col < pickerSavedCount
                        && inRect(mouseX, mouseY, x + 318 + col * PICKER_SWATCH_PITCH, sy,
                                PICKER_SWATCH, PICKER_SWATCH)) {
                    return 18 + row * 2 + col;
                }
            }
            if (row < pickerRecentCount && inRect(mouseX, mouseY, x + 301, sy,
                    PICKER_SWATCH, PICKER_SWATCH)) {
                return 12 + row;
            }
        }
        return -1;
    }

    private void applyPickerSwatch(int slot) {
        int argb;
        if (slot < 12) {
            argb = PICKER_DEFAULTS[slot];
        } else if (slot < 18) {
            argb = pickerRecent[slot - 12];
        } else {
            argb = pickerSaved[slot - 18];
        }
        hsvFromArgb(argb, pickerHsv);
        pickerHue = pickerHsv[0];
        pickerSat = pickerHsv[1];
        pickerBri = pickerHsv[2];
        pickerAlpha = (argb >>> 24) & 0xFF;
        pickerHex = hexValue(argb);
        applyPickerValue();
        pushRecentColor(argb);
    }

    /** Drag math from research/108 5.3: both axes clamp to the inside of the widget. */
    private void pickerDragAt(int mouseX, int mouseY) {
        if (pickerDrag == 1) {
            int u = (mouseX - pickerSvX) * 255 / Math.max(1, PICKER_SV_W - 2);
            int v = 255 - (mouseY - pickerSvY) * 255 / Math.max(1, PICKER_SV_H - 2);
            pickerSat = clampInt(u, 0, 255);
            pickerBri = clampInt(v, 0, 255);
        } else if (pickerDrag == 2) {
            int v = (mouseY - (pickerHueY + 1)) * 360 / Math.max(1, pickerColH - 2);
            pickerHue = ((v % 360) + 360) % 360;
        } else if (pickerDrag == 3) {
            int a = 255 - (mouseY - (pickerAlphaY + 1)) * 255 / Math.max(1, pickerColH - 2);
            pickerAlpha = clampInt(a, 0, 255);
        } else if (pickerDrag == 4) {
            if (pickerOption < 0 || pickerOption >= optCount) {
                return;
            }
            int u = (mouseX - pickerChromaSliderX) * (CHROMA_SPEED_MAX - CHROMA_SPEED_MIN)
                    / Math.max(1, pickerChromaSliderW - 1);
            chromaSpeed[pickerOption] = clampInt(CHROMA_SPEED_MIN + u,
                    CHROMA_SPEED_MIN, CHROMA_SPEED_MAX);
            return;
        } else {
            return;
        }
        pickerHex = hexValue(pickerArgb());
        applyPickerValue();
    }

    private void applyPickerValue() {
        if (pickerOption < 0 || pickerOption >= optCount) {
            return;
        }
        setOptionValue(pickerOption, colorWireValue(pickerOption, pickerArgb()));
    }

    private void commitPicker() {
        if (pickerOption < 0 || pickerOption >= optCount) {
            return;
        }
        int argb = pickerArgb();
        pushRecentColor(argb);
        setOptionValue(pickerOption, colorWireValue(pickerOption, argb));
        pickerHex = hexValue(argb);
        pickerDrag = 0;
    }

    /** Saved (favourite) colours, most recent first, cap 12. */
    private void pushSavedColor(int argb) {
        int at = -1;
        for (int i = 0; i < pickerSavedCount; i++) {
            if (pickerSaved[i] == argb) {
                at = i;
                break;
            }
        }
        if (at == 0) {
            return;
        }
        int limit = at < 0 ? Math.min(pickerSavedCount, PICKER_SAVED_CAP - 1) : at;
        for (int i = limit; i > 0; i--) {
            pickerSaved[i] = pickerSaved[i - 1];
        }
        pickerSaved[0] = argb;
        if (at < 0 && pickerSavedCount < PICKER_SAVED_CAP) {
            pickerSavedCount++;
        }
    }

    /** The header star: saves the colour, or unsaves it when it is already a favourite. */
    private void toggleSavedColor(int argb) {
        int at = -1;
        for (int i = 0; i < pickerSavedCount; i++) {
            if (pickerSaved[i] == argb) {
                at = i;
                break;
            }
        }
        if (at < 0) {
            pushSavedColor(argb);
            return;
        }
        for (int i = at; i < pickerSavedCount - 1; i++) {
            pickerSaved[i] = pickerSaved[i + 1];
        }
        pickerSavedCount--;
        if (pickerSavedCount < PICKER_SAVED_CAP) {
            pickerSaved[pickerSavedCount] = 0;
        }
    }

    private void pushRecentColor(int argb) {
        int at = -1;
        for (int i = 0; i < pickerRecentCount; i++) {
            if (pickerRecent[i] == argb) {
                at = i;
                break;
            }
        }
        if (at == 0) {
            return;
        }
        int stop = at < 0 ? Math.min(pickerRecentCount, PICKER_RECENT_CAP - 1) : at;
        for (int i = stop; i > 0; i--) {
            pickerRecent[i] = pickerRecent[i - 1];
        }
        pickerRecent[0] = argb;
        if (at < 0 && pickerRecentCount < PICKER_RECENT_CAP) {
            pickerRecentCount++;
        }
    }

    /** Hex field keys: 8 value chars, upper-case, non-hex stripped; Enter applies, Esc cancels. */
    private boolean pickerHexKey(char typedChar, int keyCode) {
        if (!pickerHexEditing) {
            return false;
        }
        if (keyCode == KEY_ESCAPE) {
            pickerHexEditing = false;
            pickerHex = hexValue(pickerArgb());
            return true;
        }
        if (keyCode == KEY_ENTER) {
            String padded = padHex8(pickerHex);
            int argb = parseColor("#" + padded, pickerArgb());
            hsvFromArgb(argb, pickerHsv);
            pickerHue = pickerHsv[0];
            pickerSat = pickerHsv[1];
            pickerBri = pickerHsv[2];
            pickerAlpha = (argb >>> 24) & 0xFF;
            pickerHexEditing = false;
            pickerHex = hexValue(argb);
            if (pickerOption >= 0 && pickerOption < optCount) {
                setOptionValue(pickerOption, formatColorHex(argb));
            }
            return true;
        }
        if (keyCode == KEY_BACK) {
            if (pickerHex.length() > 0) {
                pickerHex = pickerHex.substring(0, pickerHex.length() - 1);
            }
            return true;
        }
        int digit = hexDigit(typedChar);
        if (digit >= 0 && pickerHex.length() < PICKER_MAX_HEX) {
            pickerHex += Character.toUpperCase(typedChar);
        }
        return true;
    }

    private static String padHex8(String value) {
        StringBuilder out = new StringBuilder(value == null ? "" : value);
        while (out.length() < 8) {
            out.insert(0, '0');
        }
        return out.length() > 8 ? out.substring(out.length() - 8) : out.toString();
    }

    // ======================================================================================
    // Cosmetics tab
    // ======================================================================================

    /**
     * Category rail: Lunar's 27-node tree collapsed to the top-level 9 plus the children that
     * actually appear in the pushed data. Rows above {@link #cosRailRows} are scrolled.
     */
    private void drawRailCosmetics() {
        int y = railY + PAD;
        this.q.a("Categories", railX + PAD, y, TEXT_DIM);
        y += 12;
        String total = cosItemCount == 1 ? "1 cosmetic" : cosItemCount + " cosmetics";
        this.q.a(fit(total, railW - PAD * 2), railX + PAD, y, TEXT_DISABLED);
        y += 11;
        boolean all = cosCategoryFilter.length() == 0;
        if (all) {
            roundRect(railX + PAD, y, railW - PAD * 2, cosRailRowH, RADIUS_ROW, TAB_BG_SELECTED);
            roundRect(railX + PAD, y, 2, cosRailRowH, 1, ACCENT);
        }
        this.q.a(fit("All", railW - PAD * 2 - 22), railX + PAD + 6, y + 2, all ? TEXT : TEXT_DIM);
        String allCount = String.valueOf(cosItemCount);
        this.q.a(allCount, railX + railW - PAD - 2 - this.q.a(allCount), y + 2,
                all ? TEXT : TEXT_DISABLED);
        y += cosRailRowH + 2;
        if (cosRailTop != y) {
            cosRailTop = y;
            cosRailBottom = railY + railH - PAD;
        }
        if (cosRailRows == 0) {
            this.q.a(fit("no catalogue", railW - PAD * 2), railX + PAD, y + 2, TEXT_DISABLED);
            return;
        }
        for (int i = 0; i < cosRailRows; i++) {
            int ry = cosRailY[i];
            if (ry < 0 || ry + cosRailRowH > cosRailBottom) {
                continue;
            }
            boolean selected = cosRailFilters[i] != null
                    && cosRailFilters[i].equalsIgnoreCase(cosCategoryFilter);
            boolean hover = inRect(lastMouseX, lastMouseY, railX + PAD, ry,
                    railW - PAD * 2, cosRailRowH);
            if (selected || hover) {
                roundRect(railX + PAD, ry, railW - PAD * 2, cosRailRowH, RADIUS_ROW,
                        selected ? TAB_BG_SELECTED : ROW_HOVER);
            }
            if (selected) {
                roundRect(railX + PAD, ry, 2, cosRailRowH, 1, ACCENT);
            }
            int indent = cosRailDepth[i] * 8;
            String label = cosRailLabels[i] == null ? "-" : cosRailLabels[i];
            String count = String.valueOf(cosRailCount[i]);
            int right = railX + railW - PAD - 2;
            int labelW = Math.max(1, right - (railX + PAD + 6 + indent) - this.q.a(count) - 4);
            this.q.a(fit(label, labelW), railX + PAD + 6 + indent, ry + 2,
                    selected ? TEXT : (cosRailDepth[i] == 0 ? TEXT_DIM : TEXT_DISABLED));
            this.q.a(count, right - this.q.a(count), ry + 2,
                    selected ? TEXT : TEXT_DISABLED);
        }
        drawScrollbar(railX + railW - 4, cosRailTop, 3,
                Math.max(0, cosRailBottom - cosRailTop), cosRailRows,
                Math.max(1, (cosRailBottom - cosRailTop) / cosRailRowH), cosRailScroll);
    }

    private void drawCosmeticsContent() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        drawCosmeticSubtabs(x, y, w);
        String raw = OjbsHelper.getCosmeticsPanel();
        boolean empty = raw == null || raw.trim().isEmpty();
        if (empty && cosItemCount == 0 && cosOutfitCount == 0) {
            this.q.a(fit("No appearance data yet (run with cosmetics=on)", w), x,
                    cosToolbarBottom + 2, TEXT_DIM);
            return;
        }
        if (cosSubTab == COS_SUB_RAW) {
            drawCosmeticRaw(x, cosSubY + CHIP_H + 4, w);
            return;
        }
        if (cosSubTab == COS_SUB_OUTFITS) {
            drawCosmeticOutfits();
            return;
        }
        if (cosSubTab == COS_SUB_WARDROBE) {
            drawCosmeticWardrobe();
            return;
        }
        drawCosmeticToolbar();
        if (cosItemCount == 0) {
            this.q.a(fit("Panel has no cosmetic lines - see Raw", Math.max(1, cosGridW)),
                    cosGridX, cosGridY + 2, TEXT_DIM);
            this.q.a(fit("Grammar: #id Name [category] kind asset=ok", Math.max(1, cosGridW)),
                    cosGridX, cosGridY + 12, TEXT_DISABLED);
            if (cosDetailW > 0) {
                drawCosmeticDetail();
            }
            return;
        }
        drawCosmeticGrid();
        if (cosDetailW > 0) {
            drawCosmeticDetail();
        }
    }

    private void drawCosmeticSubtabs(int x, int y, int w) {
        for (int i = 0; i < COS_SUB_LABELS.length; i++) {
            boolean on = i == cosSubTab;
            boolean hover = inRect(lastMouseX, lastMouseY, cosSubX[i], cosSubY, cosSubW[i], CHIP_H);
            roundRect(cosSubX[i], cosSubY, cosSubW[i], CHIP_H, RADIUS_CHIP,
                    on ? CHIP_BG_ON : (hover ? ROW_HOVER : CHIP_BG));
            if (on) {
                fill(cosSubX[i] + 3, cosSubY + CHIP_H - 2, Math.max(1, cosSubW[i] - 6), 1, ACCENT);
            }
            String label = fit(COS_SUB_LABELS[i], cosSubW[i] - 8);
            this.q.a(label, cosSubX[i] + (cosSubW[i] - this.q.a(label)) / 2, cosSubY + 3,
                    on ? WHITE : TEXT_DIM);
        }
        String source = cosDataSource();
        int sw = this.q.a(source);
        int last = COS_SUB_LABELS.length - 1;
        if (x + w - sw > cosSubX[last] + cosSubW[last] + 4) {
            this.q.a(source, x + w - sw, cosSubY + 3, TEXT_DISABLED);
        }
    }

    /** Where the Locker's rows come from: the pushed panel, the optional getters, or both. */
    private String cosDataSource() {
        probeCosGetters();
        int found = 0;
        for (int i = 0; i < COS_GETTERS; i++) {
            if (cosGetters[i] != null) {
                found++;
            }
        }
        if (found == 0) {
            return "panel";
        }
        return found == COS_GETTERS ? "panel+api" : "api";
    }

    /** Mode chips, search field, sort button and the four filter chips. */
    private void drawCosmeticToolbar() {
        for (int i = 0; i < COS_MODE_LABELS.length; i++) {
            boolean on = i == cosMode;
            boolean hover = inRect(lastMouseX, lastMouseY, cosModeX[i], cosModeY, cosModeW[i], CHIP_H);
            roundRect(cosModeX[i], cosModeY, cosModeW[i], CHIP_H, RADIUS_CHIP,
                    on ? ACCENT_DARK : (hover ? ROW_HOVER : CHIP_BG));
            if (on) {
                roundedOutline(cosModeX[i], cosModeY, cosModeW[i], CHIP_H, RADIUS_CHIP, ACCENT);
            }
            String label = fit(COS_MODE_LABELS[i], cosModeW[i] - 6);
            this.q.a(label, cosModeX[i] + (cosModeW[i] - this.q.a(label)) / 2, cosModeY + 3,
                    on ? WHITE : TEXT_DIM);
        }
        roundRect(cosSearchX, cosSearchY, cosSearchW, cosSearchH, RADIUS_CHIP, SEARCH_FILL);
        roundedOutline(cosSearchX, cosSearchY, cosSearchW, cosSearchH, RADIUS_CHIP,
                focusArea == AREA_SEARCH ? ACCENT : SEARCH_BORDER);
        drawMagnifier(cosSearchX + 4, cosSearchY + (cosSearchH - 7) / 2,
                focusArea == AREA_SEARCH ? ACCENT_LIGHT : TEXT_DIM);
        String shown = cosQuery.length() == 0
                ? "search name, category, #id..."
                : cosQuery + ((tick / 10) % 2 == 0 ? "_" : "");
        this.q.a(fit(shown, cosSearchW - 15), cosSearchX + 13,
                cosSearchY + (cosSearchH - this.q.a) / 2 + 1,
                cosQuery.length() == 0 ? TEXT_DISABLED : TEXT);

        boolean sortHover = inRect(lastMouseX, lastMouseY, cosSortX, cosSortY, cosSortW, cosSortH);
        roundRect(cosSortX, cosSortY, cosSortW, cosSortH, RADIUS_CHIP,
                sortHover ? TAB_BG_SELECTED : TAB_BG);
        drawSortGlyph(cosSortX + 3, cosSortY + 4, sortHover ? WHITE : TEXT_DIM);
        String sort = COS_SORT_LABELS[cosSort];
        this.q.a(fit(sort, cosSortW - 15), cosSortX + 13, cosSortY + 3, TEXT_DIM);

        String[] labels = new String[4];
        labels[0] = cosAnimatedOnly ? "Animated: on" : "Animated";
        labels[1] = cosScalableOnly ? "Scalable: on" : "Scalable";
        labels[2] = cosColourFilter >= 0 && cosColourFilter < cosColourCount
                ? "Colour: " + cosColourNames[cosColourFilter] : "Colour: any";
        labels[3] = cosTagFilter >= 0 && cosTagFilter < cosTagCount
                ? "Tag: " + cosTagNames[cosTagFilter] : "Tag: any";
        for (int i = 0; i < 4; i++) {
            boolean on = (i == 0 && cosAnimatedOnly) || (i == 1 && cosScalableOnly)
                    || (i == 2 && cosColourFilter >= 0) || (i == 3 && cosTagFilter >= 0);
            boolean hover = inRect(lastMouseX, lastMouseY, cosFilterX[i], cosFilterY,
                    cosFilterW[i], CHIP_H);
            roundRect(cosFilterX[i], cosFilterY, cosFilterW[i], CHIP_H, RADIUS_CHIP,
                    on ? CHIP_BG_ON : (hover ? ROW_HOVER : CHIP_BG));
            String label = fit(labels[i], cosFilterW[i] - 6);
            this.q.a(label, cosFilterX[i] + 3, cosFilterY + 3, on ? WHITE : TEXT_DIM);
        }
    }

    private void drawCosmeticGrid() {
        if (cosGridW <= 0 || cosGridH <= 0 || cosCellW <= 0 || cosCellH <= 0) {
            return;
        }
        if (cosViewCount == 0) {
            String empty = cosMode == COS_MODE_SEARCH && cosQuery.length() > 0
                    ? "No matches" : "No cosmetics in this filter";
            this.q.a(fit(empty, cosGridW), cosGridX + 2, cosGridY + 4, TEXT_DISABLED);
        }
        for (int slot = 0; slot < COS_MAX_CELLS; slot++) {
            int index = cosCellIndex[slot];
            if (index < 0 || index >= cosItemCount) {
                continue;
            }
            int cx = cosCellX[slot];
            int cy = cosCellY[slot];
            // No scissor exists in this renderer: a partially visible cell is skipped rather
            // than bleeding over the toolbar or the detail pane.
            if (cx < cosGridX || cx + cosCellW > cosGridX + cosGridW) {
                continue;
            }
            if (cy < cosGridY || cy + cosCellH > cosGridY + cosGridH) {
                continue;
            }
            drawCosmeticCard(cx, cy, index);
        }
        drawScrollbar(cosGridX + cosGridW - 4, cosGridY, 3, cosGridH,
                cosRowCount, Math.max(1, cosRowsVisible), cosGridScroll);
    }

    /** One 185x225-proportioned cell: glyph, name, category, #id, state badges. */
    private void drawCosmeticCard(int x, int y, int index) {
        int w = cosCellW;
        int h = cosCellH;
        boolean selected = index == cosSelected;
        boolean hover = index == cosHover;
        roundRectGradient(x, y, w, h, RADIUS_CARD, CARD_FILL_TOP, CARD_FILL_BOTTOM);
        roundRect(x, y, w, h, RADIUS_CARD, CARD_OVERLAY);
        if (selected || hover) {
            roundRect(x, y, w, h, RADIUS_CARD, selected ? CARD_SELECTED : CARD_HOVER);
        }
        if (selected) {
            roundedOutline(x, y, w, h, RADIUS_CARD, ACCENT);
        }
        int inset = w < 60 ? 2 : 5;
        int iconSize = Math.min(w - inset * 2, Math.max(12, h / 2));
        int iconX = x + (w - iconSize) / 2;
        int iconY = y + inset + 2;
        drawCosmeticGlyph(iconX, iconY, iconSize, cosCategories[index]);
        // Equipped badge, top right.
        if (cosEquipped[index]) {
            int bw = this.q.a("EQ") + 4;
            roundRect(x + w - bw - 3, y + 3, bw, 9, RADIUS_CHIP, ACCENT_DARK);
            this.q.a("EQ", x + w - bw - 1, y + 4, WHITE);
        }
        // Favourite star, top left (always visible when set, hover-only otherwise).
        if (cosFavourite[index] || hover) {
            drawStar(x + 4, y + 3, 9, cosFavourite[index] ? 0xFFFFD24A : TEXT_DISABLED);
        }
        if (!cosOwned[index]) {
            drawPadlock(x + 4, y + 16, 7, TEXT_DISABLED);
        }
        int textX = x + inset + 1;
        int textW = w - inset * 2 - 2;
        int ty = iconY + iconSize + 4;
        int fh = this.q.a;
        if (ty + fh <= y + h - 12) {
            String name = cosNames[index] == null ? "-" : cosNames[index];
            this.q.a(fit(name, textW), textX, ty, selected ? WHITE : TEXT);
            ty += fh + 1;
        }
        if (ty + fh <= y + h - 12) {
            this.q.a(fit(cosCategories[index], textW), textX, ty, TEXT_DIM);
        }
        String id = "#" + (cosIds[index] == null ? "?" : cosIds[index]);
        this.q.a(fit(id, Math.max(1, textW / 2)), textX, y + h - 10, TEXT_DISABLED);
        if (h > 40) {
            String kind = cosKinds[index] == null ? "" : cosKinds[index];
            int kw = this.q.a(kind);
            this.q.a(fit(kind, textW / 2), x + w - inset - 1 - Math.min(kw, textW / 2),
                    y + h - 10, cosAssetOk[index] ? TEXT_DISABLED : WARN);
        }
    }

    /**
     * Procedural category glyph. OjbsScreen has no texture loader (it draws only avp quads),
     * so a catalogue texture path cannot be resolved here; the glyph is a coloured tile with
     * the category initial plus a shape per family. A real icon texture would slot in at the
     * top of this method once the helper exposes one.
     */
    private void drawCosmeticGlyph(int x, int y, int size, String category) {
        if (size <= 0) {
            return;
        }
        String cat = category == null ? "unknown" : category.toLowerCase(java.util.Locale.ROOT);
        int fillColor = badgeColor(cat);
        roundRect(x, y, size, size, Math.max(2, size / 8), fillColor);
        roundRect(x + 1, y + 1, size - 2, Math.max(1, size / 2), Math.max(1, size / 8),
                0x30FFFFFF);
        int ink = 0xFF10141A;
        if (cat.equals("hat") || cat.equals("headwear") || cat.equals("bandana")
                || cat.equals("mask") || cat.equals("glasses")) {
            fill(x + size / 5, y + size / 2, size - size * 2 / 5, Math.max(1, size / 10), ink);
            fill(x + size / 4, y + size / 3, size / 2, Math.max(1, size / 5), ink);
        } else if (cat.equals("cloak") || cat.equals("wings") || cat.equals("backpack")) {
            for (int r = 0; r < size / 2; r++) {
                int span = (size / 2 - r) * 2 / 3;
                fill(x + size / 2 - span, y + size / 2 + r, Math.max(1, span * 2), 1, ink);
            }
        } else if (cat.equals("pet") || cat.equals("companion")) {
            fill(x + size / 4, y + size / 3, size / 5, size / 3, ink);
            fill(x + size / 2, y + size / 3, size / 5, size / 3, ink);
            fill(x + size / 4, y + size / 2, size / 2, size / 4, ink);
        } else if (size >= 9) {
            String letter = cat.length() > 0
                    ? cat.substring(0, 1).toUpperCase(java.util.Locale.ROOT) : "?";
            this.q.a(letter, x + (size - this.q.a(letter)) / 2, y + (size - this.q.a) / 2,
                    ink);
        }
    }

    /** 7x9 padlock from quads: body plus a three-row shackle. */
    private void drawPadlock(int x, int y, int size, int argb) {
        int bodyH = Math.max(2, size / 2);
        fill(x, y + size - bodyH, size, bodyH, argb);
        int inner = Math.max(1, size - 2);
        fill(x + 1, y + 1, 1, size - bodyH - 1, argb);
        fill(x + inner - 1, y + 1, 1, size - bodyH - 1, argb);
        fill(x + 1, y, inner, 1, argb);
        fill(x + size / 2 - 1, y + size - bodyH - 1, 1, 2, 0xFF10141A);
    }

    /** Right-hand selection pane: preview, metadata and the Equip / Favourite actions. */
    private void drawCosmeticDetail() {
        if (cosDetailW <= 0 || cosDetailH <= 0) {
            return;
        }
        roundRect(cosDetailX, cosDetailY, cosDetailW, cosDetailH, RADIUS_CARD, 0x50000000);
        roundedOutline(cosDetailX, cosDetailY, cosDetailW, cosDetailH, RADIUS_CARD,
                PANEL_BORDER);
        if (cosSelected < 0 || cosSelected >= cosItemCount) {
            this.q.a(fit("Select an item", cosDetailW - 8), cosDetailX + 4, cosDetailY + 4,
                    TEXT_DISABLED);
            return;
        }
        int index = cosSelected;
        drawCosmeticPreview();
        int x = cosDetailX + 4;
        int w = cosDetailW - 8;
        int y = cosPreviewY + cosPreviewH + 3;
        int bottom = cosEquipY - 2;
        int fh = this.q.a;
        String name = cosNames[index] == null ? "-" : cosNames[index];
        if (y + fh <= bottom) {
            this.q.a(fit(name, w), x, y, WHITE);
            y += fh + 1;
        }
        if (y + fh <= bottom) {
            this.q.a(fit("#" + cosIds[index] + "  " + cosCategories[index], w), x, y, TEXT_DIM);
            y += fh;
        }
        if (y + fh <= bottom) {
            this.q.a(fit(cosKinds[index] + (cosAssetOk[index] ? "  asset ok" : "  asset missing"),
                    w), x, y, cosAssetOk[index] ? TEXT_DIM : WARN);
            y += fh;
        }
        if (y + fh <= bottom) {
            this.q.a(fit(cosEquipped[index] ? "equipped" : (cosOwned[index] ? "owned" : "locked"),
                    w), x, y, cosEquipped[index] ? ACCENT_LIGHT
                    : (cosOwned[index] ? OK : TEXT_DISABLED));
            y += fh;
        }
        if (y + fh <= bottom && cosColors[index] != null && cosColors[index].length() > 0) {
            this.q.a(fit("colours: " + cosColors[index], w), x, y, TEXT_DIM);
            y += fh;
        }
        if (y + fh <= bottom && cosTags[index] != null && cosTags[index].length() > 0) {
            this.q.a(fit("tags: " + cosTags[index], w), x, y, TEXT_DIM);
            y += fh;
        }
        if (y + fh <= bottom) {
            String flags = (cosAnimated[index] ? "animated" : "static")
                    + (cosScalable[index] ? "  scalable" : "");
            this.q.a(fit(flags, w), x, y, TEXT_DISABLED);
        }
        // Equip / unequip.
        boolean equipHover = inRect(lastMouseX, lastMouseY, cosEquipX, cosEquipY,
                cosEquipW, cosEquipH);
        boolean canEquip = cosOwned[index];
        roundRect(cosEquipX, cosEquipY, cosEquipW, cosEquipH, RADIUS_CHIP,
                canEquip ? (equipHover ? ACCENT : ACCENT_DARK) : TAB_BG);
        if (canEquip) {
            roundedOutline(cosEquipX, cosEquipY, cosEquipW, cosEquipH, RADIUS_CHIP, ACCENT_LIGHT);
        }
        String equipLabel = cosEquipped[index] ? "Unequip" : "Equip";
        this.q.a(equipLabel, cosEquipX + (cosEquipW - this.q.a(equipLabel)) / 2,
                cosEquipY + 2, canEquip ? WHITE : TEXT_DISABLED);
        // Favourite.
        boolean favHover = inRect(lastMouseX, lastMouseY, cosFavX, cosFavY, cosFavW, cosFavH);
        roundRect(cosFavX, cosFavY, cosFavW, cosFavH, RADIUS_CHIP,
                favHover ? ROW_HOVER : TAB_BG);
        drawStar(cosFavX + 3, cosFavY + 2, 8, cosFavourite[index] ? 0xFFFFD24A : TEXT_DIM);
        this.q.a("Fav", cosFavX + 14, cosFavY + 2,
                cosFavourite[index] ? 0xFFFFD24A : TEXT_DIM);
    }

    /**
     * 2D stand-in for Lunar's 3D dummy: a pedestal built row by row from {@code isqrt}, a bust
     * (head, shoulders, torso) and a category-tinted glow behind the item. Same primitives the
     * rest of the screen uses; no GL state beyond avp quads.
     */
    private void drawCosmeticPreview() {
        int x = cosPreviewX;
        int y = cosPreviewY;
        int w = cosPreviewW;
        int h = cosPreviewH;
        if (w <= 0 || h <= 0) {
            return;
        }
        roundRect(x, y, w, h, RADIUS_CARD, 0x40101418);
        int cx = x + w / 2;
        int baseY = y + h - 6;
        int rx = Math.max(4, Math.min(w / 2, (int) (w / 3 * cosZoom)));
        // Pedestal: half-ellipse rows, widened by the zoom.
        for (int dy = 0; dy < 4; dy++) {
            int span = isqrt(Math.max(0, rx * rx - (dy * rx / 4) * (dy * rx / 4)));
            fill(cx - span, baseY + dy, span * 2, 1, dy == 0 ? 0x604F94FC : 0x301E1E1E);
        }
        if (drawProjectedPreview(x, y, w, h)) {
            drawPreviewChrome(x, y, w, h);
            return;
        }
        int scale = Math.min(w / 3, h / 3);
        if (scale < 6) {
            return;
        }
        scale = Math.max(4, Math.min(Math.min(w, h) / 2, (int) (scale * cosZoom)));
        float yawRad = (float) Math.toRadians(cosYaw);
        int yawShift = (int) (Math.sin(yawRad) * scale * 0.45f);
        float face = Math.abs((float) Math.cos(yawRad));
        int bodyW = Math.max(2, (int) (scale * 2 / 3 * (0.55f + 0.45f * face)));
        int head = Math.max(3, scale / 4);
        int bustY = baseY - scale;
        int pitchShift = (int) (cosPitch * scale / 120.0f);
        // Shoulders and torso; rows lean toward the yaw offset so a spin reads.
        for (int r = 0; r < scale; r++) {
            int span = bodyW / 2 + (r < scale / 3 ? (scale / 3 - r) / 2 : 0);
            int lean = yawShift * r / Math.max(1, scale);
            fill(cx - span + lean, bustY + r, span * 2, 1, r < 2 ? 0x30FFFFFF : 0x204F94FC);
        }
        // Head: narrowed by yaw, lifted by pitch.
        int headW = Math.max(2, (int) (head * (0.55f + 0.45f * face)));
        roundRect(cx - headW / 2 + yawShift, bustY - head - 1 + pitchShift,
                headW, head, Math.max(1, head / 3), 0xFFB8A88E);
        // Item glow: a category-tinted diamond above the bust, following the camera.
        int glow = Math.max(4, scale / 3);
        int tint = badgeColor(cosCategories[cosSelected]);
        for (int r = 0; r < glow; r++) {
            int span = glow - r;
            fill(cx - span + yawShift * 2, bustY - head - 3 - glow + r + pitchShift,
                    span * 2, 1, (tint & 0x00FFFFFF) | (((r + 1) * 0x30 / glow) << 24));
        }
        // The item itself: the same procedural category glyph the cards use.
        int icon = Math.max(6, Math.min(scale / 2, 14));
        int iconX = Math.max(x + 2, Math.min(x + w - icon - 2, cx - icon / 2 + yawShift * 2));
        int iconY = Math.max(y + 2, bustY - head - 2 - icon + pitchShift);
        drawCosmeticGlyph(iconX, iconY, icon, cosCategories[cosSelected]);
        if (cosEquipped[cosSelected]) {
            roundedOutline(x + 1, y + 1, w - 2, h - 2, RADIUS_CARD, ACCENT);
        }
        drawPreviewChrome(x, y, w, h);
    }

    /** Preset name, preset arrows, zoom and hint shared by the 3D and fallback previews. */
    private void drawPreviewChrome(int x, int y, int w, int h) {
        int cx = x + w / 2;
        String preset = fit(cosPresetName(), Math.max(1, w - 26));
        this.q.a(preset, cx - this.q.a(preset) / 2, cosPresetBarY, TEXT_DISABLED);
        this.q.a("<", cosPresetPrevX + 2, cosPresetPrevY, TEXT_DIM);
        this.q.a(">", cosPresetNextX + 2, cosPresetNextY, TEXT_DIM);
        String zoom = "x" + (Math.round(cosZoom * 10) / 10.0f);
        this.q.a(zoom, x + w - this.q.a(zoom) - 2, y + 2, TEXT_DISABLED);
        if (h > 30) {
            this.q.a("drag - wheel", x + 2, y + 2, TEXT_DISABLED);
        }
    }

    /**
     * Projects the agent-built preview rows into the pane and fills the quads back-to-front.
     *
     * <p>The rows are camera space (see OjbsWorld) around the origin: the model straddles the
     * camera plane symmetrically, so a perspective divide on {@code z} would collapse half of
     * it. The projection is therefore orthographic - x/y scaled to the pane - and z only
     * shades the quad (it is already the painter order, farthest first under the -Z camera).
     * Returns false when there is nothing to draw for the selected item, leaving the 2D bust
     * as the fallback.
     */
    private boolean drawProjectedPreview(int x, int y, int w, int h) {
        if (cosSelected >= 0 && cosSelected < cosItemCount && cosIds[cosSelected] != null
                && !cosIds[cosSelected].equals(cosPreviewRequestedId)) {
            // Selection moved through a path that did not request (view rebuild, page switch).
            cosPreviewBuiltFor = null;
            cosRequestPreview(true);
        }
        int revision = Boot.getPreviewRevision();
        if (revision != cosPreviewRowsRevision) {
            cosPreviewRowsRevision = revision;
            cosPreviewRows = Boot.getPreviewQuads();
            cosPreviewBuiltFor = cosPreviewRequestedId;
        }
        String[] rows = cosPreviewRows;
        if (rows == null || rows.length == 0 || cosSelected < 0 || cosSelected >= cosItemCount
                || cosPreviewBuiltFor == null || cosIds[cosSelected] == null
                || !cosPreviewBuiltFor.equals(cosIds[cosSelected])) {
            return false;
        }
        // Model-space extents are a handful of preview units (a full player model is ~4 tall),
        // so a fifth of the short axis puts one on screen and lets the zoom show.
        float scale = Math.max(4.0f, Math.min(w, h) * 0.22f);
        float cx = x + w / 2.0f;
        float cy = y + h * 0.55f;
        float minDepth = Float.MAX_VALUE;
        float maxDepth = -Float.MAX_VALUE;
        for (int r = 0; r < rows.length; r++) {
            String row = rows[r];
            if (row == null) {
                continue;
            }
            String[] f = row.split("\\|", -1);
            if (f.length != COS_PREVIEW_ROW_FIELDS || !"p".equals(f[0])) {
                continue;
            }
            float depth = (float) parseDouble(f[4], 0);
            if (!Float.isNaN(depth) && !Float.isInfinite(depth)) {
                minDepth = Math.min(minDepth, depth);
                maxDepth = Math.max(maxDepth, depth);
            }
        }
        float span = maxDepth > minDepth ? maxDepth - minDepth : 0.0f;
        int drawn = 0;
        for (int r = 0; r < rows.length; r++) {
            String row = rows[r];
            if (row == null) {
                continue;
            }
            String[] f = row.split("\\|", -1);
            if (f.length != COS_PREVIEW_ROW_FIELDS || !"p".equals(f[0])) {
                continue;
            }
            boolean ok = true;
            for (int c = 0; c < 4 && ok; c++) {
                float vx = (float) parseDouble(f[5 + c * 3], 0);
                float vy = (float) parseDouble(f[6 + c * 3], 0);
                float px = cx + vx * scale;
                float py = cy - vy * scale;
                if (px < x - 64 || px > x + w + 64 || py < y - 64 || py > y + h + 64) {
                    ok = false;
                    break;
                }
                cosProjX[c] = Math.round(px);
                cosProjY[c] = Math.round(py);
            }
            if (!ok) {
                continue;
            }
            // -Z is forward: a larger z is nearer, and the rows are already far-to-near.
            float depth = (float) parseDouble(f[4], 0);
            float shade = span <= 1.0e-6f ? 0.7f : (depth - minDepth) / span;
            int base = cosPreviewPartColor(f[2]);
            fillProjectedPolygon(cosProjX, cosProjY, scaleArgb(base, 0.30f + 0.30f * shade),
                    x, y, w, h);
            outlineProjectedPolygon(cosProjX, cosProjY, scaleArgb(base, 0.55f + 0.40f * shade),
                    x, y, w, h);
            drawn++;
        }
        if (drawn > 0 && cosEquipped[cosSelected]) {
            roundedOutline(x + 1, y + 1, w - 2, h - 2, RADIUS_CARD, ACCENT);
        }
        return drawn > 0;
    }

    /** Part name -> preview tint (Lunar's glass blue for the body, warm skin for the head). */
    private static int cosPreviewPartColor(String part) {
        if ("head".equals(part) || "headwear".equals(part)) {
            return 0xFFB8A88E;
        }
        if ("right_arm".equals(part) || "left_arm".equals(part)) {
            return 0xFF779DD9;
        }
        if ("right_leg".equals(part) || "left_leg".equals(part)) {
            return 0xFF3DDC84;
        }
        if ("body".equals(part)) {
            return 0xFF4F94FC;
        }
        return 0xFFA8A8A8;
    }

    /** ARGB scaled in alpha (and lifted toward white by {@code factor} on the rgb). */
    private static int scaleArgb(int argb, float factor) {
        float f = Math.max(0.0f, Math.min(1.5f, factor));
        int a = Math.round(((argb >>> 24) & 0xFF) * f);
        int r = Math.min(255, Math.round(((argb >> 16) & 0xFF) * (0.5f + f * 0.5f)));
        int g = Math.min(255, Math.round(((argb >> 8) & 0xFF) * (0.5f + f * 0.5f)));
        int b = Math.min(255, Math.round((argb & 0xFF) * (0.5f + f * 0.5f)));
        return (Math.min(255, a) << 24) | (r << 16) | (g << 8) | b;
    }

    /** Scanline fill of the four projected corners, clipped to the preview pane. */
    private void fillProjectedPolygon(int[] xs, int[] ys, int argb, int clipX, int clipY,
            int clipW, int clipH) {
        int minY = ys[0];
        int maxY = ys[0];
        for (int i = 1; i < 4; i++) {
            minY = Math.min(minY, ys[i]);
            maxY = Math.max(maxY, ys[i]);
        }
        minY = Math.max(minY, clipY);
        maxY = Math.min(maxY, clipY + clipH - 1);
        for (int py = minY; py <= maxY; py++) {
            int n = cosProjectedCrossings(xs, ys, py);
            for (int k = 0; k + 1 < n; k += 2) {
                int x0 = Math.max(cosProjCross[k], clipX);
                int x1 = Math.min(cosProjCross[k + 1], clipX + clipW);
                if (x1 > x0) {
                    fill(x0, py, x1 - x0, 1, argb);
                }
            }
        }
    }

    /** Four 1 px edges along the projected corners, clipped to the preview pane. */
    private void outlineProjectedPolygon(int[] xs, int[] ys, int argb, int clipX, int clipY,
            int clipW, int clipH) {
        for (int i = 0; i < 4; i++) {
            int j = (i + 1) % 4;
            drawClippedLine(xs[i], ys[i], xs[j], ys[j], argb, clipX, clipY, clipW, clipH);
        }
    }

    /** Bresenham line clipped per pixel to the pane (the corner bounds keep it short). */
    private void drawClippedLine(int x0, int y0, int x1, int y1, int argb, int clipX, int clipY,
            int clipW, int clipH) {
        int dx = Math.abs(x1 - x0);
        int dy = -Math.abs(y1 - y0);
        int sx = x0 < x1 ? 1 : -1;
        int sy = y0 < y1 ? 1 : -1;
        int err = dx + dy;
        int guard = 0;
        while (guard++ < 4096) {
            if (x0 >= clipX && x0 < clipX + clipW && y0 >= clipY && y0 < clipY + clipH) {
                fill(x0, y0, 1, 1, argb);
            }
            if (x0 == x1 && y0 == y1) {
                return;
            }
            int e2 = 2 * err;
            if (e2 >= dy) {
                err += dy;
                x0 += sx;
            }
            if (e2 <= dx) {
                err += dx;
                y0 += sy;
            }
        }
    }

    /** Sorted x crossings of the polygon edges at row {@code py}; returns the count. */
    private int cosProjectedCrossings(int[] xs, int[] ys, int py) {
        int n = 0;
        for (int i = 0; i < 4; i++) {
            int j = (i + 1) % 4;
            int y0 = ys[i];
            int y1 = ys[j];
            if ((y0 <= py && y1 > py) || (y1 <= py && y0 > py)) {
                float t = (py - y0) / (float) (y1 - y0);
                cosProjCross[n++] = Math.round(xs[i] + t * (xs[j] - xs[i]));
            }
        }
        for (int a = 1; a < n; a++) {
            int value = cosProjCross[a];
            int b = a - 1;
            while (b >= 0 && cosProjCross[b] > value) {
                cosProjCross[b + 1] = cosProjCross[b];
                b--;
            }
            cosProjCross[b + 1] = value;
        }
        return n;
    }

    /** Queues one preview request through the edit ring, replacing the previous request. */
    private void cosRequestPreview(boolean force) {
        if (cosSelected < 0 || cosSelected >= cosItemCount) {
            return;
        }
        String id = cosIds[cosSelected];
        if (id == null || id.length() == 0) {
            return;
        }
        long now = System.currentTimeMillis();
        if (!force && now - cosPreviewRequestMs < COS_PREVIEW_THROTTLE_MS) {
            return;
        }
        // The ring folds '|' inside a value to spaces, so the five request fields are
        // ';'-separated: the entry reads preview|request|<id>;<preset>;<yaw>;<pitch>;<zoom>.
        String value = id + ";" + cosPresetName() + ";" + Math.round(cosYaw) + ";"
                + Math.round(cosPitch) + ";" + cosZoomWire();
        if (value.length() > 64) {
            return;
        }
        if (value.equals(cosPreviewLastRequest)) {
            return;
        }
        cosPreviewLastRequest = value;
        cosPreviewRequestMs = now;
        cosPreviewRequestedId = id;
        OjbsHelper.addModEdit("preview", "request", value);
    }

    /** Zoom as a fixed two-decimal string ("0.65"), locale independent. */
    private String cosZoomWire() {
        int hundredths = Math.round(cosZoom * 100.0f);
        int fraction = hundredths % 100;
        return (hundredths / 100) + "." + (fraction < 10 ? "0" : "") + fraction;
    }

    /** Active camera-preset name: an explicit cycle, else the selected category's preset. */
    private String cosPresetName() {
        if (cosPreset >= 0 && cosPreset < COS_PRESET_COUNT) {
            return COS_CAMERA_PRESETS[cosPreset];
        }
        return cosSelected >= 0 && cosSelected < cosItemCount
                ? cosCategoryPreset(cosCategories[cosSelected]) : "DUMMY";
    }

    private int cosPresetIndexForCategory() {
        String preset = cosPresetName();
        for (int i = 0; i < COS_PRESET_COUNT; i++) {
            if (COS_CAMERA_PRESETS[i].equalsIgnoreCase(preset)) {
                return i;
            }
        }
        return COS_PRESET_COUNT - 1;
    }

    private void cosCyclePreset(int dir) {
        int base = cosPreset >= 0 ? cosPreset : cosPresetIndexForCategory();
        cosPreset = ((base + dir) % COS_PRESET_COUNT + COS_PRESET_COUNT) % COS_PRESET_COUNT;
        cosRequestPreview(true);
    }

    private void cosResetPreview() {
        cosPreset = -1;
        cosYaw = 0;
        cosPitch = 0;
        cosZoom = 1.0f;
        cosRequestPreview(true);
    }

    /** Lunar camera-preset name for a category (research/78 section 3.6), display only. */
    private String cosCategoryPreset(String category) {
        String cat = category == null ? "" : category.toLowerCase(java.util.Locale.ROOT);
        if (cat.equals("hat") || cat.equals("bandana") || cat.equals("glasses")
                || cat.equals("mask")) {
            return "HAT";
        }
        if (cat.equals("cloak") || cat.equals("backpack")) {
            return "CLOAK";
        }
        if (cat.equals("wings")) {
            return "WING";
        }
        if (cat.equals("shoes")) {
            return "SHOES";
        }
        if (cat.equals("belts")) {
            return "BELT";
        }
        if (cat.equals("neckwear")) {
            return "NECK";
        }
        if (cat.equals("wristwear")) {
            return "WRIST";
        }
        if (cat.equals("sword") || cat.equals("pickaxe") || cat.equals("axe")
                || cat.equals("shovel") || cat.equals("hoe") || cat.equals("hand")) {
            return "ITEM";
        }
        if (cat.equals("suits")) {
            return "SUITS";
        }
        return "BUST";
    }

    private void drawCosmeticOutfits() {
        int x = contentX;
        int w = contentW;
        int top = cosOutfitTop;
        if (cosOutfitCount == 0) {
            this.q.a(fit("No outfits pushed", w), x, top, TEXT_DIM);
            int y = top + 12;
            String[] notes = {
                "The helper exposes no outfit table.",
                "API: OjbsHelper.getOutfitTable() -> String[]",
                "     rows \"id|name|favorite\"",
                "Edits: addModEdit(\"outfits\", \"apply|save|favourite\", id)"
            };
            for (int i = 0; i < notes.length && y + this.q.a < contentY + contentH; i++) {
                this.q.a(fit(notes[i], w), x, y, TEXT_DISABLED);
                y += this.q.a + 1;
            }
            return;
        }
        int rowH = 20;
        for (int r = 0; r < cosOutfitRowsVisible; r++) {
            int i = cosOutfitScroll + r;
            if (i >= cosOutfitCount) {
                break;
            }
            int ry = top + r * rowH;
            boolean selected = i == cosOutfitSelected;
            boolean hover = inRect(lastMouseX, lastMouseY, x, ry, w, rowH - 1);
            roundRect(x, ry, w, rowH - 1, RADIUS_ROW,
                    selected ? ROW_SELECTED : (hover ? ROW_HOVER : ROW_BG));
            if (selected) {
                roundRect(x, ry, 2, rowH - 1, 1, ACCENT);
            }
            drawStar(x + 4, ry + 5, 9, cosOutfitFav[i] ? 0xFFFFD24A : TEXT_DISABLED);
            String name = cosOutfitNames[i] == null ? "-" : cosOutfitNames[i];
            this.q.a(fit(name, w - 60), x + 16, ry + 5, selected ? WHITE : TEXT);
            String id = cosOutfitIds[i] == null ? "" : cosOutfitIds[i];
            this.q.a(fit(id, 34), x + w - 36, ry + 5, TEXT_DISABLED);
        }
        drawScrollbar(x + w - 4, top, 3, Math.max(0, cosOutfitRowsVisible * rowH),
                cosOutfitCount, Math.max(1, cosOutfitRowsVisible), cosOutfitScroll);
        int by = cosOutfitApplyY;
        boolean applyHover = inRect(lastMouseX, lastMouseY, cosOutfitApplyX, by,
                cosOutfitBtnW, cosOutfitApplyH);
        roundRect(cosOutfitApplyX, by, cosOutfitBtnW, cosOutfitApplyH, RADIUS_CHIP,
                applyHover ? ACCENT : ACCENT_DARK);
        this.q.a("Apply", cosOutfitApplyX + 4, by + 2, WHITE);
        boolean saveHover = inRect(lastMouseX, lastMouseY, cosOutfitSaveX, by,
                cosOutfitBtnW, cosOutfitApplyH);
        roundRect(cosOutfitSaveX, by, cosOutfitBtnW, cosOutfitApplyH, RADIUS_CHIP,
                saveHover ? ROW_HOVER : TAB_BG);
        this.q.a("Save", cosOutfitSaveX + 4, by + 2, TEXT_DIM);
        boolean favHover = inRect(lastMouseX, lastMouseY, cosOutfitFavX, by,
                cosOutfitBtnW, cosOutfitApplyH);
        roundRect(cosOutfitFavX, by, cosOutfitBtnW, cosOutfitApplyH, RADIUS_CHIP,
                favHover ? ROW_HOVER : TAB_BG);
        drawStar(cosOutfitFavX + 3, by + 2, 8, TEXT_DIM);
        this.q.a("Fav", cosOutfitFavX + 13, by + 2, TEXT_DIM);
    }

    /**
     * Wardrobe sub-tab: the outfit list on the left, the selected outfit's detail on the
     * right, and one action bar (Apply / Save / Fav) at the bottom. Every action is the
     * existing edit ring: {@code outfits|apply|id}, {@code outfits|save|id},
     * {@code outfits|favourite|id}.
     */
    private void drawCosmeticWardrobe() {
        int top = cosOutfitTop;
        int limit = contentY + contentH;
        if (cosOutfitCount == 0) {
            this.q.a(fit("No outfits pushed", contentW), contentX, top, TEXT_DIM);
            int y = top + 12;
            String[] notes = {
                "API: OjbsHelper.getOutfitTable() -> String[]",
                "     rows \"id|name|favorite\"",
                "Edits: addModEdit(\"outfits\", \"apply|save|favourite\", id)"
            };
            for (int i = 0; i < notes.length && y + this.q.a < limit; i++) {
                this.q.a(fit(notes[i], contentW), contentX, y, TEXT_DISABLED);
                y += this.q.a + 1;
            }
            return;
        }
        roundRect(cosWardListX - 2, top - 2, Math.max(1, cosWardListW + 2),
                Math.max(1, cosWardApplyY - 4 - top), RADIUS_CARD, 0x30000000);
        for (int r = 0; r < cosWardRows; r++) {
            int i = cosOutfitScroll + r;
            if (i >= cosOutfitCount) {
                break;
            }
            int ry = cosWardRowY[i];
            if (ry < 0) {
                continue;
            }
            boolean selected = i == cosOutfitSelected;
            boolean hover = inRect(lastMouseX, lastMouseY, cosWardListX, ry, cosWardListW,
                    COS_WARD_ROW_H - 1);
            roundRect(cosWardListX, ry, cosWardListW, COS_WARD_ROW_H - 1, RADIUS_ROW,
                    selected ? ROW_SELECTED : (hover ? ROW_HOVER : ROW_BG));
            if (selected) {
                roundRect(cosWardListX, ry, 2, COS_WARD_ROW_H - 1, 1, ACCENT);
            }
            drawStar(cosWardListX + 4, ry + 3, 8,
                    cosOutfitFav[i] ? 0xFFFFD24A : TEXT_DISABLED);
            String name = cosOutfitNames[i] == null ? "-" : cosOutfitNames[i];
            this.q.a(fit(name, cosWardListW - 18), cosWardListX + 14, ry + 4,
                    selected ? WHITE : TEXT);
        }
        drawScrollbar(cosWardListX + cosWardListW - 4, top, 3,
                Math.max(0, cosWardApplyY - 4 - top), cosOutfitCount,
                Math.max(1, cosWardRows), cosOutfitScroll);

        if (cosWardDetailW > 12) {
            int dx = cosWardDetailX;
            int dw = cosWardDetailW;
            roundRect(dx, top - 2, dw, Math.max(1, cosWardApplyY - 4 - top), RADIUS_CARD,
                    0x40000000);
            int sel = cosOutfitSelected;
            if (sel < 0 || sel >= cosOutfitCount) {
                this.q.a(fit("Select an outfit", dw - 6), dx + 3, top, TEXT_DISABLED);
            } else {
                int dy = top;
                this.q.a(fit(cosOutfitNames[sel] == null ? "-" : cosOutfitNames[sel], dw - 6),
                        dx + 3, dy, WHITE);
                dy += this.q.a + 1;
                this.q.a(fit("#" + (cosOutfitIds[sel] == null ? "?" : cosOutfitIds[sel]),
                        dw - 6), dx + 3, dy, TEXT_DISABLED);
                dy += this.q.a + 2;
                this.q.a(fit(cosOutfitFav[sel] ? "favourite" : "not favourite", dw - 6),
                        dx + 3, dy, cosOutfitFav[sel] ? 0xFFFFD24A : TEXT_DIM);
                dy += this.q.a + 2;
                int equipped = cosEquippedCount();
                this.q.a(fit(equipped + " item" + (equipped == 1 ? "" : "s") + " equipped",
                        dw - 6), dx + 3, dy, TEXT_DIM);
                dy += this.q.a + 1;
                int shown = 0;
                for (int i = 0; i < cosItemCount && shown < 4
                        && dy + this.q.a < cosWardApplyY - 2; i++) {
                    if (!cosEquipped[i]) {
                        continue;
                    }
                    this.q.a(fit("- " + cosNames[i], dw - 6), dx + 3, dy, TEXT_DISABLED);
                    dy += this.q.a;
                    shown++;
                }
                if (equipped > shown && dy + this.q.a < cosWardApplyY - 2) {
                    this.q.a(fit("+" + (equipped - shown) + " more", dw - 6), dx + 3, dy,
                            TEXT_DISABLED);
                }
            }
        }
        int by = cosWardApplyY;
        drawWardrobeButton(cosWardApplyX, by, cosWardApplyW, "Apply", ACCENT_DARK, WHITE);
        drawWardrobeButton(cosWardSaveX, by, cosWardApplyW, "Save", TAB_BG, TEXT_DIM);
        boolean favHover = inRect(lastMouseX, lastMouseY, cosWardFavX, by, cosWardApplyW,
                COS_WARD_BTN_H);
        roundRect(cosWardFavX, by, cosWardApplyW, COS_WARD_BTN_H, RADIUS_CHIP,
                favHover ? ROW_HOVER : TAB_BG);
        int sel = cosOutfitSelected;
        boolean fav = sel >= 0 && sel < cosOutfitCount && cosOutfitFav[sel];
        drawStar(cosWardFavX + 3, by + 2, 8, fav ? 0xFFFFD24A : TEXT_DIM);
        this.q.a("Fav", cosWardFavX + 13, by + 3, fav ? 0xFFFFD24A : TEXT_DIM);
    }

    private void drawWardrobeButton(int x, int y, int w, String label, int bg, int fg) {
        boolean hover = inRect(lastMouseX, lastMouseY, x, y, w, COS_WARD_BTN_H);
        roundRect(x, y, w, COS_WARD_BTN_H, RADIUS_CHIP, hover ? ACCENT : bg);
        this.q.a(label, x + 4, y + 3, hover ? WHITE : fg);
    }

    /** Rows, scroll clamp and the action bar rects for the wardrobe sub-tab. */
    private void layoutCosmeticWardrobe() {
        int top = cosOutfitTop;
        int bottom = contentY + contentH;
        cosWardApplyY = bottom - COS_WARD_BTN_H;
        int gap = 3;
        int btnW = Math.max(18, (contentW - gap * 2) / 3);
        cosWardApplyW = btnW;
        cosWardApplyX = contentX;
        cosWardSaveX = contentX + btnW + gap;
        cosWardFavX = contentX + (btnW + gap) * 2;
        int listBottom = Math.max(top, cosWardApplyY - 4);
        cosWardRows = Math.max(1, (listBottom - top) / COS_WARD_ROW_H);
        cosOutfitRowsVisible = cosWardRows;
        cosOutfitScroll = clampInt(cosOutfitScroll, 0,
                Math.max(0, cosOutfitCount - cosWardRows));
        cosOutfitSelected = clampInt(cosOutfitSelected, 0, Math.max(0, cosOutfitCount - 1));
        int split = contentW >= 170 ? contentW * 56 / 100 : contentW;
        cosWardListX = contentX;
        cosWardListW = Math.max(1, split - 4);
        cosWardDetailX = contentX + split;
        cosWardDetailW = Math.max(0, contentW - split);
        for (int i = 0; i < COS_MAX_OUTFITS; i++) {
            cosWardRowY[i] = -1;
        }
        for (int r = 0; r < cosWardRows; r++) {
            int i = cosOutfitScroll + r;
            if (i >= cosOutfitCount) {
                break;
            }
            cosWardRowY[i] = top + r * COS_WARD_ROW_H;
        }
    }

    private int cosEquippedCount() {
        int count = 0;
        for (int i = 0; i < cosItemCount; i++) {
            if (cosEquipped[i]) {
                count++;
            }
        }
        return count;
    }

    /** Original text view, kept as the Raw sub-tab. */
    private void drawCosmeticRaw(int x, int y, int w) {
        String raw = OjbsHelper.getCosmeticsPanel();
        if (raw == null || raw.trim().isEmpty()) {
            this.q.a(fit("No appearance data yet (run with cosmetics=on)", w), x, y, TEXT_DIM);
            return;
        }
        String[] lines = raw.split("\n", -1);
        int lineH = this.q.a + 2;
        int bottom = contentY + contentH;
        int maxLines = Math.max(1, (bottom - y) / lineH + 1);
        int total = Math.min(lines.length, COS_MAX_LINES);
        boolean overflow = lines.length > maxLines;
        int shown = overflow ? Math.max(1, maxLines - 1) : total;
        for (int i = 0; i < shown && i < total; i++) {
            String line = lines[i] == null ? "" : lines[i];
            this.q.a(fit(line, w), x, y, i == 0 ? TEXT : TEXT_DIM);
            y += lineH;
        }
        if (overflow) {
            String more = "... (+" + (lines.length - shown) + " more)";
            this.q.a(fit(more, w), x, y, TEXT_DIM);
        }
    }

    // ======================================================================================
    // Cosmetics model: parse the pushed panel, build the tree and the view
    // ======================================================================================

    /** Reparses only when the panel string instance changed. Never throws. */
    private void syncCosmetics() {
        String raw = OjbsHelper.getCosmeticsPanel();
        if (raw == null) {
            raw = "";
        }
        int stamp = cosGetterStamp();
        if (cosParsed && raw == cosParsedRaw && stamp == cosParsedGetterStamp) {
            return;
        }
        cosParsedRaw = raw;
        cosParsed = true;
        cosParsedGetterStamp = stamp;
        parseCosmeticsPanel(raw);
    }

    /** Bitmask of the optional getters that resolved on the last probe. */
    private int cosGetterStamp() {
        probeCosGetters();
        int stamp = 0;
        for (int i = 0; i < COS_GETTERS; i++) {
            if (cosGetters[i] != null) {
                stamp |= 1 << i;
            }
        }
        return stamp;
    }

    /**
     * Parses the producer's line grammar into the bounded catalogue arrays. Lines that do not
     * match are user headers; the Raw sub-tab still shows them.
     */
    private void parseCosmeticsPanel(String raw) {
        if (raw == null) {
            raw = "";
        }
        cosItemCount = 0;
        cosOutfitCount = 0;
        cosRevision++;
        int start = 0;
        int length = raw.length();
        int parsedLines = 0;
        while (start <= length && parsedLines < COS_MAX_LINES) {
            int end = raw.indexOf('\n', start);
            if (end < 0) {
                end = length;
            }
            String line = raw.substring(start, end).trim();
            start = end + 1;
            parsedLines++;
            if (line.length() == 0) {
                continue;
            }
            if (line.charAt(0) == '#') {
                parseCosmeticLine(line);
            } else if (cosIsOutfitLine(line)) {
                parseOutfitLine(line);
            }
        }
        mergeCosmeticHelperRows();
        applyCosmeticOverrides();
        rebuildCosmeticsCategories();
        rebuildCosmeticFilterNames();
        cosTokenizeQuery();
        if (cosSelected < 0 || cosSelected >= cosItemCount) {
            cosSelected = cosItemCount > 0 ? 0 : -1;
        }
        cosOutfitSelected = clampInt(cosOutfitSelected, 0, Math.max(0, cosOutfitCount - 1));
        cosViewDirty = true;
        cosCellScroll = -1;
        rebuildCosmeticsView();
    }

    /** One item line: {@code #<id> <Name> [<category>] <kind> asset=ok|missing [k=v ...]}. */
    private void parseCosmeticLine(String line) {
        if (cosItemCount >= COS_MAX_ITEMS) {
            return;
        }
        int idEnd = line.indexOf(' ', 1);
        String id = (idEnd < 0 ? line.substring(1) : line.substring(1, idEnd)).trim();
        if (id.length() == 0) {
            return;
        }
        for (int i = 0; i < cosItemCount; i++) {
            if (id.equals(cosIds[i])) {
                return;
            }
        }
        int lb = line.indexOf('[');
        int rb = lb >= 0 ? line.indexOf(']', lb + 1) : -1;
        String name = idEnd < 0 ? id
                : line.substring(idEnd + 1, lb >= 0 ? lb : line.length()).trim();
        String category = rb > lb ? line.substring(lb + 1, rb).trim() : "unknown";
        String rest = rb >= 0 ? line.substring(rb + 1).trim() : "";
        String[] words = rest.length() == 0 ? new String[0] : rest.split("\\s+");
        boolean kindFirst = words.length > 0 && words[0].indexOf('=') < 0;
        int slot = cosItemCount;
        cosIds[slot] = id;
        cosNames[slot] = name.length() == 0 ? "#" + id : name;
        cosCategories[slot] = category.length() == 0 ? "unknown" : category;
        cosKinds[slot] = kindFirst ? words[0] : "unknown";
        cosColors[slot] = "";
        cosTags[slot] = "";
        cosAssetOk[slot] = true;
        cosOwned[slot] = true;
        cosFavourite[slot] = false;
        cosEquipped[slot] = false;
        cosIsNew[slot] = false;
        cosAnimated[slot] = false;
        cosScalable[slot] = false;
        cosAcquired[slot] = cosParseLong(id, slot);
        for (int k = kindFirst ? 1 : 0; k < words.length; k++) {
            cosParseField(slot, words[k]);
        }
        cosItemCount++;
    }

    /** Optional {@code key=value} tail fields; unknown keys are ignored. */
    private void cosParseField(int slot, String word) {
        int eq = word.indexOf('=');
        if (eq <= 0) {
            return;
        }
        String key = word.substring(0, eq).toLowerCase(java.util.Locale.ROOT);
        String value = word.substring(eq + 1);
        if (key.equals("asset")) {
            cosAssetOk[slot] = value.equalsIgnoreCase("ok");
        } else if (key.equals("owned")) {
            cosOwned[slot] = cosBool(value, true);
        } else if (key.equals("fav") || key.equals("favorite") || key.equals("favourite")) {
            cosFavourite[slot] = cosBool(value, false);
        } else if (key.equals("equipped") || key.equals("active")) {
            cosEquipped[slot] = cosBool(value, false);
        } else if (key.equals("new")) {
            cosIsNew[slot] = cosBool(value, false);
        } else if (key.equals("animated")) {
            cosAnimated[slot] = cosBool(value, false);
        } else if (key.equals("scalable")) {
            cosScalable[slot] = cosBool(value, false);
        } else if (key.equals("colors") || key.equals("colours")) {
            cosColors[slot] = cosCleanList(value);
        } else if (key.equals("tags")) {
            cosTags[slot] = cosCleanList(value);
        } else if (key.equals("acquired")) {
            cosAcquired[slot] = cosParseLong(value, slot);
        }
    }

    /** {@code outfit <id> <name>} - the prefix must be the whole word, not "outfits ...". */
    private static boolean cosIsOutfitLine(String line) {
        if (!line.regionMatches(true, 0, "outfit", 0, 6)) {
            return false;
        }
        return line.length() == 6 || line.charAt(6) == ' ' || line.charAt(6) == ':';
    }

    private void parseOutfitLine(String line) {
        if (cosOutfitCount >= COS_MAX_OUTFITS) {
            return;
        }
        String rest = line.substring(6).trim();
        if (rest.startsWith(":")) {
            rest = rest.substring(1).trim();
        }
        String[] words = rest.length() == 0 ? new String[0] : rest.split("\\s+");
        if (words.length == 0) {
            return;
        }
        int slot = cosOutfitCount;
        cosOutfitIds[slot] = words[0];
        StringBuilder name = new StringBuilder();
        for (int i = 1; i < words.length; i++) {
            if (words[i].indexOf('=') > 0) {
                String[] pair = words[i].split("=", 2);
                if (pair[0].equalsIgnoreCase("fav") || pair[0].equalsIgnoreCase("favorite")
                        || pair[0].equalsIgnoreCase("favourite")) {
                    cosOutfitFav[slot] = cosBool(pair[1], false);
                }
                continue;
            }
            if (name.length() > 0) {
                name.append(' ');
            }
            name.append(words[i]);
        }
        cosOutfitNames[slot] = name.length() == 0 ? words[0] : name.toString();
        cosOutfitCount++;
    }

    // ---- optional helper getters (same probe contract as the staff page) -----------------

    /** Probes getCosmeticCatalogue/getCosmeticState/getOutfitTable by reflection. */
    private void probeCosGetters() {
        int revision = OjbsHelper.getModTableRevision();
        boolean stale = tick - cosGettersTick >= COS_PROBE_TICKS;
        if (cosGettersProbed && revision == cosGettersRevision && !stale) {
            return;
        }
        cosGettersProbed = true;
        cosGettersRevision = revision;
        cosGettersTick = tick;
        for (int i = 0; i < COS_GETTERS; i++) {
            try {
                cosGetters[i] = OjbsHelper.class.getMethod(COS_GETTER_NAMES[i]);
            } catch (Throwable ignored) {
                cosGetters[i] = null;
            }
        }
    }

    /** One optional getter's rows, or null when the bridge does not expose it (yet). */
    private String[] cosHelperRows(int slot) {
        if (slot < 0 || slot >= COS_GETTERS) {
            return null;
        }
        probeCosGetters();
        java.lang.reflect.Method method = cosGetters[slot];
        if (method == null) {
            return null;
        }
        try {
            Object out = method.invoke(null);
            return out instanceof String[] ? (String[]) out : null;
        } catch (Throwable ignored) {
            return null;
        }
    }

    /**
     * Folds the optional pushes into the panel model, in order: catalogue rows add or update
     * items, state rows set owned/equipped/favourite/new by id, outfit rows upsert the
     * wardrobe list. Absent getters leave the parsed panel untouched.
     */
    private void mergeCosmeticHelperRows() {
        String[] catalogue = cosHelperRows(COS_GETTER_CATALOGUE);
        if (catalogue != null) {
            for (int r = 0; r < catalogue.length && r < COS_MAX_LINES; r++) {
                String[] f = staffFields(catalogue[r]);
                String id = field(f, 0, "");
                if (id.length() == 0) {
                    continue;
                }
                int index = cosUpsertItem(id);
                if (index < 0) {
                    break;
                }
                cosNames[index] = field(f, 1, cosNames[index]);
                cosCategories[index] = field(f, 2, cosCategories[index]);
                cosKinds[index] = field(f, 3, cosKinds[index]);
                if (f.length > 4 && f[4].length() > 0) {
                    cosAssetOk[index] = !f[4].equalsIgnoreCase("missing")
                            && cosBool(f[4], cosAssetOk[index]);
                }
                if (f.length > 5 && f[5].length() > 0) {
                    cosAnimated[index] = cosBool(f[5], cosAnimated[index]);
                }
                if (f.length > 6 && f[6].length() > 0) {
                    cosScalable[index] = cosBool(f[6], cosScalable[index]);
                }
                if (f.length > 7) {
                    cosColors[index] = cosCleanList(f[7]);
                }
                if (f.length > 8) {
                    cosTags[index] = cosCleanList(f[8]);
                }
            }
        }
        String[] state = cosHelperRows(COS_GETTER_STATE);
        if (state != null) {
            for (int r = 0; r < state.length && r < COS_MAX_LINES; r++) {
                String[] f = staffFields(state[r]);
                int index = cosIndexOf(field(f, 0, ""));
                if (index < 0) {
                    continue;
                }
                cosOwned[index] = cosBool(field(f, 1, "true"), cosOwned[index]);
                cosEquipped[index] = cosBool(field(f, 2, "false"), cosEquipped[index]);
                cosFavourite[index] = cosBool(field(f, 3, "false"), cosFavourite[index]);
                cosIsNew[index] = cosBool(field(f, 4, "false"), cosIsNew[index]);
            }
        }
        String[] outfits = cosHelperRows(COS_GETTER_OUTFITS);
        if (outfits != null) {
            for (int r = 0; r < outfits.length && r < COS_MAX_LINES; r++) {
                String[] f = staffFields(outfits[r]);
                String id = field(f, 0, "");
                if (id.length() == 0) {
                    continue;
                }
                int slot = cosOutfitIndexOf(id);
                if (slot < 0) {
                    if (cosOutfitCount >= COS_MAX_OUTFITS) {
                        break;
                    }
                    slot = cosOutfitCount++;
                    cosOutfitIds[slot] = id;
                    cosOutfitNames[slot] = id;
                    cosOutfitFav[slot] = false;
                }
                cosOutfitNames[slot] = field(f, 1, cosOutfitNames[slot]);
                cosOutfitFav[slot] = cosBool(field(f, 2, "false"), cosOutfitFav[slot]);
            }
        }
    }

    /** Finds or appends an item slot with the same defaults parseCosmeticLine uses. */
    private int cosUpsertItem(String id) {
        int index = cosIndexOf(id);
        if (index >= 0) {
            return index;
        }
        if (cosItemCount >= COS_MAX_ITEMS) {
            return -1;
        }
        index = cosItemCount++;
        cosIds[index] = id;
        cosNames[index] = "#" + id;
        cosCategories[index] = "unknown";
        cosKinds[index] = "unknown";
        cosColors[index] = "";
        cosTags[index] = "";
        cosAssetOk[index] = true;
        cosOwned[index] = true;
        cosFavourite[index] = false;
        cosEquipped[index] = false;
        cosIsNew[index] = false;
        cosAnimated[index] = false;
        cosScalable[index] = false;
        cosAcquired[index] = 0L;
        return index;
    }

    private int cosOutfitIndexOf(String id) {
        if (id == null) {
            return -1;
        }
        for (int i = 0; i < cosOutfitCount; i++) {
            if (id.equals(cosOutfitIds[i])) {
                return i;
            }
        }
        return -1;
    }

    /**
     * Re-applies optimistic toggles stamped for the current revision. A new catalogue
     * revision bumps {@link #cosRevision}, which retires every stamp, so pushed state wins.
     */
    private void applyCosmeticOverrides() {
        for (int i = 0; i < COS_MAX_ITEMS; i++) {
            if (cosOverrideRevision[i] <= 0) {
                continue;
            }
            if (cosOverrideRevision[i] != cosRevision) {
                cosOverrideRevision[i] = 0;
                continue;
            }
            if (i < cosItemCount) {
                cosEquipped[i] = cosEquipOverride[i];
                cosFavourite[i] = cosFavOverride[i];
            }
        }
        for (int i = 0; i < COS_MAX_OUTFITS; i++) {
            if (cosOutfitOverrideRevision[i] <= 0) {
                continue;
            }
            if (cosOutfitOverrideRevision[i] != cosRevision) {
                cosOutfitOverrideRevision[i] = 0;
                continue;
            }
            if (i < cosOutfitCount) {
                cosOutfitFav[i] = cosOutfitFavOverride[i];
            }
        }
    }

    /**
     * Rebuilds the category rail: the 9 Lunar top-level tabs in their enum order, each with
     * the child categories present in the data, then any unknown category as its own root.
     */
    private void rebuildCosmeticsCategories() {
        cosCatCount = 0;
        for (int i = 0; i < cosItemCount && cosCatCount < COS_MAX_CATEGORIES; i++) {
            String cat = cosCategories[i];
            if (cat == null || cat.length() == 0) {
                cat = "unknown";
            }
            boolean seen = false;
            for (int k = 0; k < cosCatCount; k++) {
                if (cat.equalsIgnoreCase(cosCatNames[k])) {
                    seen = true;
                    break;
                }
            }
            if (!seen) {
                cosCatNames[cosCatCount++] = cat;
            }
        }
        int rows = 0;
        for (int t = 0; t < COS_TOP_LEVEL.length && rows < COS_MAX_RAIL; t++) {
            String top = COS_TOP_LEVEL[t];
            int count = cosCategoryCount(top);
            if (count == 0) {
                continue;
            }
            rows = cosAddRailRow(rows, top, top, 0, count);
            for (int c = 0; c < cosCatCount && rows < COS_MAX_RAIL; c++) {
                String child = cosCatNames[c];
                if (!cosParentOf(child).equals(top) || child.equalsIgnoreCase(top)) {
                    continue;
                }
                rows = cosAddRailRow(rows, child, child, 1, cosCategoryCount(child));
            }
        }
        // Categories outside the known Lunar tree become roots of their own.
        for (int c = 0; c < cosCatCount && rows < COS_MAX_RAIL; c++) {
            String cat = cosCatNames[c];
            if (cosIsKnownCategory(cat)) {
                continue;
            }
            rows = cosAddRailRow(rows, cat, cat, 0, cosCategoryCount(cat));
        }
        cosRailRows = rows;
        cosRailScroll = clampInt(cosRailScroll, 0,
                Math.max(0, cosRailRows - Math.max(1, (cosRailBottom - cosRailTop) / cosRailRowH)));
    }

    private int cosAddRailRow(int row, String label, String filter, int depth, int count) {
        cosRailLabels[row] = label;
        cosRailFilters[row] = filter;
        cosRailDepth[row] = depth;
        cosRailCount[row] = count;
        return row + 1;
    }

    private boolean cosIsKnownCategory(String cat) {
        if (cat == null) {
            return false;
        }
        for (int t = 0; t < COS_TOP_LEVEL.length; t++) {
            if (cat.equalsIgnoreCase(COS_TOP_LEVEL[t])) {
                return true;
            }
        }
        return !cosParentOf(cat).equalsIgnoreCase(cat);
    }

    /** Items whose category (or whose parent group) equals {@code filter}. */
    private int cosCategoryCount(String filter) {
        int count = 0;
        for (int i = 0; i < cosItemCount; i++) {
            if (cosItemMatchesCategory(i, filter)) {
                count++;
            }
        }
        return count;
    }

    private boolean cosItemMatchesCategory(int item, String filter) {
        if (filter == null || filter.length() == 0) {
            return true;
        }
        String cat = cosCategories[item] == null ? "unknown" : cosCategories[item];
        return cat.equalsIgnoreCase(filter) || cosParentOf(cat).equalsIgnoreCase(filter);
    }

    /** Maps a category to its Lunar parent tab; unknown categories are their own parent. */
    private String cosParentOf(String category) {
        String cat = category == null ? "" : category.toLowerCase(java.util.Locale.ROOT);
        for (int i = 0; i < COS_HEADWEAR_CHILDREN.length; i++) {
            if (cat.equals(COS_HEADWEAR_CHILDREN[i])) {
                return "HEADWEAR";
            }
        }
        for (int i = 0; i < COS_BODYWEAR_CHILDREN.length; i++) {
            if (cat.equals(COS_BODYWEAR_CHILDREN[i])) {
                return "BODYWEAR_UI";
            }
        }
        for (int i = 0; i < COS_ITEM_CHILDREN.length; i++) {
            if (cat.equals(COS_ITEM_CHILDREN[i])) {
                return "ITEM";
            }
        }
        return category == null ? "UNKNOWN" : category.toUpperCase(java.util.Locale.ROOT);
    }

    /** Distinct tags and colours across the catalogue, capped per Lunar's chip lists. */
    private void rebuildCosmeticFilterNames() {
        cosTagCount = 0;
        cosColourCount = 0;
        for (int i = 0; i < cosItemCount; i++) {
            cosTagCount = cosCollectNames(cosTags[i], cosTagNames, cosTagCount, COS_MAX_TAGS);
            cosColourCount = cosCollectNames(cosColors[i], cosColourNames, cosColourCount,
                    COS_MAX_COLOURS);
        }
        if (cosTagFilter >= cosTagCount) {
            cosTagFilter = -1;
        }
        if (cosColourFilter >= cosColourCount) {
            cosColourFilter = -1;
        }
    }

    private int cosCollectNames(String csv, String[] into, int count, int cap) {
        if (csv == null || csv.length() == 0 || count >= cap) {
            return count;
        }
        String[] parts = csv.split(",");
        for (int p = 0; p < parts.length && count < cap; p++) {
            String name = parts[p].trim();
            if (name.length() == 0) {
                continue;
            }
            boolean seen = false;
            for (int i = 0; i < count; i++) {
                if (name.equalsIgnoreCase(into[i])) {
                    seen = true;
                    break;
                }
            }
            if (!seen) {
                into[count++] = name;
            }
        }
        return count;
    }

    // ---- list modes, sort, search ---------------------------------------------------------

    private void rebuildCosmeticsView() {
        cosViewDirty = false;
        cosViewCount = 0;
        boolean[] added = new boolean[COS_MAX_ITEMS];
        boolean searching = cosMode == COS_MODE_SEARCH && cosQuery.trim().length() > 0;
        boolean filters = cosMode == COS_MODE_FILTER;
        if (searching) {
            String whole = cosQuery.trim().toLowerCase(java.util.Locale.ROOT);
            // Pass 1: exact substring, source order.
            for (int i = 0; i < cosItemCount; i++) {
                if (!cosItemMatchesCategory(i, cosCategoryFilter) || !cosSearchable(i, whole)) {
                    continue;
                }
                added[i] = true;
                cosView[cosViewCount++] = i;
            }
            // Pass 2: every token matches.
            for (int i = 0; i < cosItemCount; i++) {
                if (added[i] || !cosItemMatchesCategory(i, cosCategoryFilter)
                        || !cosAllTokens(i)) {
                    continue;
                }
                added[i] = true;
                cosView[cosViewCount++] = i;
            }
            // Pass 3: fuzzy, score-sorted inside the fuzzy segment only.
            int fuzzyStart = cosViewCount;
            for (int i = 0; i < cosItemCount; i++) {
                if (added[i] || !cosItemMatchesCategory(i, cosCategoryFilter)) {
                    continue;
                }
                if (cosTokenScore(i) <= 0) {
                    continue;
                }
                added[i] = true;
                cosView[cosViewCount++] = i;
            }
            for (int i = fuzzyStart + 1; i < cosViewCount; i++) {
                int value = cosView[i];
                int score = cosTokenScore(value);
                int j = i - 1;
                while (j >= fuzzyStart && cosTokenScore(cosView[j]) < score) {
                    cosView[j + 1] = cosView[j];
                    j--;
                }
                cosView[j + 1] = value;
            }
        } else {
            for (int i = 0; i < cosItemCount; i++) {
                if (!cosItemMatchesCategory(i, cosCategoryFilter)) {
                    continue;
                }
                if (filters && !cosFilterMatch(i)) {
                    continue;
                }
                cosView[cosViewCount++] = i;
            }
            cosSortView();
        }
        cosRowCount = (cosViewCount + Math.max(1, cosCols) - 1) / Math.max(1, cosCols);
        cosGridScroll = clampInt(cosGridScroll, 0,
                Math.max(0, cosRowCount - Math.max(1, cosRowsVisible)));
        if (cosSelected < 0 || cosSelected >= cosItemCount) {
            cosSelected = cosViewCount > 0 ? cosView[0] : -1;
        }
        cosCellScroll = -1;
    }

    private boolean cosSearchable(int item, String whole) {
        return cosContainsIgnoreCase(cosNames[item], whole)
                || cosContainsIgnoreCase(cosCategories[item], whole)
                || cosContainsIgnoreCase(cosIds[item], whole);
    }

    private boolean cosAllTokens(int item) {
        for (int t = 0; t < cosTokenCount; t++) {
            String token = cosTokens[t];
            if (!cosContainsIgnoreCase(cosNames[item], token)
                    && !cosContainsIgnoreCase(cosCategories[item], token)
                    && !cosContainsIgnoreCase(cosIds[item], token)) {
                return false;
            }
        }
        return true;
    }

    private int cosTokenScore(int item) {
        int total = 0;
        for (int t = 0; t < cosTokenCount; t++) {
            int best = cosFuzzyScore(cosNames[item], cosTokens[t]);
            best = Math.max(best, cosFuzzyScore(cosCategories[item], cosTokens[t]));
            best = Math.max(best, cosFuzzyScore(cosIds[item], cosTokens[t]));
            if (best <= 0) {
                return 0;
            }
            total += best;
        }
        return total;
    }

    /** Subsequence score: consecutive and word-start hits weigh more; 0 when no match. */
    private int cosFuzzyScore(String text, String token) {
        if (text == null || token == null || token.length() == 0) {
            return 0;
        }
        String hay = text.toLowerCase(java.util.Locale.ROOT);
        String needle = token.toLowerCase(java.util.Locale.ROOT);
        int hi = 0;
        int score = 0;
        int last = -2;
        for (int ni = 0; ni < needle.length(); ni++) {
            char c = needle.charAt(ni);
            int found = -1;
            while (hi < hay.length()) {
                if (hay.charAt(hi) == c) {
                    found = hi;
                    hi++;
                    break;
                }
                hi++;
            }
            if (found < 0) {
                return 0;
            }
            score += 2;
            if (found == last + 1) {
                score += 3;
            }
            if (found == 0 || hay.charAt(found - 1) == ' ' || hay.charAt(found - 1) == '_'
                    || hay.charAt(found - 1) == '-') {
                score += 2;
            }
            last = found;
        }
        return score;
    }

    private void cosSortView() {
        for (int i = 1; i < cosViewCount; i++) {
            int value = cosView[i];
            int j = i - 1;
            while (j >= 0 && cosCompare(cosView[j], value) > 0) {
                cosView[j + 1] = cosView[j];
                j--;
            }
            cosView[j + 1] = value;
        }
    }

    /** Lunar's six comparators; favourites always float first (research/78 section 3.3). */
    private int cosCompare(int a, int b) {
        if (cosFavourite[a] != cosFavourite[b]) {
            return cosFavourite[a] ? -1 : 1;
        }
        switch (cosSort) {
            case 0: // Equipped first
                if (cosEquipped[a] != cosEquipped[b]) {
                    return cosEquipped[a] ? -1 : 1;
                }
                return cosCompareName(a, b);
            case 1: // New first
                if (cosIsNew[a] != cosIsNew[b]) {
                    return cosIsNew[a] ? -1 : 1;
                }
                return cosCompareName(a, b);
            case 2: // Alphabetical A-Z
                return cosCompareName(a, b);
            case 3: // Alphabetical Z-A
                return -cosCompareName(a, b);
            case 4: // Acquired, most recent
                return cosAcquired[a] == cosAcquired[b] ? cosCompareName(a, b)
                        : (cosAcquired[a] < cosAcquired[b] ? 1 : -1);
            case 5: // Acquired, oldest
                return cosAcquired[a] == cosAcquired[b] ? cosCompareName(a, b)
                        : (cosAcquired[a] < cosAcquired[b] ? -1 : 1);
            default:
                return cosCompareName(a, b);
        }
    }

    private int cosCompareName(int a, int b) {
        String na = cosNames[a] == null ? "" : cosNames[a];
        String nb = cosNames[b] == null ? "" : cosNames[b];
        int byName = na.compareToIgnoreCase(nb);
        return byName != 0 ? byName : cosIds[a].compareTo(cosIds[b]);
    }

    private boolean cosFilterMatch(int item) {
        if (cosAnimatedOnly && !cosAnimated[item]) {
            return false;
        }
        if (cosScalableOnly && !cosScalable[item]) {
            return false;
        }
        if (cosColourFilter >= 0 && cosColourFilter < cosColourCount
                && !cosCsvHas(cosColors[item], cosColourNames[cosColourFilter])) {
            return false;
        }
        if (cosTagFilter >= 0 && cosTagFilter < cosTagCount
                && !cosCsvHas(cosTags[item], cosTagNames[cosTagFilter])) {
            return false;
        }
        return true;
    }

    private void cosTokenizeQuery() {
        cosTokenCount = 0;
        String query = cosQuery.trim();
        if (query.length() == 0) {
            return;
        }
        String[] parts = query.split("[\\s\\-/_.,:;!?()\\[\\]'\"]+");
        for (int i = 0; i < parts.length && cosTokenCount < COS_MAX_TOKENS; i++) {
            if (parts[i].length() > 0) {
                cosTokens[cosTokenCount++] = parts[i];
            }
        }
    }

    // ---- actions -------------------------------------------------------------------------

    private int cosIndexOf(String id) {
        if (id == null) {
            return -1;
        }
        for (int i = 0; i < cosItemCount; i++) {
            if (id.equals(cosIds[i])) {
                return i;
            }
        }
        return -1;
    }

    /** Equip/unequip through the edit ring (the cosmetics equip path when one exists). */
    private void cosToggleEquip(int item) {
        if (item < 0 || item >= cosItemCount) {
            return;
        }
        if (!cosOwned[item]) {
            toast("Locked - not owned");
            return;
        }
        cosEquipped[item] = !cosEquipped[item];
        cosEquipOverride[item] = cosEquipped[item];
        cosFavOverride[item] = cosFavourite[item];
        cosOverrideRevision[item] = cosRevision;
        OjbsHelper.addModEdit("cosmetics", cosEquipped[item] ? "equip" : "unequip", cosIds[item]);
        toast((cosEquipped[item] ? "Equipped " : "Unequipped ") + cosNames[item]);
        cosViewDirty = true;
    }

    private void cosToggleFavourite(int item) {
        if (item < 0 || item >= cosItemCount) {
            return;
        }
        cosFavourite[item] = !cosFavourite[item];
        cosEquipOverride[item] = cosEquipped[item];
        cosFavOverride[item] = cosFavourite[item];
        cosOverrideRevision[item] = cosRevision;
        OjbsHelper.addModEdit("cosmetics", "favourite", cosIds[item]);
        cosViewDirty = true;
        rebuildCosmeticsView();
    }

    private void cosSelect(int item) {
        if (item < 0 || item >= cosItemCount) {
            return;
        }
        if (item != cosSelected) {
            cosPreviewBuiltFor = null;
        }
        cosSelected = item;
        cosRequestPreview(true);
    }

    private void cosMoveSelection(int delta) {
        if (cosViewCount == 0) {
            return;
        }
        int pos = 0;
        for (int i = 0; i < cosViewCount; i++) {
            if (cosView[i] == cosSelected) {
                pos = i;
                break;
            }
        }
        pos = clampInt(pos + delta, 0, cosViewCount - 1);
        if (cosView[pos] != cosSelected) {
            cosPreviewBuiltFor = null;
        }
        cosSelected = cosView[pos];
        cosRequestPreview(true);
        int row = pos / Math.max(1, cosCols);
        if (row < cosGridScroll) {
            cosGridScroll = row;
        } else if (row >= cosGridScroll + Math.max(1, cosRowsVisible)) {
            cosGridScroll = row - Math.max(1, cosRowsVisible) + 1;
        }
    }

    // ---- panel value helpers --------------------------------------------------------------

    private static boolean cosBool(String value, boolean fallback) {
        if (value == null) {
            return fallback;
        }
        return value.equals("1") || value.equalsIgnoreCase("true")
                || value.equalsIgnoreCase("yes") || value.equalsIgnoreCase("on");
    }

    private static long cosParseLong(String value, int fallback) {
        if (value == null) {
            return fallback;
        }
        try {
            return Long.parseLong(value.trim());
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    private static String cosCleanList(String value) {
        if (value == null) {
            return "";
        }
        String clean = value.replace('[', ' ').replace(']', ' ').replace(';', ',');
        String[] parts = clean.split(",");
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < parts.length; i++) {
            String part = parts[i].trim();
            if (part.length() == 0) {
                continue;
            }
            if (out.length() > 0) {
                out.append(',');
            }
            out.append(part);
        }
        return out.toString();
    }

    private static boolean cosCsvHas(String csv, String name) {
        if (csv == null || name == null || csv.length() == 0) {
            return false;
        }
        String[] parts = csv.split(",");
        for (int i = 0; i < parts.length; i++) {
            if (parts[i].trim().equalsIgnoreCase(name)) {
                return true;
            }
        }
        return false;
    }

    private static boolean cosContainsIgnoreCase(String haystack, String needle) {
        if (haystack == null || needle == null) {
            return false;
        }
        return haystack.toLowerCase(java.util.Locale.ROOT)
                .indexOf(needle.toLowerCase(java.util.Locale.ROOT)) >= 0;
    }

    // ======================================================================================
    // Cosmetics layout
    // ======================================================================================

    private void layoutCosmetics() {
        if (this.q == null) {
            return;
        }
        syncCosmetics();
        // Rail rows: "Categories" + count line + the "All" row, then the tree rows.
        cosRailTop = railY + PAD + 23 + cosRailRowH + 2;
        cosRailBottom = railY + railH - PAD;
        int railView = Math.max(1, (cosRailBottom - cosRailTop) / cosRailRowH);
        cosRailScroll = clampInt(cosRailScroll, 0, Math.max(0, cosRailRows - railView));
        for (int i = 0; i < cosRailRows; i++) {
            int row = i - cosRailScroll;
            cosRailY[i] = row < 0 || row >= railView ? -1 : cosRailTop + row * cosRailRowH;
        }

        int x = contentX;
        int y = contentY;
        int w = contentW;
        int cx = x;
        int subGap = 3;
        int subCell = Math.max(10,
                (w - subGap * (COS_SUB_LABELS.length - 1)) / COS_SUB_LABELS.length);
        for (int i = 0; i < COS_SUB_LABELS.length; i++) {
            cosSubW[i] = Math.min(Math.max(16, this.q.a(COS_SUB_LABELS[i]) + 8), subCell);
            cosSubX[i] = cx;
            cx += cosSubW[i] + subGap;
        }
        cosSubY = y;
        int row = y + CHIP_H + 4;
        int modeW = Math.max(14, this.q.a("OWNED") + 8);
        for (int i = 0; i < COS_MODE_LABELS.length; i++) {
            cosModeW[i] = Math.min(modeW, Math.max(10, w / 4));
            cosModeX[i] = cx + i * (cosModeW[i] + 3);
        }
        // Modes right-align on the sub-tab row when they fit, otherwise wrap.
        int modesW = cosModeW[0] * 3 + 6;
        if (cx + modesW <= x + w) {
            for (int i = 0; i < 3; i++) {
                cosModeX[i] = cx + i * (cosModeW[i] + 3);
            }
            cosModeY = y;
            row = y + CHIP_H + 4;
        } else {
            for (int i = 0; i < 3; i++) {
                cosModeX[i] = x + i * (cosModeW[i] + 3);
            }
            cosModeY = y + CHIP_H + 2;
            row = cosModeY + CHIP_H + 4;
        }
        cosSortH = SEARCH_H;
        cosSortW = Math.min(Math.max(30, this.q.a(COS_SORT_LABELS[cosSort]) + 16),
                Math.max(30, w / 2));
        cosSearchX = x;
        cosSearchY = row;
        cosSearchH = SEARCH_H;
        cosSearchW = Math.max(20, w - cosSortW - 3);
        cosSortX = x + w - cosSortW;
        cosSortY = row;
        row += SEARCH_H + 3;
        int filterGap = 3;
        int fw = Math.max(12, (w - filterGap * 3) / 4);
        for (int i = 0; i < 4; i++) {
            cosFilterW[i] = fw;
            cosFilterX[i] = x + i * (fw + filterGap);
        }
        cosFilterY = row;
        cosToolbarBottom = cosFilterY + CHIP_H + 4;
        cosOutfitTop = cosSubTab == COS_SUB_ITEMS
                ? cosToolbarBottom + 2 : cosSubY + CHIP_H + 4;
        cosOutfitRowsVisible = Math.max(1, (contentY + contentH - cosOutfitTop - 18) / 20);
        cosOutfitApplyH = 14;
        cosOutfitApplyY = contentY + contentH - cosOutfitApplyH;
        cosOutfitBtnW = Math.max(18, (w - 6) / 3);
        cosOutfitApplyX = x;
        cosOutfitSaveX = x + cosOutfitBtnW + 3;
        cosOutfitFavX = x + (cosOutfitBtnW + 3) * 2;
        cosOutfitScroll = clampInt(cosOutfitScroll, 0,
                Math.max(0, cosOutfitCount - cosOutfitRowsVisible));
        if (cosSubTab == COS_SUB_WARDROBE) {
            layoutCosmeticWardrobe();
        }

        int areaTop = cosToolbarBottom;
        int areaH = Math.max(0, contentY + contentH - areaTop);
        int detailW = Math.max(0, Math.min(w / 2, w * 36 / 100));
        if (w < 180) {
            detailW = 0;
        }
        cosDetailX = x + w - detailW;
        cosDetailY = areaTop;
        cosDetailW = detailW;
        cosDetailH = areaH;
        cosGridX = x;
        cosGridY = areaTop;
        cosGridW = Math.max(1, w - detailW - (detailW > 0 ? 4 : 0));
        cosGridH = areaH;
        if (cosViewDirty) {
            rebuildCosmeticsView();
        }
        layoutCosmeticGrid();
        layoutCosmeticDetail();
    }

    /** Scales Lunar's 185x225 cell to the grid viewport, keeping the aspect and gap. */
    private void layoutCosmeticGrid() {
        int gap = COS_CELL_GAP;
        if (cosGridW <= 0 || cosGridH <= 0) {
            cosCellW = 0;
            cosCellH = 0;
            cosCols = 1;
            cosRowsVisible = 0;
            return;
        }
        int baseW = Math.max(24, Math.min(cosGridW, cosGridH * COS_CELL_W / COS_CELL_H));
        int cols = Math.max(1, Math.min(8,
                (cosGridW - COS_SCROLLBAR_RESERVE + gap) / (baseW + gap)));
        int cellW = Math.max(20,
                (cosGridW - COS_SCROLLBAR_RESERVE - gap * (cols - 1)) / cols);
        int cellH = Math.max(20, cellW * COS_CELL_H / COS_CELL_W);
        int rows = Math.max(1, Math.min(8, (cosGridH + gap) / (cellH + gap)));
        if (rows * cellH + (rows - 1) * gap > cosGridH) {
            cellH = Math.max(20, (cosGridH - gap * (rows - 1)) / rows);
            cellW = Math.max(16, cellH * COS_CELL_W / COS_CELL_H);
        }
        cosCols = cols;
        cosCellW = cellW;
        cosCellH = cellH;
        cosRowsVisible = rows;
        cosRowCount = (cosViewCount + cols - 1) / cols;
        cosGridScroll = clampInt(cosGridScroll, 0, Math.max(0, cosRowCount - rows));

        // Virtual flush: at most 8 cells are prepared per pass; the arrays keep the rest
        // from the previous pass, exactly like Lunar's rAF-budgeted row hydration.
        if (cosCellScroll != cosGridScroll || cosCellCols != cols) {
            cosCellScroll = cosGridScroll;
            cosCellCols = cols;
            cosCellCursor = 0;
            for (int i = 0; i < COS_MAX_CELLS; i++) {
                cosCellIndex[i] = -1;
            }
        }
        int startRow = Math.max(0, cosGridScroll - COS_OVERSCAN_ROWS);
        int endRow = Math.min(cosRowCount, cosGridScroll + rows + COS_OVERSCAN_ROWS);
        int totalSlots = Math.min(COS_MAX_CELLS, Math.max(0, (endRow - startRow) * cols));
        int budget = COS_ITEMS_PER_FRAME;
        while (cosCellCursor < totalSlots && budget > 0) {
            int slot = cosCellCursor;
            int vi = startRow * cols + slot;
            if (vi >= cosViewCount) {
                cosCellIndex[slot] = -1;
            } else {
                int gridRow = vi / cols;
                int col = vi % cols;
                cosCellIndex[slot] = cosView[vi];
                cosCellX[slot] = cosGridX + col * (cellW + gap);
                cosCellY[slot] = cosGridY + (gridRow - cosGridScroll) * (cellH + gap);
            }
            cosCellCursor++;
            budget--;
        }
        // Slots at or past the cursor are not valid this cycle (also clears a shrunk viewport).
        for (int s = cosCellCursor; s < COS_MAX_CELLS; s++) {
            cosCellIndex[s] = -1;
        }
    }

    private void layoutCosmeticDetail() {
        if (cosDetailW <= 0 || cosDetailH <= 0) {
            cosPreviewW = 0;
            cosPreviewH = 0;
            return;
        }
        cosPreviewX = cosDetailX + 4;
        cosPreviewY = cosDetailY + 4;
        cosPreviewW = Math.max(0, cosDetailW - 8);
        cosPreviewH = Math.min(Math.max(20, cosDetailH / 3), 64);
        if (cosPreviewH > cosDetailH - 40) {
            cosPreviewH = Math.max(0, cosDetailH - 40);
        }
        cosPresetBarY = cosPreviewY + cosPreviewH - 10;
        cosPresetPrevW = 9;
        cosPresetPrevH = 9;
        cosPresetPrevX = cosPreviewX + 2;
        cosPresetPrevY = cosPresetBarY;
        cosPresetNextW = 9;
        cosPresetNextH = 9;
        cosPresetNextX = cosPreviewX + cosPreviewW - 11;
        cosPresetNextY = cosPresetBarY;
        cosEquipH = 13;
        cosEquipX = cosDetailX + 4;
        cosEquipW = Math.max(0, cosDetailW - 8);
        cosEquipY = cosDetailY + cosDetailH - cosEquipH - 3;
        cosFavH = cosEquipH;
        cosFavW = Math.max(0, (cosEquipW - 3) / 2);
        cosFavX = cosEquipX + cosEquipW - cosFavW;
        cosFavY = cosEquipY;
        cosEquipW = Math.max(0, cosEquipW - cosFavW - 3);
    }

    // ======================================================================================
    // Cosmetics input
    // ======================================================================================

    private void mouseCosmetics(int mouseX, int mouseY, int mouseButton) {
        for (int i = 0; i < COS_SUB_LABELS.length; i++) {
            if (inRect(mouseX, mouseY, cosSubX[i], cosSubY, cosSubW[i], CHIP_H)) {
                cosSubTab = i;
                focusArea = AREA_LIST;
                return;
            }
        }
        if (cosSubTab == COS_SUB_RAW) {
            focusArea = AREA_DETAIL;
            return;
        }
        if (cosSubTab == COS_SUB_OUTFITS) {
            mouseCosmeticOutfits(mouseX, mouseY);
            return;
        }
        if (cosSubTab == COS_SUB_WARDROBE) {
            mouseCosmeticWardrobe(mouseX, mouseY);
            return;
        }
        for (int i = 0; i < COS_MODE_LABELS.length; i++) {
            if (inRect(mouseX, mouseY, cosModeX[i], cosModeY, cosModeW[i], CHIP_H)) {
                cosMode = i;
                focusArea = i == COS_MODE_SEARCH ? AREA_SEARCH : AREA_LIST;
                cosViewDirty = true;
                rebuildCosmeticsView();
                return;
            }
        }
        if (inRect(mouseX, mouseY, cosSearchX, cosSearchY, cosSearchW, cosSearchH)) {
            focusArea = AREA_SEARCH;
            cosMode = COS_MODE_SEARCH;
            cosViewDirty = true;
            return;
        }
        if (inRect(mouseX, mouseY, cosSortX, cosSortY, cosSortW, cosSortH)) {
            cosSort = mouseButton == 1
                    ? (cosSort + COS_SORT_COUNT - 1) % COS_SORT_COUNT
                    : (cosSort + 1) % COS_SORT_COUNT;
            cosViewDirty = true;
            rebuildCosmeticsView();
            return;
        }
        if (inRect(mouseX, mouseY, cosFilterX[0], cosFilterY, cosFilterW[0], CHIP_H)) {
            cosAnimatedOnly = !cosAnimatedOnly;
            cosViewDirty = true;
            rebuildCosmeticsView();
            return;
        }
        if (inRect(mouseX, mouseY, cosFilterX[1], cosFilterY, cosFilterW[1], CHIP_H)) {
            cosScalableOnly = !cosScalableOnly;
            cosViewDirty = true;
            rebuildCosmeticsView();
            return;
        }
        if (inRect(mouseX, mouseY, cosFilterX[2], cosFilterY, cosFilterW[2], CHIP_H)) {
            cosColourFilter = cosColourFilter + 1 >= cosColourCount ? -1 : cosColourFilter + 1;
            cosViewDirty = true;
            rebuildCosmeticsView();
            return;
        }
        if (inRect(mouseX, mouseY, cosFilterX[3], cosFilterY, cosFilterW[3], CHIP_H)) {
            cosTagFilter = cosTagFilter + 1 >= cosTagCount ? -1 : cosTagFilter + 1;
            cosViewDirty = true;
            rebuildCosmeticsView();
            return;
        }
        // Category rail: the "All" row first, then the tree rows.
        if (inRect(mouseX, mouseY, railX + PAD, railY + PAD + 23, railW - PAD * 2,
                cosRailRowH)) {
            cosCategoryFilter = "";
            focusArea = AREA_LIST;
            cosViewDirty = true;
            rebuildCosmeticsView();
            return;
        }
        for (int i = 0; i < cosRailRows; i++) {
            if (cosRailY[i] < 0 || !inRect(mouseX, mouseY, railX + PAD, cosRailY[i],
                    railW - PAD * 2, cosRailRowH)) {
                continue;
            }
            String filter = cosRailFilters[i];
            if (filter != null && filter.equalsIgnoreCase(cosCategoryFilter)) {
                cosCategoryFilter = "";
            } else {
                cosCategoryFilter = filter == null ? "" : filter;
            }
            focusArea = AREA_LIST;
            cosViewDirty = true;
            rebuildCosmeticsView();
            return;
        }
        // Grid cells.
        for (int slot = 0; slot < COS_MAX_CELLS; slot++) {
            int index = cosCellIndex[slot];
            if (index < 0 || cosCellIndex[slot] >= cosItemCount) {
                continue;
            }
            if (inRect(mouseX, mouseY, cosCellX[slot], cosCellY[slot], cosCellW, cosCellH)) {
                cosSelect(index);
                focusArea = AREA_LIST;
                return;
            }
        }
        // Preview camera: middle-click resets, the arrows cycle the 14 presets, a drag
        // anywhere else on the pane rotates (the wheel zooms in k()).
        if (cosPreviewW > 0 && cosPreviewH > 0
                && inRect(mouseX, mouseY, cosPreviewX, cosPreviewY, cosPreviewW, cosPreviewH)) {
            if (mouseButton == 2) {
                cosResetPreview();
                return;
            }
            if (mouseButton == 0 && inRect(mouseX, mouseY, cosPresetPrevX, cosPresetPrevY,
                    cosPresetPrevW, cosPresetPrevH)) {
                cosCyclePreset(-1);
                return;
            }
            if (mouseButton == 0 && inRect(mouseX, mouseY, cosPresetNextX, cosPresetNextY,
                    cosPresetNextW, cosPresetNextH)) {
                cosCyclePreset(1);
                return;
            }
            if (mouseButton == 0) {
                cosPreviewDrag = true;
                cosPreviewDragX = mouseX;
                cosPreviewDragY = mouseY;
            }
            return;
        }
        // Detail actions (only when the pane is on screen).
        if (cosDetailW > 0 && cosSelected >= 0 && cosSelected < cosItemCount) {
            if (inRect(mouseX, mouseY, cosEquipX, cosEquipY, cosEquipW, cosEquipH)) {
                cosToggleEquip(cosSelected);
                return;
            }
            if (inRect(mouseX, mouseY, cosFavX, cosFavY, cosFavW, cosFavH)) {
                cosToggleFavourite(cosSelected);
                return;
            }
        }
        focusArea = AREA_DETAIL;
    }

    private void mouseCosmeticOutfits(int mouseX, int mouseY) {
        int rowH = 20;
        for (int r = 0; r < cosOutfitRowsVisible; r++) {
            int i = cosOutfitScroll + r;
            if (i >= cosOutfitCount) {
                break;
            }
            if (inRect(mouseX, mouseY, contentX, cosOutfitTop + r * rowH, contentW, rowH - 1)) {
                cosOutfitSelected = i;
                return;
            }
        }
        if (cosOutfitCount == 0) {
            return;
        }
        String id = cosOutfitIds[cosOutfitSelected];
        if (id == null) {
            return;
        }
        if (inRect(mouseX, mouseY, cosOutfitApplyX, cosOutfitApplyY, cosOutfitBtnW,
                cosOutfitApplyH)) {
            OjbsHelper.addModEdit("outfits", "apply", id);
            toast("Apply outfit " + cosOutfitNames[cosOutfitSelected]);
        } else if (inRect(mouseX, mouseY, cosOutfitSaveX, cosOutfitApplyY, cosOutfitBtnW,
                cosOutfitApplyH)) {
            OjbsHelper.addModEdit("outfits", "save", id);
            toast("Saved outfit " + cosOutfitNames[cosOutfitSelected]);
        } else if (inRect(mouseX, mouseY, cosOutfitFavX, cosOutfitApplyY, cosOutfitBtnW,
                cosOutfitApplyH)) {
            cosOutfitFav[cosOutfitSelected] = !cosOutfitFav[cosOutfitSelected];
            cosOutfitFavOverride[cosOutfitSelected] = cosOutfitFav[cosOutfitSelected];
            cosOutfitOverrideRevision[cosOutfitSelected] = cosRevision;
            OjbsHelper.addModEdit("outfits", "favourite", id);
        }
    }

    private void mouseCosmeticWardrobe(int mouseX, int mouseY) {
        for (int r = 0; r < cosWardRows; r++) {
            int i = cosOutfitScroll + r;
            if (i >= cosOutfitCount) {
                break;
            }
            if (cosWardRowY[i] >= 0 && inRect(mouseX, mouseY, cosWardListX,
                    cosWardRowY[i], cosWardListW, COS_WARD_ROW_H - 1)) {
                cosOutfitSelected = i;
                return;
            }
        }
        if (cosOutfitCount == 0) {
            return;
        }
        int sel = cosOutfitSelected;
        if (sel < 0 || sel >= cosOutfitCount) {
            return;
        }
        String id = cosOutfitIds[sel];
        if (id == null) {
            return;
        }
        if (inRect(mouseX, mouseY, cosWardApplyX, cosWardApplyY, cosWardApplyW,
                COS_WARD_BTN_H)) {
            OjbsHelper.addModEdit("outfits", "apply", id);
            toast("Apply outfit " + cosOutfitNames[sel]);
        } else if (inRect(mouseX, mouseY, cosWardSaveX, cosWardApplyY, cosWardApplyW,
                COS_WARD_BTN_H)) {
            OjbsHelper.addModEdit("outfits", "save", id);
            toast("Saved outfit " + cosOutfitNames[sel]);
        } else if (inRect(mouseX, mouseY, cosWardFavX, cosWardApplyY, cosWardApplyW,
                COS_WARD_BTN_H)) {
            cosOutfitFav[sel] = !cosOutfitFav[sel];
            cosOutfitFavOverride[sel] = cosOutfitFav[sel];
            cosOutfitOverrideRevision[sel] = cosRevision;
            OjbsHelper.addModEdit("outfits", "favourite", id);
        }
    }

    private void keyCosmetics(char typedChar, int keyCode) {
        if (focusArea == AREA_SEARCH) {
            if (keyCode == KEY_ESCAPE) {
                focusArea = AREA_LIST;
            } else if (keyCode == KEY_ENTER) {
                focusArea = AREA_LIST;
            } else if (keyCode == KEY_BACK) {
                if (cosQuery.length() > 0) {
                    cosQuery = cosQuery.substring(0, cosQuery.length() - 1);
                    cosTokenizeQuery();
                    cosViewDirty = true;
                    rebuildCosmeticsView();
                }
            } else if (typedChar >= 32 && typedChar != 127 && cosQuery.length() < MAX_SEARCH) {
                cosQuery += typedChar;
                cosTokenizeQuery();
                cosViewDirty = true;
                rebuildCosmeticsView();
            }
            return;
        }
        if (cosSubTab == COS_SUB_OUTFITS || cosSubTab == COS_SUB_WARDROBE) {
            if (keyCode == KEY_UP) {
                cosOutfitSelected = Math.max(0, cosOutfitSelected - 1);
            } else if (keyCode == KEY_DOWN) {
                cosOutfitSelected = Math.min(Math.max(0, cosOutfitCount - 1),
                        cosOutfitSelected + 1);
            } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                if (cosOutfitCount > 0 && cosOutfitIds[cosOutfitSelected] != null) {
                    OjbsHelper.addModEdit("outfits", "apply", cosOutfitIds[cosOutfitSelected]);
                    toast("Apply outfit " + cosOutfitNames[cosOutfitSelected]);
                }
            } else if ((typedChar == 'f' || typedChar == 'F')
                    && cosOutfitIds[cosOutfitSelected] != null) {
                cosOutfitFav[cosOutfitSelected] = !cosOutfitFav[cosOutfitSelected];
                cosOutfitFavOverride[cosOutfitSelected] = cosOutfitFav[cosOutfitSelected];
                cosOutfitOverrideRevision[cosOutfitSelected] = cosRevision;
                OjbsHelper.addModEdit("outfits", "favourite", cosOutfitIds[cosOutfitSelected]);
            }
            return;
        }
        if (cosSubTab != COS_SUB_ITEMS) {
            return;
        }
        if (keyCode == KEY_LBRACKET) {
            cosCyclePreset(-1);
            return;
        }
        if (keyCode == KEY_RBRACKET) {
            cosCyclePreset(1);
            return;
        }
        if (keyCode == KEY_R) {
            cosResetPreview();
            return;
        }
        if (keyCode == KEY_MINUS || keyCode == KEY_EQUALS) {
            cosZoom = Math.max(COS_ZOOM_MIN, Math.min(COS_ZOOM_MAX,
                    cosZoom + (keyCode == KEY_EQUALS ? COS_ZOOM_STEP : -COS_ZOOM_STEP)));
            return;
        }
        if (keyCode == KEY_LEFT) {
            cosMoveSelection(-1);
        } else if (keyCode == KEY_RIGHT) {
            cosMoveSelection(1);
        } else if (keyCode == KEY_UP) {
            cosMoveSelection(-Math.max(1, cosCols));
        } else if (keyCode == KEY_DOWN) {
            cosMoveSelection(Math.max(1, cosCols));
        } else if (keyCode == KEY_PAGE_UP) {
            cosMoveSelection(-Math.max(1, cosRowsVisible * cosCols));
        } else if (keyCode == KEY_PAGE_DOWN) {
            cosMoveSelection(Math.max(1, cosRowsVisible * cosCols));
        } else if (keyCode == KEY_HOME) {
            cosMoveSelection(-cosViewCount);
        } else if (keyCode == KEY_END) {
            cosMoveSelection(cosViewCount);
        } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
            cosToggleEquip(cosSelected);
        } else if (typedChar == 'f' || typedChar == 'F') {
            cosToggleFavourite(cosSelected);
        } else if (typedChar == 'm' || typedChar == 'M') {
            cosMode = (cosMode + 1) % COS_MODE_LABELS.length;
            focusArea = cosMode == COS_MODE_SEARCH ? AREA_SEARCH : AREA_LIST;
            cosViewDirty = true;
            rebuildCosmeticsView();
        } else if (typedChar == 's' || typedChar == 'S') {
            cosSort = (cosSort + 1) % COS_SORT_COUNT;
            cosViewDirty = true;
            rebuildCosmeticsView();
        }
    }

    // ======================================================================================
    // Apollo tab
    // ======================================================================================

    private static final String[] APOLLO_SECTION_LABELS = {
        "Summary", "Cooldowns", "Notifications", "Titles", "Beams", "Borders", "Team", "Waypoints"
    };
    /** Module ids written to the edit ring when a family toggle flips. */
    private static final String[] APOLLO_MODULE_IDS = {
        "summary", "cooldowns", "notifications", "titles", "beams", "borders", "team", "waypoints"
    };
    private static final int APOLLO_ROW_H = 14;
    private static final int APOLLO_ROW_CAP = APOLLO_SECTIONS + 2;
    private static final int APOLLO_VALUE_CAP = 8;

    private final boolean[] apolloModuleOn = {true, true, true, true, true, true, true, true};
    /** Row kinds: 0..7 a module family, 8 the HUD gate, 9 the chat overlay gate. */
    private final int[] apolloRowKind = new int[APOLLO_ROW_CAP];
    private final int[] apolloRowY = new int[APOLLO_ROW_CAP];
    private int apolloRowCount;
    private int apolloRowToggleX;
    private int apolloRowToggleW;
    private int apolloActionX;
    private int apolloActionY;
    private int apolloActionW;
    private int apolloActionH;
    private boolean apolloActionVisible;

    private void drawRailApollo() {
        int y = railY + PAD;
        this.q.a("Stores", railX + PAD, y, TEXT_DIM);
        for (int i = 0; i < APOLLO_SECTIONS; i++) {
            int ry = apolloRowY(i);
            boolean selected = i == apolloSection;
            if (selected) {
                roundRect(railX + PAD, ry, railW - PAD * 2, 14, RADIUS_ROW, TAB_BG_SELECTED);
                roundRect(railX + PAD, ry, 2, 14, 1, ACCENT);
            }
            this.q.a(fit(APOLLO_SECTION_LABELS[i], railW - PAD * 2 - 20), railX + PAD + 6, ry + 3,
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
                        + apolloCount(3) + OjbsHelper.getBeamCount()
                        + OjbsHelper.getBorderCount() + OjbsHelper.getTeamMemberCount()
                        + OjbsWorld.getMarkerCount();
            case 1:
                return OjbsHelper.getCooldownCount();
            case 2:
                return OjbsHelper.getNotificationCount();
            case 3:
                return OjbsHelper.getTitleText() != null && OjbsHelper.getTitleText().length() > 0
                        && OjbsHelper.getTitleEndMillis() > System.currentTimeMillis() ? 1 : 0;
            case 4:
                return OjbsHelper.getBeamCount();
            case 5:
                return OjbsHelper.getBorderCount();
            case 6:
                return OjbsHelper.getTeamMemberCount();
            case 7:
                return OjbsWorld.getMarkerCount();
            default:
                return 0;
        }
    }

    /**
     * Row rects for the content pane. Summary lists every family plus the two live render
     * gates; a family page has one header row (with the toggle) and, where the family has a
     * clear helper, an action chip at the bottom.
     */
    private void layoutApolloContent() {
        int x = contentX;
        int w = contentW;
        int y = contentY + this.q.a + 10;
        apolloRowCount = 0;
        apolloRowToggleX = x + w - 30;
        apolloRowToggleW = 26;
        apolloActionVisible = false;
        if (apolloSection == 0) {
            for (int i = 0; i < APOLLO_SECTIONS && apolloRowCount < APOLLO_ROW_CAP; i++) {
                apolloRowKind[apolloRowCount] = i;
                apolloRowY[apolloRowCount] = y;
                apolloRowCount++;
                y += APOLLO_ROW_H;
            }
            if (apolloRowCount < APOLLO_ROW_CAP) {
                apolloRowKind[apolloRowCount] = 8;
                apolloRowY[apolloRowCount++] = y;
                y += APOLLO_ROW_H;
            }
            if (apolloRowCount < APOLLO_ROW_CAP) {
                apolloRowKind[apolloRowCount] = 9;
                apolloRowY[apolloRowCount++] = y;
            }
        } else {
            apolloRowKind[0] = apolloSection;
            apolloRowY[0] = y;
            apolloRowCount = 1;
            apolloActionX = x + 4;
            apolloActionW = 44;
            apolloActionH = 12;
            apolloActionY = contentY + contentH - 14;
            apolloActionVisible = apolloHasAction(apolloSection);
        }
    }

    private boolean apolloHasAction(int section) {
        return section == 1 || section == 2 || section == 3 || section == 4
                || section == 5 || section == 7;
    }

    private boolean apolloRowOn(int kind) {
        if (kind >= 0 && kind < APOLLO_SECTIONS) {
            return apolloModuleOn[kind];
        }
        if (kind == 8) {
            return OjbsHelper.hudEnabled;
        }
        return OjbsHelper.isChatOverlayEnabled();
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
        layoutApolloContent();
        if (apolloSection == 0) {
            for (int i = 0; i < apolloRowCount; i++) {
                int kind = apolloRowKind[i];
                int ry = apolloRowY[i];
                String label = kind < APOLLO_SECTIONS ? APOLLO_SECTION_LABELS[kind]
                        : (kind == 8 ? "HUD" : "Chat overlay");
                this.q.a(fit(label, w - 90), x + 4, ry + 2, TEXT_DIM);
                String value = kind < APOLLO_SECTIONS ? String.valueOf(apolloCount(kind))
                        : (apolloRowOn(kind) ? "on" : "off");
                this.q.a(value, apolloRowToggleX - 6 - this.q.a(value), ry + 2,
                        "0".equals(value) || "off".equals(value) ? TEXT_DISABLED : TEXT);
                drawSwitch(apolloRowToggleX + 4, ry + 3, apolloRowOn(kind));
            }
        } else {
            int ry = apolloRowY[0];
            int count = apolloCount(apolloSection);
            this.q.a(APOLLO_SECTION_LABELS[apolloSection], x + 4, ry + 2, TEXT);
            drawSwitch(apolloRowToggleX + 4, ry + 3, apolloRowOn(apolloSection));
            int vy = ry + APOLLO_ROW_H + 2;
            if (apolloSection == 3) {
                String title = OjbsHelper.getTitleText();
                if (title == null || title.length() == 0) {
                    this.q.a("no title", x + 6, vy, TEXT_DISABLED);
                    vy += 10;
                } else {
                    String[] lines = title.split("\n", -1);
                    for (int i = 0; i < lines.length && i < 3; i++) {
                        this.q.a(fit(lines[i], w - 12), x + 6, vy,
                                i == 0 ? TEXT : TEXT_DIM);
                        vy += 10;
                    }
                }
                long left = Math.max(0L, OjbsHelper.getTitleEndMillis()
                        - System.currentTimeMillis());
                this.q.a("scale " + formatFloat(OjbsHelper.getTitleScale())
                        + " - " + (left / 1000L) + "s left", x + 6, vy, TEXT_DISABLED);
            } else if (apolloSection == 7) {
                this.q.a("markers " + OjbsWorld.getMarkerCount(), x + 6, vy, TEXT_DIM);
                vy += 10;
                this.q.a("holograms " + OjbsWorld.getHologramCount(), x + 6, vy, TEXT_DIM);
                vy += 10;
                this.q.a("3D waypoint pass is Rust-owned; Clear drops the queued primitives.",
                        x + 6, vy, TEXT_DISABLED);
            } else {
                int shown = Math.min(APOLLO_VALUE_CAP, count);
                for (int i = 0; i < shown; i++) {
                    this.q.a(fit(apolloValue(apolloSection, i), w - 12), x + 6, vy, TEXT_DIM);
                    vy += 10;
                }
                if (count == 0) {
                    this.q.a("empty", x + 6, vy, TEXT_DISABLED);
                } else if (count > shown) {
                    this.q.a("... (+" + (count - shown) + " more)", x + 6, vy, TEXT_DISABLED);
                }
            }
            if (apolloActionVisible) {
                boolean hover = inRect(lastMouseX, lastMouseY, apolloActionX, apolloActionY,
                        apolloActionW, apolloActionH);
                roundRect(apolloActionX, apolloActionY, apolloActionW, apolloActionH,
                        RADIUS_CHIP, hover ? ACCENT_DARK : TAB_BG);
                String caption = "Clear";
                this.q.a(caption, apolloActionX + (apolloActionW - this.q.a(caption)) / 2,
                        apolloActionY + 2, hover ? WHITE : TEXT_DIM);
            }
        }
        if (apolloSection == 0) {
            this.q.a("toggles queue apollo edits; counts are live", x,
                    contentY + contentH - 10, TEXT_DISABLED);
        }
    }

    private String apolloValue(int section, int index) {
        String value = null;
        switch (section) {
            case 1: value = OjbsHelper.getCooldownName(index); break;
            case 2: value = OjbsHelper.getNotificationTitle(index); break;
            case 4: value = OjbsHelper.getBeamId(index); break;
            case 5: value = OjbsHelper.getBorderId(index); break;
            case 6: value = OjbsHelper.getTeamMember(index); break;
            default: break;
        }
        return value == null ? "-" : value;
    }

    /** Content-pane click: module toggles, the HUD/chat gates, or a family clear chip. */
    private boolean apolloContentClick(int mouseX, int mouseY) {
        layoutApolloContent();
        for (int i = 0; i < apolloRowCount; i++) {
            if (inRect(mouseX, mouseY, apolloRowToggleX, apolloRowY[i],
                    apolloRowToggleW + 4, APOLLO_ROW_H - 2)) {
                int kind = apolloRowKind[i];
                if (kind >= 0 && kind < APOLLO_SECTIONS) {
                    apolloSetModule(kind, !apolloModuleOn[kind]);
                } else if (kind == 8) {
                    OjbsHelper.setHudEnabled(!OjbsHelper.hudEnabled);
                } else {
                    OjbsHelper.setChatOverlayEnabled(!OjbsHelper.isChatOverlayEnabled());
                }
                return true;
            }
        }
        if (apolloActionVisible && inRect(mouseX, mouseY, apolloActionX, apolloActionY,
                apolloActionW, apolloActionH)) {
            apolloRunAction();
            return true;
        }
        return false;
    }

    private void apolloSetModule(int index, boolean on) {
        if (index < 0 || index >= APOLLO_SECTIONS) {
            return;
        }
        apolloModuleOn[index] = on;
        // No helper setter exists for an Apollo module state, so the toggle travels the
        // same edit ring every other menu edit uses (Rust owns ApolloModuleState).
        OjbsHelper.addModEdit("apollo", APOLLO_MODULE_IDS[index], String.valueOf(on));
        toast(APOLLO_SECTION_LABELS[index] + (on ? " enabled" : " disabled"));
    }

    private void apolloRunAction() {
        switch (apolloSection) {
            case 1: OjbsHelper.clearCooldowns(); toast("Cooldowns cleared"); break;
            case 2: OjbsHelper.clearNotifications(); toast("Notifications cleared"); break;
            case 3: OjbsHelper.clearTitle(); toast("Title cleared"); break;
            case 4: OjbsHelper.clearBeams(); toast("Beams cleared"); break;
            case 5: OjbsHelper.clearBorders(); toast("Borders cleared"); break;
            case 7: OjbsWorld.clearWaypoints(); toast("Waypoints cleared"); break;
            default: break;
        }
    }

    // ======================================================================================
    // Web UI tab (research/131, research/132, research/134)
    // ======================================================================================
    // OjbsHelper hosts Lunar's HTML UI (WebOSR) as HUD element 70 and exposes the public
    // API this page drives:
    //   setWebUiEnabled(boolean), setWebUiOpen(boolean), isWebUiEnabled(),
    //   isWebUiOpen(), isWebUiFailed(), getWebUiDebug(), getWebUiKey(), setWebUiKey(int).
    // OPEN enables and opens the host, then closes this menu: webUiPollInput only forwards
    // input while no screen is open, so the HTML surface must be on top to be usable.
    // No route setter exists on the helper, so a route click queues the edit ring line
    // webui|route|<route> (OjbsHelper.addModEdit) for Rust to drain.
    //
    // Route table: Lunar's SPA routes with the route-specific payload extras beyond the
    // 15-payload mount baseline and the distinct JS->Java bridge calls, counted from
    // research/134 section 3 (section 4 ranks the same routes slightly differently).
    private static final String[] WEB_ROUTES = {
        "/home", "/hud", "/locker", "/navigator", "/configure_waypoint", "/profile_viewer",
        "/profile_share", "/rewind", "/emote_wheel", "/spray_wheel", "/marker_wheel",
        "/language", "/spirit_leap", "/screenshot_upload", "/shader_cloak_editor",
        "/profit_tracker", "/server_discovery", "/multiplayer_wrapped"
    };
    /** Route-specific payload extras beyond the baseline (research/134 section 3). */
    private static final int[] WEB_ROUTE_PAYLOADS = {
        5, 0, 10, 4, 1, 0, 1, 10, 2, 1, 1, 0, 1, 1, 1, 1, 2, 1
    };
    /** Distinct JS->Java bridge calls (research/134 section 3). */
    private static final int[] WEB_ROUTE_CALLS = {
        21, 2, 50, 36, 7, 0, 8, 89, 4, 3, 1, 10, 7, 1, 13, 10, 14, 1
    };
    /**
     * Route-specific payload extras, parallel to WEB_ROUTES, named from research/134
     * section 3 (the counts above are the same table). "" means baseline only.
     */
    private static final String[] WEB_ROUTE_EXTRA_PROVIDERS = {
        "homeButtons,homeRadio,homeTheme,promotion,socialMedia",
        "",
        "badges,cosmetics,emotes,homeButtons,lunarPlus,outfits,savedSkins,socialMedia,sprays,styngr",
        "player,waypointGroupImportExport,waypointImportExport,waypointModImport",
        "player",
        "",
        "profileShare",
        "rewind,rewindCreateProject,rewindDev,rewindExport,rewindInteraction,rewindMedia,rewindPacks,rewindProperties,rewindTimeline,rewindTimelinesList",
        "emotes,styngr",
        "sprays",
        "markers",
        "",
        "spiritLeap",
        "screenshotUpload",
        "shaderEditor",
        "profitTracker",
        "serverDiscovery,serverPing",
        "serverDiscovery"
    };
    /** The 15 payloads every route gets at mount (research/134 section 3 baseline). */
    private static final String WEB_BASELINE_PROVIDERS_A =
            "metadata, language, accounts, mods, settings, skyblock, waypoints";
    private static final String WEB_BASELINE_PROVIDERS_B =
            "assetsClient, friends, conversations, hostedWorlds, colors, cosmeticPreview, uiState, notification";
    /** Detail panel under the list: four text lines plus the PUSH ROUTE button. */
    private static final int WEB_DETAIL_H = 42;
    private static final int WEB_ROW_H = 12;
    private static final int WEB_BTN_H = 12;
    private static final int WEB_BTN_COUNT = 3;
    private static final String[] WEB_BTN_LABELS = {"OPEN UI", "CLOSE", "OFF"};
    private static final String WEB_PUSH_LABEL = "PUSH ROUTE";
    private static final int WEB_STATUS_LINES = 3;

    // ---- Share / saved-skins sub-pages (research/147) ------------------------------------
    // Lunar hosts profile sharing as the WebOSR profileShare route (LCPS codes, share hash,
    // import) and saved skins in the cosmetics savedSkins bridge. This helper has neither
    // REST client nor skin store, so both pages render a pushed table and queue every write
    // as one ring row for Rust to drain:
    //   share|<action>|<payload>   share, copy, stop, preview, import
    //   skin|<action>|<payload>    apply, save, delete, favorite, unfavorite
    // Reads are optional getters probed by reflection (same contract as staff / waypoints):
    //   getShareTable()       profile|<name>|<display>|<active>   code|<LCPS code>
    //                         hash|<sha256 hex>   share|<code>|<name>|<uploadedAt>
    //                         limit|<int>   status|<line>
    //   getSavedSkinsTable()  skin|<hash>|<name>|<type>|<favIndex>|<url>   actual|<hash>
    //                         type|<id>|<name>|<defaultUrl>   status|<line>
    // Without the getters the pages stay usable: the LCPS parser and the clipboard work
    // locally and every action still queues its ring row (the pushed display is inert).
    private static final String[] WEB_SUB_LABELS = {"ROUTES", "SHARE", "SKINS"};
    private static final int WEB_SUB_COUNT = WEB_SUB_LABELS.length;
    private static final int WEB_SUB_ROUTES = 0;
    private static final int WEB_SUB_SHARE = 1;
    private static final int WEB_SUB_SKINS = 2;
    private static final int WEB_SUB_H = 12;

    private static final int SHARE_MAX_LIST = 16;
    private static final int SHARE_MAX_STATUS = 4;
    private static final int SHARE_CODE_MAX = 32;
    private static final int SHARE_ROW_H = 12;
    private static final int SHARE_PROBE_TICKS = 100;
    private static final String[] SHARE_GETTER_NAMES = {"getShareTable"};
    /** Lunar's LCPS shape (research/147 1.2): LCPS- plus 12 letters, word-bounded. */
    private static final java.util.regex.Pattern SHARE_CODE_PATTERN =
            java.util.regex.Pattern.compile("(?<![A-Za-z0-9])LCPS-[A-Za-z]{12}(?![A-Za-z0-9])",
                    java.util.regex.Pattern.CASE_INSENSITIVE);
    private static final String SHARE_CODE_HINT = "LCPS-ABCDEFGHIJKL";

    private static final int SKIN_MAX = 24;
    private static final int SKIN_FAV_SLOTS = 8;
    private static final int SKIN_MAX_STATUS = 4;
    private static final int SKIN_MAX_TYPES = 8;
    private static final int SKIN_ROW_H = 12;
    private static final int SKIN_PROBE_TICKS = 100;
    private static final String[] SKIN_GETTER_NAMES = {"getSavedSkinsTable"};

    private int webSubTab;
    private int webSubY;
    private final int[] webSubX = new int[WEB_SUB_COUNT];
    private final int[] webSubW = new int[WEB_SUB_COUNT];

    private final java.lang.reflect.Method[] shareGetters =
            new java.lang.reflect.Method[SHARE_GETTER_NAMES.length];
    private boolean shareGettersProbed;
    private int shareGettersRevision = -1;
    private int shareGettersTick;
    private String[] shareParsedRows;
    private String shareCode = "";
    private String shareHash = "";
    private String shareProfile = "";
    private int shareLimit = PROFILE_MAX;
    private final String[] shareListCodes = new String[SHARE_MAX_LIST];
    private final String[] shareListNames = new String[SHARE_MAX_LIST];
    private final String[] shareListDates = new String[SHARE_MAX_LIST];
    private int shareListCount;
    private final String[] shareStatus = new String[SHARE_MAX_STATUS];
    private String shareLocalStatus = "";
    private String shareBuffer = "";
    private boolean shareFieldFocused;
    private int shareSelected;
    private int shareScroll;
    private int shareHeaderY;
    private int shareProfileBoxX;
    private int shareProfileBoxY;
    private int shareProfileBoxW;
    private int shareProfileBoxH;
    private int shareProfileArrowLX;
    private int shareProfileArrowRX;
    private int shareProfileNameX;
    private int shareProfileNameW;
    private int shareBtnX;
    private int shareBtnY;
    private int shareBtnW;
    private int shareBtnH;
    private int shareCodeX;
    private int shareCodeY;
    private int shareCodeW;
    private int shareCodeH;
    private int shareCopyX;
    private int shareCopyY;
    private int shareCopyW;
    private int shareCopyH;
    private int shareHashY;
    private int shareImportLabelY;
    private int shareFieldX;
    private int shareFieldY;
    private int shareFieldW;
    private int shareFieldH;
    private int sharePasteX;
    private int sharePasteY;
    private int sharePasteW;
    private int sharePasteH;
    private int sharePreviewX;
    private int sharePreviewY;
    private int sharePreviewW;
    private int sharePreviewH;
    private int shareImportX;
    private int shareImportY;
    private int shareImportW;
    private int shareImportH;
    private int shareStatusY;
    private int shareListHeaderY;
    private int shareListTop;
    private int shareListBottom;
    private int shareRowsVisible;

    private final java.lang.reflect.Method[] skinGetters =
            new java.lang.reflect.Method[SKIN_GETTER_NAMES.length];
    private boolean skinGettersProbed;
    private int skinGettersRevision = -1;
    private int skinGettersTick;
    private String[] skinParsedRows;
    private final String[] skinHash = new String[SKIN_MAX];
    private final String[] skinName = new String[SKIN_MAX];
    private final String[] skinType = new String[SKIN_MAX];
    private final String[] skinUrl = new String[SKIN_MAX];
    private final int[] skinFavIndex = new int[SKIN_MAX];
    private int skinCount;
    private String skinActualHash = "";
    private final String[] skinTypeIds = new String[SKIN_MAX_TYPES];
    private final String[] skinTypeNames = new String[SKIN_MAX_TYPES];
    private int skinTypeCount;
    private final String[] skinStatus = new String[SKIN_MAX_STATUS];
    private String skinLocalStatus = "";
    private int skinSelected;
    private int skinScroll;
    private int skinHeaderY;
    private int skinActualY;
    private int skinRingLabelY;
    private final int[] skinFavX = new int[SKIN_FAV_SLOTS];
    private final int[] skinFavY = new int[SKIN_FAV_SLOTS];
    private int skinFavW;
    private int skinFavH;
    private int skinListHeaderY;
    private int skinListTop;
    private int skinListBottom;
    private int skinRowsVisible;
    private int skinStatusY;
    private int skinApplyX;
    private int skinApplyY;
    private int skinApplyW;
    private int skinApplyH;
    private int skinFavBtnX;
    private int skinFavBtnY;
    private int skinFavBtnW;
    private int skinFavBtnH;
    private int skinSaveX;
    private int skinSaveY;
    private int skinSaveW;
    private int skinSaveH;
    private int skinDeleteX;
    private int skinDeleteY;
    private int skinDeleteW;
    private int skinDeleteH;

    private int webRouteScroll;
    private int webRowX;
    private int webRowW;
    private int webRowTop = -1;
    private int webRowBottom = -1;
    private int webRowsVisible;
    private int webDetailY;
    private int webPushX;
    private int webPushY;
    private int webPushW;
    private int webPushH;
    private int webBtnX;
    private int webBtnW;
    private final int[] webBtnY = new int[WEB_BTN_COUNT];
    private String webLastRoute = "";
    private final String[] webStatusLines = new String[WEB_STATUS_LINES];
    /**
     * Optional direct route setter, probed by reflection like the staff/cosmetics getters:
     * OjbsHelper.setWebUiRoute(String). Absent means the edit-ring line is the path.
     */
    private java.lang.reflect.Method webSetRouteMethod;
    private boolean webSetRouteProbed;
    private int webSetRouteTick;

    private void layoutWebUiTab() {
        if (this.q == null) {
            return;
        }
        webBtnX = railX + PAD;
        webBtnW = Math.max(1, railW - PAD * 2);
        for (int i = 0; i < WEB_BTN_COUNT; i++) {
            webBtnY[i] = Math.max(railY + PAD,
                    railY + railH - (WEB_BTN_COUNT - i) * (WEB_BTN_H + 2));
        }
        for (int i = 0; i < WEB_STATUS_LINES; i++) {
            webStatusLines[i] = null;
        }
        wrapInto(OjbsHelper.getWebUiDebug(), webBtnW, webStatusLines);

        if (webSubTab < 0 || webSubTab >= WEB_SUB_COUNT) {
            webSubTab = WEB_SUB_ROUTES;
        }
        webSubY = contentY;
        int tx = contentX + 1;
        int subLimit = contentX + contentW;
        for (int i = 0; i < WEB_SUB_COUNT; i++) {
            webSubW[i] = Math.min(this.q.a(WEB_SUB_LABELS[i]) + 10,
                    Math.max(10, subLimit - tx));
            webSubX[i] = tx;
            tx += webSubW[i] + 3;
        }
        if (webSubTab == WEB_SUB_SHARE) {
            layoutWebShare();
        } else if (webSubTab == WEB_SUB_SKINS) {
            layoutWebSkins();
        } else {
            layoutWebRoutes();
        }
    }

    private void layoutWebRoutes() {
        webRowX = contentX + 1;
        webRowW = Math.max(1, contentW - 8);
        // Header: sub-tab strip, debug line, note line, column labels (drawWebRoutes).
        int header = WEB_SUB_H + 4 + this.q.a * 3 + 14;
        webRowTop = contentY + header;
        // The detail panel owns the bottom strip; the list scrolls above it.
        webDetailY = Math.max(webRowTop + WEB_ROW_H, contentY + contentH - WEB_DETAIL_H);
        webRowBottom = Math.max(webRowTop, webDetailY - 2);
        int span = Math.max(0, webRowBottom - webRowTop);
        webRowsVisible = Math.max(1, span / WEB_ROW_H);
        webRouteScroll = clampInt(webRouteScroll, 0,
                Math.max(0, WEB_ROUTES.length - webRowsVisible));
        webPushH = Math.max(9, this.q.a);
        webPushW = Math.min(this.q.a(WEB_PUSH_LABEL) + 10, Math.max(10, contentW - 4));
        webPushX = Math.max(contentX + 1, contentX + contentW - webPushW - 2);
        webPushY = webDetailY + 1;
    }

    private void layoutWebShare() {
        int fh = this.q.a;
        int x = contentX + 1;
        int w = Math.max(1, contentW - 8);
        int y = webSubY + WEB_SUB_H + 4;

        shareHeaderY = y;
        y += fh + 3;

        shareProfileBoxY = y;
        shareProfileBoxH = 12;
        shareBtnW = this.q.a("SHARE") + 10;
        shareBtnH = 12;
        shareBtnX = x + w - shareBtnW;
        shareBtnY = y;
        int boxX = x + this.q.a("PROFILE") + 5;
        int boxW = Math.max(30, shareBtnX - 4 - boxX);
        shareProfileBoxX = boxX;
        shareProfileBoxW = boxW;
        shareProfileArrowLX = boxX + 2;
        shareProfileArrowRX = boxX + boxW - 11;
        shareProfileNameX = boxX + 11;
        shareProfileNameW = Math.max(1, boxW - 22);
        y += 14;

        shareCodeX = x;
        shareCodeY = y;
        shareCodeH = 22;
        shareCopyW = this.q.a("COPY") + 10;
        shareCopyH = shareCodeH;
        shareCopyX = x + w - shareCopyW;
        shareCopyY = y;
        shareCodeW = Math.max(40, w - shareCopyW - 4);
        y += shareCodeH + 3;

        shareHashY = y;
        y += 11;

        shareImportLabelY = y;
        y += fh + 2;

        shareFieldH = 12;
        shareFieldY = y;
        shareFieldX = x;
        sharePasteW = this.q.a("PASTE") + 8;
        sharePasteH = 12;
        sharePreviewW = this.q.a("PREVIEW") + 8;
        sharePreviewH = 12;
        shareImportW = this.q.a("IMPORT") + 8;
        shareImportH = 12;
        shareFieldW = Math.max(30,
                w - (sharePasteW + sharePreviewW + shareImportW + 9));
        sharePasteX = shareFieldX + shareFieldW + 3;
        sharePasteY = y;
        sharePreviewX = sharePasteX + sharePasteW + 3;
        sharePreviewY = y;
        shareImportX = sharePreviewX + sharePreviewW + 3;
        shareImportY = y;
        y += 15;

        shareStatusY = y;
        y += 20;

        shareListHeaderY = y;
        y += fh + 2;

        shareListTop = y;
        shareListBottom = contentY + contentH - 10;
        shareRowsVisible = Math.max(1,
                Math.max(0, shareListBottom - shareListTop) / SHARE_ROW_H);
        shareScroll = clampInt(shareScroll, 0,
                Math.max(0, shareListCount - shareRowsVisible));
    }

    private void layoutWebSkins() {
        int fh = this.q.a;
        int x = contentX + 1;
        int w = Math.max(1, contentW - 8);
        int y = webSubY + WEB_SUB_H + 4;

        skinHeaderY = y;
        y += fh + 3;
        skinActualY = y;
        y += 10;
        skinRingLabelY = y;
        y += fh + 1;

        skinFavH = 12;
        int slotW = Math.max(12, (w - 3 * 3) / 4);
        skinFavW = slotW;
        for (int slot = 0; slot < SKIN_FAV_SLOTS; slot++) {
            skinFavX[slot] = x + (slot % 4) * (slotW + 3);
            skinFavY[slot] = y + (slot / 4) * (skinFavH + 2);
        }
        y += 2 * (skinFavH + 2) + 2;

        skinListHeaderY = y;
        y += fh + 2;

        skinApplyH = 12;
        skinApplyY = contentY + contentH - skinApplyH;
        skinStatusY = skinApplyY - 10;
        skinListTop = y;
        skinListBottom = Math.max(skinListTop, skinStatusY - 2);
        skinRowsVisible = Math.max(1,
                Math.max(0, skinListBottom - skinListTop) / SKIN_ROW_H);
        skinScroll = clampInt(skinScroll, 0, Math.max(0, skinCount - skinRowsVisible));

        int bw = Math.max(20, (w - 3 * 3) / 4);
        skinApplyX = x;
        skinApplyW = bw;
        skinFavBtnX = x + bw + 3;
        skinFavBtnY = skinApplyY;
        skinFavBtnW = bw;
        skinFavBtnH = skinApplyH;
        skinSaveX = x + 2 * (bw + 3);
        skinSaveY = skinApplyY;
        skinSaveW = bw;
        skinSaveH = skinApplyH;
        skinDeleteX = x + 3 * (bw + 3);
        skinDeleteY = skinApplyY;
        skinDeleteW = bw;
        skinDeleteH = skinApplyH;
    }

    private int webRouteRowY(int index) {
        return webRowTop + index * WEB_ROW_H - webRouteScroll * WEB_ROW_H;
    }

    private void drawRailWebUi() {
        int x = railX + PAD;
        int y = railY + PAD;
        int w = Math.max(1, railW - PAD * 2);
        this.q.a("Web UI", x, y, TEXT_DIM);
        y += 12;
        boolean failed = OjbsHelper.isWebUiFailed();
        boolean enabled = OjbsHelper.isWebUiEnabled();
        String state = failed ? "FAILED" : (enabled ? "ENABLED" : "DISABLED");
        roundRect(x, y - 1, w, 10, RADIUS_CHIP, 0x1AFFFFFF);
        this.q.a(fit(state, w - 4), x + 3, y,
                failed ? WARN : (enabled ? OK : TEXT_DISABLED));
        y += 12;
        this.q.a(OjbsHelper.isWebUiOpen() ? "open: yes" : "open: no", x, y,
                OjbsHelper.isWebUiOpen() ? ACCENT_LIGHT : TEXT_DIM);
        y += 10;
        int key = OjbsHelper.getWebUiKey();
        String keyName = key == 0 ? "none" : Keyboard.getKeyName(key);
        this.q.a(fit("key: " + keyName, w), x, y, TEXT_DISABLED);
        y += 10;
        String pageLine;
        if (webSubTab == WEB_SUB_SHARE) {
            pageLine = "page: share - " + (shareCode.length() == 0 ? "no code" : shareCode);
        } else if (webSubTab == WEB_SUB_SKINS) {
            pageLine = "page: skins - " + skinCount + " saved";
        } else {
            pageLine = webLastRoute.length() == 0 ? "route: -" : "route: " + webLastRoute;
        }
        this.q.a(fit(pageLine, w), x, y, TEXT_DISABLED);
        y += 12;
        for (int i = 0; i < WEB_STATUS_LINES; i++) {
            if (webStatusLines[i] == null) {
                continue;
            }
            this.q.a(fit(webStatusLines[i], w), x, y, TEXT_DISABLED);
            y += 9;
        }
        for (int i = 0; i < WEB_BTN_COUNT; i++) {
            boolean hover = inRect(webPointerX, webPointerY, webBtnX, webBtnY[i],
                    webBtnW, WEB_BTN_H);
            int fillArgb = i == 0 ? (hover ? ACCENT_DARK : 0x2E4F94FC)
                    : (hover ? ROW_HOVER : TAB_BG);
            roundRect(webBtnX, webBtnY[i], webBtnW, WEB_BTN_H, RADIUS_CHIP, fillArgb);
            roundedOutline(webBtnX, webBtnY[i], webBtnW, WEB_BTN_H, RADIUS_CHIP,
                    i == 0 ? 0x604F94FC : 0x30FFFFFF);
            String label = WEB_BTN_LABELS[i];
            this.q.a(label, webBtnX + (webBtnW - this.q.a(label)) / 2, webBtnY[i] + 2,
                    i == 0 ? WHITE : TEXT_DIM);
        }
    }

    private void drawWebUiContent() {
        drawWebSubTabs();
        if (webSubTab == WEB_SUB_SHARE) {
            drawWebShare();
            return;
        }
        if (webSubTab == WEB_SUB_SKINS) {
            drawWebSkins();
            return;
        }
        drawWebRoutes();
    }

    private void drawWebSubTabs() {
        for (int i = 0; i < WEB_SUB_COUNT; i++) {
            boolean active = i == webSubTab;
            boolean hover = inRect(webPointerX, webPointerY, webSubX[i], webSubY,
                    webSubW[i], WEB_SUB_H);
            roundRect(webSubX[i], webSubY, webSubW[i], WEB_SUB_H, RADIUS_CHIP,
                    active ? ROW_SELECTED : (hover ? ROW_HOVER : TAB_BG));
            if (active) {
                roundedOutline(webSubX[i], webSubY, webSubW[i], WEB_SUB_H, RADIUS_CHIP,
                        ACCENT);
            }
            this.q.a(WEB_SUB_LABELS[i],
                    webSubX[i] + (webSubW[i] - this.q.a(WEB_SUB_LABELS[i])) / 2,
                    webSubY + 2, active ? WHITE : TEXT_DIM);
        }
    }

    private void drawWebRoutes() {
        int x = contentX;
        int y = webSubY + WEB_SUB_H + 4;
        int w = contentW;
        int fh = this.q.a;
        boolean failed = OjbsHelper.isWebUiFailed();
        boolean enabled = OjbsHelper.isWebUiEnabled();
        roundRect(x, y - 2, w, fh + 4, RADIUS_CHIP,
                failed ? 0x2EE86A6A : (enabled ? 0x1A5788D2 : 0x1AFFFFFF));
        this.q.a(fit(OjbsHelper.getWebUiDebug(), w - 6), x + 3, y,
                failed ? WARN : (enabled ? ACCENT_LIGHT : TEXT_DIM));
        y += fh + 4;
        fill(x, y, w, 1, PANEL_DIVIDER);
        y += 5;
        String hint = OjbsHelper.isWebUiOpen()
                ? "webui is open - HTML surface on top; CLOSE hides it"
                : "15 baseline payloads per route - click a route to push it";
        this.q.a(fit(hint, w), x, y, OjbsHelper.isWebUiOpen() ? OK : TEXT_DISABLED);
        y += fh + 3;
        this.q.a("ROUTE", x + 2, y, TEXT_DIM);
        String cols = fit("p payloads / c calls", Math.max(0, w - this.q.a("ROUTE") - 8));
        this.q.a(cols, x + w - this.q.a(cols), y, TEXT_DIM);
        y += fh + 2;
        webRowTop = y;
        webDetailY = Math.max(webRowTop + WEB_ROW_H, contentY + contentH - WEB_DETAIL_H);
        webRowBottom = Math.max(webRowTop, webDetailY - 2);
        int span = Math.max(0, webRowBottom - webRowTop);
        webRowsVisible = Math.max(1, span / WEB_ROW_H);
        for (int i = 0; i < WEB_ROUTES.length; i++) {
            int ry = webRouteRowY(i);
            if (ry < webRowTop || ry + WEB_ROW_H > webRowBottom) {
                continue;
            }
            boolean selected = WEB_ROUTES[i].equals(webLastRoute);
            boolean hover = inRect(webPointerX, webPointerY, webRowX, ry, webRowW, WEB_ROW_H - 1);
            if (selected || hover) {
                roundRect(webRowX, ry, webRowW, WEB_ROW_H - 1, RADIUS_ROW,
                        selected ? ROW_SELECTED : ROW_HOVER);
            }
            if (selected) {
                roundRect(webRowX, ry, 2, WEB_ROW_H - 1, 1, ACCENT);
            }
            String counts = "p" + WEB_ROUTE_PAYLOADS[i] + " c" + WEB_ROUTE_CALLS[i];
            int countsW = this.q.a(counts);
            this.q.a(fit(WEB_ROUTES[i], webRowW - countsW - 14), webRowX + 5, ry + 2,
                    selected ? WHITE : (hover ? TEXT : TEXT_DIM));
            this.q.a(counts, webRowX + webRowW - 5 - countsW, ry + 2, TEXT_DISABLED);
        }
        drawScrollbar(webRowX + webRowW + 2, webRowTop, 3, Math.max(0, webRowBottom - webRowTop),
                WEB_ROUTES.length, webRowsVisible, webRouteScroll);
        drawWebRouteDetail();
    }

    private int webRouteIndex() {
        for (int i = 0; i < WEB_ROUTES.length; i++) {
            if (WEB_ROUTES[i].equals(webLastRoute)) {
                return i;
            }
        }
        return -1;
    }

    private String webRouteExtras(int index) {
        if (index < 0 || index >= WEB_ROUTE_EXTRA_PROVIDERS.length) {
            return "";
        }
        return WEB_ROUTE_EXTRA_PROVIDERS[index];
    }

    /**
     * Detail strip under the route list: the selected route's required providers from
     * research/134 (15-payload baseline plus the route extras), the row's payload/call
     * counts, and the PUSH ROUTE button. Fail-soft: an unknown selection draws the empty
     * state and the button disarms.
     */
    private void drawWebRouteDetail() {
        int x = contentX;
        int w = contentW;
        int y = webDetailY;
        int lh = this.q.a;
        roundRect(x, y, w, WEB_DETAIL_H, RADIUS_CHIP, 0x1AFFFFFF);
        roundedOutline(x, y, w, WEB_DETAIL_H, RADIUS_CHIP, 0x28FFFFFF);

        int index = webRouteIndex();
        String route = index < 0 ? "select a route" : WEB_ROUTES[index];
        int labelW = Math.max(10, webPushX - x - 6);
        this.q.a(fit(route, labelW), x + 3, y + 2, index < 0 ? TEXT_DIM : WHITE);

        boolean armed = index >= 0;
        boolean hover = armed && inRect(webPointerX, webPointerY, webPushX, webPushY,
                webPushW, webPushH);
        roundRect(webPushX, webPushY, webPushW, webPushH, RADIUS_CHIP,
                armed ? (hover ? ACCENT_DARK : 0x2E4F94FC) : TAB_BG);
        roundedOutline(webPushX, webPushY, webPushW, webPushH, RADIUS_CHIP,
                armed ? 0x604F94FC : 0x30FFFFFF);
        this.q.a(WEB_PUSH_LABEL, webPushX + (webPushW - this.q.a(WEB_PUSH_LABEL)) / 2,
                webPushY + 2, armed ? (hover ? WHITE : ACCENT_LIGHT) : TEXT_DISABLED);

        this.q.a(fit("baseline 15: " + WEB_BASELINE_PROVIDERS_A, w - 6), x + 3,
                y + 2 + lh, TEXT_DIM);
        this.q.a(fit(WEB_BASELINE_PROVIDERS_B, w - 6), x + 3, y + 2 + lh * 2, TEXT_DIM);
        String counts = index < 0 ? ""
                : ("p" + WEB_ROUTE_PAYLOADS[index] + " / c" + WEB_ROUTE_CALLS[index]);
        String extras = webRouteExtras(index);
        String extrasLine = index < 0 ? "route extras: -"
                : ("route extras: " + (extras.length() == 0 ? "none (baseline only)" : extras));
        int countsW = counts.length() == 0 ? 0 : this.q.a(counts) + 6;
        this.q.a(fit(extrasLine, Math.max(10, w - 6 - countsW)), x + 3, y + 2 + lh * 3, TEXT);
        if (countsW > 0) {
            this.q.a(counts, x + w - 3 - this.q.a(counts), y + 2 + lh * 3, TEXT_DISABLED);
        }
    }

    // ---- Share page ----------------------------------------------------------------------

    private void drawWebShare() {
        refreshShareModel();
        int fh = this.q.a;
        int x = contentX + 1;
        int w = Math.max(1, contentW - 8);

        this.q.a("PROFILE SHARE", x, shareHeaderY, TEXT);
        String slots = shareListCount + " of " + shareLimit + " share slots used";
        int slotsW = this.q.a(slots);
        if (slotsW < w / 2) {
            this.q.a(slots, x + w - slotsW, shareHeaderY, TEXT_DIM);
        }

        this.q.a("PROFILE", x, shareProfileBoxY + 2, TEXT_DIM);
        roundRect(shareProfileBoxX, shareProfileBoxY, shareProfileBoxW, shareProfileBoxH,
                RADIUS_CHIP, FIELD_BG);
        roundedOutline(shareProfileBoxX, shareProfileBoxY, shareProfileBoxW,
                shareProfileBoxH, RADIUS_CHIP, SEARCH_BORDER);
        drawCyclerArrow(shareProfileArrowLX - 6, shareProfileBoxY - 1, false);
        drawCyclerArrow(shareProfileArrowRX - 6, shareProfileBoxY - 1, true);
        this.q.a(fit(currentShareProfileName(), shareProfileNameW),
                shareProfileNameX, shareProfileBoxY + 2, TEXT);
        drawSmallButton(shareBtnX, shareBtnY, shareBtnW, shareBtnH, "SHARE", ACCENT_DARK,
                WHITE, true);

        roundRect(shareCodeX, shareCodeY, shareCodeW, shareCodeH, RADIUS_CHIP, FIELD_BG);
        roundedOutline(shareCodeX, shareCodeY, shareCodeW, shareCodeH, RADIUS_CHIP,
                shareCode.length() > 0 ? 0x604F94FC : SEARCH_BORDER);
        this.q.a("LCPS CODE", shareCodeX + 5, shareCodeY + 3, TEXT_DISABLED);
        String codeText = shareCode.length() == 0 ? "not shared yet" : shareCode;
        this.q.a(fit(codeText, shareCodeW - 10), shareCodeX + 5, shareCodeY + 12,
                shareCode.length() == 0 ? TEXT_DISABLED : ACCENT_LIGHT);
        drawSmallButton(shareCopyX, shareCopyY, shareCopyW, shareCopyH, "COPY",
                shareCode.length() > 0 ? ROW_SELECTED : TAB_BG,
                shareCode.length() > 0 ? WHITE : TEXT_DISABLED, shareCode.length() > 0);

        this.q.a(fit("share hash: " + (shareHash.length() == 0 ? "-" : shareHash), w),
                x, shareHashY, TEXT_DIM);

        this.q.a("IMPORT PROFILE - paste or type an LCPS code", x, shareImportLabelY,
                TEXT_DIM);
        roundRect(shareFieldX, shareFieldY, shareFieldW, shareFieldH, RADIUS_CHIP,
                FIELD_BG);
        roundedOutline(shareFieldX, shareFieldY, shareFieldW, shareFieldH, RADIUS_CHIP,
                shareFieldFocused ? ACCENT : SEARCH_BORDER);
        String shown = shareBuffer
                + (shareFieldFocused && (tick / 10) % 2 == 0 ? "_" : "");
        this.q.a(fit(shown.length() == 0 ? SHARE_CODE_HINT : shown, shareFieldW - 8),
                shareFieldX + 4, shareFieldY + 2,
                shareBuffer.length() == 0 ? TEXT_DISABLED : TEXT);
        boolean valid = shareCodeValid(shareBuffer);
        drawSmallButton(sharePasteX, sharePasteY, sharePasteW, sharePasteH, "PASTE",
                TAB_BG, TEXT_DIM, true);
        drawSmallButton(sharePreviewX, sharePreviewY, sharePreviewW, sharePreviewH,
                "PREVIEW", valid ? ROW_SELECTED : TAB_BG, valid ? WHITE : TEXT_DISABLED,
                valid);
        drawSmallButton(shareImportX, shareImportY, shareImportW, shareImportH, "IMPORT",
                valid ? ACCENT_DARK : TAB_BG, valid ? WHITE : TEXT_DISABLED, valid);

        int sy = shareStatusY;
        if (shareLocalStatus.length() > 0) {
            this.q.a(fit(shareLocalStatus, w), x, sy, ACCENT_LIGHT);
            sy += 9;
        }
        for (int i = 0; i < SHARE_MAX_STATUS && sy < shareStatusY + 11; i++) {
            if (shareStatus[i] == null) {
                continue;
            }
            this.q.a(fit(shareStatus[i], w), x, sy, TEXT_DISABLED);
            sy += 9;
        }

        this.q.a("YOUR SHARES", x, shareListHeaderY, TEXT_DIM);
        if (shareListCount == 0) {
            this.q.a(fit("no shared profiles pushed - getShareTable() feeds this list", w),
                    x, shareListTop, TEXT_DISABLED);
            return;
        }
        int rowW = Math.max(1, contentW - 8);
        int stopW = this.q.a("STOP") + 6;
        int copyW = this.q.a("COPY") + 6;
        for (int i = 0; i < shareListCount; i++) {
            int ry = shareRowY(i);
            if (ry < shareListTop || ry + SHARE_ROW_H > shareListBottom) {
                continue;
            }
            boolean selected = i == shareSelected;
            boolean hover = inRect(webPointerX, webPointerY, x, ry, rowW,
                    SHARE_ROW_H - 1);
            if (selected || hover) {
                roundRect(x, ry, rowW, SHARE_ROW_H - 1, RADIUS_ROW,
                        selected ? ROW_SELECTED : ROW_HOVER);
            }
            this.q.a(fit(shareListCodes[i], w / 3), x + 4, ry + 2,
                    selected ? WHITE : ACCENT_LIGHT);
            int nameX = x + w / 3 + 6;
            String meta = shareListDates[i] == null || shareListDates[i].length() == 0
                    ? shareListNames[i]
                    : shareListNames[i] + " - " + shareListDates[i];
            int metaW = Math.max(1, x + w - stopW - copyW - 12 - nameX);
            this.q.a(fit(meta, metaW), nameX, ry + 2, TEXT_DIM);
            this.q.a("COPY", x + w - stopW - copyW - 8, ry + 2, TEXT_DIM);
            this.q.a("STOP", x + w - stopW - 2, ry + 2, WARN);
        }
        drawScrollbar(x + rowW + 2, shareListTop, 3,
                Math.max(0, shareListBottom - shareListTop), shareListCount,
                shareRowsVisible, shareScroll);
    }

    // ---- Saved-skins page ----------------------------------------------------------------

    private void drawWebSkins() {
        refreshSkinModel();
        int x = contentX + 1;
        int w = Math.max(1, contentW - 8);

        this.q.a("SAVED SKINS", x, skinHeaderY, TEXT);
        String count = skinCount + (skinCount == 1 ? " skin" : " skins");
        this.q.a(count, x + w - this.q.a(count), skinHeaderY, TEXT_DIM);

        int actual = skinIndexOf(skinActualHash);
        String current = actual >= 0 ? skinName[actual]
                : (skinActualHash.length() == 0 ? "-" : skinActualHash);
        this.q.a(fit("current: " + current, w), x, skinActualY, TEXT_DIM);

        this.q.a("FAVOURITES - 8 slot ring", x, skinRingLabelY, TEXT_DIM);
        for (int slot = 0; slot < SKIN_FAV_SLOTS; slot++) {
            int index = skinForFavourite(slot);
            boolean filled = index >= 0;
            boolean selected = filled && index == skinSelected;
            roundRect(skinFavX[slot], skinFavY[slot], skinFavW, skinFavH, RADIUS_CHIP,
                    selected ? ROW_SELECTED : (filled ? 0x1A5788D2 : TAB_BG));
            roundedOutline(skinFavX[slot], skinFavY[slot], skinFavW, skinFavH,
                    RADIUS_CHIP, filled ? 0x404F94FC : 0x18FFFFFF);
            String label = filled ? fit(skinName[index], skinFavW - 8) : "-";
            this.q.a(label, skinFavX[slot] + 4, skinFavY[slot] + 2,
                    filled ? (selected ? WHITE : ACCENT_LIGHT) : TEXT_DISABLED);
        }

        this.q.a("SAVED SKINS - click a row, then an action", x, skinListHeaderY, TEXT_DIM);
        if (skinCount == 0) {
            this.q.a(fit("no saved-skins table pushed - getSavedSkinsTable() feeds this list",
                    w), x, skinListTop, TEXT_DISABLED);
        }
        for (int i = 0; i < skinCount; i++) {
            int ry = skinRowY(i);
            if (ry < skinListTop || ry + SKIN_ROW_H > skinListBottom) {
                continue;
            }
            boolean selected = i == skinSelected;
            boolean hover = inRect(webPointerX, webPointerY, x, ry, w, SKIN_ROW_H - 1);
            if (selected || hover) {
                roundRect(x, ry, w, SKIN_ROW_H - 1, RADIUS_ROW,
                        selected ? ROW_SELECTED : ROW_HOVER);
            }
            if (skinFavIndex[i] >= 0 && skinFavIndex[i] < SKIN_FAV_SLOTS) {
                roundRect(x + 3, ry + 2, 8, 8, 2, 0x2E4F94FC);
                this.q.a(String.valueOf(skinFavIndex[i] + 1), x + 4, ry + 3, ACCENT_LIGHT);
            } else {
                fill(x + 4, ry + 5, 6, 1, 0x20FFFFFF);
            }
            String type = skinTypeLabel(skinType[i]);
            int typeW = this.q.a(type);
            this.q.a(fit(skinName[i], Math.max(1, w - 20 - typeW - 8)), x + 15, ry + 2,
                    selected ? WHITE : TEXT);
            this.q.a(type, x + w - 4 - typeW, ry + 2, TEXT_DISABLED);
        }
        drawScrollbar(x + w + 2, skinListTop, 3,
                Math.max(0, skinListBottom - skinListTop), skinCount, skinRowsVisible,
                skinScroll);

        boolean has = selectedSkinHash().length() > 0;
        boolean favourited = skinSelected >= 0 && skinSelected < skinCount
                && skinFavIndex[skinSelected] >= 0;
        drawSmallButton(skinApplyX, skinApplyY, skinApplyW, skinApplyH, "APPLY",
                has ? ROW_SELECTED : TAB_BG, has ? WHITE : TEXT_DISABLED, has);
        drawSmallButton(skinFavBtnX, skinFavBtnY, skinFavBtnW, skinFavBtnH,
                favourited ? "UNFAV" : "FAV", has ? ROW_SELECTED : TAB_BG,
                has ? WHITE : TEXT_DISABLED, has);
        drawSmallButton(skinSaveX, skinSaveY, skinSaveW, skinSaveH, "SAVE", TAB_BG,
                TEXT_DIM, true);
        drawSmallButton(skinDeleteX, skinDeleteY, skinDeleteW, skinDeleteH, "DELETE",
                has ? 0x4EE86A6A : TAB_BG, has ? WHITE : TEXT_DISABLED, has);

        if (skinLocalStatus.length() > 0) {
            this.q.a(fit(skinLocalStatus, w), x, skinStatusY, ACCENT_LIGHT);
        } else if (skinStatus[0] != null) {
            this.q.a(fit(skinStatus[0], w), x, skinStatusY, TEXT_DISABLED);
        }
    }

    private void drawSmallButton(int x, int y, int w, int h, String label, int fillArgb,
            int textArgb, boolean enabled) {
        if (w <= 0 || h <= 0) {
            return;
        }
        boolean hover = enabled && inRect(webPointerX, webPointerY, x, y, w, h);
        roundRect(x, y, w, h, RADIUS_CHIP, hover ? ROW_HOVER : fillArgb);
        if (enabled) {
            roundedOutline(x, y, w, h, RADIUS_CHIP, 0x304F94FC);
        }
        String text = fit(label, w - 2);
        this.q.a(text, x + (w - this.q.a(text)) / 2, y + (h - this.q.a) / 2 + 1,
                enabled ? (hover ? WHITE : textArgb) : TEXT_DISABLED);
    }

    // ---- Share / saved-skins model -------------------------------------------------------

    private void probeShareGetters() {
        int revision = OjbsHelper.getModTableRevision();
        boolean stale = tick - shareGettersTick >= SHARE_PROBE_TICKS;
        if (shareGettersProbed && revision == shareGettersRevision && !stale) {
            return;
        }
        shareGettersProbed = true;
        shareGettersRevision = revision;
        shareGettersTick = tick;
        for (int i = 0; i < SHARE_GETTER_NAMES.length; i++) {
            try {
                shareGetters[i] = OjbsHelper.class.getMethod(SHARE_GETTER_NAMES[i]);
            } catch (Throwable ignored) {
                shareGetters[i] = null;
            }
        }
    }

    private String[] shareHelperRows() {
        probeShareGetters();
        java.lang.reflect.Method method = shareGetters[0];
        if (method == null) {
            return null;
        }
        try {
            Object out = method.invoke(null);
            return out instanceof String[] ? (String[]) out : null;
        } catch (Throwable ignored) {
            return null;
        }
    }

    private void refreshShareModel() {
        String[] rows = shareHelperRows();
        if (rows != shareParsedRows) {
            shareParsedRows = rows;
            parseShareRows(rows);
        }
        shareSelected = clampInt(shareSelected, 0, Math.max(0, shareListCount - 1));
        shareScroll = clampInt(shareScroll, 0,
                Math.max(0, shareListCount - shareRowsVisible));
    }

    private void parseShareRows(String[] rows) {
        shareCode = "";
        shareHash = "";
        shareProfile = "";
        shareLimit = PROFILE_MAX;
        shareListCount = 0;
        for (int s = 0; s < SHARE_MAX_STATUS; s++) {
            shareStatus[s] = null;
        }
        if (rows == null) {
            return;
        }
        int status = 0;
        for (int r = 0; r < rows.length && r < 256; r++) {
            if (rows[r] == null) {
                continue;
            }
            String[] f = rows[r].split("\\|", -1);
            String tag = field(f, 0, "");
            if ("code".equals(tag)) {
                shareCode = shareCodeText(field(f, 1, ""));
            } else if ("hash".equals(tag)) {
                shareHash = shareClean(field(f, 1, ""), 64);
            } else if ("profile".equals(tag)) {
                String name = shareClean(field(f, 1, ""), 20);
                if (shareProfile.length() == 0 || staffBool(field(f, 3, "false"))) {
                    shareProfile = name;
                }
            } else if ("share".equals(tag)) {
                if (shareListCount < SHARE_MAX_LIST) {
                    int i = shareListCount++;
                    shareListCodes[i] = shareCodeText(field(f, 1, ""));
                    shareListNames[i] = shareClean(field(f, 2, "Shared"), 24);
                    shareListDates[i] = shareClean(field(f, 3, ""), 24);
                }
            } else if ("limit".equals(tag)) {
                shareLimit = clampInt(parseInt(field(f, 1, "8"), PROFILE_MAX), 1, 64);
            } else if ("status".equals(tag) && status < SHARE_MAX_STATUS) {
                shareStatus[status++] = shareClean(field(f, 1, ""), 64);
            }
        }
        if (shareLimit < shareListCount) {
            shareLimit = shareListCount;
        }
    }

    private void probeSkinGetters() {
        int revision = OjbsHelper.getModTableRevision();
        boolean stale = tick - skinGettersTick >= SKIN_PROBE_TICKS;
        if (skinGettersProbed && revision == skinGettersRevision && !stale) {
            return;
        }
        skinGettersProbed = true;
        skinGettersRevision = revision;
        skinGettersTick = tick;
        for (int i = 0; i < SKIN_GETTER_NAMES.length; i++) {
            try {
                skinGetters[i] = OjbsHelper.class.getMethod(SKIN_GETTER_NAMES[i]);
            } catch (Throwable ignored) {
                skinGetters[i] = null;
            }
        }
    }

    private String[] skinHelperRows() {
        probeSkinGetters();
        java.lang.reflect.Method method = skinGetters[0];
        if (method == null) {
            return null;
        }
        try {
            Object out = method.invoke(null);
            return out instanceof String[] ? (String[]) out : null;
        } catch (Throwable ignored) {
            return null;
        }
    }

    private void refreshSkinModel() {
        String[] rows = skinHelperRows();
        if (rows != skinParsedRows) {
            skinParsedRows = rows;
            parseSkinRows(rows);
        }
        skinSelected = clampInt(skinSelected, 0, Math.max(0, skinCount - 1));
        skinScroll = clampInt(skinScroll, 0, Math.max(0, skinCount - skinRowsVisible));
    }

    private void parseSkinRows(String[] rows) {
        skinCount = 0;
        skinTypeCount = 0;
        skinActualHash = "";
        for (int s = 0; s < SKIN_MAX_STATUS; s++) {
            skinStatus[s] = null;
        }
        if (rows == null) {
            return;
        }
        int status = 0;
        for (int r = 0; r < rows.length && r < 256; r++) {
            if (rows[r] == null) {
                continue;
            }
            String[] f = rows[r].split("\\|", -1);
            String tag = field(f, 0, "");
            if ("skin".equals(tag)) {
                if (skinCount < SKIN_MAX) {
                    int i = skinCount++;
                    skinHash[i] = shareClean(field(f, 1, ""), 64);
                    skinName[i] = shareClean(field(f, 2, "Skin"), 32);
                    skinType[i] = shareClean(field(f, 3, ""), 16);
                    int fav = parseInt(field(f, 4, "-1"), -1);
                    skinFavIndex[i] = fav >= 0 && fav < SKIN_FAV_SLOTS ? fav : -1;
                    skinUrl[i] = shareClean(field(f, 5, ""), 128);
                }
            } else if ("actual".equals(tag)) {
                skinActualHash = shareClean(field(f, 1, ""), 64);
            } else if ("type".equals(tag)) {
                if (skinTypeCount < SKIN_MAX_TYPES) {
                    int t = skinTypeCount++;
                    skinTypeIds[t] = shareClean(field(f, 1, ""), 16);
                    skinTypeNames[t] = shareClean(field(f, 2, ""), 24);
                }
            } else if ("status".equals(tag) && status < SKIN_MAX_STATUS) {
                skinStatus[status++] = shareClean(field(f, 1, ""), 64);
            }
        }
    }

    private static String shareClean(String value, int max) {
        if (value == null) {
            return "";
        }
        String clean = value.replace('\r', ' ').replace('\n', ' ').replace('|', ' ').trim();
        return truncateText(clean, max);
    }

    /** Lunar's LCPS shape: LCPS- plus 12 letters, not glued to an alphanumeric. */
    private static String lcpsCodeIn(String text) {
        if (text == null || text.length() == 0) {
            return "";
        }
        java.util.regex.Matcher matcher = SHARE_CODE_PATTERN.matcher(text);
        if (!matcher.find()) {
            return "";
        }
        return matcher.group().toUpperCase(java.util.Locale.ROOT);
    }

    private static boolean shareCodeValid(String code) {
        return code != null && SHARE_CODE_PATTERN.matcher(code.trim()).matches();
    }

    /** A pushed code row, normalised to Lunar's uppercase LCPS form when it parses. */
    private static String shareCodeText(String value) {
        String clean = shareClean(value, 24);
        String code = lcpsCodeIn(clean);
        return code.length() > 0 ? code : clean;
    }

    private String currentShareProfileName() {
        if (shareProfile.length() > 0) {
            return shareProfile;
        }
        if (profileIndex >= 0 && profileIndex < profileCount && profileNames[profileIndex] != null) {
            return profileNames[profileIndex];
        }
        String name = OjbsHelper.getProfileName();
        return name == null || name.length() == 0 ? "Default" : name;
    }

    private int shareRowY(int index) {
        return shareListTop + (index - shareScroll) * SHARE_ROW_H;
    }

    private int skinRowY(int index) {
        return skinListTop + (index - skinScroll) * SKIN_ROW_H;
    }

    private int skinIndexOf(String hash) {
        if (hash == null || hash.length() == 0) {
            return -1;
        }
        for (int i = 0; i < skinCount; i++) {
            if (hash.equals(skinHash[i])) {
                return i;
            }
        }
        return -1;
    }

    private int skinForFavourite(int slot) {
        for (int i = 0; i < skinCount; i++) {
            if (skinFavIndex[i] == slot) {
                return i;
            }
        }
        return -1;
    }

    private String skinTypeLabel(String type) {
        if (type != null) {
            for (int t = 0; t < skinTypeCount; t++) {
                if (type.equalsIgnoreCase(skinTypeIds[t])) {
                    return skinTypeNames[t];
                }
            }
        }
        return type == null || type.length() == 0 ? "?" : type;
    }

    private String selectedSkinHash() {
        if (skinSelected < 0 || skinSelected >= skinCount) {
            return "";
        }
        return skinHash[skinSelected] == null ? "" : skinHash[skinSelected];
    }

    private void skinEnsureVisible() {
        int view = Math.max(1, skinRowsVisible);
        if (skinSelected < skinScroll) {
            skinScroll = skinSelected;
        }
        if (skinSelected >= skinScroll + view) {
            skinScroll = skinSelected - view + 1;
        }
    }

    // ---- Share / saved-skins actions -----------------------------------------------------

    private void queueShare(String action, String payload) {
        String value = payload == null ? "" : payload;
        OjbsHelper.addModEdit("share", action, value);
        shareLocalStatus = "queued share|" + action + "|" + value;
        toast("share|" + action + " queued");
    }

    private void queueSkin(String action, String payload) {
        String value = payload == null ? "" : payload;
        OjbsHelper.addModEdit("skin", action, value);
        skinLocalStatus = "queued skin|" + action + "|" + value;
        toast("skin|" + action + " queued");
    }

    private void copyShareCode(String code) {
        String clean = lcpsCodeIn(code);
        if (clean.length() == 0) {
            toast("No LCPS code to copy");
            return;
        }
        clipboardSet(clean);
        OjbsHelper.addModEdit("share", "copy", clean);
        shareLocalStatus = "copied " + clean + " (queued share|copy)";
        toast("Copied " + clean);
    }

    private void pasteShareCode() {
        String code = lcpsCodeIn(clipboardGet());
        if (code.length() == 0) {
            toast("Clipboard has no LCPS code");
            return;
        }
        shareBuffer = code;
        shareFieldFocused = true;
        toast("Pasted " + code);
    }

    private void previewShareCode() {
        String code = lcpsCodeIn(shareBuffer);
        if (code.length() == 0) {
            toast("Enter an LCPS code");
            return;
        }
        shareBuffer = code;
        queueShare("preview", code);
    }

    private void importShareCode() {
        if (!shareCodeValid(shareBuffer)) {
            toast("Enter a valid LCPS code");
            return;
        }
        queueShare("import", lcpsCodeIn(shareBuffer));
    }

    private void skinApplySelected() {
        String hash = selectedSkinHash();
        if (hash.length() == 0) {
            toast("Select a saved skin");
            return;
        }
        queueSkin("apply", hash);
    }

    private void skinDeleteSelected() {
        String hash = selectedSkinHash();
        if (hash.length() == 0) {
            toast("Select a saved skin");
            return;
        }
        queueSkin("delete", hash);
    }

    private void skinToggleFavourite() {
        String hash = selectedSkinHash();
        if (hash.length() == 0) {
            toast("Select a saved skin");
            return;
        }
        int index = skinIndexOf(hash);
        if (index >= 0 && skinFavIndex[index] >= 0) {
            skinFavIndex[index] = -1;
            queueSkin("unfavorite", hash);
            return;
        }
        int slot = -1;
        for (int s = 0; s < SKIN_FAV_SLOTS; s++) {
            if (skinForFavourite(s) < 0) {
                slot = s;
                break;
            }
        }
        if (slot < 0) {
            toast("Favourite ring full (8)");
            return;
        }
        if (index >= 0) {
            skinFavIndex[index] = slot;
        }
        queueSkin("favorite", hash + ";" + slot);
    }

    private void mouseWebShare(int mouseX, int mouseY) {
        refreshShareModel();
        layoutWebShare();
        if (inRect(mouseX, mouseY, shareProfileArrowLX, shareProfileBoxY, 9,
                shareProfileBoxH)) {
            profileSwitch(profileIndex - 1);
            return;
        }
        if (inRect(mouseX, mouseY, shareProfileArrowRX, shareProfileBoxY, 9,
                shareProfileBoxH)) {
            profileSwitch(profileIndex + 1);
            return;
        }
        if (inRect(mouseX, mouseY, shareBtnX, shareBtnY, shareBtnW, shareBtnH)) {
            queueShare("share", currentShareProfileName());
            return;
        }
        if (inRect(mouseX, mouseY, shareCopyX, shareCopyY, shareCopyW, shareCopyH)) {
            copyShareCode(shareCode);
            return;
        }
        if (inRect(mouseX, mouseY, shareFieldX, shareFieldY, shareFieldW, shareFieldH)) {
            shareFieldFocused = true;
            focusArea = AREA_DETAIL;
            return;
        }
        shareFieldFocused = false;
        if (inRect(mouseX, mouseY, sharePasteX, sharePasteY, sharePasteW, sharePasteH)) {
            pasteShareCode();
            return;
        }
        if (inRect(mouseX, mouseY, sharePreviewX, sharePreviewY, sharePreviewW,
                sharePreviewH)) {
            previewShareCode();
            return;
        }
        if (inRect(mouseX, mouseY, shareImportX, shareImportY, shareImportW,
                shareImportH)) {
            importShareCode();
            return;
        }
        int rowX = contentX + 1;
        int rowW = Math.max(1, contentW - 8);
        int stopW = this.q.a("STOP") + 6;
        int copyW = this.q.a("COPY") + 6;
        for (int i = 0; i < shareListCount; i++) {
            int ry = shareRowY(i);
            if (ry < shareListTop || ry + SHARE_ROW_H > shareListBottom) {
                continue;
            }
            if (!inRect(mouseX, mouseY, rowX, ry, rowW, SHARE_ROW_H - 1)) {
                continue;
            }
            shareSelected = i;
            if (inRect(mouseX, mouseY, rowX + rowW - stopW - 2, ry, stopW,
                    SHARE_ROW_H - 1)) {
                queueShare("stop", shareListCodes[i]);
            } else if (inRect(mouseX, mouseY, rowX + rowW - stopW - copyW - 8, ry,
                    copyW, SHARE_ROW_H - 1)) {
                copyShareCode(shareListCodes[i]);
            }
            return;
        }
    }

    private void mouseWebSkins(int mouseX, int mouseY) {
        refreshSkinModel();
        layoutWebSkins();
        for (int slot = 0; slot < SKIN_FAV_SLOTS; slot++) {
            if (inRect(mouseX, mouseY, skinFavX[slot], skinFavY[slot], skinFavW,
                    skinFavH)) {
                int index = skinForFavourite(slot);
                if (index >= 0) {
                    skinSelected = index;
                }
                return;
            }
        }
        int rowX = contentX + 1;
        int rowW = Math.max(1, contentW - 8);
        for (int i = 0; i < skinCount; i++) {
            int ry = skinRowY(i);
            if (ry < skinListTop || ry + SKIN_ROW_H > skinListBottom) {
                continue;
            }
            if (inRect(mouseX, mouseY, rowX, ry, rowW, SKIN_ROW_H - 1)) {
                skinSelected = i;
                focusArea = AREA_DETAIL;
                return;
            }
        }
        if (inRect(mouseX, mouseY, skinApplyX, skinApplyY, skinApplyW, skinApplyH)) {
            skinApplySelected();
            return;
        }
        if (inRect(mouseX, mouseY, skinFavBtnX, skinFavBtnY, skinFavBtnW, skinFavBtnH)) {
            skinToggleFavourite();
            return;
        }
        if (inRect(mouseX, mouseY, skinSaveX, skinSaveY, skinSaveW, skinSaveH)) {
            queueSkin("save", "true");
            return;
        }
        if (inRect(mouseX, mouseY, skinDeleteX, skinDeleteY, skinDeleteW, skinDeleteH)) {
            skinDeleteSelected();
        }
    }

    private void keyWebUi(char typedChar, int keyCode) {
        if (webSubTab == WEB_SUB_SHARE) {
            if (shareFieldFocused) {
                if (keyCode == KEY_ENTER) {
                    previewShareCode();
                    return;
                }
                if (keyCode == KEY_BACK) {
                    if (shareBuffer.length() > 0) {
                        shareBuffer = shareBuffer.substring(0, shareBuffer.length() - 1);
                    }
                    return;
                }
                if (keyCode == KEY_DELETE) {
                    shareBuffer = "";
                    return;
                }
                if (typedChar >= 32 && typedChar != 127
                        && shareBuffer.length() < SHARE_CODE_MAX) {
                    char c = Character.toUpperCase(typedChar);
                    if ((c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '-') {
                        shareBuffer += c;
                    }
                }
                return;
            }
            if (keyCode == KEY_UP) {
                shareSelected = clampInt(shareSelected - 1, 0,
                        Math.max(0, shareListCount - 1));
            } else if (keyCode == KEY_DOWN) {
                shareSelected = clampInt(shareSelected + 1, 0,
                        Math.max(0, shareListCount - 1));
            } else if (keyCode == KEY_ENTER) {
                previewShareCode();
            }
            return;
        }
        if (webSubTab == WEB_SUB_SKINS) {
            if (keyCode == KEY_UP) {
                skinSelected = clampInt(skinSelected - 1, 0, Math.max(0, skinCount - 1));
                skinEnsureVisible();
            } else if (keyCode == KEY_DOWN) {
                skinSelected = clampInt(skinSelected + 1, 0, Math.max(0, skinCount - 1));
                skinEnsureVisible();
            } else if (keyCode == KEY_ENTER) {
                skinApplySelected();
            } else if (keyCode == KEY_DELETE) {
                skinDeleteSelected();
            }
            return;
        }
        if (webSubTab == WEB_SUB_ROUTES) {
            int index = webRouteIndex();
            if (keyCode == KEY_UP || keyCode == KEY_DOWN) {
                int next = index < 0 ? 0
                        : clampInt(index + (keyCode == KEY_UP ? -1 : 1), 0,
                                WEB_ROUTES.length - 1);
                webLastRoute = WEB_ROUTES[next];
                webEnsureRouteVisible(next);
            } else if (keyCode == KEY_ENTER && index >= 0) {
                pushWebRoute(webLastRoute);
            }
        }
    }

    private void openSharePage() {
        switchTab(TAB_WEBUI);
        webSubTab = WEB_SUB_SHARE;
        String code = lcpsCodeIn(clipboardGet());
        if (code.length() > 0) {
            shareBuffer = code;
            shareFieldFocused = true;
            focusArea = AREA_DETAIL;
            toast("LCPS code found in clipboard");
        } else {
            toast("Profile sharing");
        }
        layoutWebUiTab();
    }

    private void mouseWebUi(int mouseX, int mouseY) {
        layoutWebUiTab();
        if (inRect(mouseX, mouseY, webBtnX, webBtnY[0], webBtnW, WEB_BTN_H)) {
            openWebUi();
            return;
        }
        if (inRect(mouseX, mouseY, webBtnX, webBtnY[1], webBtnW, WEB_BTN_H)) {
            OjbsHelper.setWebUiOpen(false);
            toast("Web UI closed");
            return;
        }
        if (inRect(mouseX, mouseY, webBtnX, webBtnY[2], webBtnW, WEB_BTN_H)) {
            OjbsHelper.setWebUiEnabled(false);
            toast("Web UI disabled");
            return;
        }
        for (int i = 0; i < WEB_SUB_COUNT; i++) {
            if (inRect(mouseX, mouseY, webSubX[i], webSubY, webSubW[i], WEB_SUB_H)) {
                webSubTab = i;
                shareFieldFocused = false;
                focusArea = AREA_DETAIL;
                layoutWebUiTab();
                return;
            }
        }
        if (webSubTab == WEB_SUB_SHARE) {
            mouseWebShare(mouseX, mouseY);
            return;
        }
        if (webSubTab == WEB_SUB_SKINS) {
            mouseWebSkins(mouseX, mouseY);
            return;
        }
        if (inRect(mouseX, mouseY, webPushX, webPushY, webPushW, webPushH)) {
            if (webLastRoute.length() == 0) {
                toast("Select a route first");
                return;
            }
            pushWebRoute(webLastRoute);
            return;
        }
        for (int i = 0; i < WEB_ROUTES.length; i++) {
            int ry = webRouteRowY(i);
            if (ry < webRowTop || ry + WEB_ROW_H > webRowBottom) {
                continue;
            }
            if (inRect(mouseX, mouseY, webRowX, ry, webRowW, WEB_ROW_H - 1)) {
                webLastRoute = WEB_ROUTES[i];
                pushWebRoute(WEB_ROUTES[i]);
                return;
            }
        }
    }

    /**
     * Reflective probe for the optional direct route setter, same contract as the staff /
     * cosmetics getters: absent (older helper, different classloader) leaves the ring path
     * in charge, and a miss is retried every {@link #COS_PROBE_TICKS} ticks.
     */
    private void probeWebSetRoute() {
        if (webSetRouteMethod != null) {
            return;
        }
        if (webSetRouteProbed && tick - webSetRouteTick < COS_PROBE_TICKS) {
            return;
        }
        webSetRouteProbed = true;
        webSetRouteTick = tick;
        try {
            webSetRouteMethod = OjbsHelper.class.getMethod("setWebUiRoute", String.class);
        } catch (Throwable ignored) {
            webSetRouteMethod = null;
        }
    }

    /** Pushes one route: direct setter when present, edit-ring fallback otherwise. */
    private void pushWebRoute(String route) {
        if (route == null || route.length() == 0) {
            return;
        }
        probeWebSetRoute();
        if (webSetRouteMethod != null) {
            try {
                webSetRouteMethod.invoke(null, route);
                toast(route + " pushed");
                return;
            } catch (Throwable ignored) {
                webSetRouteMethod = null;
            }
        }
        OjbsHelper.addModEdit("webui", "route", route);
        toast(route + " queued");
    }

    private void webEnsureRouteVisible(int index) {
        if (index < webRouteScroll) {
            webRouteScroll = index;
        } else if (index >= webRouteScroll + webRowsVisible) {
            webRouteScroll = index - webRowsVisible + 1;
        }
        webRouteScroll = clampInt(webRouteScroll, 0,
                Math.max(0, WEB_ROUTES.length - webRowsVisible));
    }

    /** Enables and shows the HTML host, then leaves the menu so it can take input. */
    private void openWebUi() {
        OjbsHelper.setWebUiEnabled(true);
        OjbsHelper.setWebUiOpen(true);
        if (OjbsHelper.isWebUiFailed()) {
            toast("Web UI failed - see log");
            return;
        }
        toast("Web UI open");
        closeScreen();
    }

    // ======================================================================================
    // Settings tab: Lunar's three-chip shell (research/87)
    // ======================================================================================
    //
    // The global Settings rail is three SettingsContainers (GENERAL / PERFORMANCE /
    // CONTROLS), not the 26-value SettingsPage enum - that enum is the shared section
    // taxonomy behind mods and per-mod pages. Each page renders the pushed option table of
    // its source mod when the agent provides one (the general.json / performance.json /
    // controls.json equivalents); otherwise the known Lunar option names are drawn as inert
    // reference rows. Edits and resets use the same OjbsHelper.addModEdit ring as mod
    // options, so Rust persists them through one path.
    //
    // Keybind values mirror KeyCombo {value, shift, alt, control}: the helpers below keep the
    // tuple in text form (the helper has no nested classes), clash keys are
    // (key, shift, alt, control), and capture follows Lunar - Esc clears, left click clears,
    // mouse button n is KEY_MOUSE(n+1), modifiers are read while held, and a modifier held
    // for 200 ms commits as a lone value key.

    /** Known Lunar options of the General page; inert until general.json is pushed. */
    private static final String[] INERT_GENERAL = {
        "advancedMode|boolean|false|false|0|1|Advanced Mode",
        "rawMouseInput|boolean|true|true|0|1|Raw Mouse Input",
        "autoReconnectDelay|int|5|5|5|60|Auto Reconnect Delay",
        "autoReconnectMaxAttempts|int|3|3|1|10|Auto Reconnect Attempts",
        "lunarSoundsVolume|float|1.0|1.0|0|1|Lunar Sounds Volume",
        "sneakAnimationSpeed|float|1.0|1.0|0|2|Sneak Animation Speed",
        "uiScrollSpeed|int|32|32|1|100|UI Scroll Speed",
        "mainMenuStyle|enum|LUNAR|LUNAR,MINECRAFT,CLASSIC|0|2|Main Menu Style",
        "useMinecraftScale|enum|AUTO|AUTO,SMALL,NORMAL,LARGE|0|3|Use Minecraft Scale",
        "popupLocation|enum|TOP_RIGHT|TOP_LEFT,TOP_RIGHT,BOTTOM_LEFT,BOTTOM_RIGHT|0|3|Popup Location",
        "background|boolean|true|true|0|1|Background",
        "brackets|boolean|true|true|0|1|Brackets",
        "textShadow|boolean|true|true|0|1|Text Shadow",
        "border|boolean|false|false|0|1|Border",
        "backgroundColor|color|#6F000000|#6F000000|0|1|Background Colour",
        "backgroundWidth|int|56|56|40|72|Background Width",
        "backgroundHeight|int|18|18|10|24|Background Height",
        "borderThickness|float|0.5|0.5|0.5|3|Border Thickness"
    };

    /** Known Lunar options of the Performance page; inert until performance.json is pushed. */
    private static final String[] INERT_PERFORMANCE = {
        "limitFps|int|30|30|15|300|Limit FPS",
        "menuFpsLimit|int|120|120|30|500|Menu FPS Limit",
        "entities|int|48|48|16|256|Entities",
        "tileEntities|int|48|48|16|256|Tile Entities",
        "terrainAtlasMinLod|float|0|0|0|4|Terrain Atlas Min LOD",
        "lazyChunkLoading|enum|MEDIUM|OFF,LOW,MEDIUM,HIGH|0|3|Lazy Chunk Loading",
        "webUiSamples|enum|OFF|OFF,2X,4X|0|2|Web UI Samples"
    };

    /** Known Lunar options of the Controls page; inert until controls.json is pushed. */
    private static final String[] INERT_CONTROLS = {
        "modMenu|keybind|RSHIFT|RSHIFT|0|0|Mod Menu",
        "waypointsKeybind|keybind|M|M|0|0|Waypoints",
        "emoteWheelKeybind|keybind|B|B|0|0|Emote Wheel",
        "sprayWheelKeybind|keybind|Y|Y|0|0|Spray Wheel",
        "dropStack|keybind|LCTRL|LCTRL|0|0|Drop Stack",
        "friendMenuKey|keybind|SHIFT+TAB|SHIFT+TAB|0|0|Friend Menu",
        "sprayAlwaysSnap|boolean|true|true|0|1|Spray Always Snap"
    };

    private void drawSettingsTab() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int h = contentH;
        if (w <= 4 || h <= 4) {
            return;
        }
        drawSettingsSheet(x, y, w, h);
        drawSettingsChips(x, y, w);
        fill(x + 1, y + SETTINGS_HEADER_H, Math.max(0, w - 2), 1, LUNAR_HAIRLINE);
        drawSettingsPage(x, y + SETTINGS_HEADER_H + 4, w);
        drawDropdown();
        if (hoverOption >= 0 && hoverOption < optCount && optClash[hoverOption]
                && !isBindOption(hoverOption)
                && optClashWith[hoverOption] != null && optClashWith[hoverOption].length() > 0) {
            drawTooltip("clashes with " + optClashWith[hoverOption], lastMouseX, lastMouseY);
        }
    }

    /** Nested ModMenuWidget card: outer/inner fills and the border, exact Lunar ARGB. */
    private void drawSettingsSheet(int x, int y, int w, int h) {
        roundRect(x - 1, y, w + 2, h, 4, LUNAR_SHELL_OUTER);
        roundRect(x, y + 1, w, h - 2, 3, LUNAR_SHELL_INNER);
        roundedOutline(x, y + 1, w, h - 2, 5, LUNAR_SHELL_BORDER);
        roundRectTop(x, y + 1, w, Math.min(SETTINGS_HEADER_H, h - 2), 5, LUNAR_SHELL_HEADER);
    }

    /** 16 px tabs at y+8, 8 px gaps, centred; close 16x16 at (w-24, 8) like the shell. */
    private void drawSettingsChips(int x, int y, int w) {
        for (int i = 0; i < chipActiveCount; i++) {
            boolean on = i == settingsChip;
            boolean hover = i == hoverSettingsChip;
            roundRect(chipX[i], chipY[i], chipW[i], CHIP_H, RADIUS_CHIP,
                    on ? CHIP_BG_ON : (hover ? ROW_HOVER : CHIP_BG));
            if (on) {
                fill(chipX[i] + 4, chipY[i] + CHIP_H - 2, Math.max(1, chipW[i] - 8), 1, ACCENT);
            }
            String label = fit(SETTINGS_CATS[i], chipW[i] - 8);
            this.q.a(label, chipX[i] + (chipW[i] - this.q.a(label)) / 2, chipY[i] + 3,
                    on ? WHITE : TEXT_DIM);
        }
        int cx = x + w - 24;
        int cy = y + SETTINGS_TAB_TOP;
        boolean hover = inRect(lastMouseX, lastMouseY, cx, cy, CLOSE_SIZE, CLOSE_SIZE);
        drawCloseBox(cx, cy, CLOSE_SIZE, hover);
    }

    private void drawSettingsPage(int x, int y, int w) {
        String title = settingsChip >= 0 && settingsChip < SETTINGS_CATS.length
                ? SETTINGS_CATS[settingsChip] : "";
        String spaced = letterSpace(title);
        this.q.a(spaced, x + 6, y + 2, TEXT);
        String source;
        if (settingsChip == SETTINGS_CHAT) {
            source = chatPage == CHAT_PAGE_TABS ? "tab editor" : "helper chat API";
        } else if (settingsPagePushed) {
            source = "pushed - " + settingsSourceModId;
        } else {
            source = "not pushed - reference rows";
        }
        int sourceX = x + 6 + this.q.a(spaced) + 8;
        if (sourceX + this.q.a(source) < optSearchX - 4) {
            this.q.a(source, sourceX, y + 3, TEXT_DISABLED);
        }
        if (settingsChip != SETTINGS_CHAT || chatPage == CHAT_PAGE_OPTIONS) {
            drawOptionSearch();
        }
        if (settingsChip == SETTINGS_CHAT) {
            drawChatSubChips();
            if (chatPage == CHAT_PAGE_TABS) {
                drawChatTabEditor(x, w);
            } else {
                drawOptions(x, settingsOptionsTop, w, settingsOptionsBottom);
            }
        } else {
            drawOptions(x, settingsOptionsTop, w, settingsOptionsBottom);
        }
        if (settingsChip == 2) {
            drawVanillaConflicts(x + 6, settingsOptionsBottom + 4, w - 12);
        }
        if (settingsChip == 0) {
            drawMenuSettings(x, w);
        }
        String note;
        if (settingsChip == SETTINGS_CHAT) {
            note = chatPage == CHAT_PAGE_TABS
                    ? "RMB deletes; patterns: ; rules, - negate, * ? wildcards"
                    : "Writes go through the helper's chat setters; grey = no setter";
        } else if (settingsPagePushed) {
            note = "Edits and resets use the shared mod edit ring.";
        } else if (settingsChip == 1) {
            note = "Push performance.json options to edit them here.";
        } else if (settingsChip == 2) {
            note = "Push controls.json options to edit them here.";
        } else {
            note = "Push general.json options to edit them here.";
        }
        if (settingsChip != 0) {
            // General has the menu-local note under its four rows instead.
            this.q.a(fit(note, w - 12), x + 6, contentY + contentH - 10, TEXT_DISABLED);
        }
    }

    /** OPTIONS / TABS sub-chips of the chat page, on the second header row. */
    private void drawChatSubChips() {
        for (int i = 0; i < CHAT_SUB_COUNT; i++) {
            boolean on = i == chatPage;
            boolean hover = i == hoverChatSub;
            roundRect(chatSubX[i], chatSubY, chatSubW[i], CHIP_H, RADIUS_CHIP,
                    on ? CHIP_BG_ON : (hover ? ROW_HOVER : CHIP_BG));
            if (on) {
                fill(chatSubX[i] + 4, chatSubY + CHIP_H - 2, Math.max(1, chatSubW[i] - 8), 1, ACCENT);
            }
            String label = fit(CHAT_SUB_LABELS[i], chatSubW[i] - 8);
            this.q.a(label, chatSubX[i] + (chatSubW[i] - this.q.a(label)) / 2, chatSubY + 3,
                    on ? WHITE : TEXT_DIM);
        }
    }

    /** Tab editor: one row per tab (name/kind/unread, then prefix and patterns). */
    private void drawChatTabEditor(int x, int w) {
        int count = OjbsHelper.getChatTabCount();
        int active = OjbsHelper.getChatActiveTab();
        for (int i = 0; i < count && i < chatTabRowY.length; i++) {
            int ry = chatTabRowY[i];
            if (ry < 0) {
                continue;
            }
            boolean selected = i == chatTabSel;
            boolean hover = i == chatTabHover;
            roundRect(x + 2, ry, w - 8, CHAT_TAB_ROW_H - 2, RADIUS_ROW,
                    selected ? ROW_SELECTED : (hover ? ROW_HOVER : ROW_BG));
            if (i == active) {
                roundRect(x + 2, ry, 2, CHAT_TAB_ROW_H - 2, 1, ACCENT);
            }
            int kind = OjbsHelper.getChatTabKind(i);
            String name = OjbsHelper.getChatTabName(i);
            if (name == null) {
                name = "-";
            }
            int textX = x + 8;
            int line2 = ry + 11;
            if (chatTabEditField == CHAT_TAB_FIELD_NAME && selected) {
                String shown = chatTabEditBuffer + ((tick / 10) % 2 == 0 ? "_" : "");
                fill(textX - 2, ry + 1, Math.max(10, w - 80), 10, FIELD_BG);
                this.q.a(fit(shown, Math.max(1, w - 86)), textX, ry + 2, WHITE);
            } else {
                this.q.a(fit(name, Math.max(1, w - 100)), textX, ry + 2,
                        selected ? WHITE : TEXT);
            }
            String kindLabel = CHAT_TAB_KIND_LABELS[clampInt(kind, 0, CHAT_TAB_KIND_LABELS.length - 1)];
            int kindW = this.q.a(kindLabel);
            this.q.a(kindLabel, x + w - 12 - kindW, ry + 2, BADGE_COLORS[kind % BADGE_COLORS.length]);
            int unread = OjbsHelper.getChatTabUnread(i);
            if (unread > 0) {
                String badge = String.valueOf(unread);
                int bx = x + w - 16 - kindW - this.q.a(badge);
                fill(bx - 3, ry + 3, 3, 3, 0xFFED4245);
                this.q.a(badge, bx, ry + 2, 0xFFED4245);
            }
            String prefix = OjbsHelper.getChatTabPrefix(i);
            String patterns = OjbsHelper.getChatTabPatterns(i);
            if (chatTabEditField == CHAT_TAB_FIELD_PREFIX && selected) {
                drawTabField(x + 8, line2, w - 16, chatTabEditBuffer, "prefix");
            } else if (chatTabEditField == CHAT_TAB_FIELD_PATTERNS && selected) {
                drawTabField(x + 8, line2, w - 16, chatTabEditBuffer, "patterns");
            } else {
                String line = (prefix == null || prefix.length() == 0 ? "" : prefix)
                        + (patterns == null || patterns.length() == 0 ? "" : "  " + patterns);
                if (line.length() == 0) {
                    line = i == 0 ? "every message" : "no prefix or patterns";
                }
                this.q.a(fit(line, w - 16), x + 8, line2, TEXT_DISABLED);
            }
        }
        if (count == 0) {
            this.q.a("no tabs", x + 8, chatTabListTop + 2, TEXT_DIM);
        }
        for (int i = 0; i < CHAT_TAB_BTN_COUNT; i++) {
            boolean enabled = chatTabButtonEnabled(i);
            boolean hover = enabled && inRect(lastMouseX, lastMouseY, chatTabBtnX[i],
                    chatTabBarY, chatTabBtnW[i], CHAT_TAB_BAR_H - 2);
            roundRect(chatTabBtnX[i], chatTabBarY, chatTabBtnW[i], CHAT_TAB_BAR_H - 2,
                    RADIUS_CHIP, enabled ? (hover ? ACCENT_DARK : TAB_BG) : 0x08FFFFFF);
            String label = fit(CHAT_TAB_BTN_LABELS[i], chatTabBtnW[i] - 4);
            this.q.a(label, chatTabBtnX[i] + (chatTabBtnW[i] - this.q.a(label)) / 2,
                    chatTabBarY + 2, enabled ? (hover ? WHITE : TEXT_DIM) : TEXT_DISABLED);
        }
    }

    private void drawTabField(int x, int y, int w, String value, String hint) {
        fill(x - 2, y - 1, w, 10, FIELD_BG);
        roundedOutline(x - 2, y - 1, w, 10, 2, ACCENT);
        String shown = value == null || value.length() == 0 ? hint : value;
        String caret = (tick / 10) % 2 == 0 ? "_" : "";
        this.q.a(fit(shown + caret, w - 4), x, y, value == null || value.length() == 0
                ? TEXT_DISABLED : WHITE);
    }

    private boolean chatTabButtonEnabled(int button) {
        int count = OjbsHelper.getChatTabCount();
        switch (button) {
            case 0: return count < OjbsHelper.CHAT_MAX_TABS;
            case 1: return chatTabSel > 0 && chatTabSel < count;
            case 2: return chatTabSel > 0 && chatTabSel < count;
            case 3: return chatTabSel > 1 && chatTabSel < count;
            case 4: return chatTabSel > 0 && chatTabSel + 1 < count;
            case 5: return chatTabSel >= 0 && chatTabSel < count;
            case 6: return chatTabSel > 0 && chatTabSel < count;
            default: return false;
        }
    }

    private void chatTabButton(int button) {
        if (!chatTabButtonEnabled(button)) {
            return;
        }
        if (chatTabEditField >= 0 && button != 1) {
            chatTabCommitEdit();
        }
        switch (button) {
            case 0: {
                int at = OjbsHelper.addChatTab("Tab " + (OjbsHelper.getChatTabCount() + 1),
                        OjbsHelper.CHAT_TAB_CUSTOM, "", "*");
                if (at >= 0) {
                    chatTabSel = at;
                    toast("Tab added");
                } else {
                    toast("Tab list full");
                }
                break;
            }
            case 1:
                chatTabBeginEdit(CHAT_TAB_FIELD_NAME);
                break;
            case 2:
                chatTabCycleKind();
                break;
            case 3:
                chatTabMove(-1);
                break;
            case 4:
                chatTabMove(1);
                break;
            case 5:
                OjbsHelper.chatSelectTab(chatTabSel);
                break;
            case 6:
                OjbsHelper.removeChatTab(chatTabSel);
                chatTabSel = clampInt(chatTabSel, 0, Math.max(0, OjbsHelper.getChatTabCount() - 1));
                break;
            default:
                break;
        }
    }

    private void chatTabBeginEdit(int field) {
        int count = OjbsHelper.getChatTabCount();
        if (chatTabSel < 0 || chatTabSel >= count) {
            return;
        }
        if (field == CHAT_TAB_FIELD_NAME && chatTabSel == 0) {
            return;   // the ALL tab is fixed
        }
        chatTabEditField = field;
        if (field == CHAT_TAB_FIELD_NAME) {
            chatTabEditBuffer = OjbsHelper.getChatTabName(chatTabSel);
        } else if (field == CHAT_TAB_FIELD_PREFIX) {
            chatTabEditBuffer = OjbsHelper.getChatTabPrefix(chatTabSel);
        } else {
            chatTabEditBuffer = OjbsHelper.getChatTabPatterns(chatTabSel);
        }
        if (chatTabEditBuffer == null) {
            chatTabEditBuffer = "";
        }
    }

    private void chatTabEditKey(char typedChar, int keyCode) {
        if (keyCode == KEY_ENTER) {
            chatTabCommitEdit();
            return;
        }
        if (keyCode == KEY_ESCAPE) {
            chatTabEditField = -1;
            return;
        }
        if (keyCode == KEY_BACK) {
            if (chatTabEditBuffer.length() > 0) {
                chatTabEditBuffer = chatTabEditBuffer.substring(0,
                        chatTabEditBuffer.length() - 1);
            }
            return;
        }
        int max = chatTabEditField == CHAT_TAB_FIELD_NAME ? CHAT_TAB_NAME_MAX
                : (chatTabEditField == CHAT_TAB_FIELD_PREFIX ? CHAT_TAB_PREFIX_MAX
                        : CHAT_TAB_PATTERNS_MAX);
        if (typedChar >= 32 && typedChar != 127 && chatTabEditBuffer.length() < max) {
            chatTabEditBuffer += typedChar;
        }
    }

    /** Reads every tab into the scratch arrays before a rebuild. */
    private void chatTabReadAll() {
        int count = Math.min(OjbsHelper.getChatTabCount(), OjbsHelper.CHAT_MAX_TABS);
        for (int i = 0; i < count; i++) {
            chatTabScratchNames[i] = OjbsHelper.getChatTabName(i);
            chatTabScratchKinds[i] = OjbsHelper.getChatTabKind(i);
            chatTabScratchPrefix[i] = OjbsHelper.getChatTabPrefix(i);
            chatTabScratchPatterns[i] = OjbsHelper.getChatTabPatterns(i);
        }
    }

    /**
     * Rebuilds tabs 1..n from the scratch arrays. The helper only exposes append and
     * remove-by-index, so a rename or reorder is remove-from-the-top then re-add in order.
     * Tab 0 (ALL) is never touched and the active tab is restored afterwards.
     */
    private void chatTabRebuild(int select) {
        int count = OjbsHelper.getChatTabCount();
        int active = OjbsHelper.getChatActiveTab();
        for (int i = count - 1; i >= 1; i--) {
            OjbsHelper.removeChatTab(i);
        }
        for (int i = 1; i < count; i++) {
            String name = chatTabScratchNames[i] == null || chatTabScratchNames[i].length() == 0
                    ? "Tab " + (i + 1) : chatTabScratchNames[i];
            OjbsHelper.addChatTab(name, chatTabScratchKinds[i],
                    chatTabScratchPrefix[i], chatTabScratchPatterns[i]);
        }
        OjbsHelper.chatSelectTab(clampInt(active, 0, Math.max(0, OjbsHelper.getChatTabCount() - 1)));
        chatTabSel = clampInt(select, 0, Math.max(0, OjbsHelper.getChatTabCount() - 1));
    }

    private void chatTabCommitEdit() {
        int field = chatTabEditField;
        chatTabEditField = -1;
        if (field < 0 || chatTabSel <= 0 || chatTabSel >= OjbsHelper.getChatTabCount()) {
            return;
        }
        String value = chatTabEditBuffer == null ? "" : chatTabEditBuffer.trim();
        chatTabReadAll();
        if (field == CHAT_TAB_FIELD_NAME) {
            if (value.length() > 0) {
                chatTabScratchNames[chatTabSel] = value;
            }
        } else if (field == CHAT_TAB_FIELD_PREFIX) {
            chatTabScratchPrefix[chatTabSel] = value;
        } else {
            chatTabScratchPatterns[chatTabSel] = value;
        }
        chatTabRebuild(chatTabSel);
    }

    private void chatTabMove(int direction) {
        if (chatTabSel + direction < 1 || chatTabSel + direction >= OjbsHelper.getChatTabCount()) {
            return;
        }
        chatTabReadAll();
        int other = chatTabSel + direction;
        String name = chatTabScratchNames[chatTabSel];
        chatTabScratchNames[chatTabSel] = chatTabScratchNames[other];
        chatTabScratchNames[other] = name;
        int kind = chatTabScratchKinds[chatTabSel];
        chatTabScratchKinds[chatTabSel] = chatTabScratchKinds[other];
        chatTabScratchKinds[other] = kind;
        String prefix = chatTabScratchPrefix[chatTabSel];
        chatTabScratchPrefix[chatTabSel] = chatTabScratchPrefix[other];
        chatTabScratchPrefix[other] = prefix;
        String patterns = chatTabScratchPatterns[chatTabSel];
        chatTabScratchPatterns[chatTabSel] = chatTabScratchPatterns[other];
        chatTabScratchPatterns[other] = patterns;
        chatTabRebuild(other);
    }

    private void chatTabCycleKind() {
        if (chatTabSel <= 0 || chatTabSel >= OjbsHelper.getChatTabCount()) {
            return;
        }
        chatTabReadAll();
        int kind = chatTabScratchKinds[chatTabSel];
        // PM(1) -> PLAYER(2) -> CUSTOM(3) -> PM(1); ALL stays on tab 0 only.
        chatTabScratchKinds[chatTabSel] = kind >= OjbsHelper.CHAT_TAB_CUSTOM
                ? OjbsHelper.CHAT_TAB_PM : kind + 1;
        chatTabRebuild(chatTabSel);
    }

    /** The four menu-local settings stay on the General page, below the option table. */
    private void drawMenuSettings(int x, int w) {
        if (settingsMenuTop <= contentY) {
            return;
        }
        this.q.a("THIS MENU", x + 6, settingsMenuTop, TEXT_DIM);
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            int ry = settingY[i];
            if (ry + OPTION_ROW_H > contentY + contentH) {
                continue;
            }
            boolean hover = i == hoverSetting;
            if (hover || i == settingCursor) {
                roundRect(settingX[i] + 1, ry, settingW[i] - 2, OPTION_ROW_H - 1, RADIUS_ROW,
                        i == settingCursor ? ROW_SELECTED : ROW_HOVER);
            }
            this.q.a(fit(OjbsHelper.getSettingLabel(i), settingW[i] - 34),
                    settingX[i] + DETAIL_INDENT, ry + 5, LUNAR_OPTION_LABEL);
            drawSwitch(settingX[i] + settingW[i] - 22, ry + 3, OjbsHelper.getSetting(i));
        }
        if (settingsMenuTop + 10 + 2 * OPTION_ROW_H + 8 <= contentY + contentH) {
            this.q.a("Session-only until Rust persists them.", x + 6,
                    settingsMenuTop + 10 + 2 * OPTION_ROW_H, TEXT_DISABLED);
        }
    }
    // ---- vanilla keybind integration (read-only) -----------------------------------------

    /**
     * Vanilla's KeyBinding table, read once by reflection and never written (research/87
     * section 4): {@code ave.t} is GameSettings, its {@code aw}/{@code ax} fields are
     * KeyBinding[], and each binding carries {@code d} = description and {@code e} = key
     * code (research/02 section 1.10). Every access is reflective and every failure is
     * swallowed, so a moved field only leaves this section saying "not reachable".
     */
    private void probeVanillaBinds() {
        if (vanillaProbed) {
            return;
        }
        Object mc = this.j;
        if (mc == null) {
            return;
        }
        vanillaProbed = true;
        try {
            Object settings = reflectiveField(mc, "t");
            Object[] bindings = bindingArrayOf(settings);
            if (bindings == null) {
                settings = findSettingsObject(mc);
                bindings = bindingArrayOf(settings);
            }
            if (bindings == null) {
                return;
            }
            for (int i = 0; i < bindings.length && vanillaBindCount < MAX_VANILLA_BINDS; i++) {
                Object binding = bindings[i];
                if (binding == null) {
                    continue;
                }
                Object codeValue = reflectiveField(binding, "e");
                Object nameValue = reflectiveField(binding, "d");
                if (!(codeValue instanceof Integer) || !(nameValue instanceof String)) {
                    continue;
                }
                int code = ((Integer) codeValue).intValue();
                if (code == 0) {
                    continue;
                }
                vanillaKeyCodes[vanillaBindCount] = code;
                vanillaKeyNames[vanillaBindCount] = (String) nameValue;
                vanillaBindCount++;
            }
            vanillaAvailable = vanillaBindCount > 0;
        } catch (Throwable ignored) {
            vanillaAvailable = false;
        }
    }

    private static Object[] bindingArrayOf(Object settings) {
        if (settings == null) {
            return null;
        }
        Object aw = reflectiveField(settings, "aw");
        if (aw instanceof Object[]) {
            return (Object[]) aw;
        }
        Object ax = reflectiveField(settings, "ax");
        return ax instanceof Object[] ? (Object[]) ax : null;
    }

    /** One field by name, walking the superclass chain a bounded number of levels. */
    private static Object reflectiveField(Object owner, String name) {
        if (owner == null || name == null) {
            return null;
        }
        Class<?> type = owner.getClass();
        for (int depth = 0; type != null && depth < 8; depth++) {
            try {
                java.lang.reflect.Field field = type.getDeclaredField(name);
                field.setAccessible(true);
                return field.get(owner);
            } catch (NoSuchFieldException ignored) {
                type = type.getSuperclass();
            } catch (Throwable ignored) {
                return null;
            }
        }
        return null;
    }

    /** Fallback when ave.t moved: first object field that owns a KeyBinding-like array. */
    private static Object findSettingsObject(Object mc) {
        Class<?> type = mc.getClass();
        for (int depth = 0; type != null && depth < 8; depth++) {
            java.lang.reflect.Field[] fields = type.getDeclaredFields();
            for (int i = 0; i < fields.length; i++) {
                try {
                    Class<?> fieldType = fields[i].getType();
                    if (fieldType.isPrimitive() || fieldType.isArray()) {
                        continue;
                    }
                    fields[i].setAccessible(true);
                    Object value = fields[i].get(mc);
                    if (value != null && hasBindingArray(value)) {
                        return value;
                    }
                } catch (Throwable ignored) {
                    // keep scanning
                }
            }
            type = type.getSuperclass();
        }
        return null;
    }

    private static boolean hasBindingArray(Object owner) {
        Class<?> type = owner.getClass();
        for (int depth = 0; type != null && depth < 8; depth++) {
            java.lang.reflect.Field[] fields = type.getDeclaredFields();
            for (int i = 0; i < fields.length; i++) {
                Class<?> fieldType = fields[i].getType();
                if (!fieldType.isArray() || fieldType.getComponentType() == null
                        || fieldType.getComponentType().isPrimitive()) {
                    continue;
                }
                try {
                    fields[i].setAccessible(true);
                    Object value = fields[i].get(owner);
                    if (value instanceof Object[] && ((Object[]) value).length >= 16) {
                        return true;
                    }
                } catch (Throwable ignored) {
                    // keep scanning
                }
            }
            type = type.getSuperclass();
        }
        return false;
    }

    private void drawVanillaConflicts(int x, int y, int w) {
        probeVanillaBinds();
        this.q.a("VANILLA KEYBINDS", x, y, TEXT_DIM);
        y += 11;
        if (!vanillaAvailable) {
            this.q.a(fit("Vanilla keybind table not reachable by reflection.", w), x, y,
                    TEXT_DISABLED);
            return;
        }
        int shown = 0;
        // Clashing rows first: the first five bindings are rarely the interesting ones.
        for (int pass = 0; pass < 2 && shown < 5; pass++) {
            for (int v = 0; v < vanillaBindCount && shown < 5; v++) {
                String clashes = vanillaClashLabel(v);
                if (pass == 0 && clashes.length() == 0) {
                    continue;
                }
                if (pass == 1 && clashes.length() > 0) {
                    continue;
                }
                String line = shortVanillaName(vanillaKeyNames[v]) + " - " + vanillaKeyName(v)
                        + (clashes.length() > 0 ? "  [" + clashes + "]" : "");
                if (y + 9 > contentY + contentH) {
                    return;
                }
                this.q.a(fit(line, w), x, y,
                        clashes.length() > 0 ? LUNAR_KEY_CLASH : TEXT_DISABLED);
                y += 9;
                shown++;
            }
        }
    }

    private String vanillaKeyName(int index) {
        if (index < 0 || index >= vanillaBindCount) {
            return "NONE";
        }
        int code = vanillaKeyCodes[index];
        if (code < 0) {
            // 1.8.9 mouse binds are -100 + button; -100 is the left button.
            return "MOUSE" + (code + 101);
        }
        return keyName(code);
    }

    private String vanillaClashLabel(int index) {
        String key = vanillaKeyName(index);
        String out = "";
        for (int i = 0; i < modCount; i++) {
            if (!modEnabled[i]) {
                continue;
            }
            String bind = modKeybinds[i];
            String[] keys = bindVanillaKeys(bind);
            for (int k = 0; k < keys.length; k++) {
                if (key.equals(keys[k])) {
                    out = appendName(out, modNames[i]);
                    break;
                }
            }
        }
        for (int v = 0; v < vanillaBindCount; v++) {
            if (v != index && vanillaKeyName(v).equals(key)) {
                out = appendName(out, shortVanillaName(vanillaKeyNames[v]));
            }
        }
        return out;
    }

    private static String shortVanillaName(String description) {
        if (description == null) {
            return "-";
        }
        String name = description.trim();
        if (name.startsWith("key.")) {
            name = name.substring(4);
        }
        name = name.replace('.', ' ');
        if (name.length() == 0) {
            return "-";
        }
        return Character.toUpperCase(name.charAt(0)) + name.substring(1);
    }

    // ---- keybind model (research/87 section 3) -------------------------------------------

    private static final int BIND_SHIFT = 1;
    private static final int BIND_ALT = 2;
    private static final int BIND_CTRL = 4;

    /** Marker-free bind text: {@code !} opts out of clash detection, {@code ?} hides it. */
    private static String bindStrip(String text) {
        if (text == null) {
            return "";
        }
        String clean = text.trim();
        int start = 0;
        while (start < clean.length()
                && (clean.charAt(start) == '!' || clean.charAt(start) == '?')) {
            start++;
        }
        return start == 0 ? clean : clean.substring(start).trim();
    }

    private static boolean bindOptOut(String text) {
        return text != null && text.trim().startsWith("!");
    }

    private static boolean bindHidden(String text) {
        return text != null && text.trim().startsWith("?");
    }

    /** Canonical base key: upper case, no {@code KEY_} prefix, Lunar mouse names folded. */
    private static String canonicalKeyName(String token) {
        String t = token == null ? "" : token.trim().toUpperCase(java.util.Locale.ROOT);
        if (t.startsWith("KEY_")) {
            t = t.substring(4);
        }
        if (t.length() == 0 || "NONE".equals(t)) {
            return "";
        }
        if (t.startsWith("MOUSE")) {
            String rest = t.substring(5);
            if ("LEFT".equals(rest)) {
                return "MOUSE1";
            }
            if ("RIGHT".equals(rest)) {
                return "MOUSE2";
            }
            if ("MIDDLE".equals(rest)) {
                return "MOUSE3";
            }
            int button = parseInt(rest, -1);
            if (button < 0) {
                return "MOUSE1";
            }
            // Lunar's KEY_MOUSE(n+1); the pre-87 MOUSE0 (left) folds into MOUSE1.
            return "MOUSE" + (button == 0 ? 1 : button);
        }
        return t;
    }

    /**
     * The chord model. A bind is one or more comma-separated chords; a chord is a set of
     * modifier flags ({@link #BIND_CTRL}, {@link #BIND_ALT}, {@link #BIND_SHIFT}) plus one
     * or more value keys pressed together. Canonical text is {@code CTRL+ALT+SHIFT+KEY+K2},
     * alternatives joined with {@code ", "}. The model is stateless text so it round-trips
     * through the helper's String option values and the Rust KeyCombo codec unchanged.
     */
    private static int bindModifierFlag(String token) {
        String t = token == null ? "" : token.trim().toUpperCase(java.util.Locale.ROOT);
        if ("SHIFT".equals(t)) {
            return BIND_SHIFT;
        }
        if ("ALT".equals(t) || "OPTION".equals(t)) {
            return BIND_ALT;
        }
        if ("CTRL".equals(t) || "CONTROL".equals(t)) {
            return BIND_CTRL;
        }
        return 0;
    }

    /** Comma-separated chords of a bind, markers stripped, empty parts dropped (cap 8). */
    private static String[] bindChords(String text) {
        String clean = bindStrip(text);
        if (clean.length() == 0) {
            return new String[0];
        }
        String[] parts = clean.split(",", -1);
        String[] out = new String[Math.min(parts.length, 8)];
        int n = 0;
        for (int k = 0; k < parts.length && n < out.length; k++) {
            String chord = parts[k].trim();
            if (chord.length() > 0) {
                out[n++] = chord;
            }
        }
        if (n == out.length) {
            return out;
        }
        String[] trimmed = new String[n];
        System.arraycopy(out, 0, trimmed, 0, n);
        return trimmed;
    }

    private static boolean keyIsCtrl(String key) {
        return "LCTRL".equals(key) || "RCTRL".equals(key) || "CONTROL".equals(key);
    }

    private static boolean keyIsAlt(String key) {
        return "LALT".equals(key) || "RALT".equals(key) || "MENU".equals(key);
    }

    private static boolean keyIsShift(String key) {
        return "LSHIFT".equals(key) || "RSHIFT".equals(key);
    }

    /** Canonical chord text: modifiers CTRL, ALT, SHIFT, then the value keys in order. */
    private static String bindChordText(int flags, String[] keys, int count) {
        int mods = flags;
        boolean anyKey = false;
        for (int k = 0; k < count; k++) {
            if (keys[k] == null || keys[k].length() == 0) {
                continue;
            }
            anyKey = true;
            // A modifier pressed as the value key is not repeated as its own prefix.
            if (keyIsCtrl(keys[k])) {
                mods &= ~BIND_CTRL;
            } else if (keyIsAlt(keys[k])) {
                mods &= ~BIND_ALT;
            } else if (keyIsShift(keys[k])) {
                mods &= ~BIND_SHIFT;
            }
        }
        if (!anyKey) {
            return "";
        }
        StringBuilder out = new StringBuilder(20);
        if ((mods & BIND_CTRL) != 0) {
            out.append("CTRL+");
        }
        if ((mods & BIND_ALT) != 0) {
            out.append("ALT+");
        }
        if ((mods & BIND_SHIFT) != 0) {
            out.append("SHIFT+");
        }
        boolean first = true;
        for (int k = 0; k < count; k++) {
            if (keys[k] == null || keys[k].length() == 0) {
                continue;
            }
            if (!first) {
                out.append('+');
            }
            out.append(keys[k]);
            first = false;
        }
        return out.toString();
    }

    /** Canonical form of one chord; "" when it holds no value key. */
    private static String bindChord(String text) {
        if (text == null) {
            return "";
        }
        String[] parts = text.split("\\+", -1);
        int flags = 0;
        String[] keys = new String[MAX_CHORD_KEYS];
        int n = 0;
        for (int k = 0; k < parts.length; k++) {
            String token = parts[k].trim();
            if (token.length() == 0) {
                continue;
            }
            int flag = bindModifierFlag(token);
            if (flag != 0) {
                flags |= flag;
                continue;
            }
            String key = canonicalKeyName(token);
            if (key.length() == 0 || n >= MAX_CHORD_KEYS) {
                continue;
            }
            boolean dup = false;
            for (int j = 0; j < n; j++) {
                if (key.equals(keys[j])) {
                    dup = true;
                    break;
                }
            }
            if (!dup) {
                keys[n++] = key;
            }
        }
        return bindChordText(flags, keys, n);
    }

    /** Canonical whole bind: chords normalized and joined; "" when nothing is bound. */
    private static String bindNormalize(String text) {
        String[] chords = bindChords(text);
        StringBuilder out = new StringBuilder(24);
        for (int k = 0; k < chords.length; k++) {
            String chord = bindChord(chords[k]);
            if (chord.length() == 0) {
                continue;
            }
            if (out.length() > 0) {
                out.append(", ");
            }
            out.append(chord);
        }
        return out.toString();
    }

    /** Lunar display order: CTRL, ALT, SHIFT, key; alternatives joined with ", ". */
    private static String bindDisplay(String text) {
        String canonical = bindNormalize(text);
        if (canonical.length() == 0) {
            return "NONE";
        }
        return canonical.length() > MAX_BIND_LENGTH
                ? canonical.substring(0, MAX_BIND_LENGTH) : canonical;
    }

    /** Stored form: empty for unbound, otherwise the canonical display text. */
    private static String bindStore(String text) {
        return bindNormalize(text);
    }

    /** Sorted value keys of one chord with its modifier bits, the clash tuple. */
    private static String bindChordClashKey(String chord) {
        String[] parts = chord.split("\\+", -1);
        int flags = 0;
        String[] keys = new String[MAX_CHORD_KEYS];
        int n = 0;
        for (int k = 0; k < parts.length; k++) {
            String token = parts[k].trim();
            if (token.length() == 0) {
                continue;
            }
            int flag = bindModifierFlag(token);
            if (flag != 0) {
                flags |= flag;
                continue;
            }
            String key = canonicalKeyName(token);
            if (key.length() > 0 && n < MAX_CHORD_KEYS) {
                keys[n++] = key;
            }
        }
        if (n == 0) {
            return "";
        }
        // Key order does not matter in a chord: K+L is L+K.
        for (int a = 1; a < n; a++) {
            String key = keys[a];
            int b = a - 1;
            while (b >= 0 && keys[b].compareTo(key) > 0) {
                keys[b + 1] = keys[b];
                b--;
            }
            keys[b + 1] = key;
        }
        StringBuilder out = new StringBuilder(16);
        for (int k = 0; k < n; k++) {
            if (k > 0) {
                out.append('+');
            }
            out.append(keys[k]);
        }
        return out.append('|')
                .append((flags & BIND_SHIFT) != 0 ? '1' : '0')
                .append((flags & BIND_ALT) != 0 ? '1' : '0')
                .append((flags & BIND_CTRL) != 0 ? '1' : '0')
                .toString();
    }

    /** Every clash tuple of a bind, alternatives included, or an empty string. */
    private static String bindClashKey(String text) {
        if (bindOptOut(text) || bindHidden(text)) {
            return "";
        }
        String[] chords = bindChords(text);
        String[] tuples = new String[chords.length];
        int n = 0;
        for (int k = 0; k < chords.length; k++) {
            String tuple = bindChordClashKey(chords[k]);
            if (tuple.length() > 0) {
                tuples[n++] = tuple;
            }
        }
        if (n == 0) {
            return "";
        }
        // Sort so a reordered alternative list still compares equal.
        for (int a = 1; a < n; a++) {
            String tuple = tuples[a];
            int b = a - 1;
            while (b >= 0 && tuples[b].compareTo(tuple) > 0) {
                tuples[b + 1] = tuples[b];
                b--;
            }
            tuples[b + 1] = tuple;
        }
        StringBuilder out = new StringBuilder(32);
        for (int k = 0; k < n; k++) {
            if (k > 0) {
                out.append(';');
            }
            out.append(tuples[k]);
        }
        return out.toString();
    }

    /** True when any chord of {@code a} equals any chord of {@code b}. */
    private static boolean bindClashes(String a, String b) {
        String ta = bindClashKey(a);
        String tb = bindClashKey(b);
        if (ta.length() == 0 || tb.length() == 0) {
            return false;
        }
        String[] ca = ta.split(";");
        String[] cb = tb.split(";");
        for (int i = 0; i < ca.length; i++) {
            for (int j = 0; j < cb.length; j++) {
                if (ca[i].equals(cb[j])) {
                    return true;
                }
            }
        }
        return false;
    }

    /** Unmodified single keys of a bind, for the vanilla KeyBinding clash pass. */
    private static String[] bindVanillaKeys(String text) {
        String[] chords = bindChords(text);
        String[] out = new String[chords.length];
        int n = 0;
        for (int k = 0; k < chords.length; k++) {
            String[] parts = chords[k].split("\\+", -1);
            int mods = 0;
            String key = "";
            int keys = 0;
            for (int p = 0; p < parts.length; p++) {
                String token = parts[p].trim();
                if (token.length() == 0) {
                    continue;
                }
                int flag = bindModifierFlag(token);
                if (flag != 0) {
                    mods |= flag;
                } else {
                    key = canonicalKeyName(token);
                    keys++;
                }
            }
            if (mods == 0 && keys == 1 && key.length() > 0) {
                out[n++] = key;
            }
        }
        String[] trimmed = new String[n];
        System.arraycopy(out, 0, trimmed, 0, n);
        return trimmed;
    }

    private static String appendName(String existing, String name) {
        String clean = name == null ? "" : name.trim();
        if (clean.length() == 0) {
            return existing == null ? "" : existing;
        }
        String base = existing == null ? "" : existing;
        if (base.length() == 0) {
            return clean;
        }
        if (containsIgnoreCase(base, clean)) {
            return base;
        }
        String joined = base + ", " + clean;
        return joined.length() <= 48 ? joined : joined.substring(0, 48);
    }

    /** Recomputed on every table sync and after a bind: whole-table clash pass. */
    private void computeModClashes() {
        for (int i = 0; i < OjbsHelper.MAX_MODS; i++) {
            modClash[i] = false;
            modClashWith[i] = "";
        }
        probeVanillaBinds();
        for (int i = 0; i < modCount; i++) {
            // Lunar skips disabled features, hidden options and ignoreClashing options.
            if (!modEnabled[i]) {
                continue;
            }
            String bind = modKeybinds[i];
            if (bindClashKey(bind).length() == 0) {
                continue;
            }
            for (int j = 0; j < i; j++) {
                if (!modEnabled[j] || !bindClashes(bind, modKeybinds[j])) {
                    continue;
                }
                modClash[i] = true;
                modClash[j] = true;
                modClashWith[i] = appendName(modClashWith[i], modNames[j]);
                modClashWith[j] = appendName(modClashWith[j], modNames[i]);
            }
            // Vanilla has no modifier model: only an unmodified single-key chord collides.
            String[] vanillaKeys = bindVanillaKeys(bind);
            for (int k = 0; k < vanillaKeys.length; k++) {
                for (int v = 0; v < vanillaBindCount; v++) {
                    if (vanillaKeys[k].equals(vanillaKeyName(v))) {
                        modClash[i] = true;
                        modClashWith[i] = appendName(modClashWith[i],
                                shortVanillaName(vanillaKeyNames[v]));
                        break;
                    }
                }
            }
        }
    }

    /**
     * Clash pass for the option rows of the active page. Runs on every tab (mod detail,
     * HUD, settings, waypoints, staff), comparing option binds with each other, with the
     * mod keybinds and with the vanilla KeyBinding table. Assignment is never blocked;
     * the chip turns red and the tooltip names the other owner.
     */
    private void computeOptionClashes() {
        for (int i = 0; i < OjbsHelper.MAX_OPTION_SPECS; i++) {
            optClash[i] = false;
            optClashWith[i] = "";
        }
        int bindRows = 0;
        for (int i = 0; i < optCount; i++) {
            if (!optInert[i] && isBindOption(i)) {
                bindRows++;
            }
        }
        if (bindRows == 0) {
            return;
        }
        probeVanillaBinds();
        for (int i = 0; i < optCount; i++) {
            if (optInert[i] || !isBindOption(i)) {
                continue;
            }
            String bind = optionBindText(i);
            if (bindClashKey(bind).length() == 0) {
                continue;
            }
            for (int m = 0; m < modCount; m++) {
                if (!modEnabled[m] || !bindClashes(bind, modKeybinds[m])) {
                    continue;
                }
                optClash[i] = true;
                optClashWith[i] = appendName(optClashWith[i], modNames[m]);
            }
            for (int k = 0; k < i; k++) {
                if (optInert[k] || !isBindOption(k)
                        || !bindClashes(bind, optionBindText(k))) {
                    continue;
                }
                optClash[i] = true;
                optClash[k] = true;
                optClashWith[i] = appendName(optClashWith[i], optLabel[k]);
                optClashWith[k] = appendName(optClashWith[k], optLabel[i]);
            }
            String[] vanillaKeys = bindVanillaKeys(bind);
            for (int v = 0; v < vanillaBindCount; v++) {
                for (int k = 0; k < vanillaKeys.length; k++) {
                    if (vanillaKeys[k].equals(vanillaKeyName(v))) {
                        optClash[i] = true;
                        optClashWith[i] = appendName(optClashWith[i],
                                shortVanillaName(vanillaKeyNames[v]));
                        break;
                    }
                }
            }
        }
    }

    /** True for the rows that carry a key chord: keybind and auto-text hotkey. */
    private boolean isBindOption(int i) {
        return optType[i] == TYPE_KEYBIND || optType[i] == TYPE_AUTOTEXT;
    }

    /** The chord half of a bind option (auto-text keeps its command after a ';'). */
    private String optionBindText(int i) {
        if (optType[i] == TYPE_AUTOTEXT) {
            return autoTextKey(i);
        }
        return optValue[i] == null ? "" : optValue[i];
    }

    /** Reset slot of a keybind row: 8x8 at the cell's right edge (Lunar x+w-9). */
    private int optResetX(int index) {
        if (index < 0 || index >= optCount || optRowY[index] < 0) {
            return -1;
        }
        return optCellX[index] + optCellW[index] - 9;
    }

    /** Restores every option on the page through the ring; called by the reset hold. */
    private void resetPageToDefaults() {
        int changed = 0;
        for (int i = 0; i < optCount && changed < OjbsHelper.MAX_MOD_EDITS / 2; i++) {
            if (optInert[i]) {
                continue;
            }
            if (optValue[i] == null || !optValue[i].equals(optDefault[i])) {
                resetOption(i);
                changed++;
            }
        }
        toast(changed == 0 ? "Already at defaults" : "Page defaults restored");
    }

    /**
     * Per-tick hold tracking: the 200 ms commit of a lone modifier key during capture and
     * the 200 ms hold-to-restore-all on a keybind reset glyph.
     */
    private void updateHoldState() {
        long now = System.currentTimeMillis();
        if (capturingKey) {
            if (capturePendingKey >= 0) {
                if (!Keyboard.isKeyDown(capturePendingKey)) {
                    capturePendingKey = -1;
                } else if (now - capturePendingSince >= HOLD_THRESHOLD_MS) {
                    // Held past Lunar's threshold: the modifier is the bind, not a prefix.
                    assignCaptured(captureChordTextOf(capturePendingKey));
                    return;
                }
            }
            // A chord commits when its last key comes up; keys held together stay a chord.
            if (captureKeyCount > 0 && !captureAnyKeyDown()) {
                commitCaptureChord();
                return;
            }
        }
        if (resetHoldOption >= 0) {
            boolean down = Mouse.isButtonDown(0);
            boolean onGlyph = optRowY[resetHoldOption] >= 0
                    && inRect(lastMouseX, lastMouseY, optResetX(resetHoldOption),
                            optRowY[resetHoldOption] + 6, KEYBIND_RESET_SIZE, KEYBIND_RESET_SIZE);
            if (!down || !onGlyph) {
                resetHoldOption = -1;
                resetHoldFired = false;
            } else if (!resetHoldFired && now - resetHoldStart >= HOLD_THRESHOLD_MS) {
                resetHoldFired = true;
                resetPageToDefaults();
            }
        }
    }

    /** Resolves the pushed source for the active page; cached per mod-table revision. */
    private void resolveSettingsPageSource() {
        if (parsedTableRevision == settingsResolvedRevision && settingsChip == settingsResolvedPage) {
            return;
        }
        settingsResolvedRevision = parsedTableRevision;
        settingsResolvedPage = settingsChip;
        settingsSourceModId = "";
        settingsPagePushed = false;
        if (settingsChip == SETTINGS_CHAT) {
            // The chat page is this screen's own table over the helper's chat API.
            settingsSourceModId = "chat";
            return;
        }
        if (settingsChip < 0 || settingsChip >= SETTINGS_PAGE_IDS.length) {
            return;
        }
        String wanted = SETTINGS_PAGE_IDS[settingsChip];
        int found = -1;
        for (int pass = 0; pass < 4 && found < 0; pass++) {
            for (int i = 0; i < modCount; i++) {
                String id = modIds[i] == null ? "" : modIds[i].toLowerCase(java.util.Locale.ROOT);
                String name = modNames[i] == null ? "" : modNames[i].toLowerCase(java.util.Locale.ROOT);
                boolean hit;
                switch (pass) {
                    case 0:
                        hit = id.equals(wanted);
                        break;
                    case 1:
                        hit = id.equals("settings-" + wanted) || id.equals("settings/" + wanted)
                                || id.equals("settings_" + wanted);
                        break;
                    case 2:
                        hit = id.endsWith("/" + wanted) || id.endsWith("-" + wanted)
                                || id.endsWith("_" + wanted);
                        break;
                    default:
                        hit = name.equals(wanted);
                        break;
                }
                if (hit) {
                    found = i;
                    break;
                }
            }
        }
        if (found >= 0 && modOptionCounts[found] > 0) {
            settingsSourceModId = modIds[found];
            settingsPagePushed = true;
        }
    }

    private static String[] inertPageSpecs(int page) {
        switch (page) {
            case 1:
                return INERT_PERFORMANCE;
            case 2:
                return INERT_CONTROLS;
            default:
                return INERT_GENERAL;
        }
    }

    private void selectSettingsPage(int page) {
        if (page < 0 || page >= SETTINGS_CATS.length || page == settingsChip) {
            return;
        }
        settingsChip = page;
        capturingKey = false;
        captureOption = -1;
        capturePendingKey = -1;
        dropdownOption = -1;
        pickerOption = -1;
        pickerDrag = 0;
        pickerHexEditing = false;
        textOption = -1;
        optionSearchFocused = false;
        optScroll = 0;
        loadedOptionRevision = -1;
        layoutSettingsTab();
    }

    /** The option rows for the settings page, from the pushed table or the inert list. */
    private void syncSettingsOptions() {
        resolveSettingsPageSource();
        String cacheId = "settings:" + settingsChip + ":" + settingsSourceModId
                + ":" + (settingsPagePushed ? 1 : 0);
        if (settingsChip == SETTINGS_CHAT) {
            cacheId += ":chat" + chatPage;
        }
        int revision = OjbsHelper.getOptionRevision();
        if (revision == loadedOptionRevision && cacheId.equals(loadedOptionModId)) {
            return;
        }
        loadedOptionRevision = revision;
        loadedOptionModId = cacheId;
        if (settingsChip == SETTINGS_CHAT) {
            buildChatOptions();
        } else {
            String[] specs = settingsPagePushed
                    ? OjbsHelper.getOptionSpec(settingsSourceModId)
                    : inertPageSpecs(settingsChip);
            optCount = Math.min(specs.length, OjbsHelper.MAX_OPTION_SPECS);
            for (int i = 0; i < optCount; i++) {
                parseOptionSpec(i, specs[i]);
                optInert[i] = !settingsPagePushed;
                optHeader[i] = false;
            }
        }
        for (int i = optCount; i < OjbsHelper.MAX_OPTION_SPECS; i++) {
            optInert[i] = false;
            optHeader[i] = false;
            optClash[i] = false;
            optClashWith[i] = "";
        }
        buildOptionTree();
        optCursor = 0;
        optScroll = 0;
        optionQuery = "";
        optionSearchFocused = false;
        optFilterDirty = true;
        pickerOption = -1;
        pickerDrag = 0;
        computeOptionClashes();
    }

    // ---- CHAT page: option table over the helper's chat API ------------------------------

    private static final String[] CHAT_PROFANITY_LEVELS = {"OFF", "NORMAL", "HIGH", "CUSTOM"};
    private static final String[] CHAT_POPUP_POSITIONS = {
        "topCenter", "topLeft", "topRight", "bottomLeft", "bottomRight"
    };

    /** Fills the option arrays from {@link #CHAT_PAGE_ROWS} with live helper values. */
    private void buildChatOptions() {
        optCount = 0;
        if (chatPage != CHAT_PAGE_OPTIONS) {
            return;
        }
        for (int i = 0; i < CHAT_PAGE_ROWS.length && i < OjbsHelper.MAX_OPTION_SPECS; i++) {
            String[] f = CHAT_PAGE_ROWS[i].split("\\|", -1);
            optCount = i + 1;
            optClash[i] = false;
            optClashWith[i] = "";
            if (f.length > 0 && f[0].startsWith("#")) {
                optHeader[i] = true;
                optKey[i] = "#section";
                optLabel[i] = field(f, 1, "");
                optType[i] = TYPE_TEXT;
                optValue[i] = "";
                optDefault[i] = "";
                optMin[i] = "0";
                optMax[i] = "0";
                optInert[i] = true;
                continue;
            }
            boolean inert = f[0].startsWith("!");
            String key = inert ? f[0].substring(1) : f[0];
            optHeader[i] = false;
            optKey[i] = key;
            optType[i] = chatWidgetType(field(f, 1, "boolean"));
            optMin[i] = field(f, 2, "0");
            optMax[i] = field(f, 3, "1");
            optLabel[i] = field(f, 4, key);
            String choices = field(f, 5, "");
            String def = field(f, 6, "");
            if (optType[i] == TYPE_ENUM) {
                // The enum choices live in the default field, exactly as in a pushed spec.
                optDefault[i] = choices;
            } else {
                optDefault[i] = def;
            }
            if (inert) {
                optValue[i] = optType[i] == TYPE_ENUM
                        ? (def.length() > 0 ? def : chatFirstChoice(choices)) : def;
            } else {
                optValue[i] = chatOptionValue(key);
            }
            optInert[i] = inert;
        }
    }

    private static int chatWidgetType(String type) {
        if ("int".equals(type) || "integer".equals(type) || "long".equals(type)
                || "short".equals(type) || "byte".equals(type)) {
            return TYPE_INT;
        }
        if ("float".equals(type) || "double".equals(type) || "number".equals(type)) {
            return TYPE_FLOAT;
        }
        if ("enum".equals(type) || "choice".equals(type) || "select".equals(type)) {
            return TYPE_ENUM;
        }
        if ("color".equals(type) || "colour".equals(type)) {
            return TYPE_COLOR;
        }
        if ("text".equals(type) || "string".equals(type)) {
            return TYPE_TEXT;
        }
        if ("keybind".equals(type)) {
            return TYPE_KEYBIND;
        }
        if ("action".equals(type) || "button".equals(type)) {
            return TYPE_ACTION;
        }
        if ("tristate".equals(type) || "tri-state".equals(type)) {
            return TYPE_TRI_STATE;
        }
        if ("multinumber".equals(type) || "multi-number".equals(type)) {
            return TYPE_MULTI_NUMBER;
        }
        if ("dropdown".equals(type) || "deviceselect".equals(type)
                || "nameddropdown".equals(type) || "navigation".equals(type)) {
            return TYPE_DROPDOWN;
        }
        if ("multiselect".equals(type) || "multi-select".equals(type)
                || "itemselect".equals(type) || "item-select".equals(type)) {
            return TYPE_MULTI_SELECT;
        }
        if ("list".equals(type)) {
            return TYPE_LIST;
        }
        if ("scrolllist".equals(type) || "scroll-list".equals(type)) {
            return TYPE_SCROLL_LIST;
        }
        if ("autotext".equals(type) || "autotext-hotkey".equals(type)) {
            return TYPE_AUTOTEXT;
        }
        if ("sound".equals(type)) {
            return TYPE_SOUND;
        }
        if ("set".equals(type)) {
            return TYPE_SET;
        }
        if ("map".equals(type)) {
            return TYPE_MAP;
        }
        return TYPE_BOOLEAN;
    }

    private static String chatFirstChoice(String choices) {
        if (choices == null || choices.length() == 0) {
            return "";
        }
        int comma = choices.indexOf(',');
        return (comma < 0 ? choices : choices.substring(0, comma)).trim();
    }

    private static int chatChoiceIndex(String[] choices, String value) {
        if (choices == null || value == null) {
            return -1;
        }
        for (int i = 0; i < choices.length; i++) {
            if (choices[i].equalsIgnoreCase(value.trim())) {
                return i;
            }
        }
        return -1;
    }

    private static String bool(boolean value) {
        return value ? "true" : "false";
    }

    /** Live value of one chat option, read straight from the helper. */
    private static String chatOptionValue(String key) {
        switch (key) {
            case "overlay": return bool(OjbsHelper.isChatOverlayEnabled());
            case "persist": return bool(OjbsHelper.isChatPersistOptions());
            case "unlimitedChat": return bool(OjbsHelper.isChatUnlimited());
            case "modernChatLengthHypixel": return bool(OjbsHelper.isChatModernLengthHypixel());
            case "longChatSingleplayer": return bool(OjbsHelper.isChatLongSingleplayer());
            case "stackMessages": return bool(OjbsHelper.isChatStackMessages());
            case "stackMessagesTimeBased": return bool(OjbsHelper.isChatStackTimeBased());
            case "stackWindow": return String.valueOf(OjbsHelper.getChatStackWindowSeconds());
            case "chatStackIgnoreBlank": return bool(OjbsHelper.isChatStackIgnoreBlank());
            case "chatStackIgnoreBreak": return bool(OjbsHelper.isChatStackIgnoreBreak());
            case "chatHeight": return bool(OjbsHelper.isChatLift());
            case "chatShadow": return bool(OjbsHelper.isChatShadow());
            case "disableChat": return bool(OjbsHelper.isChatDisabled());
            case "noCloseMyChat": return bool(OjbsHelper.isChatNoClose());
            case "chatPingSound": return bool(OjbsHelper.isChatPingSound());
            case "chatPingExactMatch": return bool(OjbsHelper.isChatPingExact());
            case "chatHeads": return bool(OjbsHelper.isChatHeads());
            case "chatHeadsFetchUnknown": return bool(OjbsHelper.isChatHeadsFetchUnknown());
            case "smoothChat": return bool(OjbsHelper.isChatSmooth());
            case "smoothChatSpeed": return String.valueOf(OjbsHelper.getChatSmoothSpeed());
            case "previewLine": return "Send";
            case "clearChat": return "Clear";
            case "chatVisibility": return bool(!OjbsHelper.isChatHidden());
            case "chatPeek": return bool(OjbsHelper.isChatPeekHeld());
            case "chatBackgroundOpacity":
                return formatFloat(OjbsHelper.getChatBackgroundOpacity());
            case "inputFieldOpacity": return String.valueOf(OjbsHelper.getChatInputOpacity());
            case "chatOpacity": return formatFloat(OjbsHelper.getChatOpacity());
            case "chatScale": return formatFloat(OjbsHelper.getChatScale());
            case "chatWidth": return formatFloat(OjbsHelper.getChatWidth());
            case "chatHeightFocused": return formatFloat(OjbsHelper.getChatHeightFocused());
            case "chatHeightUnfocused": return formatFloat(OjbsHelper.getChatHeightUnfocused());
            case "chatMaxLines": return String.valueOf(OjbsHelper.getChatMaxLines());
            case "chatNameColor": return formatColorHex(OjbsHelper.getChatNameColor());
            case "chatNameBold": return bool(OjbsHelper.isChatNameBold());
            case "chatNameItalic": return bool(OjbsHelper.isChatNameItalic());
            case "chatNameUnderline": return bool(OjbsHelper.isChatNameUnderline());
            case "chatNameStrikethrough": return bool(OjbsHelper.isChatNameStrikethrough());
            case "chatNameObfuscated": return bool(OjbsHelper.isChatNameObfuscated());
            case "chatTimestamps": return bool(OjbsHelper.isChatTimestamps());
            case "timestampColor": return formatColorHex(OjbsHelper.getChatTimestampColor());
            case "showBrackets": return bool(OjbsHelper.isChatTimestampBrackets());
            case "bracketsColor": return formatColorHex(OjbsHelper.getChatBracketsColor());
            case "twelveHourClock": return bool(OjbsHelper.isChatTimestamp12h());
            case "showAmPm": return bool(OjbsHelper.isChatTimestampAmPm());
            case "showSeconds": return bool(OjbsHelper.isChatTimestampSeconds());
            case "timestampItalics": return bool(OjbsHelper.isChatTimestampItalic());
            case "timestampBold": return bool(OjbsHelper.isChatTimestampBold());
            case "profanity":
                return CHAT_PROFANITY_LEVELS[clampInt(OjbsHelper.getChatProfanityLevel(),
                        0, CHAT_PROFANITY_LEVELS.length - 1)];
            case "stopProfane": return bool(OjbsHelper.isChatStopProfane());
            case "filterAdd": return "";
            case "filterClear": return "Clear";
            case "copyChat": return bool(OjbsHelper.isChatCopy());
            case "copyChatRightClick": return bool(OjbsHelper.isChatCopyRightClick());
            case "hoverImagePreview": return bool(OjbsHelper.isChatHoverImagePreview());
            case "tabsActive": return bool(OjbsHelper.isChatTabsActive());
            case "showTabOutsideChat": return bool(OjbsHelper.isChatShowTabOutsideChat());
            case "tabsRemember": return bool(OjbsHelper.isChatTabsRemember());
            case "tabCloseOnSwitch": return bool(OjbsHelper.isChatTabCloseOnSwitch());
            case "tabLockRecipient": return bool(OjbsHelper.isChatTabLockRecipient());
            case "manageTabs": return "Manage";
            case "popupsPosition":
                return CHAT_POPUP_POSITIONS[clampInt(OjbsHelper.getChatPopupsPosition(),
                        0, CHAT_POPUP_POSITIONS.length - 1)];
            case "popupsMaxShown": return String.valueOf(OjbsHelper.getChatPopupsMaxShown());
            case "popupsOverrideDuration": return bool(OjbsHelper.isChatPopupsOverrideDuration());
            case "popupsDuration": return String.valueOf(OjbsHelper.getChatPopupsDurationSeconds());
            case "chatEmoji": return bool(OjbsHelper.isChatEmoji());
            case "chatEmojiUnicodeOnly": return bool(OjbsHelper.isChatEmojiUnicodeOnly());
            case "chatEmojiConvertShortcodes":
                return bool(OjbsHelper.isChatEmojiConvertShortcodes());
            case "channel0": case "channel1": case "channel2": case "channel3": case "channel4":
            case "channel5": case "channel6": case "channel7": case "channel8": case "channel9":
                return bool(OjbsHelper.getChatChannelFilter(key.charAt(7) - '0'));
            default:
                return "";
        }
    }

    /**
     * Writes one chat option through its helper setter, then re-reads the value so the row
     * always shows what the helper actually stores (clamped ranges included).
     */
    private void applyChatOption(int index, String key, String value) {
        boolean b = "true".equals(value);
        int iv = (int) Math.round(parseDouble(value, 0.0));
        float fv = (float) parseDouble(value, 0.0);
        int argb = parseColor(value, 0xFFFFFFFF);
        switch (key) {
            case "overlay": OjbsHelper.setChatOverlayEnabled(b); break;
            case "persist": OjbsHelper.setChatPersistOptions(b); break;
            case "unlimitedChat": OjbsHelper.setChatUnlimited(b); break;
            case "modernChatLengthHypixel": OjbsHelper.setChatModernLengthHypixel(b); break;
            case "longChatSingleplayer": OjbsHelper.setChatLongSingleplayer(b); break;
            case "stackMessages": OjbsHelper.setChatStackMessages(b); break;
            case "stackMessagesTimeBased": OjbsHelper.setChatStackTimeBased(b); break;
            case "stackWindow": OjbsHelper.setChatStackWindowSeconds(iv); break;
            case "chatStackIgnoreBlank": OjbsHelper.setChatStackIgnoreBlank(b); break;
            case "chatStackIgnoreBreak": OjbsHelper.setChatStackIgnoreBreak(b); break;
            case "chatHeight": OjbsHelper.setChatLift(b); break;
            case "chatShadow": OjbsHelper.setChatShadow(b); break;
            case "disableChat": OjbsHelper.setChatDisabled(b); break;
            case "noCloseMyChat": OjbsHelper.setChatNoClose(b); break;
            case "chatPingSound": OjbsHelper.setChatPingSound(b); break;
            case "chatPingExactMatch": OjbsHelper.setChatPingExact(b); break;
            case "chatHeads": OjbsHelper.setChatHeads(b); break;
            case "chatHeadsFetchUnknown": OjbsHelper.setChatHeadsFetchUnknown(b); break;
            case "smoothChat": OjbsHelper.setChatSmooth(b); break;
            case "smoothChatSpeed": OjbsHelper.setChatSmoothSpeed(iv); break;
            case "previewLine":
                OjbsHelper.addChatMessage("\u00a7b[Preview] \u00a7fChat line from the settings page");
                toast("Preview line sent");
                break;
            case "clearChat":
                OjbsHelper.clearChatMessages(true);
                toast("Chat cleared");
                break;
            case "chatVisibility":
                // The row shows the visible state; the helper stores the hidden one.
                if (b == OjbsHelper.isChatHidden()) {
                    OjbsHelper.toggleChatVisibility();
                }
                break;
            case "chatPeek": OjbsHelper.setChatPeekHeld(b); break;
            case "chatBackgroundOpacity": OjbsHelper.setChatBackgroundOpacity(fv); break;
            case "inputFieldOpacity": OjbsHelper.setChatInputOpacity(iv); break;
            case "chatOpacity": OjbsHelper.setChatOpacity(fv); break;
            case "chatScale": OjbsHelper.setChatScale(fv); break;
            case "chatWidth": OjbsHelper.setChatWidth(fv); break;
            case "chatHeightFocused": OjbsHelper.setChatHeightFocused(fv); break;
            case "chatHeightUnfocused": OjbsHelper.setChatHeightUnfocused(fv); break;
            case "chatMaxLines": OjbsHelper.setChatMaxLines(iv); break;
            case "chatNameColor": OjbsHelper.setChatNameColor(argb); break;
            case "chatNameBold": OjbsHelper.setChatNameBold(b); break;
            case "chatNameItalic": OjbsHelper.setChatNameItalic(b); break;
            case "chatNameUnderline": OjbsHelper.setChatNameUnderline(b); break;
            case "chatNameStrikethrough": OjbsHelper.setChatNameStrikethrough(b); break;
            case "chatNameObfuscated": OjbsHelper.setChatNameObfuscated(b); break;
            case "chatTimestamps": OjbsHelper.setChatTimestamps(b); break;
            case "timestampColor": OjbsHelper.setChatTimestampColor(argb); break;
            case "showBrackets": OjbsHelper.setChatTimestampBrackets(b); break;
            case "bracketsColor": OjbsHelper.setChatBracketsColor(argb); break;
            case "twelveHourClock": OjbsHelper.setChatTimestamp12h(b); break;
            case "showAmPm": OjbsHelper.setChatTimestampAmPm(b); break;
            case "showSeconds": OjbsHelper.setChatTimestampSeconds(b); break;
            case "timestampItalics": OjbsHelper.setChatTimestampItalic(b); break;
            case "timestampBold": OjbsHelper.setChatTimestampBold(b); break;
            case "profanity": {
                int level = chatChoiceIndex(CHAT_PROFANITY_LEVELS, value);
                if (level >= 0) {
                    OjbsHelper.setChatProfanityLevel(level);
                }
                break;
            }
            case "stopProfane": OjbsHelper.setChatStopProfane(b); break;
            case "filterAdd":
                if (value != null && value.length() > 0) {
                    toast(OjbsHelper.addChatFilterWord(value)
                            ? "Filter word added" : "Filter list full or word invalid");
                }
                break;
            case "filterClear":
                OjbsHelper.clearChatFilterWords();
                toast("Custom filter cleared");
                break;
            case "channel0": case "channel1": case "channel2": case "channel3": case "channel4":
            case "channel5": case "channel6": case "channel7": case "channel8": case "channel9":
                OjbsHelper.setChatChannelFilter(key.charAt(7) - '0', b);
                break;
            case "copyChat": OjbsHelper.setChatCopy(b); break;
            case "copyChatRightClick": OjbsHelper.setChatCopyRightClick(b); break;
            case "hoverImagePreview": OjbsHelper.setChatHoverImagePreview(b); break;
            case "tabsActive": OjbsHelper.setChatTabsActive(b); break;
            case "showTabOutsideChat": OjbsHelper.setChatShowTabOutsideChat(b); break;
            case "tabsRemember": OjbsHelper.setChatTabsRemember(b); break;
            case "tabCloseOnSwitch": OjbsHelper.setChatTabCloseOnSwitch(b); break;
            case "tabLockRecipient": OjbsHelper.setChatTabLockRecipient(b); break;
            case "manageTabs":
                chatPage = CHAT_PAGE_TABS;
                loadedOptionModId = "";
                break;
            case "popupsPosition": {
                int position = chatChoiceIndex(CHAT_POPUP_POSITIONS, value);
                if (position >= 0) {
                    OjbsHelper.setChatPopupsPosition(position);
                }
                break;
            }
            case "popupsMaxShown": OjbsHelper.setChatPopupsMaxShown(iv); break;
            case "popupsOverrideDuration": OjbsHelper.setChatPopupsOverrideDuration(b); break;
            case "popupsDuration": OjbsHelper.setChatPopupsDurationSeconds(iv); break;
            case "chatEmoji": OjbsHelper.setChatEmoji(b); break;
            case "chatEmojiUnicodeOnly": OjbsHelper.setChatEmojiUnicodeOnly(b); break;
            case "chatEmojiConvertShortcodes": OjbsHelper.setChatEmojiConvertShortcodes(b); break;
            default:
                return;
        }
        if (index >= 0 && index < optCount && !optHeader[index]) {
            optValue[index] = "filterAdd".equals(key) ? "" : chatOptionValue(key);
        }
    }

    /** Small red warning mark in front of a clashing key chip. */
    private void drawClashBadge(int x, int y) {
        fill(x + 1, y, 1, 1, LUNAR_KEY_CLASH);
        fill(x, y + 1, 3, 1, LUNAR_KEY_CLASH);
        fill(x, y + 2, 3, 1, LUNAR_KEY_CLASH);
    }

    /** Lunar's 14 px clash tooltip: 0x90000000 fill, white text, radius 4. */
    private void drawTooltip(String text, int mouseX, int mouseY) {
        if (text == null || text.length() == 0 || this.q == null) {
            return;
        }
        String shown = fit(text, Math.max(20, panelW - 20));
        int w = this.q.a(shown) + 10;
        int h = 14;
        int x = Math.min(mouseX + 6, panelX + panelW - w - 2);
        int y = Math.min(mouseY + 8, panelY + panelH - h - 2);
        roundRect(x, y, w, h, 4, LUNAR_TOOLTIP_FILL);
        this.q.a(shown, x + 5, y + 4, WHITE);
    }

    // ======================================================================================
    // Waypoints / Staff tabs
    // ======================================================================================

    /** Table index of the mod backing a tab, or -1 when the pushed table has none. */
    private int auxModFor(int tab) {
        String needle = tab == TAB_STAFF ? "staff" : "waypoint";
        for (int i = 0; i < modCount; i++) {
            String id = modIds[i] == null ? "" : modIds[i].toLowerCase(java.util.Locale.ROOT);
            String name = modNames[i] == null ? "" : modNames[i].toLowerCase(java.util.Locale.ROOT);
            if (id.indexOf(needle) >= 0 || name.indexOf(needle) >= 0) {
                return i;
            }
        }
        return -1;
    }

    /**
     * Placeholder page with a real path: the waypoint manager UI lives outside this helper
     * (Rust store + Apollo markers), so the tab shows the state and opens the matching mod's
     * option page when one exists.
     */
    private void drawAuxTab(int tab) {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        String title = tab == TAB_STAFF ? "Staff" : "Waypoints";
        this.q.a(title, x, y, ACCENT_LIGHT);
        fill(x, y + 11, w, 1, PANEL_DIVIDER);
        if (tab == TAB_STAFF) {
            this.q.a(fit("Staff tools are visible while a staff mod is enabled.", w), x, y + 18, TEXT_DIM);
        } else {
            this.q.a(fit("Waypoints are owned by the Rust store; Apollo pushes the 3D markers.", w),
                    x, y + 18, TEXT_DIM);
            this.q.a(fit("The in-game waypoint manager UI is not wired in this build.", w),
                    x, y + 30, TEXT_DIM);
        }
        int mod = auxModFor(tab);
        if (mod < 0) {
            this.q.a(fit("No matching mod in the pushed table.", w), x, y + 46, TEXT_DISABLED);
            return;
        }
        String state = modEnabled[mod] ? "enabled" : "disabled";
        this.q.a(fit("Mod: " + modNames[mod] + " (" + state + ")", w), x, y + 46, TEXT);
        int btnW = Math.min(120, w);
        int btnY = y + 60;
        boolean hover = inRect(lastMouseX, lastMouseY, x, btnY, btnW, 14);
        roundRect(x, btnY, btnW, 14, RADIUS_CHIP, hover ? TAB_BG_SELECTED : TAB_BG);
        roundedOutline(x, btnY, btnW, 14, RADIUS_CHIP, 0x40FFFFFF);
        String label = fit("Open " + modNames[mod] + " options", btnW - 6);
        this.q.a(label, x + (btnW - this.q.a(label)) / 2, btnY + 3, hover ? WHITE : TEXT_DIM);
    }

    // ======================================================================================
    // Staff tab (research/102)
    // ======================================================================================
    //
    // Three sections, all bounded and all readable when nothing is pushed:
    //   1. staff mod cards  - XRAY / BHOP / NAMETAGS with unlocked/enabled/armed chips;
    //                         the pill writes staff|<mod>|true|false to the edit ring.
    //   2. rank / badge     - rank colour and equipped badge from getStaffDisplay() or,
    //                         when that getter is absent, a "rank=... badge=..." line in
    //                         the pushed appearance panel.
    //   3. display settings - nametag/tab logo, plus and badge toggles
    //                         (staff|display-<key>|true|false), then the badge grid from
    //                         getBadgeCatalogue() with badge|equip|<id> / badge|clear|true.
    //
    // The helper bridge is not in this file; the exact getters are named on the field
    // block above. Without them the tab is driven by the mod table (a staff mod row's
    // enabled flag stands in for unlocked+armed) and the rank/badge/display sections draw
    // their inert state instead of failing.

    /** Optional helper getters are probed by reflection so the file compiles either way. */
    private void probeStaffGetters() {
        int revision = OjbsHelper.getModTableRevision();
        boolean stale = tick - staffGettersTick >= STAFF_PROBE_TICKS;
        if (staffGettersProbed && revision == staffGettersRevision && !stale) {
            return;
        }
        staffGettersProbed = true;
        staffGettersRevision = revision;
        staffGettersTick = tick;
        for (int i = 0; i < STAFF_GETTERS; i++) {
            try {
                staffGetters[i] = OjbsHelper.class.getMethod(STAFF_GETTER_NAMES[i]);
            } catch (Throwable ignored) {
                staffGetters[i] = null;
            }
        }
    }

    /** One optional getter's rows, or null when the bridge does not expose it (yet). */
    private String[] staffHelperRows(int slot) {
        if (slot < 0 || slot >= STAFF_GETTERS) {
            return null;
        }
        probeStaffGetters();
        java.lang.reflect.Method method = staffGetters[slot];
        if (method == null) {
            return null;
        }
        try {
            Object out = method.invoke(null);
            return out instanceof String[] ? (String[]) out : null;
        } catch (Throwable ignored) {
            return null;
        }
    }

    private static boolean staffBool(String value) {
        return "true".equalsIgnoreCase(value) || "1".equals(value)
                || "on".equalsIgnoreCase(value) || "yes".equalsIgnoreCase(value);
    }

    /** Mod key or Apollo ordinal to the 0..2 staff slot, -1 when unknown. */
    private static int staffKeyKind(String key) {
        if (key == null) {
            return -1;
        }
        String k = key.trim().toLowerCase(java.util.Locale.ROOT);
        if (k.startsWith("staff")) {
            k = k.substring(5);
        }
        if (k.startsWith("_") || k.startsWith("-")) {
            k = k.substring(1);
        }
        if ("xray".equals(k) || "x_ray".equals(k) || "1".equals(k)) {
            return 0;
        }
        if ("bhop".equals(k) || "b_hop".equals(k) || "2".equals(k)) {
            return 1;
        }
        if ("nametags".equals(k) || "nametag".equals(k) || "3".equals(k)) {
            return 2;
        }
        return -1;
    }

    /** Table index of a staff mod, or -1. Exact ids are only trusted while the tab exists. */
    private int staffModKind(int index) {
        return staffModKind(index, staffTabVisible);
    }

    /**
     * Strict pass ({@code trustExact} false) only accepts rows labelled Staff; the second
     * pass may also take exact ids ({@code xray}, {@code bhop}, {@code nametags}) once the
     * staff tab exists, so a plain HUD "nametag" row is never pulled in by mistake.
     */
    private int staffModKind(int index, boolean trustExact) {
        if (index < 0 || index >= modCount) {
            return -1;
        }
        String id = modIds[index] == null ? "" : modIds[index].toLowerCase(java.util.Locale.ROOT);
        String name = modNames[index] == null ? "" : modNames[index].toLowerCase(java.util.Locale.ROOT);
        boolean labelledStaff = id.indexOf("staff") >= 0 || name.indexOf("staff") >= 0;
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            String key = STAFF_MOD_KEYS[k];
            if (id.indexOf("staff" + key) >= 0 || id.indexOf("staff_" + key) >= 0
                    || name.indexOf(key) >= 0 && labelledStaff) {
                return k;
            }
        }
        if (labelledStaff) {
            if (name.indexOf("xray") >= 0 || name.indexOf("x-ray") >= 0) {
                return 0;
            }
            if (name.indexOf("bhop") >= 0 || name.indexOf("b-hop") >= 0) {
                return 1;
            }
            if (name.indexOf("nametag") >= 0) {
                return 2;
            }
        }
        if (trustExact) {
            if ("xray".equals(id)) {
                return 0;
            }
            if ("bhop".equals(id)) {
                return 1;
            }
            if ("nametags".equals(id) || "staffnametags".equals(id)) {
                return 2;
            }
        }
        return -1;
    }

    /** Normalises the optional pushes into the staff page's model. Never throws. */
    private void refreshStaffModel() {
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            staffModIndex[k] = -1;
            staffUnlocked[k] = false;
            staffEnabled[k] = false;
            staffArmed[k] = false;
            staffStatePushed[k] = false;
        }
        for (int pass = 0; pass < 2; pass++) {
            boolean trustExact = pass == 1 && staffTabVisible;
            if (pass == 1 && !trustExact) {
                break;
            }
            for (int i = 0; i < modCount; i++) {
                int kind = staffModKind(i, trustExact);
                if (kind >= 0 && staffModIndex[kind] < 0) {
                    staffModIndex[kind] = i;
                }
            }
        }
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            int index = staffModIndex[k];
            boolean on = index >= 0 && modEnabled[index];
            staffUnlocked[k] = on;
            staffEnabled[k] = on;
            staffArmed[k] = on;
        }
        String[] state = staffHelperRows(STAFF_GETTER_STATE);
        if (state != null) {
            for (int r = 0; r < state.length && r < 64; r++) {
                String[] f = staffFields(state[r]);
                int kind = staffKeyKind(field(f, 0, ""));
                if (kind < 0) {
                    continue;
                }
                staffStatePushed[kind] = true;
                staffUnlocked[kind] = staffBool(field(f, 1, "false"));
                staffEnabled[kind] = staffBool(field(f, 2, "false"));
                staffArmed[kind] = staffBool(field(f, 3, "false"));
            }
        }
        staffRankId = "";
        staffRankName = "";
        staffRankColor = TEXT_DIM;
        staffBadgeId = -1;
        staffBadgeName = "";
        staffBadgeCount = 0;
        for (int k = 0; k < STAFF_DISPLAY_COUNT; k++) {
            staffDisplayOn[k] = true;
            staffDisplayPushed[k] = false;
        }
        String[] display = staffHelperRows(STAFF_GETTER_DISPLAY);
        if (display != null) {
            parseStaffDisplay(display);
        }
        String[] badges = staffHelperRows(STAFF_GETTER_BADGES);
        if (badges != null) {
            parseStaffBadges(badges);
        }
        if (display == null && badges == null) {
            parseStaffPanelFallback();
        }
        // Keep the grid's equipped highlight in step with the equipped id from either push.
        if (staffBadgeCount > 0 && staffBadgeId > 0) {
            for (int k = 0; k < staffBadgeCount; k++) {
                staffBadgeEquipped[k] = parseInt(staffBadgeIds[k], -1) == staffBadgeId;
            }
        }
        // A click already wrote to the ring; keep its optimistic value for a moment so the
        // unpushed table does not snap the toggle back on the next frame.
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            if (staffOverrideUntil[k] > tick) {
                staffEnabled[k] = staffOverrideOn[k];
                staffArmed[k] = staffEnabled[k] && staffUnlocked[k];
            }
        }
    }

    private static String[] staffFields(String row) {
        return row == null ? new String[0] : row.split("\\|", -1);
    }

    private void parseStaffDisplay(String[] rows) {
        for (int r = 0; r < rows.length && r < 128; r++) {
            String[] f = staffFields(rows[r]);
            String tag = field(f, 0, "").toLowerCase(java.util.Locale.ROOT);
            if ("rank".equals(tag)) {
                staffRankId = field(f, 1, "");
                staffRankName = field(f, 2, staffRankId);
                staffRankColor = parseColor(field(f, 3, ""), TEXT_DIM);
            } else if ("badge".equals(tag)) {
                staffBadgeId = parseInt(field(f, 1, "-1"), -1);
                staffBadgeName = field(f, 2, "");
            } else if ("display".equals(tag)) {
                String key = staffNormKey(field(f, 1, ""));
                boolean on = staffBool(field(f, 2, "true"));
                for (int k = 0; k < STAFF_DISPLAY_COUNT; k++) {
                    if (staffNormKey(STAFF_DISPLAY_KEYS[k]).equals(key)) {
                        staffDisplayOn[k] = on;
                        staffDisplayPushed[k] = true;
                    }
                }
            }
        }
    }

    private static String staffNormKey(String key) {
        if (key == null) {
            return "";
        }
        String out = key.toLowerCase(java.util.Locale.ROOT);
        StringBuilder sb = new StringBuilder(out.length());
        for (int i = 0; i < out.length(); i++) {
            char c = out.charAt(i);
            if (c != '_' && c != '-' && c != ' ') {
                sb.append(c);
            }
        }
        return sb.toString();
    }

    private void parseStaffBadges(String[] rows) {
        for (int r = 0; r < rows.length && staffBadgeCount < STAFF_BADGE_MAX; r++) {
            String[] f = staffFields(rows[r]);
            int id = parseInt(field(f, 0, "-1"), -1);
            if (id <= 0) {
                continue;
            }
            String name = field(f, 1, "#" + id);
            boolean owned = f.length > 2 ? staffBool(f[2]) : true;
            boolean equipped = f.length > 3 && staffBool(f[3]);
            staffBadgeIds[staffBadgeCount] = String.valueOf(id);
            staffBadgeNames[staffBadgeCount] = name;
            staffBadgeOwned[staffBadgeCount] = owned;
            staffBadgeEquipped[staffBadgeCount] = equipped;
            if (equipped) {
                staffBadgeId = id;
                staffBadgeName = name;
            }
            staffBadgeCount++;
        }
    }

    /** Last resort: rank=/badge= fields in the pushed appearance panel text. */
    private void parseStaffPanelFallback() {
        String panel = OjbsHelper.getCosmeticsPanel();
        if (panel == null || panel.length() == 0) {
            return;
        }
        int start = 0;
        for (int line = 0; line < 64 && start < panel.length(); line++) {
            int nl = panel.indexOf('\n', start);
            String text = nl < 0 ? panel.substring(start) : panel.substring(start, nl);
            start = nl < 0 ? panel.length() : nl + 1;
            int rank = staffFindField(text, "rank");
            if (rank >= 0 && staffRankName.length() == 0) {
                String value = staffFieldValue(text, rank + 4);
                staffRankName = staffCap(value, 40);
                int hash = value.indexOf('#');
                if (hash >= 0 && hash + 7 <= value.length()) {
                    staffRankColor = parseColor(value.substring(hash, hash + 7), TEXT_DIM);
                }
            }
            int badge = staffFindField(text, "badge");
            if (badge >= 0 && staffBadgeId < 0) {
                String value = staffFieldValue(text, badge + 5);
                int id = staffLeadingInt(value);
                if (id > 0) {
                    staffBadgeId = id;
                    staffBadgeName = staffCap(value, 40);
                }
            }
        }
    }

    /** Index of a whole-word {@code key} in a panel line, or -1. */
    private static int staffFindField(String text, String key) {
        if (text == null) {
            return -1;
        }
        String lower = text.toLowerCase(java.util.Locale.ROOT);
        int from = 0;
        while (from < lower.length()) {
            int at = lower.indexOf(key, from);
            if (at < 0) {
                return -1;
            }
            int end = at + key.length();
            boolean leftOk = at == 0 || !Character.isLetterOrDigit(lower.charAt(at - 1));
            boolean rightOk = end >= lower.length() || !Character.isLetterOrDigit(lower.charAt(end));
            if (leftOk && rightOk) {
                return at;
            }
            from = end;
        }
        return -1;
    }

    /** Value after {@code key=}, {@code key:} or a bare key; capped, never null. */
    private static String staffFieldValue(String text, int from) {
        int i = from;
        while (i < text.length() && (text.charAt(i) == ' ' || text.charAt(i) == '\t')) {
            i++;
        }
        if (i < text.length() && (text.charAt(i) == '=' || text.charAt(i) == ':')) {
            i++;
        }
        while (i < text.length() && text.charAt(i) == ' ') {
            i++;
        }
        return text.substring(i).trim();
    }

    private static int staffLeadingInt(String value) {
        if (value == null) {
            return -1;
        }
        int i = 0;
        while (i < value.length() && !Character.isDigit(value.charAt(i))) {
            i++;
        }
        int start = i;
        while (i < value.length() && Character.isDigit(value.charAt(i)) && i - start < 9) {
            i++;
        }
        return start == i ? -1 : parseInt(value.substring(start, i), -1);
    }

    private static String staffCap(String value, int max) {
        if (value == null) {
            return "";
        }
        String text = value.trim();
        return text.length() <= max ? text : text.substring(0, Math.max(0, max - 3)) + "...";
    }

    // ---- staff page layout ---------------------------------------------------------------

    private void layoutStaffTab() {
        refreshStaffModel();
        if (this.q == null) {
            return;
        }
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int limit = contentY + contentH;
        int cardTop = y + 16;
        int maxCardH = Math.max(0, limit - cardTop - STAFF_INFO_RESERVE);
        staffCardH = Math.min(CARD_H, maxCardH);
        int cols = 3;
        if (w < CARD_W * 3 + CARD_GAP * 2) {
            cols = w < CARD_W ? 1 : 2;
        }
        staffCardW = Math.min(CARD_W, Math.max(20, (w - (cols - 1) * CARD_GAP) / cols));
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            staffCardX[k] = -1;
            staffCardY[k] = -1;
        }
        if (staffCardH >= 40) {
            for (int k = 0; k < STAFF_MOD_COUNT; k++) {
                int cx = x + (k % cols) * (staffCardW + CARD_GAP);
                int cy = cardTop + (k / cols) * (staffCardH + CARD_GAP);
                if (cx + staffCardW > x + w || cy + staffCardH > limit) {
                    continue;
                }
                staffCardX[k] = cx;
                staffCardY[k] = cy;
            }
        }
        int rows = Math.max(1, (STAFF_MOD_COUNT + cols - 1) / cols);
        staffInfoY = staffCardH >= 40
                ? cardTop + rows * staffCardH + (rows - 1) * CARD_GAP + 4
                : cardTop + 2;
        staffDisplayY = staffInfoY + 24;
        staffBadgeTop = staffDisplayY + 24;
        staffBadgeBottom = limit;
        if (staffBadgeTop > limit) {
            staffBadgeTop = limit;
        }
        staffClearH = 10;
        staffClearW = this.q.a("Clear") + 8;
        staffClearX = x + w - staffClearW;
        staffClearY = staffBadgeTop;
    }

    // ---- staff page draw -----------------------------------------------------------------

    private void drawStaffTab() {
        refreshStaffModel();
        int x = contentX;
        int y = contentY;
        int w = contentW;
        if (detailOpen && selectedMod >= 0 && selectedMod < modCount) {
            drawModDetail();
            return;
        }
        this.q.a("Staff", x, y, ACCENT_LIGHT);
        fill(x, y + 11, w, 1, PANEL_DIVIDER);
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            drawStaffCard(k);
        }
        drawStaffRankCard();
        drawStaffDisplaySettings();
        drawStaffBadgeGrid();
    }

    private void drawStaffCard(int kind) {
        int x = staffCardX[kind];
        int y = staffCardY[kind];
        if (x < 0 || y < 0 || staffCardW < 20 || staffCardH < 24) {
            return;
        }
        boolean hover = inRect(lastMouseX, lastMouseY, x, y, staffCardW, staffCardH);
        roundRectGradient(x, y, staffCardW, staffCardH, 6, CARD_FILL_TOP, CARD_FILL_BOTTOM);
        roundRect(x, y, staffCardW, staffCardH, 6, CARD_OVERLAY);
        if (hover) {
            roundRect(x, y, staffCardW, staffCardH, 6, CARD_HOVER);
        }
        int icon = 18;
        int iconColor = staffStatePushed[kind] ? ACCENT_DARK
                : (staffUnlocked[kind] ? ACCENT : 0xFF3A3F4A);
        roundRect(x + 5, y + 6, icon, icon, 3, iconColor);
        String letter = STAFF_MOD_LABELS[kind].substring(0, 1);
        this.q.a(letter, x + 5 + (icon - this.q.a(letter)) / 2,
                y + 6 + (icon - this.q.a) / 2, WHITE);
        this.q.a(fit(STAFF_MOD_LABELS[kind], staffCardW - icon - 12), x + icon + 9,
                y + 11, TEXT);

        int chipX = x + 5;
        int chipW = Math.max(10, staffCardW - 10);
        int chipY = y + 30;
        int chipH = 11;
        if (chipY + chipH * 3 + 4 <= y + staffCardH - 18) {
            drawStaffChip(chipX, chipY, chipW, "UNLOCKED", staffUnlocked[kind], OK);
            drawStaffChip(chipX, chipY + chipH + 2, chipW, "ENABLED", staffEnabled[kind],
                    SWITCH_ON);
            drawStaffChip(chipX, chipY + (chipH + 2) * 2, chipW, "ARMED", staffArmed[kind],
                    ACCENT_LIGHT);
        }

        int pillY = y + staffCardH - 18;
        boolean on = staffEnabled[kind];
        roundRect(x + 1, pillY, staffCardW - 2, 17, 4, on ? SWITCH_ON : SWITCH_OFF);
        if (inRect(lastMouseX, lastMouseY, x + 1, pillY, staffCardW - 2, 17)) {
            roundedOutline(x + 1, pillY, staffCardW - 2, 17, 4, 0x60FFFFFF);
        }
        String pill = !staffUnlocked[kind] && staffStatePushed[kind]
                ? "Locked" : (on ? "Enabled" : "Disabled");
        this.q.a(pill, x + (staffCardW - this.q.a(pill)) / 2, pillY + 5, WHITE);
    }

    private void drawStaffChip(int x, int y, int w, String label, boolean on, int onColor) {
        roundRect(x, y, w, 11, 3, on ? withAlpha(onColor, 0x40) : ROW_BG);
        if (on) {
            roundedOutline(x, y, w, 11, 3, withAlpha(onColor, 0x80));
        }
        this.q.a(fit(label, w - 4), x + 2, y + 2, on ? onColor : TEXT_DISABLED);
    }

    private void drawStaffRankCard() {
        int limit = contentY + contentH;
        if (staffInfoY + 20 > limit) {
            return;
        }
        int x = contentX;
        int w = contentW;
        roundRect(x, staffInfoY, w, 20, RADIUS_ROW, ROW_BG);
        roundedOutline(x, staffInfoY, w, 20, RADIUS_ROW, PANEL_EDGE);
        int swatch = 8;
        roundRect(x + 6, staffInfoY + 6, swatch, swatch, 2, staffRankColor);
        String rank = staffRankName.length() > 0 ? staffRankName
                : (staffRankId.length() > 0 ? staffRankId : "rank not pushed");
        String rankHex = staffRankName.length() > 0 || staffRankId.length() > 0
                ? " " + formatColorHex(staffRankColor) : "";
        this.q.a(fit(rank + rankHex, w / 2 - 10), x + 20, staffInfoY + 6, staffRankColor);
        String badge = staffBadgeId > 0
                ? "Badge #" + staffBadgeId + (staffBadgeName.length() > 0
                        ? " " + staffBadgeName : "")
                : "No badge equipped";
        String shown = fit(badge, w / 2 - 8);
        this.q.a(shown, x + w - 6 - this.q.a(shown), staffInfoY + 6,
                staffBadgeId > 0 ? TEXT : TEXT_DISABLED);
    }

    private void drawStaffDisplaySettings() {
        int limit = contentY + contentH;
        if (staffDisplayY + 11 > limit) {
            return;
        }
        int x = contentX;
        int w = contentW;
        this.q.a("Nametag / Tab", x, staffDisplayY, TEXT_DIM);
        int cellW = Math.max(20, w / STAFF_DISPLAY_COUNT);
        for (int k = 0; k < STAFF_DISPLAY_COUNT; k++) {
            int dx = x + k * cellW;
            int dy = staffDisplayY + 10;
            if (dx + cellW > x + w || dy + 11 > limit) {
                break;
            }
            boolean hover = inRect(lastMouseX, lastMouseY, dx, dy, cellW - 2, 11);
            if (hover) {
                roundRect(dx, dy, cellW - 2, 11, 3, ROW_HOVER);
            }
            this.q.a(fit(STAFF_DISPLAY_LABELS[k], cellW - 16), dx + 1, dy + 2,
                    staffDisplayPushed[k] ? TEXT : TEXT_DIM);
            drawCardToggle(dx + cellW - 13, dy + 2, staffDisplayOn[k]);
        }
    }

    private void drawStaffBadgeGrid() {
        int limit = contentY + contentH;
        if (staffBadgeTop + 12 > limit) {
            return;
        }
        int x = contentX;
        int w = contentW;
        this.q.a("Badges", x, staffBadgeTop, TEXT_DIM);
        if (staffBadgeCount > 0) {
            boolean clearHover = inRect(lastMouseX, lastMouseY, staffClearX, staffClearY,
                    staffClearW, staffClearH);
            roundRect(staffClearX, staffClearY, staffClearW, staffClearH, RADIUS_CHIP,
                    clearHover ? TAB_BG_SELECTED : TAB_BG);
            this.q.a("Clear", staffClearX + 4, staffClearY + 2,
                    clearHover ? WHITE : TEXT_DIM);
        }
        for (int k = 0; k < STAFF_BADGE_MAX; k++) {
            staffBadgeCellX[k] = -1;
            staffBadgeCellY[k] = -1;
        }
        int gridTop = staffBadgeTop + 12;
        if (staffBadgeCount == 0) {
            this.q.a(fit("No badge catalogue pushed", w), x, gridTop, TEXT_DISABLED);
            return;
        }
        int cols = Math.max(1, Math.min(8, w / 34));
        staffBadgeCellW = Math.max(1, w / cols);
        staffBadgeCellH = 10;
        int rows = Math.max(0, (staffBadgeBottom - gridTop) / staffBadgeCellH);
        for (int r = 0; r < rows; r++) {
            for (int c = 0; c < cols; c++) {
                int index = r * cols + c;
                if (index >= staffBadgeCount) {
                    break;
                }
                int cx = x + c * staffBadgeCellW;
                int cy = gridTop + r * staffBadgeCellH;
                staffBadgeCellX[index] = cx;
                staffBadgeCellY[index] = cy;
                drawStaffBadgeCell(index, cx, cy);
            }
        }
    }

    private void drawStaffBadgeCell(int index, int x, int y) {
        int w = staffBadgeCellW;
        int h = staffBadgeCellH;
        if (w < 10) {
            return;
        }
        boolean hover = inRect(lastMouseX, lastMouseY, x, y, w - 1, h - 1);
        boolean equipped = staffBadgeEquipped[index];
        roundRect(x, y, w - 1, h - 1, 2, equipped ? ROW_SELECTED : (hover ? ROW_HOVER : ROW_BG));
        if (equipped) {
            roundedOutline(x, y, w - 1, h - 1, 2, ACCENT);
        }
        String label = "[" + staffBadgeIds[index] + "] " + staffBadgeNames[index];
        this.q.a(fit(label, w - 5), x + 2, y + 2,
                staffBadgeOwned[index] ? TEXT : TEXT_DISABLED);
    }

    // ---- staff page input ----------------------------------------------------------------

    private void mouseStaff(int mouseX, int mouseY, int mouseButton) {
        if (profileRailClick(mouseX, mouseY, mouseButton)) {
            return;
        }
        if (detailOpen) {
            mouseModDetail(mouseX, mouseY, mouseButton, true);
            return;
        }
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            int x = staffCardX[k];
            int y = staffCardY[k];
            if (x < 0 || !inRect(mouseX, mouseY, x, y, staffCardW, staffCardH)) {
                continue;
            }
            if (inRect(mouseX, mouseY, x + 1, y + staffCardH - 20, staffCardW - 2, 20)) {
                toggleStaffMod(k);
                return;
            }
            int index = staffModIndex[k];
            if (index >= 0) {
                selectMod(index);
                detailOpen = true;
                focusArea = AREA_DETAIL;
            }
            return;
        }
        if (staffBadgeCount > 0 && inRect(mouseX, mouseY, staffClearX, staffClearY,
                staffClearW, staffClearH)) {
            clearStaffBadge();
            return;
        }
        for (int k = 0; k < staffBadgeCount; k++) {
            if (staffBadgeCellX[k] >= 0 && inRect(mouseX, mouseY, staffBadgeCellX[k],
                    staffBadgeCellY[k], staffBadgeCellW, staffBadgeCellH)) {
                equipStaffBadge(k);
                return;
            }
        }
        int cellW = Math.max(20, contentW / STAFF_DISPLAY_COUNT);
        for (int k = 0; k < STAFF_DISPLAY_COUNT; k++) {
            int dx = contentX + k * cellW;
            int dy = staffDisplayY + 10;
            if (inRect(mouseX, mouseY, dx, dy, cellW - 2, 11)) {
                toggleStaffDisplay(k);
                return;
            }
        }
    }

    private void toggleStaffMod(int kind) {
        if (kind < 0 || kind >= STAFF_MOD_COUNT) {
            return;
        }
        boolean next = !staffEnabled[kind];
        if (next && staffStatePushed[kind] && !staffUnlocked[kind]) {
            toast("Locked by the server");
            return;
        }
        staffEnabled[kind] = next;
        staffArmed[kind] = next && staffUnlocked[kind];
        staffOverrideOn[kind] = next;
        staffOverrideUntil[kind] = tick + 100;
        int index = staffModIndex[kind];
        if (index >= 0) {
            modEnabled[index] = next;
            modTouched[index] = ++touchClock;
        }
        OjbsHelper.addModEdit("staff", STAFF_MOD_KEYS[kind], String.valueOf(next));
        viewDirty = true;
    }

    private void toggleStaffDisplay(int slot) {
        if (slot < 0 || slot >= STAFF_DISPLAY_COUNT) {
            return;
        }
        boolean next = !staffDisplayOn[slot];
        staffDisplayOn[slot] = next;
        OjbsHelper.addModEdit("staff", "display-" + STAFF_DISPLAY_KEYS[slot],
                String.valueOf(next));
    }

    private void equipStaffBadge(int index) {
        if (index < 0 || index >= staffBadgeCount) {
            return;
        }
        String id = staffBadgeIds[index];
        OjbsHelper.addModEdit("badge", "equip", id);
        for (int k = 0; k < staffBadgeCount; k++) {
            staffBadgeEquipped[k] = k == index;
        }
        staffBadgeId = parseInt(id, -1);
        staffBadgeName = staffBadgeNames[index];
        toast("Badge " + id + " equipped");
    }

    private void clearStaffBadge() {
        OjbsHelper.addModEdit("badge", "clear", "true");
        for (int k = 0; k < staffBadgeCount; k++) {
            staffBadgeEquipped[k] = false;
        }
        staffBadgeId = -1;
        staffBadgeName = "";
        toast("Badge cleared");
    }

    // ======================================================================================
    // Waypoints tab (research/68)
    // ======================================================================================
    //
    // Group rail (name/server/visibility/default), waypoint list (colour swatch, coords,
    // dimension, server-handled and forced badges), and one bottom pane that doubles as
    // waypoint detail/editor, group editor, delete confirm and .lcwaypoint transfer field.
    // Every mutation goes through the edit ring under id "waypoint" (grammar on the field
    // block above); the optional getWaypointTable() getter is probed by reflection.

    private static boolean wpBool(String value) {
        return "true".equalsIgnoreCase(value) || "1".equals(value)
                || "on".equalsIgnoreCase(value) || "yes".equalsIgnoreCase(value);
    }

    /** Trims, folds CR/LF/pipe to spaces and caps; never null. */
    private static String wpClean(String value, int max) {
        if (value == null) {
            return "";
        }
        String s = value.replace('\r', ' ').replace('\n', ' ').replace('|', ' ').trim();
        if (max > 0 && s.length() > max) {
            s = s.substring(0, max).trim();
        }
        return s;
    }

    private static String wpNum(double value) {
        if (Double.isNaN(value) || Double.isInfinite(value)) {
            return "0";
        }
        if (value == Math.rint(value) && Math.abs(value) < 1.0e15) {
            return Long.toString((long) value);
        }
        double rounded = Math.round(value * 1000.0) / 1000.0;
        if (rounded == Math.rint(rounded) && Math.abs(rounded) < 1.0e15) {
            return Long.toString((long) rounded);
        }
        return Double.toString(rounded);
    }

    private static double wpClampD(double value, double min, double max) {
        if (Double.isNaN(value) || Double.isInfinite(value)) {
            return 0;
        }
        if (value < min) {
            return min;
        }
        return value > max ? max : value;
    }

    private static String wpDimLabel(int dim) {
        if (dim == -999) {
            return "All";
        }
        if (dim == 0) {
            return "Overworld";
        }
        if (dim == -1) {
            return "Nether";
        }
        if (dim == 1) {
            return "End";
        }
        return "Dim " + dim;
    }

    private int wpWaypointIndex(String id) {
        if (id == null || id.length() == 0) {
            return -1;
        }
        for (int i = 0; i < wpCount; i++) {
            if (id.equals(wpId[i])) {
                return i;
            }
        }
        return -1;
    }

    private int wpGroupIndex(String id) {
        if (id == null || id.length() == 0) {
            return -1;
        }
        for (int i = 0; i < wpGroupCount; i++) {
            if (id.equals(wpGroupId[i])) {
                return i;
            }
        }
        return -1;
    }

    private String wpGroupNameFor(String id) {
        int g = wpGroupIndex(id);
        if (g < 0) {
            return "None";
        }
        return wpGroupName[g] == null || wpGroupName[g].length() == 0 ? "Group" : wpGroupName[g];
    }

    private int wpEnsureWaypoint(String id) {
        int idx = wpWaypointIndex(id);
        if (idx >= 0) {
            return idx;
        }
        if (wpCount >= WP_MAX_WAYPOINTS) {
            return -1;
        }
        idx = wpCount++;
        wpId[idx] = id;
        wpName[idx] = "Waypoint";
        wpX[idx] = 0;
        wpY[idx] = 0;
        wpZ[idx] = 0;
        wpDim[idx] = -999;
        wpColor[idx] = ACCENT;
        wpServerHandled[idx] = false;
        wpForced[idx] = false;
        wpVisible[idx] = true;
        wpGroup[idx] = "";
        wpServer[idx] = "mp:local";
        wpWorld[idx] = "world";
        wpSortIndex[idx] = idx;
        wpAddedAt[idx] = System.currentTimeMillis();
        return idx;
    }

    private int wpEnsureGroup(String id) {
        int idx = wpGroupIndex(id);
        if (idx >= 0) {
            return idx;
        }
        if (wpGroupCount >= WP_MAX_GROUPS) {
            return -1;
        }
        idx = wpGroupCount++;
        wpGroupId[idx] = id;
        wpGroupName[idx] = "Group";
        wpGroupServer[idx] = "mp:local";
        wpGroupVisible[idx] = true;
        wpGroupDefault[idx] = false;
        return idx;
    }

    private void wpRemoveWaypointAt(int idx) {
        if (idx < 0 || idx >= wpCount) {
            return;
        }
        if (wpId[idx] != null && wpId[idx].equals(wpSelectedId)) {
            wpSelectedId = "";
            wpSelected = -1;
        }
        for (int i = idx; i < wpCount - 1; i++) {
            wpId[i] = wpId[i + 1];
            wpName[i] = wpName[i + 1];
            wpX[i] = wpX[i + 1];
            wpY[i] = wpY[i + 1];
            wpZ[i] = wpZ[i + 1];
            wpDim[i] = wpDim[i + 1];
            wpColor[i] = wpColor[i + 1];
            wpServerHandled[i] = wpServerHandled[i + 1];
            wpForced[i] = wpForced[i + 1];
            wpVisible[i] = wpVisible[i + 1];
            wpGroup[i] = wpGroup[i + 1];
            wpServer[i] = wpServer[i + 1];
            wpWorld[i] = wpWorld[i + 1];
            wpSortIndex[i] = wpSortIndex[i + 1];
            wpAddedAt[i] = wpAddedAt[i + 1];
        }
        int last = wpCount - 1;
        wpId[last] = null;
        wpName[last] = null;
        wpGroup[last] = null;
        wpServer[last] = null;
        wpWorld[last] = null;
        wpCount--;
    }

    private void wpRemoveGroupAt(int idx) {
        if (idx < 0 || idx >= wpGroupCount) {
            return;
        }
        for (int i = idx; i < wpGroupCount - 1; i++) {
            wpGroupId[i] = wpGroupId[i + 1];
            wpGroupName[i] = wpGroupName[i + 1];
            wpGroupServer[i] = wpGroupServer[i + 1];
            wpGroupVisible[i] = wpGroupVisible[i + 1];
            wpGroupDefault[i] = wpGroupDefault[i + 1];
        }
        int last = wpGroupCount - 1;
        wpGroupId[last] = null;
        wpGroupName[last] = null;
        wpGroupServer[last] = null;
        wpGroupVisible[last] = false;
        wpGroupDefault[last] = false;
        wpGroupCount--;
        if (idx < wpGroupEditIndex) {
            wpGroupEditIndex--;
        }
    }

    private void wpDeleteGroupById(String id, boolean withMembers) {
        int g = wpGroupIndex(id);
        if (g < 0) {
            return;
        }
        if (withMembers) {
            for (int i = wpCount - 1; i >= 0; i--) {
                if (id.equals(wpGroup[i])) {
                    wpRemoveWaypointAt(i);
                }
            }
        } else {
            for (int i = 0; i < wpCount; i++) {
                if (id.equals(wpGroup[i])) {
                    wpGroup[i] = "";
                }
            }
        }
        wpRemoveGroupAt(g);
        if (id.equals(wpSelectedGroupId)) {
            wpSelectedGroupId = "";
        }
    }

    private static boolean wpSame(String a, String b) {
        return (a == null ? "" : a).equals(b == null ? "" : b);
    }

    /** Duplicate names inside one server/world get " (n)" up to 100 tries (research/68 6.4). */
    private String wpUniqueName(String base, String server, String world, int ignore) {
        String root = wpClean(base, WP_GROUP_MAX_FIELD);
        if (root.length() == 0) {
            root = "Waypoint";
        }
        String candidate = root;
        for (int n = 1; n <= 100; n++) {
            boolean clash = false;
            for (int i = 0; i < wpCount; i++) {
                if (i == ignore) {
                    continue;
                }
                if (candidate.equalsIgnoreCase(wpName[i] == null ? "" : wpName[i])
                        && wpSame(wpServer[i], server) && wpSame(wpWorld[i], world)) {
                    clash = true;
                    break;
                }
            }
            if (!clash) {
                return candidate;
            }
            candidate = root + " (" + n + ")";
            if (candidate.length() > WP_GROUP_MAX_FIELD) {
                candidate = candidate.substring(0, WP_GROUP_MAX_FIELD);
            }
        }
        return candidate;
    }

    private void wpMarkLocal() {
        wpSuppressPushUntil = tick + 100;
    }

    private String wpExportServer(int idx) {
        String s = wpClean(wpServer[idx], 32);
        return s.length() == 0 ? "mp:local" : s;
    }

    private String wpExportWorld(int idx) {
        String w = wpClean(wpWorld[idx], 24);
        return w.length() == 0 ? "world" : w;
    }

    // ---- optional helper getter -----------------------------------------------------------

    private void probeWaypointGetters() {
        int revision = OjbsHelper.getModTableRevision();
        boolean stale = tick - wpGettersTick >= WP_PROBE_TICKS;
        if (wpGettersProbed && revision == wpGettersRevision && !stale) {
            return;
        }
        wpGettersProbed = true;
        wpGettersRevision = revision;
        wpGettersTick = tick;
        for (int i = 0; i < WP_GETTERS; i++) {
            try {
                wpGetters[i] = OjbsHelper.class.getMethod(WP_GETTER_NAMES[i]);
            } catch (Throwable ignored) {
                wpGetters[i] = null;
            }
        }
    }

    private String[] waypointHelperRows() {
        probeWaypointGetters();
        java.lang.reflect.Method method = wpGetters[0];
        if (method == null) {
            return null;
        }
        try {
            Object out = method.invoke(null);
            return out instanceof String[] ? (String[]) out : null;
        } catch (Throwable ignored) {
            return null;
        }
    }

    // ---- model refresh: pushed table, or ring replay on open ------------------------------

    private void refreshWaypointModel() {
        wpModelInit = true;
        probeWaypointGetters();
        String[] rows = waypointHelperRows();
        if (rows != null && tick >= wpSuppressPushUntil) {
            wpParsePushedTable(rows);
            wpRingReplayed = true;
        } else if (rows == null && !wpRingReplayed) {
            wpRingReplayed = true;
            wpReplayRing();
        }
        wpClampState();
    }

    private void wpParsePushedTable(String[] rows) {
        wpGroupCount = 0;
        wpCount = 0;
        for (int r = 0; r < rows.length && r < 256; r++) {
            String row = rows[r];
            if (row == null) {
                continue;
            }
            String[] f = row.split("\\|", -1);
            String tag = field(f, 0, "");
            if ("group".equals(tag)) {
                String id = field(f, 1, "");
                if (id.length() == 0 || wpGroupCount >= WP_MAX_GROUPS) {
                    continue;
                }
                int g = wpGroupCount++;
                wpGroupId[g] = wpClean(id, 32);
                wpGroupName[g] = wpClean(field(f, 2, "Group"), 32);
                wpGroupServer[g] = wpClean(field(f, 3, "mp:local"), 24);
                wpGroupVisible[g] = wpBool(field(f, 4, "true"));
                wpGroupDefault[g] = wpBool(field(f, 5, "false"));
            } else if ("waypoint".equals(tag)) {
                String id = field(f, 1, "");
                if (id.length() == 0 || wpCount >= WP_MAX_WAYPOINTS) {
                    continue;
                }
                int i = wpCount++;
                wpId[i] = wpClean(id, 32);
                wpName[i] = wpClean(field(f, 2, "Waypoint"), 32);
                wpX[i] = wpClampD(parseDouble(field(f, 3, "0"), 0), -WP_COORD_LIMIT, WP_COORD_LIMIT);
                wpY[i] = wpClampD(parseDouble(field(f, 4, "0"), 0), -WP_COORD_LIMIT, WP_COORD_LIMIT);
                wpZ[i] = wpClampD(parseDouble(field(f, 5, "0"), 0), -WP_COORD_LIMIT, WP_COORD_LIMIT);
                wpDim[i] = parseInt(field(f, 6, "-999"), -999);
                wpColor[i] = parseColor(field(f, 7, ""), ACCENT);
                wpServerHandled[i] = wpBool(field(f, 8, "true"));
                wpForced[i] = wpBool(field(f, 9, "false"));
                wpVisible[i] = wpBool(field(f, 10, "true"));
                wpGroup[i] = wpClean(field(f, 11, ""), 32);
                wpServer[i] = wpClean(field(f, 12, "mp:local"), 32);
                wpWorld[i] = wpClean(field(f, 13, "world"), 24);
                wpSortIndex[i] = parseInt(field(f, 14, String.valueOf(i)), i);
                wpAddedAt[i] = System.currentTimeMillis() - i;
            }
        }
    }

    private void wpReplayRing() {
        String[] edits = OjbsHelper.getModEdits();
        for (int e = 0; e < edits.length; e++) {
            String row = edits[e];
            if (row == null || !row.startsWith("waypoint|")) {
                continue;
            }
            String[] f = row.split("\\|", -1);
            if (f.length < 3) {
                continue;
            }
            String key = f[1];
            String value = f[2];
            if (key.startsWith("wpn-")) {
                int i = wpEnsureWaypoint(key.substring(4));
                if (i >= 0) {
                    wpName[i] = wpClean(value, WP_GROUP_MAX_FIELD);
                }
            } else if (key.startsWith("wpb-")) {
                int i = wpEnsureWaypoint(key.substring(4));
                if (i < 0) {
                    continue;
                }
                String[] p = value.split(";", -1);
                wpX[i] = wpClampD(parseDouble(field(p, 0, "0"), 0), -WP_COORD_LIMIT, WP_COORD_LIMIT);
                wpY[i] = wpClampD(parseDouble(field(p, 1, "0"), 0), -WP_COORD_LIMIT, WP_COORD_LIMIT);
                wpZ[i] = wpClampD(parseDouble(field(p, 2, "0"), 0), -WP_COORD_LIMIT, WP_COORD_LIMIT);
                wpDim[i] = parseInt(field(p, 3, "-999"), -999);
                wpColor[i] = parseColor(field(p, 4, ""), ACCENT);
            } else if (key.startsWith("wpm-")) {
                int i = wpEnsureWaypoint(key.substring(4));
                if (i < 0) {
                    continue;
                }
                String[] p = value.split(";", -1);
                wpGroup[i] = wpClean(field(p, 0, ""), 32);
                wpServerHandled[i] = wpBool(field(p, 1, "false"));
                wpForced[i] = wpBool(field(p, 2, "false"));
                wpVisible[i] = wpBool(field(p, 3, "true"));
            } else if (key.startsWith("wpw-")) {
                int i = wpEnsureWaypoint(key.substring(4));
                if (i < 0) {
                    continue;
                }
                String[] p = value.split(";", -1);
                wpServer[i] = wpClean(field(p, 0, "mp:local"), 32);
                wpWorld[i] = wpClean(field(p, 1, "world"), 24);
            } else if (key.startsWith("wpd-")) {
                int i = wpWaypointIndex(key.substring(4));
                if (i >= 0) {
                    wpRemoveWaypointAt(i);
                }
            } else if (key.startsWith("gnew-") || key.startsWith("grp-")) {
                int g = wpEnsureGroup(key.substring(key.indexOf('-') + 1));
                if (g >= 0) {
                    wpGroupName[g] = wpClean(value, WP_GROUP_MAX_FIELD);
                }
            } else if (key.startsWith("gmeta-")) {
                int g = wpEnsureGroup(key.substring(6));
                if (g < 0) {
                    continue;
                }
                String[] p = value.split(";", -1);
                wpGroupServer[g] = wpClean(field(p, 0, "mp:local"), 24);
                wpGroupVisible[g] = wpBool(field(p, 1, "true"));
                wpGroupDefault[g] = wpBool(field(p, 2, "false"));
            } else if (key.startsWith("gdel-")) {
                wpDeleteGroupById(key.substring(5), wpBool(value));
            } else if ("sort".equals(key)) {
                for (int m = 0; m < WP_SORT_KEYS.length; m++) {
                    if (WP_SORT_KEYS[m].equalsIgnoreCase(value)) {
                        wpSortMode = m;
                    }
                }
            }
        }
    }

    private boolean wpInOrder(int idx) {
        for (int i = 0; i < wpOrderCount; i++) {
            if (wpOrder[i] == idx) {
                return true;
            }
        }
        return false;
    }

    private void wpClampState() {
        if (wpGroupIndex(wpSelectedGroupId) < 0) {
            wpSelectedGroupId = "";
        }
        wpSelected = wpWaypointIndex(wpSelectedId);
        wpRebuildOrder();
        int maxG = Math.max(0, wpGroupCount + 1 - Math.max(1, wpGroupVisibleRows));
        wpGroupScroll = clampInt(wpGroupScroll, 0, maxG);
        int maxW = Math.max(0, wpOrderCount - Math.max(1, wpListVisibleRows));
        wpListScroll = clampInt(wpListScroll, 0, maxW);
        if (wpSelected < 0 || !wpInOrder(wpSelected)) {
            wpSelected = wpOrderCount > 0 ? wpOrder[0] : -1;
            wpSelectedId = wpSelected >= 0 && wpId[wpSelected] != null ? wpId[wpSelected] : "";
        }
        if (wpGroupEditIndex >= wpGroupCount) {
            wpGroupEditIndex = -1;
        }
    }

    private void wpRebuildOrder() {
        wpOrderCount = 0;
        for (int i = 0; i < wpCount; i++) {
            if (wpSelectedGroupId.length() > 0 && !wpSelectedGroupId.equals(wpGroup[i])) {
                continue;
            }
            wpOrder[wpOrderCount++] = i;
        }
        for (int a = 1; a < wpOrderCount; a++) {
            int key = wpOrder[a];
            int b = a - 1;
            while (b >= 0 && wpCompareOrder(wpOrder[b], key) > 0) {
                wpOrder[b + 1] = wpOrder[b];
                b--;
            }
            wpOrder[b + 1] = key;
        }
    }

    private int wpCompareOrder(int a, int b) {
        if (wpSortMode == WP_SORT_NAME) {
            String na = wpName[a] == null ? "" : wpName[a];
            String nb = wpName[b] == null ? "" : wpName[b];
            int c = na.compareToIgnoreCase(nb);
            if (c != 0) {
                return c;
            }
        } else if (wpSortMode == WP_SORT_RECENT) {
            if (wpAddedAt[a] != wpAddedAt[b]) {
                return wpAddedAt[a] > wpAddedAt[b] ? -1 : 1;
            }
        }
        if (wpSortIndex[a] != wpSortIndex[b]) {
            return wpSortIndex[a] < wpSortIndex[b] ? -1 : 1;
        }
        return a < b ? -1 : (a > b ? 1 : 0);
    }

    // ---- edit-ring writes ----------------------------------------------------------------

    private void wpPushWaypoint(int idx) {
        if (idx < 0 || idx >= wpCount || wpId[idx] == null) {
            return;
        }
        String id = wpId[idx];
        OjbsHelper.addModEdit("waypoint", "wpn-" + id,
                wpClean(wpName[idx], WP_GROUP_MAX_FIELD));
        String body = wpNum(wpX[idx]) + ";" + wpNum(wpY[idx]) + ";" + wpNum(wpZ[idx])
                + ";" + wpDim[idx] + ";" + formatColorHex(wpColor[idx]);
        OjbsHelper.addModEdit("waypoint", "wpb-" + id, body);
        String meta = wpClean(wpGroup[idx], 32) + ";" + wpServerHandled[idx]
                + ";" + wpForced[idx] + ";" + wpVisible[idx];
        OjbsHelper.addModEdit("waypoint", "wpm-" + id, meta);
        String env = wpExportServer(idx) + ";" + wpExportWorld(idx);
        OjbsHelper.addModEdit("waypoint", "wpw-" + id, env);
        wpMarkLocal();
    }

    private void wpPushGroup(int idx, boolean created) {
        if (idx < 0 || idx >= wpGroupCount || wpGroupId[idx] == null) {
            return;
        }
        String id = wpGroupId[idx];
        OjbsHelper.addModEdit("waypoint", (created ? "gnew-" : "grp-") + id,
                wpClean(wpGroupName[idx], WP_GROUP_MAX_FIELD));
        String meta = wpClean(wpGroupServer[idx], 24) + ";" + wpGroupVisible[idx]
                + ";" + wpGroupDefault[idx];
        OjbsHelper.addModEdit("waypoint", "gmeta-" + id, meta);
        wpMarkLocal();
    }

    // ---- waypoint / group operations ------------------------------------------------------

    private String wpNewGroupId() {
        return "g" + Long.toString(System.currentTimeMillis(), 36) + "x" + (++wpGroupIdClock);
    }

    private void wpCreateWaypoint() {
        if (wpCount >= WP_MAX_WAYPOINTS) {
            toast("Waypoint limit reached");
            return;
        }
        String id = "w" + Long.toString(System.currentTimeMillis(), 36) + "x" + (++wpIdClock);
        int idx = wpEnsureWaypoint(id);
        if (idx < 0) {
            return;
        }
        String group = wpGroupIndex(wpSelectedGroupId) >= 0 ? wpSelectedGroupId : "";
        String server = "mp:local";
        String world = "world";
        wpName[idx] = wpUniqueName("Waypoint", server, world, idx);
        wpX[idx] = 0;
        wpY[idx] = 64;
        wpZ[idx] = 0;
        wpDim[idx] = -999;
        wpColor[idx] = ACCENT;
        wpServerHandled[idx] = false;
        wpForced[idx] = false;
        wpVisible[idx] = true;
        wpGroup[idx] = group;
        wpServer[idx] = server;
        wpWorld[idx] = world;
        wpSortIndex[idx] = wpCount;
        wpAddedAt[idx] = System.currentTimeMillis();
        wpPushWaypoint(idx);
        wpSelectedId = id;
        wpSelected = idx;
        wpPane = WP_PANE_WAYPOINT;
        wpField = -1;
        wpRebuildOrder();
        wpStartEditField(WP_FIELD_NAME);
        focusArea = AREA_DETAIL;
        toast("Waypoint added");
    }

    private void wpDeleteSelected() {
        int idx = wpWaypointIndex(wpSelectedId);
        if (idx < 0) {
            toast("No waypoint selected");
            return;
        }
        if (wpForced[idx]) {
            toast("Server waypoint - removal blocked");
            return;
        }
        String id = wpId[idx];
        String name = wpName[idx];
        wpRemoveWaypointAt(idx);
        OjbsHelper.addModEdit("waypoint", "wpd-" + id, "true");
        wpMarkLocal();
        wpSelectedId = "";
        wpSelected = -1;
        wpPane = WP_PANE_WAYPOINT;
        wpField = -1;
        wpRebuildOrder();
        if (wpOrderCount > 0) {
            wpSelected = wpOrder[0];
            wpSelectedId = wpId[wpSelected] == null ? "" : wpId[wpSelected];
        }
        toast("Removed " + (name == null || name.length() == 0 ? "waypoint" : name));
    }

    private void wpToggleVisible(int idx) {
        if (idx < 0 || idx >= wpCount) {
            return;
        }
        wpVisible[idx] = !wpVisible[idx];
        wpPushWaypoint(idx);
        toast(wpVisible[idx] ? "Waypoint shown" : "Waypoint hidden");
    }

    private void wpCycleWaypointGroup() {
        int idx = wpWaypointIndex(wpSelectedId);
        if (idx < 0) {
            return;
        }
        int cur = wpGroupIndex(wpGroup[idx]);
        int next = cur + 1;
        if (next >= wpGroupCount) {
            next = -1;
        }
        wpGroup[idx] = next < 0 ? "" : wpGroupId[next];
        wpPushWaypoint(idx);
        wpRebuildOrder();
        toast("Group: " + (next < 0 ? "None" : wpGroupNameFor(wpGroupId[next])));
    }

    private void wpCycleSort() {
        wpSortMode = (wpSortMode + 1) % WP_SORT_LABELS.length;
        OjbsHelper.addModEdit("waypoint", "sort", WP_SORT_KEYS[wpSortMode]);
        wpMarkLocal();
        wpRebuildOrder();
        wpListScroll = 0;
        toast("Sort: " + WP_SORT_LABELS[wpSortMode]);
    }

    private void wpBeginGroupNew() {
        if (wpGroupCount >= WP_MAX_GROUPS) {
            toast("Group limit reached");
            return;
        }
        wpPane = WP_PANE_GROUP_EDIT;
        wpGroupEditMode = 0;
        wpGroupEditIndex = -1;
        wpGroupDraftName = "Group " + (wpGroupCount + 1);
        wpGroupDraftServer = "mp:local";
        wpGroupDraftVisible = true;
        wpGroupDraftDefault = false;
        wpField = -1;
        wpStartEditField(WP_FIELD_GROUP_NAME);
        focusArea = AREA_DETAIL;
    }

    private void wpBeginGroupRename() {
        int g = wpGroupIndex(wpSelectedGroupId);
        if (g < 0) {
            toast("Select a group first");
            return;
        }
        wpPane = WP_PANE_GROUP_EDIT;
        wpGroupEditMode = 1;
        wpGroupEditIndex = g;
        wpGroupDraftName = wpGroupName[g] == null ? "" : wpGroupName[g];
        wpGroupDraftServer = wpGroupServer[g] == null ? "" : wpGroupServer[g];
        wpGroupDraftVisible = wpGroupVisible[g];
        wpGroupDraftDefault = wpGroupDefault[g];
        wpField = -1;
        wpStartEditField(WP_FIELD_GROUP_NAME);
        focusArea = AREA_DETAIL;
    }

    private void wpCommitGroupEdit() {
        if (wpField == WP_FIELD_GROUP_NAME || wpField == WP_FIELD_GROUP_SERVER) {
            wpCommitField(false);
        }
        String name = wpClean(wpGroupDraftName, WP_GROUP_MAX_FIELD);
        if (name.length() == 0) {
            toast("Group needs a name");
            return;
        }
        String server = wpClean(wpGroupDraftServer, 24);
        if (server.length() == 0) {
            server = "mp:local";
        }
        int idx;
        boolean created = false;
        if (wpGroupEditMode == 0) {
            if (wpGroupCount >= WP_MAX_GROUPS) {
                toast("Group limit reached");
                return;
            }
            idx = wpEnsureGroup(wpNewGroupId());
            if (idx < 0) {
                return;
            }
            created = true;
        } else {
            idx = wpGroupEditIndex;
            if (idx < 0 || idx >= wpGroupCount) {
                wpPane = WP_PANE_WAYPOINT;
                return;
            }
        }
        wpGroupName[idx] = name;
        wpGroupServer[idx] = server;
        wpGroupVisible[idx] = wpGroupDraftVisible;
        wpGroupDefault[idx] = wpGroupDraftDefault;
        if (wpGroupDraftDefault) {
            for (int g = 0; g < wpGroupCount; g++) {
                if (g != idx && wpGroupDefault[g]) {
                    wpGroupDefault[g] = false;
                    wpPushGroup(g, false);
                }
            }
        }
        wpPushGroup(idx, created);
        if (created) {
            wpSelectedGroupId = wpGroupId[idx];
        }
        wpPane = WP_PANE_WAYPOINT;
        wpGroupEditIndex = -1;
        wpField = -1;
        wpRebuildOrder();
        toast(created ? "Group created" : "Group updated");
    }

    private void wpBeginGroupDelete() {
        int g = wpGroupIndex(wpSelectedGroupId);
        if (g < 0) {
            toast("Select a group first");
            return;
        }
        wpPane = WP_PANE_GROUP_DELETE;
        wpGroupEditIndex = g;
        wpField = -1;
        focusArea = AREA_DETAIL;
    }

    private void wpCommitGroupDelete(boolean withMembers) {
        int g = wpGroupEditIndex;
        if (g < 0 || g >= wpGroupCount) {
            wpPane = WP_PANE_WAYPOINT;
            return;
        }
        String id = wpGroupId[g];
        String name = wpGroupName[g];
        int members = 0;
        for (int i = 0; i < wpCount; i++) {
            if (id != null && id.equals(wpGroup[i])) {
                members++;
            }
        }
        OjbsHelper.addModEdit("waypoint", "gdel-" + id, String.valueOf(withMembers));
        wpDeleteGroupById(id, withMembers);
        wpMarkLocal();
        wpPane = WP_PANE_WAYPOINT;
        wpGroupEditIndex = -1;
        wpSelectedGroupId = "";
        wpField = -1;
        wpRebuildOrder();
        toast("Group " + (name == null ? "" : name) + " deleted ("
                + (withMembers ? members + " members" : "members kept") + ")");
    }

    // ---- field editing -------------------------------------------------------------------

    private void wpStartEditField(int field) {
        if (field < 0 || field > WP_FIELD_TRANSFER) {
            return;
        }
        if (field <= WP_FIELD_COLOR) {
            int idx = wpWaypointIndex(wpSelectedId);
            if (idx < 0) {
                return;
            }
            wpPane = WP_PANE_WAYPOINT;
            switch (field) {
                case WP_FIELD_NAME:
                    wpEditBuffer = wpName[idx] == null ? "" : wpName[idx];
                    break;
                case WP_FIELD_X:
                    wpEditBuffer = wpNum(wpX[idx]);
                    break;
                case WP_FIELD_Y:
                    wpEditBuffer = wpNum(wpY[idx]);
                    break;
                case WP_FIELD_Z:
                    wpEditBuffer = wpNum(wpZ[idx]);
                    break;
                case WP_FIELD_DIM:
                    wpEditBuffer = String.valueOf(wpDim[idx]);
                    break;
                case WP_FIELD_COLOR:
                    wpEditBuffer = formatColorHex(wpColor[idx]);
                    break;
                default:
                    wpEditBuffer = "";
                    break;
            }
        } else if (field == WP_FIELD_GROUP_NAME) {
            wpEditBuffer = wpGroupDraftName == null ? "" : wpGroupDraftName;
        } else if (field == WP_FIELD_GROUP_SERVER) {
            wpEditBuffer = wpGroupDraftServer == null ? "" : wpGroupDraftServer;
        } else if (field == WP_FIELD_TRANSFER) {
            wpEditBuffer = wpTransferText == null ? "" : wpTransferText;
        }
        wpField = field;
        focusArea = AREA_DETAIL;
    }

    private void wpCommitField(boolean advance) {
        int field = wpField;
        if (field < 0) {
            return;
        }
        String text = wpEditBuffer == null ? "" : wpEditBuffer.trim();
        int next = -1;
        if (field <= WP_FIELD_COLOR) {
            int idx = wpWaypointIndex(wpSelectedId);
            if (idx >= 0) {
                switch (field) {
                    case WP_FIELD_NAME: {
                        String name = wpClean(text, WP_GROUP_MAX_FIELD);
                        if (name.length() > 0) {
                            wpName[idx] = wpUniqueName(name, wpServer[idx], wpWorld[idx], idx);
                            wpPushWaypoint(idx);
                        }
                        break;
                    }
                    case WP_FIELD_X:
                        wpX[idx] = wpClampD(parseDouble(text, wpX[idx]),
                                -WP_COORD_LIMIT, WP_COORD_LIMIT);
                        wpPushWaypoint(idx);
                        break;
                    case WP_FIELD_Y:
                        wpY[idx] = wpClampD(parseDouble(text, wpY[idx]),
                                -WP_COORD_LIMIT, WP_COORD_LIMIT);
                        wpPushWaypoint(idx);
                        break;
                    case WP_FIELD_Z:
                        wpZ[idx] = wpClampD(parseDouble(text, wpZ[idx]),
                                -WP_COORD_LIMIT, WP_COORD_LIMIT);
                        wpPushWaypoint(idx);
                        break;
                    case WP_FIELD_DIM: {
                        int dim = parseInt(text, wpDim[idx]);
                        if (dim < WP_DIM_MIN || dim > WP_DIM_MAX) {
                            dim = wpDim[idx];
                        }
                        wpDim[idx] = dim;
                        wpPushWaypoint(idx);
                        break;
                    }
                    case WP_FIELD_COLOR:
                        wpColor[idx] = parseColor(text, wpColor[idx]);
                        wpPushWaypoint(idx);
                        break;
                    default:
                        break;
                }
                if (advance) {
                    next = field + 1;
                    if (next > WP_FIELD_COLOR) {
                        next = -1;
                    }
                }
            }
        } else if (field == WP_FIELD_GROUP_NAME) {
            String name = wpClean(text, WP_GROUP_MAX_FIELD);
            if (name.length() > 0) {
                wpGroupDraftName = name;
            }
            if (advance) {
                next = WP_FIELD_GROUP_SERVER;
            }
        } else if (field == WP_FIELD_GROUP_SERVER) {
            wpGroupDraftServer = wpClean(text, 24);
            if (wpGroupDraftServer.length() == 0) {
                wpGroupDraftServer = "mp:local";
            }
            if (advance) {
                next = WP_FIELD_GROUP_NAME;
            }
        } else if (field == WP_FIELD_TRANSFER) {
            wpTransferText = text.length() > WP_TRANSFER_MAX
                    ? text.substring(0, WP_TRANSFER_MAX) : text;
            if (advance) {
                next = WP_FIELD_TRANSFER;
            }
        }
        wpField = -1;
        if (advance && next >= 0) {
            wpStartEditField(next);
        }
    }

    private boolean wpFieldContains(int field, int mx, int my) {
        if (field >= WP_FIELD_NAME && field <= WP_FIELD_COLOR) {
            return inRect(mx, my, wpFieldX[field], wpFieldY[field],
                    wpFieldW[field], wpFieldH[field]);
        }
        if (field == WP_FIELD_GROUP_NAME) {
            return inRect(mx, my, wpGroupNameX, wpGroupNameY, wpGroupNameW, wpGroupNameH);
        }
        if (field == WP_FIELD_GROUP_SERVER) {
            return inRect(mx, my, wpGroupServerX, wpGroupServerY,
                    wpGroupServerW, wpGroupServerH);
        }
        if (field == WP_FIELD_TRANSFER) {
            return inRect(mx, my, wpTransferFieldX, wpTransferFieldY,
                    wpTransferFieldW, wpTransferFieldH);
        }
        return false;
    }

    // ---- .lcwaypoint transfer ------------------------------------------------------------

    private void wpOpenTransfer() {
        wpCommitField(false);
        wpPane = WP_PANE_TRANSFER;
        wpField = -1;
        focusArea = AREA_DETAIL;
    }

    private void wpTransferExport() {
        if (wpField == WP_FIELD_TRANSFER) {
            wpCommitField(false);
        }
        String json = wpBuildExport();
        wpTransferText = json;
        int total = (json.length() + WP_TRANSFER_CHUNK - 1) / WP_TRANSFER_CHUNK;
        if (total > WP_TRANSFER_CHUNKS) {
            total = WP_TRANSFER_CHUNKS;
        }
        // Newest-first so the ring's oldest-entry drop never eats the head of this export.
        for (int chunk = total - 1; chunk >= 0; chunk--) {
            int at = chunk * WP_TRANSFER_CHUNK;
            String part = json.substring(at, Math.min(json.length(), at + WP_TRANSFER_CHUNK));
            OjbsHelper.addModEdit("waypoint", "export-" + chunk, chunk + ":" + part);
        }
        OjbsHelper.addModEdit("waypoint", "export-count", String.valueOf(total));
        wpMarkLocal();
        toast("Exported " + wpCount + " waypoints (" + json.length() + " chars)");
    }

    private void wpTransferImport() {
        if (wpField == WP_FIELD_TRANSFER) {
            wpCommitField(false);
        }
        int added = wpImportJson(wpTransferText);
        if (added <= 0) {
            toast("Nothing to import");
            return;
        }
        wpRebuildOrder();
        toast("Imported " + added + " waypoints");
    }

    private static String wpJsonString(String value) {
        StringBuilder sb = new StringBuilder();
        sb.append('"');
        if (value != null) {
            for (int i = 0; i < value.length() && i < 128; i++) {
                char c = value.charAt(i);
                if (c == '"' || c == '\\') {
                    sb.append('\\').append(c);
                } else if (c == '\n') {
                    sb.append("\\n");
                } else if (c == '\r') {
                    sb.append("\\r");
                } else if (c == '\t') {
                    sb.append("\\t");
                } else if (c == '|') {
                    sb.append(' ');
                } else if (c >= 32 && c < 127) {
                    sb.append(c);
                }
            }
        }
        sb.append('"');
        return sb.toString();
    }

    private String wpExportObject(int i) {
        StringBuilder b = new StringBuilder();
        b.append("{\"id\":").append(wpJsonString(wpId[i] == null ? "" : wpId[i]));
        b.append(",\"name\":").append(wpJsonString(wpName[i] == null ? "" : wpName[i]));
        b.append(",\"location\":{\"x\":").append(wpNum(wpX[i]))
                .append(",\"y\":").append(wpNum(wpY[i]))
                .append(",\"z\":").append(wpNum(wpZ[i])).append('}');
        b.append(",\"dimension\":").append(wpDim[i]);
        b.append(",\"visible\":").append(wpVisible[i]);
        b.append(",\"color\":").append(wpColor[i]);
        b.append(",\"renderConfig\":{\"showBeam\":true,\"showText\":true,")
                .append("\"showDistance\":true,\"highlightBlock\":false,")
                .append("\"icon\":\"PI_MAP_PIN_SOLID\",\"color\":{\"value\":")
                .append(wpColor[i]).append("}}");
        b.append(",\"sortIndex\":").append(wpSortIndex[i]);
        if (wpGroup[i] != null && wpGroup[i].length() > 0) {
            b.append(",\"groupId\":").append(wpJsonString(wpGroup[i]));
        }
        b.append(",\"unremovable\":").append(wpForced[i]);
        b.append(",\"handledByServer\":").append(wpServerHandled[i]);
        b.append(",\"world\":").append(wpJsonString(wpExportWorld(i)));
        b.append('}');
        return b.toString();
    }

    /** {"waypoints":{"<server>":{"<world>":{"<name>":{...}}}},"context":{}} capped to the ring budget. */
    private String wpBuildExport() {
        StringBuilder sb = new StringBuilder();
        sb.append("{\"waypoints\":{");
        String[] servers = new String[WP_MAX_WAYPOINTS];
        int serverCount = 0;
        for (int i = 0; i < wpCount; i++) {
            String s = wpExportServer(i);
            boolean seen = false;
            for (int k = 0; k < serverCount; k++) {
                if (s.equals(servers[k])) {
                    seen = true;
                    break;
                }
            }
            if (!seen && serverCount < servers.length) {
                servers[serverCount++] = s;
            }
        }
        for (int s = 0; s < serverCount; s++) {
            if (s > 0) {
                sb.append(',');
            }
            sb.append(wpJsonString(servers[s])).append(":{");
            String[] worlds = new String[WP_MAX_WAYPOINTS];
            int worldCount = 0;
            for (int i = 0; i < wpCount; i++) {
                if (!servers[s].equals(wpExportServer(i))) {
                    continue;
                }
                String w = wpExportWorld(i);
                boolean seen = false;
                for (int k = 0; k < worldCount; k++) {
                    if (w.equals(worlds[k])) {
                        seen = true;
                        break;
                    }
                }
                if (!seen && worldCount < worlds.length) {
                    worlds[worldCount++] = w;
                }
            }
            for (int wi = 0; wi < worldCount; wi++) {
                if (wi > 0) {
                    sb.append(',');
                }
                sb.append(wpJsonString(worlds[wi])).append(":{");
                boolean first = true;
                for (int i = 0; i < wpCount; i++) {
                    if (!servers[s].equals(wpExportServer(i))
                            || !worlds[wi].equals(wpExportWorld(i))) {
                        continue;
                    }
                    String obj = wpExportObject(i);
                    if (sb.length() + obj.length() + 64 > WP_TRANSFER_MAX) {
                        continue;
                    }
                    if (!first) {
                        sb.append(',');
                    }
                    first = false;
                    String name = wpName[i] == null || wpName[i].length() == 0
                            ? "Waypoint" : wpName[i];
                    sb.append(wpJsonString(name)).append(':').append(obj);
                }
                sb.append('}');
            }
            sb.append('}');
        }
        sb.append("},\"context\":{}}");
        return sb.toString();
    }

    // ---- minimal bounded JSON reader for import ------------------------------------------

    private int wpImportJson(String text) {
        if (text == null) {
            return 0;
        }
        String trimmed = text.trim();
        if (trimmed.length() == 0 || trimmed.charAt(0) != '{') {
            return 0;
        }
        wpJson = trimmed;
        wpJsonPos = 0;
        wpJsonDepth = 0;
        wpJsonAdded = 0;
        wpJsonSkipWs();
        if (wpJsonPeek() != '{') {
            return 0;
        }
        wpJsonPos++;
        int guard = 0;
        while (guard++ < 1024) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                break;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                break;
            }
            String key = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                break;
            }
            wpJsonPos++;
            wpJsonSkipWs();
            if ("waypoints".equals(key)) {
                wpJsonParseWaypoints();
            } else {
                wpJsonSkipValue();
            }
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
        int added = wpJsonAdded;
        wpJson = "";
        return added;
    }

    private void wpJsonParseWaypoints() {
        wpJsonSkipWs();
        if (wpJsonPeek() != '{') {
            wpJsonSkipValue();
            return;
        }
        wpJsonPos++;
        int guard = 0;
        while (guard++ < 256) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                return;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                wpJsonSkipValue();
                return;
            }
            String server = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                return;
            }
            wpJsonPos++;
            wpJsonParseWorlds(server);
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
    }

    private void wpJsonParseWorlds(String server) {
        wpJsonSkipWs();
        if (wpJsonPeek() != '{') {
            wpJsonSkipValue();
            return;
        }
        wpJsonPos++;
        int guard = 0;
        while (guard++ < 128) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                return;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                wpJsonSkipValue();
                return;
            }
            String world = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                return;
            }
            wpJsonPos++;
            wpJsonParseNamed(server, world);
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
    }

    private void wpJsonParseNamed(String server, String world) {
        wpJsonSkipWs();
        if (wpJsonPeek() != '{') {
            wpJsonSkipValue();
            return;
        }
        wpJsonPos++;
        int guard = 0;
        while (guard++ < 256) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                return;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                wpJsonSkipValue();
                return;
            }
            String nameKey = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                return;
            }
            wpJsonPos++;
            wpJsonParseWaypoint(server, world, nameKey);
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
    }

    private void wpJsonParseWaypoint(String server, String world, String keyName) {
        wpJsonSkipWs();
        if (wpJsonPeek() != '{') {
            wpJsonSkipValue();
            return;
        }
        wpJsonPos++;
        String name = keyName;
        double x = 0;
        double y = 0;
        double z = 0;
        int dim = -999;
        int color = ACCENT;
        boolean visible = true;
        boolean forced = false;
        boolean handled = false;
        String groupId = "";
        int guard = 0;
        while (guard++ < 64) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                break;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                break;
            }
            String key = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                break;
            }
            wpJsonPos++;
            wpJsonSkipWs();
            if ("location".equals(key)) {
                double[] loc = new double[3];
                wpJsonParseLocation(loc);
                x = loc[0];
                y = loc[1];
                z = loc[2];
            } else if ("dimension".equals(key)) {
                dim = (int) Math.round(wpJsonReadNumber());
            } else if ("visible".equals(key)) {
                visible = wpJsonReadBool();
            } else if ("unremovable".equals(key) || "forced".equals(key)) {
                forced = wpJsonReadBool();
            } else if ("handledByServer".equals(key)) {
                handled = wpJsonReadBool();
            } else if ("color".equals(key)) {
                color = (int) Math.round(wpJsonReadNumber());
            } else if ("name".equals(key)) {
                String n = wpJsonReadString();
                if (n != null && n.length() > 0) {
                    name = n;
                }
            } else if ("groupId".equals(key)) {
                groupId = wpJsonReadString();
            } else if ("renderConfig".equals(key)) {
                int rc = wpJsonParseRenderColor();
                if (rc != Integer.MIN_VALUE) {
                    color = rc;
                }
            } else {
                wpJsonSkipValue();
            }
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
        if (wpCount >= WP_MAX_WAYPOINTS) {
            return;
        }
        String serverKey = wpClean(server, 32);
        if (serverKey.length() == 0) {
            serverKey = "mp:local";
        }
        String worldKey = wpClean(world, 24);
        if (worldKey.length() == 0) {
            worldKey = "world";
        }
        String cleanName = wpUniqueName(wpClean(name, WP_GROUP_MAX_FIELD),
                serverKey, worldKey, -1);
        String id = "w" + Long.toString(System.currentTimeMillis(), 36) + "x" + (++wpIdClock);
        int idx = wpEnsureWaypoint(id);
        if (idx < 0) {
            return;
        }
        wpName[idx] = cleanName;
        wpX[idx] = wpClampD(x, -WP_COORD_LIMIT, WP_COORD_LIMIT);
        wpY[idx] = wpClampD(y, -WP_COORD_LIMIT, WP_COORD_LIMIT);
        wpZ[idx] = wpClampD(z, -WP_COORD_LIMIT, WP_COORD_LIMIT);
        wpDim[idx] = dim < WP_DIM_MIN || dim > WP_DIM_MAX ? -999 : dim;
        wpColor[idx] = color;
        wpServerHandled[idx] = handled;
        wpForced[idx] = forced;
        wpVisible[idx] = visible;
        wpGroup[idx] = wpClean(groupId, 32);
        wpServer[idx] = serverKey;
        wpWorld[idx] = worldKey;
        wpSortIndex[idx] = wpCount;
        wpAddedAt[idx] = System.currentTimeMillis();
        wpPushWaypoint(idx);
        wpJsonAdded++;
    }

    private void wpJsonParseLocation(double[] out) {
        if (wpJsonPeek() != '{') {
            wpJsonSkipValue();
            return;
        }
        wpJsonPos++;
        int guard = 0;
        while (guard++ < 16) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                return;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                return;
            }
            String key = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                return;
            }
            wpJsonPos++;
            wpJsonSkipWs();
            if ("x".equals(key) || "y".equals(key) || "z".equals(key)) {
                double val = wpJsonReadNumber();
                if ("x".equals(key)) {
                    out[0] = val;
                } else if ("y".equals(key)) {
                    out[1] = val;
                } else {
                    out[2] = val;
                }
            } else {
                wpJsonSkipValue();
            }
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
    }

    private int wpJsonParseRenderColor() {
        if (wpJsonPeek() != '{') {
            wpJsonSkipValue();
            return Integer.MIN_VALUE;
        }
        wpJsonPos++;
        int result = Integer.MIN_VALUE;
        int guard = 0;
        while (guard++ < 32) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                return result;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                return result;
            }
            String key = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                return result;
            }
            wpJsonPos++;
            wpJsonSkipWs();
            if ("color".equals(key)) {
                result = wpJsonParseColorValue(result);
            } else {
                wpJsonSkipValue();
            }
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
        return result;
    }

    private int wpJsonParseColorValue(int fallback) {
        if (wpJsonPeek() != '{') {
            wpJsonSkipValue();
            return fallback;
        }
        wpJsonPos++;
        int result = fallback;
        int guard = 0;
        while (guard++ < 8) {
            wpJsonSkipWs();
            char c = wpJsonPeek();
            if (c == '}') {
                wpJsonPos++;
                return result;
            }
            if (c == ',') {
                wpJsonPos++;
                continue;
            }
            if (c != '"') {
                return result;
            }
            String key = wpJsonReadString();
            wpJsonSkipWs();
            if (wpJsonPeek() != ':') {
                return result;
            }
            wpJsonPos++;
            wpJsonSkipWs();
            if ("value".equals(key)) {
                result = (int) Math.round(wpJsonReadNumber());
            } else {
                wpJsonSkipValue();
            }
            wpJsonSkipWs();
            if (wpJsonPeek() == ',') {
                wpJsonPos++;
            }
        }
        return result;
    }

    private void wpJsonSkipWs() {
        while (wpJsonPos < wpJson.length()) {
            char c = wpJson.charAt(wpJsonPos);
            if (c == ' ' || c == '\t' || c == '\r' || c == '\n') {
                wpJsonPos++;
            } else {
                break;
            }
        }
    }

    private char wpJsonPeek() {
        return wpJsonPos < wpJson.length() ? wpJson.charAt(wpJsonPos) : '\0';
    }

    private String wpJsonReadString() {
        if (wpJsonPeek() != '"') {
            return "";
        }
        wpJsonPos++;
        StringBuilder sb = new StringBuilder();
        while (wpJsonPos < wpJson.length() && sb.length() < 128) {
            char c = wpJson.charAt(wpJsonPos++);
            if (c == '"') {
                break;
            }
            if (c == '\\' && wpJsonPos < wpJson.length()) {
                char e = wpJson.charAt(wpJsonPos++);
                if (e == 'n') {
                    sb.append('\n');
                } else if (e == 'r') {
                    sb.append('\r');
                } else if (e == 't') {
                    sb.append('\t');
                } else if (e == 'u') {
                    int cp = 0;
                    for (int k = 0; k < 4 && wpJsonPos < wpJson.length(); k++) {
                        int d = hexDigit(wpJson.charAt(wpJsonPos++));
                        if (d < 0) {
                            cp = 0;
                            break;
                        }
                        cp = (cp << 4) | d;
                    }
                    if (cp >= 32 && cp < 127) {
                        sb.append((char) cp);
                    }
                } else {
                    sb.append(e);
                }
            } else if (c >= 32 && c < 127) {
                sb.append(c);
            }
        }
        return sb.toString();
    }

    private double wpJsonReadNumber() {
        int start = wpJsonPos;
        while (wpJsonPos < wpJson.length()) {
            char c = wpJson.charAt(wpJsonPos);
            if ((c >= '0' && c <= '9') || c == '-' || c == '+' || c == '.'
                    || c == 'e' || c == 'E') {
                wpJsonPos++;
            } else {
                break;
            }
        }
        if (start == wpJsonPos) {
            return 0;
        }
        return parseDouble(wpJson.substring(start, wpJsonPos), 0);
    }

    private boolean wpJsonReadBool() {
        if (wpJson.startsWith("true", wpJsonPos)) {
            wpJsonPos += 4;
            return true;
        }
        if (wpJson.startsWith("false", wpJsonPos)) {
            wpJsonPos += 5;
            return false;
        }
        wpJsonSkipValue();
        return false;
    }

    private void wpJsonSkipValue() {
        if (wpJsonDepth > 24) {
            wpJsonPos = wpJson.length();
            return;
        }
        wpJsonSkipWs();
        char c = wpJsonPeek();
        if (c == '"') {
            wpJsonReadString();
            return;
        }
        if (c == '{' || c == '[') {
            char open = c;
            char close = c == '{' ? '}' : ']';
            wpJsonPos++;
            wpJsonDepth++;
            int guard = 0;
            while (wpJsonPos < wpJson.length() && guard++ < 4096) {
                wpJsonSkipWs();
                char cc = wpJsonPeek();
                if (cc == close) {
                    wpJsonPos++;
                    break;
                }
                if (cc == ',') {
                    wpJsonPos++;
                    continue;
                }
                if (open == '{' && cc == '"') {
                    wpJsonReadString();
                    wpJsonSkipWs();
                    if (wpJsonPeek() == ':') {
                        wpJsonPos++;
                    }
                    wpJsonSkipValue();
                } else {
                    wpJsonSkipValue();
                }
            }
            wpJsonDepth--;
            return;
        }
        while (wpJsonPos < wpJson.length()) {
            char cc = wpJson.charAt(wpJsonPos);
            if (cc == ',' || cc == '}' || cc == ']' || cc == ' ' || cc == '\t'
                    || cc == '\r' || cc == '\n') {
                break;
            }
            wpJsonPos++;
        }
    }

    // ---- waypoints layout ----------------------------------------------------------------

    private void layoutWaypointsTab() {
        refreshWaypointModel();
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int limit = contentY + contentH;
        int toolbarY = y + 14;
        int toolbarH = 12;
        wpNewX = x;
        wpNewY = toolbarY;
        wpNewW = 34;
        wpNewH = toolbarH;
        wpSortX = wpNewX + wpNewW + 3;
        wpSortY = toolbarY;
        String sortLabel = "Sort: " + WP_SORT_LABELS[wpSortMode];
        wpSortW = this.q != null
                ? Math.min(92, Math.max(40, this.q.a(sortLabel) + 8)) : 70;
        wpSortH = toolbarH;
        wpTransferBtnX = wpSortX + wpSortW + 3;
        wpTransferBtnY = toolbarY;
        wpTransferBtnW = 46;
        wpTransferBtnH = toolbarH;
        int top = toolbarY + toolbarH + 4;
        int paneH = Math.min(82, Math.max(0, limit - top - 30));
        if (paneH < 44) {
            paneH = Math.max(0, limit - top);
        }
        wpPaneX = x;
        wpPaneY = limit - paneH;
        wpPaneW = w;
        wpPaneH = paneH;
        int bodyBottom = wpPaneY - 3;
        wpRailX = x;
        wpRailY = top;
        wpRailW = Math.min(98, Math.max(40, w / 4));
        wpRailH = Math.max(0, bodyBottom - top);
        int btnH = 11;
        int btnY = wpRailY + wpRailH - btnH;
        int gw = Math.max(10, (wpRailW - 4) / 3);
        wpGroupNewX = wpRailX;
        wpGroupNewY = btnY;
        wpGroupNewW = gw;
        wpGroupNewH = btnH;
        wpGroupRenX = wpRailX + gw + 2;
        wpGroupRenY = btnY;
        wpGroupRenW = gw;
        wpGroupRenH = btnH;
        wpGroupDelX = wpRailX + (gw + 2) * 2;
        wpGroupDelY = btnY;
        wpGroupDelW = gw;
        wpGroupDelH = btnH;
        wpGroupListTop = wpRailY + 10;
        wpGroupListBottom = Math.max(wpGroupListTop, btnY - 2);
        wpGroupVisibleRows = Math.max(0,
                (wpGroupListBottom - wpGroupListTop) / WP_GROUP_ROW_H);
        wpListX = wpRailX + wpRailW + 4;
        wpListY = top;
        wpListW = Math.max(0, x + w - wpListX);
        wpListH = wpRailH;
        wpListVisibleRows = Math.max(0, wpListH / WP_WAYPOINT_ROW_H);
        wpGroupScroll = clampInt(wpGroupScroll, 0,
                Math.max(0, wpGroupCount + 1 - Math.max(1, wpGroupVisibleRows)));
        wpListScroll = clampInt(wpListScroll, 0,
                Math.max(0, wpOrderCount - Math.max(1, wpListVisibleRows)));
        wpSelected = wpWaypointIndex(wpSelectedId);
        if (wpSelected < 0 || !wpInOrder(wpSelected)) {
            wpSelected = wpOrderCount > 0 ? wpOrder[0] : -1;
            wpSelectedId = wpSelected >= 0 && wpId[wpSelected] != null
                    ? wpId[wpSelected] : "";
        }
        layoutWaypointPane();
    }

    private void layoutWaypointPane() {
        int px = wpPaneX;
        int py = wpPaneY;
        int pw = wpPaneW;
        if (wpPane == WP_PANE_WAYPOINT) {
            int fx = px + 4;
            int fy = py + 15;
            int fh = 13;
            int gap = 3;
            int fixed = 42 * 3 + 30 + 58 + gap * 5;
            int nameW = Math.max(24, pw - 8 - fixed);
            wpFieldX[WP_FIELD_NAME] = fx;
            wpFieldY[WP_FIELD_NAME] = fy;
            wpFieldW[WP_FIELD_NAME] = nameW;
            wpFieldH[WP_FIELD_NAME] = fh;
            fx += nameW + gap;
            wpFieldX[WP_FIELD_X] = fx;
            wpFieldY[WP_FIELD_X] = fy;
            wpFieldW[WP_FIELD_X] = 42;
            wpFieldH[WP_FIELD_X] = fh;
            fx += 42 + gap;
            wpFieldX[WP_FIELD_Y] = fx;
            wpFieldY[WP_FIELD_Y] = fy;
            wpFieldW[WP_FIELD_Y] = 42;
            wpFieldH[WP_FIELD_Y] = fh;
            fx += 42 + gap;
            wpFieldX[WP_FIELD_Z] = fx;
            wpFieldY[WP_FIELD_Z] = fy;
            wpFieldW[WP_FIELD_Z] = 42;
            wpFieldH[WP_FIELD_Z] = fh;
            fx += 42 + gap;
            wpFieldX[WP_FIELD_DIM] = fx;
            wpFieldY[WP_FIELD_DIM] = fy;
            wpFieldW[WP_FIELD_DIM] = 30;
            wpFieldH[WP_FIELD_DIM] = fh;
            fx += 30 + gap;
            wpFieldX[WP_FIELD_COLOR] = fx;
            wpFieldY[WP_FIELD_COLOR] = fy;
            wpFieldW[WP_FIELD_COLOR] = 58;
            wpFieldH[WP_FIELD_COLOR] = fh;
            int ay = py + 32;
            wpSaveX = px + 4;
            wpSaveY = ay;
            wpSaveW = 32;
            wpSaveH = 12;
            wpDeleteX = wpSaveX + wpSaveW + 3;
            wpDeleteY = ay;
            wpDeleteW = 38;
            wpDeleteH = 12;
            wpVisX = wpDeleteX + wpDeleteW + 3;
            wpVisY = ay;
            wpVisW = 46;
            wpVisH = 12;
            wpAssignX = wpVisX + wpVisW + 3;
            wpAssignY = ay;
            wpAssignW = Math.max(20, px + pw - 4 - wpAssignX);
            wpAssignH = 12;
        } else if (wpPane == WP_PANE_GROUP_EDIT) {
            int fx = px + 4;
            int fy = py + 15;
            int fh = 13;
            int totalW = Math.max(60, pw - 8);
            int nameW = Math.max(30, totalW * 55 / 100);
            wpGroupNameX = fx;
            wpGroupNameY = fy;
            wpGroupNameW = nameW;
            wpGroupNameH = fh;
            wpGroupServerX = fx + nameW + 4;
            wpGroupServerY = fy;
            wpGroupServerW = Math.max(24, totalW - nameW - 4);
            wpGroupServerH = fh;
            int ay = py + 32;
            wpGroupVisBtnX = px + 4;
            wpGroupVisBtnY = ay;
            wpGroupVisBtnW = 46;
            wpGroupVisBtnH = 12;
            wpGroupDefBtnX = wpGroupVisBtnX + wpGroupVisBtnW + 3;
            wpGroupDefBtnY = ay;
            wpGroupDefBtnW = 46;
            wpGroupDefBtnH = 12;
            wpGroupSaveX = wpGroupDefBtnX + wpGroupDefBtnW + 8;
            wpGroupSaveY = ay;
            wpGroupSaveW = 34;
            wpGroupSaveH = 12;
            wpGroupCancelX = wpGroupSaveX + wpGroupSaveW + 3;
            wpGroupCancelY = ay;
            wpGroupCancelW = 40;
            wpGroupCancelH = 12;
        } else if (wpPane == WP_PANE_GROUP_DELETE) {
            int ay = py + 32;
            wpDelWithX = px + 4;
            wpDelWithY = ay;
            wpDelWithW = 78;
            wpDelWithH = 12;
            wpDelKeepX = wpDelWithX + wpDelWithW + 3;
            wpDelKeepY = ay;
            wpDelKeepW = 78;
            wpDelKeepH = 12;
            wpDelCancelX = wpDelKeepX + wpDelKeepW + 3;
            wpDelCancelY = ay;
            wpDelCancelW = 44;
            wpDelCancelH = 12;
        } else if (wpPane == WP_PANE_TRANSFER) {
            wpTransferFieldX = px + 4;
            wpTransferFieldY = py + 15;
            wpTransferFieldW = Math.max(40, pw - 8);
            wpTransferFieldH = 13;
            int ay = py + 32;
            wpTrImportX = px + 4;
            wpTrImportY = ay;
            wpTrImportW = 42;
            wpTrImportH = 12;
            wpTrExportX = wpTrImportX + wpTrImportW + 3;
            wpTrExportY = ay;
            wpTrExportW = 42;
            wpTrExportH = 12;
            wpTrBackX = wpTrExportX + wpTrExportW + 3;
            wpTrBackY = ay;
            wpTrBackW = 34;
            wpTrBackH = 12;
        }
    }

    // ---- waypoints draw ------------------------------------------------------------------

    private void wpDrawButton(int bx, int by, int bw, int bh, String label,
            boolean active, boolean enabled) {
        if (bw <= 0 || bh <= 0) {
            return;
        }
        boolean hover = enabled && inRect(lastMouseX, lastMouseY, bx, by, bw, bh);
        roundRect(bx, by, bw, bh, RADIUS_CHIP,
                active ? TAB_BG_SELECTED : (hover ? ROW_HOVER : TAB_BG));
        roundedOutline(bx, by, bw, bh, RADIUS_CHIP,
                active ? ACCENT : (hover ? 0x60FFFFFF : PANEL_EDGE));
        String shown = fit(label, bw - 4);
        int tx = bx + (bw - this.q.a(shown)) / 2;
        this.q.a(shown, tx, by + (bh - this.q.a) / 2,
                enabled ? (active ? WHITE : TEXT) : TEXT_DISABLED);
    }

    /** Keeps the tail of an overlong field (transfer text, active edit buffer). */
    private String wpFitTail(String text, int maxWidth) {
        if (this.q == null || text == null || maxWidth <= 0) {
            return "";
        }
        if (this.q.a(text) <= maxWidth) {
            return text;
        }
        int per = Math.max(1, this.q.a("M"));
        int keep = Math.max(1, maxWidth / per);
        if (keep >= text.length()) {
            return text;
        }
        if (keep <= 3) {
            return text.substring(text.length() - keep);
        }
        return "..." + text.substring(text.length() - (keep - 3));
    }

    private void drawWaypointsTab() {
        refreshWaypointModel();
        int x = contentX;
        int y = contentY;
        int w = contentW;
        this.q.a("Waypoints", x, y, ACCENT_LIGHT);
        fill(x, y + 11, w, 1, PANEL_DIVIDER);
        String count = wpOrderCount + (wpOrderCount == 1 ? " waypoint" : " waypoints");
        String shown = fit(count, w / 2);
        this.q.a(shown, x + w - this.q.a(shown), y, TEXT_DIM);
        wpDrawButton(wpNewX, wpNewY, wpNewW, wpNewH, "New", false, true);
        wpDrawButton(wpSortX, wpSortY, wpSortW, wpSortH,
                "Sort: " + WP_SORT_LABELS[wpSortMode], false, true);
        wpDrawButton(wpTransferBtnX, wpTransferBtnY, wpTransferBtnW, wpTransferBtnH,
                "Transfer", wpPane == WP_PANE_TRANSFER, true);
        drawWpGroupRail();
        drawWpList();
        drawWpPane();
    }

    private void drawWpGroupRail() {
        int x = wpRailX;
        int y = wpRailY;
        int w = wpRailW;
        if (w <= 0 || wpRailH <= 0) {
            return;
        }
        this.q.a("Groups", x + 1, y, TEXT_DIM);
        int rows = wpGroupCount + 1;
        int visible = Math.max(1, wpGroupVisibleRows);
        for (int r = 0; r < visible; r++) {
            int row = wpGroupScroll + r;
            if (row >= rows) {
                break;
            }
            int ry = wpGroupListTop + r * WP_GROUP_ROW_H;
            boolean selected = row == 0
                    ? wpSelectedGroupId.length() == 0
                    : wpGroupId[row - 1] != null
                            && wpGroupId[row - 1].equals(wpSelectedGroupId);
            boolean hover = inRect(lastMouseX, lastMouseY, x, ry, w, WP_GROUP_ROW_H - 1);
            roundRect(x, ry, w, WP_GROUP_ROW_H - 1, RADIUS_ROW,
                    selected ? ROW_SELECTED : (hover ? ROW_HOVER : ROW_BG));
            if (selected) {
                roundRect(x, ry, 2, WP_GROUP_ROW_H - 1, 1, ACCENT);
            }
            if (row == 0) {
                this.q.a(fit("All", w - 6), x + 5, ry + 2, selected ? WHITE : TEXT);
                this.q.a(fit(wpCount + " total", w - 6), x + 5, ry + 10, TEXT_DIM);
            } else {
                int g = row - 1;
                String name = wpGroupName[g] == null ? "Group" : wpGroupName[g];
                String line = (wpGroupDefault[g] ? "* " : "") + name;
                this.q.a(fit(line, w - 6), x + 5, ry + 2, selected ? WHITE : TEXT);
                String server = wpGroupServer[g] == null ? "" : wpGroupServer[g];
                String vis = wpGroupVisible[g] ? "V" : "-";
                int visW = this.q.a(vis);
                this.q.a(fit(server, Math.max(0, w - 10 - visW)), x + 5, ry + 10,
                        TEXT_DIM);
                this.q.a(vis, x + w - 3 - visW, ry + 10,
                        wpGroupVisible[g] ? OK : TEXT_DISABLED);
            }
        }
        if (rows > visible) {
            drawScrollbar(x + w - 3, wpGroupListTop, 2,
                    Math.max(0, wpGroupListBottom - wpGroupListTop),
                    rows, visible, wpGroupScroll);
        }
        boolean hasGroup = wpGroupIndex(wpSelectedGroupId) >= 0;
        wpDrawButton(wpGroupNewX, wpGroupNewY, wpGroupNewW, wpGroupNewH, "New", false, true);
        wpDrawButton(wpGroupRenX, wpGroupRenY, wpGroupRenW, wpGroupRenH, "Ren", false, hasGroup);
        wpDrawButton(wpGroupDelX, wpGroupDelY, wpGroupDelW, wpGroupDelH, "Del", false, hasGroup);
    }

    private void drawWpList() {
        int x = wpListX;
        int y = wpListY;
        int w = wpListW;
        if (w < 40 || wpListH < WP_WAYPOINT_ROW_H) {
            return;
        }
        if (wpOrderCount == 0) {
            String msg = wpSelectedGroupId.length() > 0
                    ? "No waypoints in this group" : "No waypoints - click New";
            this.q.a(fit(msg, w), x + 2, y + 4, TEXT_DISABLED);
            return;
        }
        int visible = Math.max(1, wpListVisibleRows);
        for (int r = 0; r < visible; r++) {
            int pos = wpListScroll + r;
            if (pos >= wpOrderCount) {
                break;
            }
            int idx = wpOrder[pos];
            if (idx < 0 || idx >= wpCount) {
                continue;
            }
            drawWpRow(idx, x, y + r * WP_WAYPOINT_ROW_H, w, WP_WAYPOINT_ROW_H - 2);
        }
        if (wpOrderCount > visible) {
            drawScrollbar(x + w - 3, y, 3, wpListH, wpOrderCount, visible, wpListScroll);
        }
    }

    private void drawWpRow(int idx, int rx, int ry, int rw, int rh) {
        boolean selected = wpId[idx] != null && wpId[idx].equals(wpSelectedId);
        boolean hover = inRect(lastMouseX, lastMouseY, rx, ry, rw, rh);
        roundRect(rx, ry, rw, rh, RADIUS_ROW,
                selected ? ROW_SELECTED : (hover ? ROW_HOVER : ROW_BG));
        if (selected) {
            roundedOutline(rx, ry, rw, rh, RADIUS_ROW, ACCENT);
        }
        roundRect(rx + 4, ry + 4, 8, 8, 2, wpColor[idx]);
        int bx = rx + rw - 4;
        String visLabel = wpVisible[idx] ? "V" : "H";
        int visW = 10;
        bx -= visW;
        boolean visHover = inRect(lastMouseX, lastMouseY, bx, ry + 2, visW, rh - 4);
        roundRect(bx, ry + 3, visW, rh - 6, 2,
                visHover ? ROW_HOVER : (wpVisible[idx] ? 0x3329D67A : 0x33DE2152));
        this.q.a(visLabel, bx + (visW - this.q.a(visLabel)) / 2,
                ry + (rh - this.q.a) / 2, wpVisible[idx] ? OK : TEXT_DIM);
        bx -= 3;
        if (wpForced[idx]) {
            String fix = "FIX";
            int fw = this.q.a(fix) + 4;
            bx -= fw;
            roundRect(bx, ry + 3, fw, rh - 6, 2, 0x33E86A6A);
            this.q.a(fix, bx + 2, ry + (rh - this.q.a) / 2, WARN);
            bx -= 2;
        }
        if (wpServerHandled[idx]) {
            String srv = "SRV";
            int sw = this.q.a(srv) + 4;
            bx -= sw;
            roundRect(bx, ry + 3, sw, rh - 6, 2, 0x335788D2);
            this.q.a(srv, bx + 2, ry + (rh - this.q.a) / 2, ACCENT_LIGHT);
            bx -= 2;
        }
        int tx = rx + 16;
        int nameW = Math.max(10, bx - tx);
        String name = wpName[idx] == null ? "Waypoint" : wpName[idx];
        this.q.a(fit(name, nameW), tx, ry + 2,
                wpVisible[idx] ? (selected ? WHITE : TEXT) : TEXT_DISABLED);
        String coords = wpNum(wpX[idx]) + ", " + wpNum(wpY[idx]) + ", " + wpNum(wpZ[idx]);
        String line2 = coords + "  " + wpDimLabel(wpDim[idx]);
        this.q.a(fit(line2, Math.max(10, rx + rw - 6 - tx)), tx, ry + 11, TEXT_DIM);
    }

    private void drawWpPane() {
        int x = wpPaneX;
        int y = wpPaneY;
        int w = wpPaneW;
        int h = wpPaneH;
        if (h <= 0 || w <= 0) {
            return;
        }
        roundRect(x, y, w, h, RADIUS_CARD, ROW_BG);
        roundedOutline(x, y, w, h, RADIUS_CARD, PANEL_EDGE);
        if (wpPane == WP_PANE_GROUP_EDIT) {
            drawWpGroupEditPane();
        } else if (wpPane == WP_PANE_GROUP_DELETE) {
            drawWpGroupDeletePane();
        } else if (wpPane == WP_PANE_TRANSFER) {
            drawWpTransferPane();
        } else {
            drawWpDetailPane();
        }
    }

    private void drawWpField(int field, int x, int y, int w, int h, String label, String value) {
        boolean active = wpField == field;
        boolean hover = inRect(lastMouseX, lastMouseY, x, y, w, h);
        roundRect(x, y, w, h, 3, FIELD_BG);
        roundedOutline(x, y, w, h, 3,
                active ? ACCENT : (hover ? 0x60FFFFFF : PANEL_BORDER));
        String shown;
        if (active) {
            shown = wpFitTail((wpEditBuffer == null ? "" : wpEditBuffer) + "_", w - 4);
        } else if (field == WP_FIELD_TRANSFER) {
            shown = wpFitTail(value == null ? "" : value, w - 4);
        } else if (label != null && label.length() > 0) {
            shown = fit(label + " " + (value == null ? "" : value), w - 4);
        } else {
            shown = fit(value == null ? "" : value, w - 4);
        }
        this.q.a(shown, x + 2, y + (h - this.q.a) / 2, active ? WHITE : TEXT);
    }

    private void drawWpDetailPane() {
        int x = wpPaneX;
        int y = wpPaneY;
        int w = wpPaneW;
        int idx = wpWaypointIndex(wpSelectedId);
        if (idx < 0) {
            this.q.a(fit("Select a waypoint or click New", w - 8), x + 4, y + 4, TEXT_DIM);
            this.q.a(fit("N new - Del remove - Tab focus", w - 8), x + 4, y + 16, TEXT_DISABLED);
            return;
        }
        this.q.a(fit("Waypoint", w - 8), x + 4, y + 4, TEXT_DIM);
        String hint = wpField >= WP_FIELD_NAME && wpField <= WP_FIELD_COLOR
                ? "Enter save - Tab next - Esc cancel" : "Click a field to edit";
        String shownHint = fit(hint, w / 2);
        this.q.a(shownHint, x + w - 4 - this.q.a(shownHint), y + 4, TEXT_DISABLED);
        drawWpField(WP_FIELD_NAME, wpFieldX[WP_FIELD_NAME], wpFieldY[WP_FIELD_NAME],
                wpFieldW[WP_FIELD_NAME], wpFieldH[WP_FIELD_NAME], "",
                wpName[idx] == null ? "" : wpName[idx]);
        drawWpField(WP_FIELD_X, wpFieldX[WP_FIELD_X], wpFieldY[WP_FIELD_X],
                wpFieldW[WP_FIELD_X], wpFieldH[WP_FIELD_X], "X", wpNum(wpX[idx]));
        drawWpField(WP_FIELD_Y, wpFieldX[WP_FIELD_Y], wpFieldY[WP_FIELD_Y],
                wpFieldW[WP_FIELD_Y], wpFieldH[WP_FIELD_Y], "Y", wpNum(wpY[idx]));
        drawWpField(WP_FIELD_Z, wpFieldX[WP_FIELD_Z], wpFieldY[WP_FIELD_Z],
                wpFieldW[WP_FIELD_Z], wpFieldH[WP_FIELD_Z], "Z", wpNum(wpZ[idx]));
        drawWpField(WP_FIELD_DIM, wpFieldX[WP_FIELD_DIM], wpFieldY[WP_FIELD_DIM],
                wpFieldW[WP_FIELD_DIM], wpFieldH[WP_FIELD_DIM], "D",
                String.valueOf(wpDim[idx]));
        drawWpField(WP_FIELD_COLOR, wpFieldX[WP_FIELD_COLOR], wpFieldY[WP_FIELD_COLOR],
                wpFieldW[WP_FIELD_COLOR], wpFieldH[WP_FIELD_COLOR], "",
                formatColorHex(wpColor[idx]));
        wpDrawButton(wpSaveX, wpSaveY, wpSaveW, wpSaveH, "Save", false, true);
        wpDrawButton(wpDeleteX, wpDeleteY, wpDeleteW, wpDeleteH, "Delete", false,
                !wpForced[idx]);
        wpDrawButton(wpVisX, wpVisY, wpVisW, wpVisH,
                wpVisible[idx] ? "Shown" : "Hidden", wpVisible[idx], true);
        wpDrawButton(wpAssignX, wpAssignY, wpAssignW, wpAssignH,
                "Group: " + wpGroupNameFor(wpGroup[idx]), false, true);
        String meta = "D: " + wpDimLabel(wpDim[idx]) + "  "
                + (wpServerHandled[idx] ? "server-handled" : "local")
                + (wpForced[idx] ? "  forced" : "") + "  "
                + wpExportServer(idx) + " / " + wpExportWorld(idx);
        this.q.a(fit(meta, w - 8), x + 4, y + 50, TEXT_DIM);
    }

    private void drawWpGroupEditPane() {
        int x = wpPaneX;
        int y = wpPaneY;
        int w = wpPaneW;
        String title = wpGroupEditMode == 0 ? "New group" : "Rename group";
        this.q.a(fit(title, w - 8), x + 4, y + 4, TEXT_DIM);
        drawWpField(WP_FIELD_GROUP_NAME, wpGroupNameX, wpGroupNameY,
                wpGroupNameW, wpGroupNameH, "Name", wpGroupDraftName);
        drawWpField(WP_FIELD_GROUP_SERVER, wpGroupServerX, wpGroupServerY,
                wpGroupServerW, wpGroupServerH, "Server", wpGroupDraftServer);
        wpDrawButton(wpGroupVisBtnX, wpGroupVisBtnY, wpGroupVisBtnW, wpGroupVisBtnH,
                wpGroupDraftVisible ? "Vis: on" : "Vis: off", wpGroupDraftVisible, true);
        wpDrawButton(wpGroupDefBtnX, wpGroupDefBtnY, wpGroupDefBtnW, wpGroupDefBtnH,
                "Default", wpGroupDraftDefault, true);
        wpDrawButton(wpGroupSaveX, wpGroupSaveY, wpGroupSaveW, wpGroupSaveH, "Save", false, true);
        wpDrawButton(wpGroupCancelX, wpGroupCancelY, wpGroupCancelW, wpGroupCancelH,
                "Cancel", false, true);
        this.q.a(fit("Enter save - Esc cancel", w - 8), x + 4, y + 50, TEXT_DISABLED);
    }

    private void drawWpGroupDeletePane() {
        int x = wpPaneX;
        int y = wpPaneY;
        int w = wpPaneW;
        int g = wpGroupEditIndex;
        String name = g >= 0 && g < wpGroupCount && wpGroupName[g] != null
                ? wpGroupName[g] : "";
        int members = 0;
        if (g >= 0 && g < wpGroupCount && wpGroupId[g] != null) {
            for (int i = 0; i < wpCount; i++) {
                if (wpGroupId[g].equals(wpGroup[i])) {
                    members++;
                }
            }
        }
        this.q.a(fit("Delete group \"" + name + "\"?", w - 8), x + 4, y + 4, TEXT);
        this.q.a(fit(members + (members == 1 ? " member" : " members")
                + " in this group", w - 8), x + 4, y + 15, TEXT_DIM);
        wpDrawButton(wpDelWithX, wpDelWithY, wpDelWithW, wpDelWithH,
                "With members", false, true);
        wpDrawButton(wpDelKeepX, wpDelKeepY, wpDelKeepW, wpDelKeepH,
                "Keep members", false, true);
        wpDrawButton(wpDelCancelX, wpDelCancelY, wpDelCancelW, wpDelCancelH,
                "Cancel", false, true);
    }

    private void drawWpTransferPane() {
        int x = wpPaneX;
        int y = wpPaneY;
        int w = wpPaneW;
        this.q.a(fit("Import / Export (.lcwaypoint)", w - 8), x + 4, y + 4, TEXT_DIM);
        drawWpField(WP_FIELD_TRANSFER, wpTransferFieldX, wpTransferFieldY,
                wpTransferFieldW, wpTransferFieldH, "", wpTransferText);
        wpDrawButton(wpTrImportX, wpTrImportY, wpTrImportW, wpTrImportH,
                "Import", false, true);
        wpDrawButton(wpTrExportX, wpTrExportY, wpTrExportW, wpTrExportH,
                "Export", false, true);
        wpDrawButton(wpTrBackX, wpTrBackY, wpTrBackW, wpTrBackH, "Back", false, true);
        String status = "Chars: " + (wpTransferText == null ? 0 : wpTransferText.length())
                + " - paste .lcwaypoint JSON or Export";
        this.q.a(fit(status, w - 8), x + 4, y + 50, TEXT_DISABLED);
    }

    // ---- waypoints input -----------------------------------------------------------------

    private void mouseWaypoints(int mouseX, int mouseY, int mouseButton) {
        if (profileRailClick(mouseX, mouseY, mouseButton)) {
            return;
        }
        if (wpField >= 0) {
            if (wpFieldContains(wpField, mouseX, mouseY)) {
                focusArea = AREA_DETAIL;
                return;
            }
            wpCommitField(false);
        }
        if (inRect(mouseX, mouseY, wpNewX, wpNewY, wpNewW, wpNewH)) {
            wpCreateWaypoint();
            return;
        }
        if (inRect(mouseX, mouseY, wpSortX, wpSortY, wpSortW, wpSortH)) {
            wpCycleSort();
            return;
        }
        if (inRect(mouseX, mouseY, wpTransferBtnX, wpTransferBtnY,
                wpTransferBtnW, wpTransferBtnH)) {
            wpOpenTransfer();
            return;
        }
        if (wpPane == WP_PANE_WAYPOINT && mouseWaypointPane(mouseX, mouseY)) {
            return;
        }
        if (wpPane == WP_PANE_GROUP_EDIT && mouseWaypointGroupEdit(mouseX, mouseY)) {
            return;
        }
        if (wpPane == WP_PANE_GROUP_DELETE && mouseWaypointGroupDelete(mouseX, mouseY)) {
            return;
        }
        if (wpPane == WP_PANE_TRANSFER && mouseWaypointTransfer(mouseX, mouseY)) {
            return;
        }
        boolean hasGroup = wpGroupIndex(wpSelectedGroupId) >= 0;
        if (inRect(mouseX, mouseY, wpGroupNewX, wpGroupNewY, wpGroupNewW, wpGroupNewH)) {
            wpBeginGroupNew();
            return;
        }
        if (hasGroup && inRect(mouseX, mouseY, wpGroupRenX, wpGroupRenY,
                wpGroupRenW, wpGroupRenH)) {
            wpBeginGroupRename();
            return;
        }
        if (hasGroup && inRect(mouseX, mouseY, wpGroupDelX, wpGroupDelY,
                wpGroupDelW, wpGroupDelH)) {
            wpBeginGroupDelete();
            return;
        }
        if (inRect(mouseX, mouseY, wpRailX, wpGroupListTop, wpRailW,
                Math.max(0, wpGroupListBottom - wpGroupListTop))) {
            int r = (mouseY - wpGroupListTop) / WP_GROUP_ROW_H;
            int row = wpGroupScroll + r;
            int rows = wpGroupCount + 1;
            if (r >= 0 && row >= 0 && row < rows) {
                if (row == 0) {
                    wpSelectedGroupId = "";
                    wpListScroll = 0;
                    wpRebuildOrder();
                } else {
                    int g = row - 1;
                    int visX = wpRailX + wpRailW - 12;
                    int ry = wpGroupListTop + r * WP_GROUP_ROW_H;
                    if (inRect(mouseX, mouseY, visX, ry + 9, 12, 10)) {
                        wpGroupVisible[g] = !wpGroupVisible[g];
                        wpPushGroup(g, false);
                        toast(wpGroupVisible[g] ? "Group shown" : "Group hidden");
                    } else {
                        wpSelectedGroupId = wpGroupId[g] == null ? "" : wpGroupId[g];
                        wpListScroll = 0;
                        wpRebuildOrder();
                    }
                }
                focusArea = AREA_LIST;
                return;
            }
        }
        if (inRect(mouseX, mouseY, wpListX, wpListY, wpListW, wpListH)) {
            int r = (mouseY - wpListY) / WP_WAYPOINT_ROW_H;
            int pos = wpListScroll + r;
            if (r >= 0 && pos >= 0 && pos < wpOrderCount) {
                int idx = wpOrder[pos];
                int ry = wpListY + r * WP_WAYPOINT_ROW_H;
                int visX = wpListX + wpListW - 14;
                if (inRect(mouseX, mouseY, visX, ry + 2, 12, WP_WAYPOINT_ROW_H - 6)) {
                    wpToggleVisible(idx);
                } else {
                    wpSelected = idx;
                    wpSelectedId = wpId[idx] == null ? "" : wpId[idx];
                    wpPane = WP_PANE_WAYPOINT;
                    wpField = -1;
                    focusArea = AREA_DETAIL;
                }
                return;
            }
        }
        focusArea = AREA_DETAIL;
    }

    private boolean mouseWaypointPane(int mouseX, int mouseY) {
        for (int f = WP_FIELD_NAME; f <= WP_FIELD_COLOR; f++) {
            if (inRect(mouseX, mouseY, wpFieldX[f], wpFieldY[f], wpFieldW[f], wpFieldH[f])) {
                wpStartEditField(f);
                return true;
            }
        }
        if (inRect(mouseX, mouseY, wpSaveX, wpSaveY, wpSaveW, wpSaveH)) {
            int idx = wpWaypointIndex(wpSelectedId);
            if (idx >= 0) {
                wpPushWaypoint(idx);
                toast("Waypoint saved");
            } else {
                toast("No waypoint selected");
            }
            return true;
        }
        if (inRect(mouseX, mouseY, wpDeleteX, wpDeleteY, wpDeleteW, wpDeleteH)) {
            wpDeleteSelected();
            return true;
        }
        if (inRect(mouseX, mouseY, wpVisX, wpVisY, wpVisW, wpVisH)) {
            int idx = wpWaypointIndex(wpSelectedId);
            if (idx >= 0) {
                wpToggleVisible(idx);
            }
            return true;
        }
        if (inRect(mouseX, mouseY, wpAssignX, wpAssignY, wpAssignW, wpAssignH)) {
            wpCycleWaypointGroup();
            return true;
        }
        return false;
    }

    private boolean mouseWaypointGroupEdit(int mouseX, int mouseY) {
        if (inRect(mouseX, mouseY, wpGroupNameX, wpGroupNameY,
                wpGroupNameW, wpGroupNameH)) {
            wpStartEditField(WP_FIELD_GROUP_NAME);
            return true;
        }
        if (inRect(mouseX, mouseY, wpGroupServerX, wpGroupServerY,
                wpGroupServerW, wpGroupServerH)) {
            wpStartEditField(WP_FIELD_GROUP_SERVER);
            return true;
        }
        if (inRect(mouseX, mouseY, wpGroupVisBtnX, wpGroupVisBtnY,
                wpGroupVisBtnW, wpGroupVisBtnH)) {
            wpGroupDraftVisible = !wpGroupDraftVisible;
            return true;
        }
        if (inRect(mouseX, mouseY, wpGroupDefBtnX, wpGroupDefBtnY,
                wpGroupDefBtnW, wpGroupDefBtnH)) {
            wpGroupDraftDefault = !wpGroupDraftDefault;
            return true;
        }
        if (inRect(mouseX, mouseY, wpGroupSaveX, wpGroupSaveY,
                wpGroupSaveW, wpGroupSaveH)) {
            wpCommitGroupEdit();
            return true;
        }
        if (inRect(mouseX, mouseY, wpGroupCancelX, wpGroupCancelY,
                wpGroupCancelW, wpGroupCancelH)) {
            wpField = -1;
            wpPane = WP_PANE_WAYPOINT;
            wpGroupEditIndex = -1;
            return true;
        }
        return false;
    }

    private boolean mouseWaypointGroupDelete(int mouseX, int mouseY) {
        if (inRect(mouseX, mouseY, wpDelWithX, wpDelWithY, wpDelWithW, wpDelWithH)) {
            wpCommitGroupDelete(true);
            return true;
        }
        if (inRect(mouseX, mouseY, wpDelKeepX, wpDelKeepY, wpDelKeepW, wpDelKeepH)) {
            wpCommitGroupDelete(false);
            return true;
        }
        if (inRect(mouseX, mouseY, wpDelCancelX, wpDelCancelY, wpDelCancelW, wpDelCancelH)) {
            wpPane = WP_PANE_WAYPOINT;
            wpGroupEditIndex = -1;
            return true;
        }
        return false;
    }

    private boolean mouseWaypointTransfer(int mouseX, int mouseY) {
        if (inRect(mouseX, mouseY, wpTransferFieldX, wpTransferFieldY,
                wpTransferFieldW, wpTransferFieldH)) {
            wpStartEditField(WP_FIELD_TRANSFER);
            return true;
        }
        if (inRect(mouseX, mouseY, wpTrImportX, wpTrImportY, wpTrImportW, wpTrImportH)) {
            wpTransferImport();
            return true;
        }
        if (inRect(mouseX, mouseY, wpTrExportX, wpTrExportY, wpTrExportW, wpTrExportH)) {
            wpTransferExport();
            return true;
        }
        if (inRect(mouseX, mouseY, wpTrBackX, wpTrBackY, wpTrBackW, wpTrBackH)) {
            wpField = -1;
            wpPane = WP_PANE_WAYPOINT;
            return true;
        }
        return false;
    }

    /** Typing capture while a waypoint field is active; returns true to swallow the key. */
    private boolean keyWaypointsText(char typedChar, int keyCode) {
        if (selectedTab != TAB_WAYPOINTS || wpField < 0) {
            return false;
        }
        if (keyCode == KEY_ESCAPE) {
            wpField = -1;
            return true;
        }
        if (keyCode == KEY_ENTER) {
            wpCommitField(false);
            return true;
        }
        if (keyCode == KEY_TAB) {
            int field = wpField;
            wpCommitField(false);
            if (field >= WP_FIELD_NAME && field < WP_FIELD_COLOR) {
                wpStartEditField(field + 1);
            } else if (field == WP_FIELD_GROUP_NAME) {
                wpStartEditField(WP_FIELD_GROUP_SERVER);
            } else if (field == WP_FIELD_GROUP_SERVER) {
                wpStartEditField(WP_FIELD_GROUP_NAME);
            } else if (field == WP_FIELD_TRANSFER) {
                wpStartEditField(WP_FIELD_TRANSFER);
            }
            return true;
        }
        int limit = WP_GROUP_MAX_FIELD;
        if (wpField == WP_FIELD_TRANSFER) {
            limit = WP_TRANSFER_MAX;
        } else if (wpField == WP_FIELD_COLOR) {
            limit = 12;
        } else if (wpField == WP_FIELD_X || wpField == WP_FIELD_Y || wpField == WP_FIELD_Z) {
            limit = 14;
        } else if (wpField == WP_FIELD_DIM) {
            limit = 6;
        } else if (wpField == WP_FIELD_GROUP_SERVER) {
            limit = 24;
        }
        if (keyCode == KEY_BACK || keyCode == KEY_DELETE) {
            if (wpEditBuffer != null && wpEditBuffer.length() > 0) {
                wpEditBuffer = wpEditBuffer.substring(0, wpEditBuffer.length() - 1);
            }
            return true;
        }
        if (typedChar >= 32 && typedChar != 127 && typedChar != '|') {
            if (wpEditBuffer == null) {
                wpEditBuffer = "";
            }
            if (wpEditBuffer.length() < limit) {
                wpEditBuffer = wpEditBuffer + typedChar;
            }
        }
        return true;
    }

    private void keyWaypoints(int keyCode) {
        if (wpPane == WP_PANE_GROUP_EDIT) {
            if (keyCode == KEY_ENTER) {
                wpCommitGroupEdit();
            }
            return;
        }
        if (wpPane == WP_PANE_GROUP_DELETE) {
            if (keyCode == KEY_ENTER) {
                wpCommitGroupDelete(true);
            }
            return;
        }
        if (wpPane == WP_PANE_TRANSFER) {
            return;
        }
        if (keyCode == WP_KEY_N) {
            wpCreateWaypoint();
            return;
        }
        if (keyCode == KEY_DELETE) {
            wpDeleteSelected();
            return;
        }
        if (keyCode == KEY_UP || keyCode == KEY_DOWN) {
            if (wpOrderCount == 0) {
                return;
            }
            int pos = -1;
            for (int i = 0; i < wpOrderCount; i++) {
                if (wpOrder[i] == wpSelected) {
                    pos = i;
                    break;
                }
            }
            if (pos < 0) {
                pos = 0;
            } else {
                pos += keyCode == KEY_UP ? -1 : 1;
            }
            pos = clampInt(pos, 0, wpOrderCount - 1);
            int idx = wpOrder[pos];
            wpSelected = idx;
            wpSelectedId = wpId[idx] == null ? "" : wpId[idx];
            int view = Math.max(1, wpListVisibleRows);
            if (pos < wpListScroll) {
                wpListScroll = pos;
            } else if (pos >= wpListScroll + view) {
                wpListScroll = pos - view + 1;
            }
            return;
        }
        if (keyCode == KEY_ENTER && wpWaypointIndex(wpSelectedId) >= 0) {
            wpStartEditField(WP_FIELD_NAME);
        }
    }

    /** Esc inside the waypoint pane modes (field Esc is swallowed earlier). */
    private boolean keyWaypointsEscape() {
        if (wpPane == WP_PANE_GROUP_EDIT || wpPane == WP_PANE_GROUP_DELETE
                || wpPane == WP_PANE_TRANSFER) {
            wpField = -1;
            wpPane = WP_PANE_WAYPOINT;
            wpGroupEditIndex = -1;
            return true;
        }
        return false;
    }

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
     * selected name in the hub. Geometry follows Lunar's 480 px wheel (research/78 section 5):
     * outer 240, hole 97, 8 x 45 degrees from -112.5. Page 0 shows the eight equipped slots;
     * later pages browse the table 8 at a time. The hovered wedge is filled by clipping each
     * ring run to the sector's angular interval; the drag target gets a second, lighter pass.
     */
    private void drawEmoteWheel() {
        if (this.q == null) {
            return;
        }
        int cx = wheelCenterX;
        int cy = wheelCenterY;
        int r = wheelRadius;
        int ri = wheelHoleRadius;
        if (r < 8 || ri >= r) {
            return;
        }
        fill(0, 0, this.l, this.m, 0x99101418);
        int base = 0xE0181C24;
        int selectedFill = 0xC05788D2;
        int dragFill = 0x50FFFFFF;
        for (int dy = -r; dy <= r; dy++) {
            int wo = isqrt(r * r - dy * dy);
            int wi = Math.abs(dy) <= ri ? isqrt(ri * ri - dy * dy) : 0;
            if (wo <= wi) {
                continue;
            }
            fill(cx - wo, cy + dy, wo - wi, 1, base);
            fill(cx + wi, cy + dy, wo - wi, 1, base);
            if (wheelSector >= 0 && wheelSector < EMOTE_SECTORS) {
                drawWheelWedgeRow(wheelSector, dy, cx, cy, wo, wi, selectedFill);
            }
            if (wheelDragTo >= 0 && wheelDragTo != wheelSector && wheelDragTo < EMOTE_SECTORS) {
                drawWheelWedgeRow(wheelDragTo, dy, cx, cy, wo, wi, dragFill);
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
        int labelR = r * WHEEL_LABEL_RADIUS / WHEEL_DESIGN_OUTER;
        int nameR = Math.max(ri + 2, r * 62 / 100);
        int maxLabel = Math.max(8, (int) (Math.toRadians(45.0) * nameR) - 2);
        int hovered = -1;
        for (int k = 0; k < EMOTE_SECTORS; k++) {
            int emote = wheelPageEmote(k);
            double phi = Math.toRadians(k * 45.0 - 90.0);
            int nx = cx + (int) Math.round(labelR * Math.cos(phi));
            int ny = cy + (int) Math.round(labelR * Math.sin(phi));
            String number = String.valueOf(k + 1);
            this.q.a(number, nx - this.q.a(number) / 2, ny - fh / 2,
                    k == wheelSector ? WHITE : TEXT_DISABLED);
            if (emote >= 0 && wheelIsEquipped(emote)) {
                fill(nx + 5, ny - 1, 3, 3, ACCENT_LIGHT);
            }
            String name = emote >= 0 && emoteNames[emote] != null ? emoteNames[emote] : "-";
            int lx = cx + (int) Math.round(nameR * Math.cos(phi));
            int ly = cy + (int) Math.round(nameR * Math.sin(phi));
            String label = fit(name, maxLabel);
            this.q.a(label, lx - this.q.a(label) / 2, ly - fh / 2,
                    emote < 0 ? TEXT_DISABLED : (k == wheelSector ? WHITE : TEXT_DIM));
            if (k == wheelSector) {
                hovered = emote;
            }
        }
        String hubName = hovered >= 0 && emoteNames[hovered] != null
                ? emoteNames[hovered] : "Hold V";
        int hubW = Math.max(8, ri * 2 - 10);
        String hub = fit(hubName, hubW);
        this.q.a(hub, cx - this.q.a(hub) / 2, cy - fh - 1,
                hovered >= 0 ? TEXT : TEXT_DISABLED);
        String page = fit("Page " + (wheelPage + 1) + "/" + wheelPageCount(), hubW);
        this.q.a(page, cx - this.q.a(page) / 2, cy + 1, TEXT_DIM);
        String hint = fit(wheelPage == 0 ? "click play - drag swap" : "click equip", hubW);
        this.q.a(hint, cx - this.q.a(hint) / 2, cy + fh + 3, TEXT_DISABLED);
    }

    /** Fills one ring row of a wedge; {@code wo}/{@code wi} are the outer/inner half-widths. */
    private void drawWheelWedgeRow(int sector, int dy, int cx, int cy, int wo, int wi,
            int argb) {
        computeWheelRow(sector, dy);
        if (wheelRowHi <= wheelRowLo) {
            return;
        }
        int a = Math.max(cx - wo, wheelRowLo);
        int b = Math.min(cx - wi, wheelRowHi);
        if (b > a) {
            fill(a, cy + dy, b - a, 1, argb);
        }
        a = Math.max(cx + wi, wheelRowLo);
        b = Math.min(cx + wo, wheelRowHi);
        if (b > a) {
            fill(a, cy + dy, b - a, 1, argb);
        }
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
        boolean canHold = !failed && !capturingKey && !searchFocused && !optionSearchFocused
                && !profileEditing && !pickerHexEditing
                && textOption < 0 && dropdownOption < 0 && chatTabEditField < 0;
        boolean held = canHold && Keyboard.isKeyDown(KEY_V);
        if (held) {
            if (!wheelActive) {
                wheelActive = true;
                wheelSector = -1;
                wheelPage = 0;
                wheelDragFrom = -1;
                wheelDragTo = -1;
                wheelClicked = false;
            }
            wheelSector = wheelSectorAt(mouseX, mouseY);
        } else if (wheelActive) {
            int sector = wheelSector;
            wheelActive = false;
            wheelSector = -1;
            wheelDragFrom = -1;
            wheelDragTo = -1;
            // Lunar plays the hovered slot when the wheel key is released; a click during
            // the hold already played, so only the plain release path fires here.
            if (!wheelClicked && wheelPage == 0 && sector >= 0) {
                playWheelEmote(wheelPageEmote(sector));
            }
        }
    }

    /** Emote index shown in one wheel segment for the current page, or -1 when empty. */
    private int wheelPageEmote(int segment) {
        if (segment < 0 || segment >= WHEEL_SLOTS) {
            return -1;
        }
        if (wheelPage == 0) {
            return emoteIndexById(wheelSlotIds[segment]);
        }
        int index = (wheelPage - 1) * WHEEL_SLOTS + segment;
        return index < emoteCount ? index : -1;
    }

    private int wheelPageCount() {
        if (emoteCount <= 0) {
            return 1;
        }
        return 1 + (emoteCount + WHEEL_SLOTS - 1) / WHEEL_SLOTS;
    }

    private void wheelPageStep(int direction) {
        wheelPage = clampInt(wheelPage + direction, 0, Math.max(0, wheelPageCount() - 1));
    }

    private int emoteIndexById(String id) {
        if (id == null) {
            return -1;
        }
        for (int i = 0; i < emoteCount; i++) {
            if (id.equals(emoteIds[i])) {
                return i;
            }
        }
        return -1;
    }

    private int wheelSlotOfId(String id) {
        if (id == null) {
            return -1;
        }
        for (int i = 0; i < WHEEL_SLOTS; i++) {
            if (id.equals(wheelSlotIds[i])) {
                return i;
            }
        }
        return -1;
    }

    private boolean wheelIsEquipped(int emote) {
        return emote >= 0 && emote < emoteCount && wheelSlotOfId(emoteIds[emote]) >= 0;
    }

    /** Plays through the edit ring path the Rust side already drains. */
    private void playWheelEmote(int emote) {
        if (emote < 0 || emote >= emoteCount || emoteIds[emote] == null) {
            return;
        }
        OjbsHelper.addModEdit("emote", "wheel", emoteIds[emote]);
        toast("Playing " + (emoteNames[emote] == null ? emoteIds[emote] : emoteNames[emote]));
    }

    /** Puts an emote in a slot, swapping with the slot the emote already occupied. */
    private void equipWheelSlot(int slot, int emote) {
        if (slot < 0 || slot >= WHEEL_SLOTS || emote < 0 || emote >= emoteCount
                || emoteIds[emote] == null) {
            return;
        }
        String id = emoteIds[emote];
        int existing = wheelSlotOfId(id);
        String previous = wheelSlotIds[slot];
        wheelSlotIds[slot] = id;
        if (existing >= 0 && existing != slot) {
            wheelSlotIds[existing] = previous;
            if (previous != null) {
                OjbsHelper.addModEdit("emote", "slot" + (existing + 1), previous);
            }
        }
        OjbsHelper.addModEdit("emote", "slot" + (slot + 1), id);
        toast("Slot " + (slot + 1) + ": "
                + (emoteNames[emote] == null ? id : emoteNames[emote]));
    }

    private void swapWheelSlots(int a, int b) {
        if (a < 0 || b < 0 || a >= WHEEL_SLOTS || b >= WHEEL_SLOTS || a == b) {
            return;
        }
        String tmp = wheelSlotIds[a];
        wheelSlotIds[a] = wheelSlotIds[b];
        wheelSlotIds[b] = tmp;
        if (wheelSlotIds[a] != null) {
            OjbsHelper.addModEdit("emote", "slot" + (a + 1), wheelSlotIds[a]);
        }
        if (wheelSlotIds[b] != null) {
            OjbsHelper.addModEdit("emote", "slot" + (b + 1), wheelSlotIds[b]);
        }
    }

    private void wheelMousePress(int mouseX, int mouseY, int mouseButton) {
        if (mouseButton != 0) {
            return;
        }
        int segment = wheelSectorAt(mouseX, mouseY);
        wheelClicked = segment >= 0;
        wheelDragFrom = segment;
        wheelDragTo = segment;
    }

    private void wheelMouseRelease(int mouseX, int mouseY) {
        int from = wheelDragFrom;
        wheelDragFrom = -1;
        wheelDragTo = -1;
        if (from < 0) {
            return;
        }
        int to = wheelSectorAt(mouseX, mouseY);
        if (to < 0) {
            return;
        }
        if (wheelPage == 0) {
            if (from == to) {
                playWheelEmote(wheelPageEmote(from));
            } else {
                swapWheelSlots(from, to);
            }
        } else {
            equipWheelSlot(to, wheelPageEmote(from));
        }
    }

    /** Sector under the mouse: 0 is up, then clockwise; -1 inside the hole or outside. */
    private int wheelSectorAt(int mouseX, int mouseY) {
        if (wheelRadius <= 0) {
            return -1;
        }
        int dx = mouseX - wheelCenterX;
        int dy = mouseY - wheelCenterY;
        long distSq = (long) dx * dx + (long) dy * dy;
        if (distSq < (long) wheelHoleRadius * wheelHoleRadius
                || distSq > (long) wheelRadius * wheelRadius) {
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
        int pw = Math.min(PANEL_W_REF, screenW - 16);
        int ph = Math.min(PANEL_H_REF, screenH - 16);
        if (pw < 320 || ph < 180) {
            pw = screenW;
            ph = screenH;
        }
        panelW = Math.max(40, pw);
        panelH = Math.max(40, ph);
        panelX = (screenW - panelW) / 2;
        panelY = (screenH - panelH) / 2;

        headerH = Math.min(HEADER_H, Math.max(10, panelH / 3));
        boolean profileTab = usesProfileRail();
        footerH = profileTab ? 0 : Math.min(FOOTER_H, Math.max(8, panelH / 5));
        bodyY = panelY + headerH + 1;
        bodyH = Math.max(0, panelH - headerH - footerH - 1);
        footerY = panelY + panelH - footerH;

        if (profileTab) {
            // Lunar root (research/52 3.2): 105 px profile rail, content at
            // (x+110, y+42, w-115, h-48).
            railW = Math.min(RAIL_W, Math.max(40, panelW / 2));
            railX = panelX;
            railY = panelY + PROFILE_TOP;
            railH = Math.max(0, panelH - PROFILE_LIST_H_OFF);
            contentX = panelX + CONTENT_X_OFF;
            contentY = panelY + CONTENT_Y_OFF;
            contentW = Math.max(1, panelW - CONTENT_W_OFF);
            contentH = Math.max(0, panelH - CONTENT_H_OFF);
            layoutProfileRail();
        } else {
            int railMin = Math.min(RAIL_W, Math.max(40, panelW / 2));
            railW = Math.min(railMin, panelW / 3 + 10);
            if (selectedTab == TAB_HUD) {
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
        }

        tabH = Math.min(TAB_H, Math.max(8, headerH - 4));
        tabY = panelY + (headerH - tabH) / 2;
        closeW = CLOSE_SIZE;
        closeH = CLOSE_SIZE;
        closeX = panelX + panelW - CLOSE_RIGHT;
        closeY = panelY + CLOSE_TOP;
        if (closeY + closeH > panelY + headerH) {
            closeY = panelY + Math.max(0, (headerH - closeH) / 2);
        }

        // 125: the strip is Lunar's root three (MODS / SETTINGS / WAYPOINTS); every other page
        // lives under the overflow box, so no label is ever truncated to fit.
        for (int i = 0; i < TABS.length; i++) {
            tabW[i] = 0;
        }
        int available = Math.max(40, panelW - 8 - CLOSE_RIGHT);
        tabTracked = true;
        int total = tabStripWidth();
        if (total > available) {
            tabTracked = false;
            total = tabStripWidth();
        }
        if (total > available) {
            int sum = 0;
            for (int i = 0; i < TABS.length; i++) {
                if (tabInStrip(i) && tabVisible(i)) {
                    sum += tabW[i];
                }
            }
            for (int i = 0; i < TABS.length; i++) {
                if (tabInStrip(i) && tabVisible(i)) {
                    tabW[i] = Math.max(10, tabW[i] * available / Math.max(1, sum));
                }
            }
        }
        tabStartX = panelX + Math.max(4, (panelW - tabStripWidth()) / 2);
        int tx = tabStartX;
        for (int i = 0; i < TABS.length; i++) {
            if (!tabInStrip(i) || !tabVisible(i)) {
                continue;
            }
            tabX[i] = tx;
            tx += tabW[i] + TAB_GAP;
        }
        tabOverflowX = tx;
        tabOverflowW = this.q != null ? this.q.a("...") + TAB_PAD_X : 24;
        int limit = panelX + panelW - CLOSE_RIGHT - 4;
        if (tabOverflowX + tabOverflowW > limit) {
            tabOverflowW = Math.max(10, limit - tabOverflowX);
        }
        // Overflow dropdown geometry: one 12 px row per page not in the strip.
        int widest = 40;
        int rows = 0;
        for (int i = 0; i < TABS.length; i++) {
            overflowRowY[i] = -1;
            if (tabInStrip(i) || !tabVisible(i)) {
                continue;
            }
            widest = Math.max(widest, this.q != null
                    ? this.q.a(letterSpace(TABS[i].toUpperCase(java.util.Locale.ROOT))) + 16 : 40);
            rows++;
        }
        overflowPanelW = Math.min(widest, Math.max(10, panelX + panelW - 4 - tabOverflowX));
        overflowPanelY = tabY + tabH + 2;
        overflowPanelH = rows * TAB_OVERFLOW_ROW + 4;
        int orow = 0;
        for (int i = 0; i < TABS.length; i++) {
            if (tabInStrip(i) || !tabVisible(i)) {
                continue;
            }
            overflowRowY[i] = overflowPanelY + 2 + orow * TAB_OVERFLOW_ROW;
            orow++;
        }
    }

    /** Strip width including the overflow box; also refills tabW from the current labels. */
    private int tabStripWidth() {
        int total = 0;
        int count = 0;
        for (int i = 0; i < TABS.length; i++) {
            if (!tabInStrip(i) || !tabVisible(i)) {
                continue;
            }
            tabW[i] = this.q != null ? this.q.a(tabLabel(i)) + TAB_PAD_X : 30;
            total += tabW[i];
            count++;
        }
        total += Math.max(1, count) * TAB_GAP;
        total += this.q != null ? this.q.a("...") + TAB_PAD_X : 24;
        return total;
    }

    /** Lunar's root strip: MODS / SETTINGS / WAYPOINTS (research/125 section 2). */
    private boolean tabInStrip(int index) {
        return index == TAB_MODS || index == TAB_SETTINGS || index == TAB_WAYPOINTS;
    }

    private String tabLabel(int index) {
        String text = TABS[index].toUpperCase(java.util.Locale.ROOT);
        return tabTracked ? letterSpace(text) : text;
    }

    /** Tabs that draw the Lunar root: profile rail on the left, content on the right. */
    private boolean usesProfileRail() {
        return selectedTab == TAB_MODS || selectedTab == TAB_SETTINGS
                || selectedTab == TAB_WAYPOINTS || selectedTab == TAB_STAFF;
    }

    private boolean tabVisible(int index) {
        return index != TAB_STAFF || staffTabVisible;
    }

    /**
     * Profile rail geometry (research/52 3.2): list panel (0, y+42, 105, h-70) radius 8,
     * a footer panel of buttons, and the edit-HUD-layout button under it.
     */
    private void layoutProfileRail() {
        profileListX = panelX;
        profileListY = panelY + PROFILE_TOP;
        profileListW = Math.min(RAIL_W, panelW);
        profileListH = Math.max(0, panelH - PROFILE_LIST_H_OFF);
        int bottom = panelY + panelH;
        profileBtnX = panelX + 2;
        hudEditBtnW = Math.max(20, Math.min(RAIL_W, panelW) - 4);
        profileBtnShareY = bottom - 46;
        profileBtnSaveY = bottom - 30;
        hudEditBtnY = bottom - 14;
        if (profileCount == 0) {
            profileNames[0] = OjbsHelper.getProfileName();
            if (profileNames[0] == null || profileNames[0].length() == 0) {
                profileNames[0] = "Default";
            }
            profileCount = 1;
            profileIndex = 0;
        }
        profileIndex = clampInt(profileIndex, 0, profileCount - 1);
    }

    private void layoutRail() {
        if (this.q == null) {
            return;
        }
        if (selectedTab == TAB_MODS) {
            layoutModsTab();
            return;
        }
        if (selectedTab == TAB_SETTINGS) {
            layoutSettingsTab();
            return;
        }
        if (selectedTab == TAB_STAFF) {
            layoutStaffTab();
            return;
        }
        if (selectedTab == TAB_WAYPOINTS) {
            layoutWaypointsTab();
            return;
        }
        if (selectedTab == TAB_WEBUI) {
            layoutWebUiTab();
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

        chipActiveCount = 4;
        int cx = x;
        int cy = y;
        for (int i = 0; i < chipActiveCount; i++) {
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

    /** Toolbar row (chips, layout/sort icons, search) and card viewport of the Mods tab. */
    private void layoutModsTab() {
        int x = contentX;
        int y = contentY;
        int w = contentW;
        chipActiveCount = categoryChipCount;
        chipTracked = true;
        int gap = 4;
        int rowY = y + 1;
        int searchMin = 60;
        int iconRoom = 14 + 4 + 14;   // layout + sort glyphs after the chips
        int chipTotal = chipRowWidth() + gap * Math.max(0, chipActiveCount - 1);
        if (chipTotal + iconRoom + gap + searchMin > w) {
            chipTracked = false;
            chipTotal = chipRowWidth() + gap * Math.max(0, chipActiveCount - 1);
        }
        int availChips = Math.max(48, w - iconRoom - gap - searchMin);
        int cx = x;
        for (int i = 0; i < chipActiveCount; i++) {
            int cw = this.q.a(chipDisplayLabel(i)) + 16;
            if (chipTotal > availChips) {
                cw = Math.max(14, cw * availChips / Math.max(1, chipTotal));
            }
            chipX[i] = cx;
            chipY[i] = rowY;
            chipW[i] = cw;
            cx += cw + gap;
        }
        // Lunar's order: nine-dot layout, then the sort arrows, then the search field.
        layoutBtnX = cx;
        layoutBtnY = rowY;
        layoutBtnW = 14;
        layoutBtnH = CHIP_H;
        sortX = layoutBtnX + 18;
        sortY = rowY;
        sortW = 14;
        sortH = CHIP_H;
        searchH = SEARCH_H;
        int searchRight = x + w;
        searchW = Math.min(114, Math.max(0, searchRight - (sortX + 18) - 4));
        searchX = searchRight - searchW;
        searchY = rowY;
        int cardsTop = rowY + CHIP_H + 7;
        cardAreaX = x;
        cardAreaY = cardsTop;
        cardAreaW = w;
        cardAreaH = Math.max(0, contentY + contentH - cardsTop);
    }

    private int chipRowWidth() {
        int sum = 0;
        for (int i = 0; i < chipActiveCount; i++) {
            sum += this.q.a(chipDisplayLabel(i)) + 16;
        }
        return sum;
    }

    /** Settings shell: three page tabs in the nested header, then the option viewport. */
    private void layoutSettingsTab() {
        if (this.q == null) {
            return;
        }
        int x = contentX;
        int y = contentY;
        int w = contentW;
        int h = contentH;
        chipActiveCount = SETTINGS_CATS.length;
        int total = 0;
        for (int i = 0; i < chipActiveCount; i++) {
            chipW[i] = this.q.a(SETTINGS_CATS[i]) + TAB_PAD_X;
            total += chipW[i];
        }
        total += Math.max(0, chipActiveCount - 1) * CHIP_GAP;
        int available = Math.max(40, w - 32);   // leave the close slot at w-24 free
        if (total > available && total > 0) {
            for (int i = 0; i < chipActiveCount; i++) {
                chipW[i] = Math.max(10, chipW[i] * available / total);
            }
            total = 0;
            for (int i = 0; i < chipActiveCount; i++) {
                total += chipW[i];
            }
            total += Math.max(0, chipActiveCount - 1) * CHIP_GAP;
        }
        int cx = x + Math.max(0, (w - total) / 2);
        int cy = y + SETTINGS_TAB_TOP;
        for (int i = 0; i < chipActiveCount; i++) {
            chipX[i] = cx;
            chipY[i] = cy;
            cx += chipW[i] + CHIP_GAP;
        }
        int pageTop = y + SETTINGS_HEADER_H + 4;
        // Page header: title left, option search right (100x14 like the detail pane).
        optSearchH = OPT_SEARCH_H;
        optSearchW = Math.min(OPT_SEARCH_W, Math.max(0, w - 12));
        optSearchX = x + w - 6 - optSearchW;
        optSearchY = pageTop + 1;
        if (settingsChip == SETTINGS_CHAT) {
            // Two sub-chips (OPTIONS / TABS) on a second header row, under the title.
            chatSubY = pageTop + SETTINGS_TITLE_H;
            int sx = x + 6;
            for (int i = 0; i < CHAT_SUB_COUNT; i++) {
                chatSubW[i] = this.q.a(CHAT_SUB_LABELS[i]) + 10;
                chatSubX[i] = sx;
                sx += chatSubW[i] + 4;
            }
        }
        settingsOptionsTop = pageTop + SETTINGS_TITLE_H + 4;
        if (settingsChip == SETTINGS_CHAT) {
            settingsOptionsTop = chatSubY + CHIP_H + 4;
        }
        int reserve = 12; // source note at the bottom
        if (settingsChip == 0) {
            reserve += 12 + (OjbsHelper.SETTING_COUNT + 1) / 2 * OPTION_ROW_H;
        }
        if (settingsChip == 2) {
            probeVanillaBinds();
            int rows = vanillaAvailable ? Math.min(5, vanillaBindCount) : 1;
            reserve += 11 + rows * 9;
        }
        if (settingsChip == SETTINGS_CHAT && chatPage == CHAT_PAGE_TABS) {
            reserve += CHAT_TAB_BAR_H + 4;
        }
        settingsOptionsBottom = y + h - reserve;
        if (settingsOptionsBottom < settingsOptionsTop) {
            settingsOptionsBottom = settingsOptionsTop;
        }
        if (settingsChip == SETTINGS_CHAT) {
            layoutChatTabEditor(x, w);
        }
        settingsMenuTop = settingsOptionsBottom + 4;
        // The four menu-local settings stay on the General page, two columns.
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            if (settingsChip != 0) {
                settingX[i] = -1;
                settingY[i] = -1;
                settingW[i] = 0;
                continue;
            }
            int col = i % 2;
            int row = i / 2;
            settingX[i] = x + col * (w / 2);
            settingY[i] = settingsMenuTop + 10 + row * OPTION_ROW_H;
            settingW[i] = w / 2;
        }
    }

    /** Tab-editor rows inside the settings viewport plus the six-button action bar. */
    private void layoutChatTabEditor(int x, int w) {
        if (this.q == null) {
            return;
        }
        chatTabListTop = settingsOptionsTop;
        chatTabListBottom = settingsOptionsBottom;
        int count = OjbsHelper.getChatTabCount();
        chatTabSel = clampInt(chatTabSel, 0, Math.max(0, count - 1));
        int rows = Math.max(1, (chatTabListBottom - chatTabListTop) / CHAT_TAB_ROW_H);
        chatTabScroll = clampInt(chatTabScroll, 0, Math.max(0, count - rows));
        if (chatTabSel < chatTabScroll) {
            chatTabScroll = chatTabSel;
        } else if (chatTabSel >= chatTabScroll + rows) {
            chatTabScroll = chatTabSel - rows + 1;
        }
        for (int i = 0; i < OjbsHelper.CHAT_MAX_TABS; i++) {
            chatTabRowY[i] = -1;
        }
        for (int r = 0; r < rows; r++) {
            int index = chatTabScroll + r;
            if (index >= count) {
                break;
            }
            chatTabRowY[index] = chatTabListTop + r * CHAT_TAB_ROW_H;
        }
        chatTabBarY = settingsOptionsBottom + 2;
        int gap = 3;
        int total = gap * (CHAT_TAB_BTN_COUNT - 1);
        for (int i = 0; i < CHAT_TAB_BTN_COUNT; i++) {
            chatTabBtnW[i] = this.q.a(CHAT_TAB_BTN_LABELS[i]) + 8;
            total += chatTabBtnW[i];
        }
        int available = Math.max(1, w - 12);
        if (total > available && total > 0) {
            for (int i = 0; i < CHAT_TAB_BTN_COUNT; i++) {
                chatTabBtnW[i] = Math.max(8, chatTabBtnW[i] * available / total);
            }
        }
        int bx = x + 6;
        for (int i = 0; i < CHAT_TAB_BTN_COUNT; i++) {
            chatTabBtnX[i] = bx;
            bx += chatTabBtnW[i] + gap;
        }
        chatTabBarX = x + 6;
    }

    private void layoutLists() {
        if (this.q == null) {
            listVisibleRows = 0;
            return;
        }
        if (selectedTab == TAB_COSMETICS) {
            layoutCosmetics();
            return;
        }
        if (selectedTab == TAB_MODS) {
            layoutCards();
            return;
        }
        if (selectedTab == TAB_WAYPOINTS) {
            return;
        }
        if (listTop < 0 || listBottom < listTop) {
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

    /** Card grid viewport: 3 columns (125), the card narrowed before a column is dropped. */
    private void layoutCards() {
        cardCols = CARD_COLS;
        // 125 section 5: keep the 4 px scrollbar gutter clear so cards never run under the
        // thumb when the grid is tight.
        int gridW = Math.max(1, cardAreaW - 4);
        int usable = Math.max(1, gridW - (cardCols - 1) * CARD_GAP);
        cardW = Math.max(56, Math.min(CARD_W, usable / cardCols));
        if (cardW * cardCols + (cardCols - 1) * CARD_GAP > gridW) {
            cardCols = Math.max(1, (gridW + CARD_GAP) / (cardW + CARD_GAP));
        }
        int cardH = cardCompact ? CARD_H_COMPACT : CARD_H;
        cardVisibleRows = Math.max(0, (cardAreaH + CARD_GAP) / (cardH + CARD_GAP));
        cardRowCount = (visibleCount + cardCols - 1) / cardCols;
        cardScroll = clampInt(cardScroll, 0, Math.max(0, cardRowCount - cardVisibleRows));
        for (int i = 0; i < modCount; i++) {
            cardX[i] = -1;
            cardY[i] = -1;
        }
        for (int r = 0; r < cardVisibleRows; r++) {
            int row = cardScroll + r;
            for (int c = 0; c < cardCols; c++) {
                int vi = row * cardCols + c;
                if (vi >= visibleCount) {
                    break;
                }
                int index = visible[vi];
                cardX[index] = cardAreaX + c * (cardW + CARD_GAP);
                cardY[index] = cardAreaY + r * (cardH + CARD_GAP);
            }
        }
    }

    private void layoutOptions() {
        boolean settings = selectedTab == TAB_SETTINGS;
        if (!settings && selectedTab != TAB_MODS && selectedTab != TAB_HUD
                && selectedTab != TAB_WAYPOINTS && selectedTab != TAB_STAFF) {
            return;
        }
        ensureOptFilter();
        if (settings) {
            if (settingsOptionsTop < 0) {
                return;
            }
            optionTop = settingsOptionsTop;
            optionBottom = settingsOptionsBottom;
        } else {
            if (selectedMod >= 0 && selectedMod < modCount) {
                optDescHeight = wrapInto(detailMeta(), Math.max(1, contentW - 12), wrapScratch) * 8 + 4;
            }
            optionTop = contentY + 27 + optDescHeight;
            optionBottom = contentY + contentH;
        }
        if ((!settings && (selectedMod < 0 || selectedMod >= modCount)) || optionBottom <= optionTop) {
            optVisibleRows = 0;
            optPackRowCount = 0;
            for (int i = 0; i < optCount; i++) {
                optRowY[i] = -1;
                optRowIndex[i] = -1;
            }
            return;
        }
        // Pack rows: half options pair into two columns of w/2; full options take a row.
        // Every option's height is known here: an open colour is 80, an open list up to 140.
        for (int k = 0; k < optFilterCount; k++) {
            int i = optFilter[k];
            optRowH[i] = optionHeight(i);
        }
        int rowCount = 0;
        int pendingHalf = -1;
        for (int k = 0; k < optFilterCount && rowCount < optPackRowA.length; k++) {
            int i = optFilter[k];
            if (isHalfOption(i)) {
                if (pendingHalf >= 0) {
                    optPackRowA[rowCount] = pendingHalf;
                    optPackRowB[rowCount] = i;
                    rowCount++;
                    pendingHalf = -1;
                } else {
                    pendingHalf = i;
                }
            } else {
                if (pendingHalf >= 0) {
                    optPackRowA[rowCount] = pendingHalf;
                    optPackRowB[rowCount] = -1;
                    rowCount++;
                    pendingHalf = -1;
                }
                if (rowCount >= optPackRowA.length) {
                    break;
                }
                optPackRowA[rowCount] = i;
                optPackRowB[rowCount] = -1;
                rowCount++;
            }
        }
        if (pendingHalf >= 0 && rowCount < optPackRowA.length) {
            optPackRowA[rowCount] = pendingHalf;
            optPackRowB[rowCount] = -1;
            rowCount++;
        }
        optPackRowCount = rowCount;
        // Variable row heights: optScroll is in rows, the visible count is walked forward,
        // and the maximum scroll is walked from the end so the last row is always reachable.
        int available = Math.max(0, optionBottom - optionTop);
        optMaxScroll = 0;
        int tail = 0;
        for (int r = optPackRowCount - 1; r >= 0; r--) {
            int rh = packRowHeight(r);
            if (tail + rh > available && tail > 0) {
                break;
            }
            tail += rh;
            optMaxScroll = r;
        }
        if (optPackRowCount == 0) {
            optMaxScroll = 0;
        }
        optScroll = clampInt(optScroll, 0, optMaxScroll);
        int visible = 0;
        int walk = 0;
        for (int r = optScroll; r < optPackRowCount; r++) {
            int rh = packRowHeight(r);
            if (walk + rh > available && visible > 0) {
                break;
            }
            walk += rh;
            visible++;
        }
        optVisibleRows = visible;
        if (optFilterCount == 0) {
            optCursor = 0;
        } else if (!isFiltered(optCursor) || optHeader[optCursor]) {
            optCursor = optFilter[nearestSelectable(0)];
        }
        for (int i = 0; i < optCount; i++) {
            optRowY[i] = -1;
            optRowIndex[i] = -1;
            optCol[i] = 0;
        }
        int drawY = optionTop;
        for (int r = 0; r < optPackRowCount; r++) {
            int a = optPackRowA[r];
            int b = optPackRowB[r];
            int rh = packRowHeight(r);
            boolean two = b >= 0;
            if (a >= 0) {
                optRowIndex[a] = r;
                optCol[a] = 0;
            }
            if (b >= 0) {
                optRowIndex[b] = r;
                optCol[b] = 1;
            }
            if (r >= optScroll && r < optScroll + optVisibleRows) {
                int y = drawY;
                if (a >= 0) {
                    placeOption(a, contentX, y, two ? contentW / 2 : contentW);
                }
                if (b >= 0) {
                    placeOption(b, contentX + contentW / 2, y, contentW / 2);
                }
            }
            drawY += rh;
        }
        if (dropdownOption >= 0) {
            positionDropdown(dropdownOption);
        }
        if (pickerOption >= 0 && pickerOption < optCount && optRowY[pickerOption] >= 0) {
            layoutColorPicker(pickerOption);
        } else if (pickerOption >= 0) {
            pickerOption = -1;
            pickerDrag = 0;
        }
        if (selectedTab == TAB_HUD && hudEditMode) {
            hudLayout();
        }
    }

    private int packRowHeight(int row) {
        int a = optPackRowA[row];
        int b = optPackRowB[row];
        int h = a >= 0 ? optRowH[a] : OPTION_ROW_H;
        if (b >= 0) {
            h = Math.max(h, optRowH[b]);
        }
        return h;
    }

    /** Row height of one option: leaf 14, open colour 80, open collection up to 140. */
    private int optionHeight(int i) {
        if (optType[i] == TYPE_COLOR) {
            return pickerOption == i ? PICKER_EXPANDED_H : PICKER_COLLAPSED_H;
        }
        if (isCollectionType(i)) {
            return optExpand[i] ? collectionHeight(i) : OPTION_ROW_H;
        }
        if (isExpandableToggle(i) && optTreeOpen[i]) {
            // ExpandableListOptionWidget: child height + 7. The children are their own
            // rows here, so the 7 is the pad under the header.
            return OPTION_ROW_H + EXPAND_CHILD_PAD;
        }
        return OPTION_ROW_H;
    }

    private int collectionHeight(int i) {
        int rows = Math.min(10, Math.max(1, collectionRowCount(i)));
        if (isScrollStyleCollection(i)) {
            return Math.min(LIST_MAX_H, rows * LIST_ROW_H + 2);
        }
        return Math.min(LIST_MAX_H, 17 + rows * LIST_ROW_H + 2);
    }

    private int collectionRowCount(int i) {
        if (optType[i] == TYPE_MULTI_SELECT) {
            return csvCount(optDefault[i]);
        }
        if (optType[i] == TYPE_MAP) {
            return mapEntryCount(optValue[i]);
        }
        return csvCount(optValue[i]);
    }

    private static int csvCount(String csv) {
        if (csv == null || csv.length() == 0) {
            return 0;
        }
        int n = 0;
        String[] parts = csv.split(",");
        for (int k = 0; k < parts.length; k++) {
            if (parts[k].trim().length() > 0) {
                n++;
            }
        }
        return n;
    }

    private void placeOption(int i, int x, int y, int w) {
        // Dotted-key nesting indents the whole cell (15 px per level); the row keeps its
        // pack slot, the widget just lives inside the narrower cell.
        int indent = Math.min(optDepth[i] * DETAIL_INDENT, Math.max(0, w / 2));
        optRowY[i] = y;
        optCellX[i] = x + indent;
        optCellW[i] = w - indent;
        layoutOptionWidget(i, x + indent, y, w - indent);
        if (i == pickerOption) {
            // The full picker grid is 338 wide (two saved-swatch columns end at +336).
            // Widen its cell up to the content edge so the swatches never clip.
            int limit = Math.max(0, contentX + contentW - optCellX[i]);
            int minW = Math.min(PICKER_MIN_W, limit);
            if (optCellW[i] < minW) {
                optCellW[i] = minW;
                layoutOptionWidget(i, optCellX[i], y, minW);
            }
        }
    }

    /**
     * Half-width options pair into two columns. Lunar derives it from the display flag:
     * toggles (collapsed) and the tri-state group are half, an expanded toggle is full,
     * and every other widget - enum, keybind, collection, sound - is full width.
     */
    private boolean isHalfOption(int i) {
        if (isExpandableToggle(i) && optTreeOpen[i]) {
            return false;
        }
        if (optType[i] == TYPE_SOUND) {
            return false;
        }
        return optType[i] == TYPE_BOOLEAN || optType[i] == TYPE_TRI_STATE;
    }

    /** Option filter: label or key contains the query, in table order. */
    private void ensureOptFilter() {
        if (!optFilterDirty) {
            return;
        }
        optFilterDirty = false;
        optFilterCount = 0;
        if (optionQuery.length() == 0) {
            for (int i = 0; i < optCount && optFilterCount < optFilter.length; i++) {
                // A collapsed expandable toggle hides its descendants; a search query
                // ignores the tree so a match under a closed parent is still reachable.
                if (treeRowVisible(i)) {
                    optFilter[optFilterCount++] = i;
                }
            }
            return;
        }
        // Mark matches, then keep a section header only when its section has one.
        for (int i = 0; i < optCount; i++) {
            optKeep[i] = !optHeader[i] && (containsIgnoreCase(optLabel[i], optionQuery)
                    || containsIgnoreCase(optKey[i], optionQuery));
        }
        boolean sectionHit = false;
        for (int i = optCount - 1; i >= 0; i--) {
            if (optHeader[i]) {
                optKeep[i] = sectionHit;
                sectionHit = false;
            } else if (optKeep[i]) {
                sectionHit = true;
            }
        }
        for (int i = 0; i < optCount && optFilterCount < optFilter.length; i++) {
            if (optKeep[i]) {
                optFilter[optFilterCount++] = i;
            }
        }
    }

    private boolean isFiltered(int option) {
        for (int k = 0; k < optFilterCount; k++) {
            if (optFilter[k] == option) {
                return true;
            }
        }
        return false;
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

        // 480 px reference wheel scaled to the screen; the hole keeps its 97/240 ratio.
        wheelCenterX = this.l / 2;
        wheelCenterY = this.m / 2;
        int span = Math.min(this.l, this.m);
        int design = Math.max(24, Math.min(WHEEL_DESIGN_SIZE, span - 12));
        wheelRadius = Math.max(8, design * WHEEL_DESIGN_OUTER / WHEEL_DESIGN_SIZE);
        wheelHoleRadius = Math.max(4, design * WHEEL_DESIGN_HOLE / WHEEL_DESIGN_SIZE);
    }

    private void layoutOptionWidget(int i, int x, int y, int w) {
        int right = x + w - 6;
        optRowH[i] = optionHeight(i);
        if (w < 40) {
            optWidgetX[i] = right;
            optWidgetW[i] = 0;
            optTrackW[i] = 0;
            return;
        }
        if (optType[i] == TYPE_BOOLEAN) {
            // HoverInfoOptionWidget: 30x10 track at the row start, label at x+36.
            optWidgetX[i] = x + DETAIL_INDENT;
            optWidgetW[i] = OPT_TOGGLE_W;
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_TRI_STATE) {
            optWidgetX[i] = x + DETAIL_INDENT;
            optWidgetW[i] = TRI_W;
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_ENUM || optType[i] == TYPE_DROPDOWN) {
            // Arrow cycler: left arrow at x+w-115, right at x+w-30, value at x+w-64.
            optWidgetX[i] = x + w - 115;
            optWidgetW[i] = Math.min(115, w - DETAIL_INDENT);
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_COLOR) {
            // Collapsed header: swatch at x+w-84, hex at x+w-68, favourite x+w-18, reset x+w-8.
            optWidgetX[i] = x + w - 84;
            optWidgetW[i] = Math.max(0, w - 84);
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_KEYBIND) {
            // Chip 70x12 at x+w-82 with the 8x8 reset at x+w-9.
            int chipW = Math.min(KEYBIND_CHIP_W, Math.max(20, w - 22));
            optWidgetW[i] = chipW;
            optWidgetX[i] = x + w - 12 - chipW;
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_TEXT) {
            // CommandOptionWidget: 90x12 at x+w-90.
            int fieldW = Math.min(90, Math.max(20, w - 20));
            optWidgetW[i] = fieldW;
            optWidgetX[i] = w >= 110 ? x + w - 90 : x + w - 6 - fieldW;
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_MULTI_NUMBER) {
            optWidgetX[i] = x + w / 3;
            int fields = Math.min(MULTI_FIELD_MAX,
                    Math.max(1, (right - optWidgetX[i] + MULTI_FIELD_GAP)
                            / (MULTI_FIELD_W + MULTI_FIELD_GAP)));
            optWidgetW[i] = fields * (MULTI_FIELD_W + MULTI_FIELD_GAP);
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_ACTION) {
            // TextLabelWidget chip: 12 high, 70 wide by default.
            int bw = Math.min(70, Math.max(24, w / 3));
            optWidgetX[i] = right - bw;
            optWidgetW[i] = bw;
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_AUTOTEXT) {
            // Chip at x+w-90, command field 140 at x+w-235, deny x+w-15, lock at the edge.
            optWidgetW[i] = Math.min(KEYBIND_CHIP_W, Math.max(20, w / 4));
            optWidgetX[i] = Math.max(x + 40, x + w - 90);
            optTrackW[i] = 0;
        } else if (optType[i] == TYPE_SOUND) {
            // SoundListOptionWidget header: value field, 6x6 reset at x+w-19, chevron -9.
            int fieldW = Math.min(90, Math.max(24, w - 62));
            optWidgetW[i] = fieldW;
            optWidgetX[i] = Math.max(x + 40, x + w - 22 - fieldW);
            optTrackW[i] = 0;
        } else if (isCollectionType(i)) {
            // The whole cell is the widget: search row plus the list viewport below it.
            optWidgetX[i] = x;
            optWidgetW[i] = w;
            optTrackW[i] = 0;
        } else {
            // NumberOptionWidget: slider from x+w/3, value left of the track, reset right.
            boolean reset = optValue[i] != null && !optValue[i].equals(optDefault[i]);
            int valueW = this.q.a(formatOptionValue(i));
            int sliderX = x + w / 3;
            int sliderW = w - w / 3;
            int labelW = this.q.a(optLabel[i]) + DETAIL_INDENT;
            if (sliderW < valueW + 30) {
                sliderW = Math.max(16, w - (labelW + valueW + 15));
                sliderX = x + labelW + 5;
            }
            if (reset) {
                sliderW -= 10;
            }
            sliderW = Math.max(16, sliderW);
            optWidgetX[i] = sliderX;
            optWidgetW[i] = sliderW;
            int pad = OPTION_ROW_H / 3;
            optTrackW[i] = Math.max(6, sliderW - pad * 4);
        }
    }

    /** Track origin of a number row: slider inset 4 plus the h/3 pad. */
    private int sliderTrackX(int index) {
        return optWidgetX[index] + 4 + OPTION_ROW_H / 3;
    }

    private void clampScroll() {
        int listMax = Math.max(0, visibleCount - listVisibleRows);
        if (listScroll > listMax) {
            listScroll = listMax;
        }
        if (listScroll < 0) {
            listScroll = 0;
        }
        int optMax = Math.max(0, optMaxScroll);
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
            if (tabVisible(i) && tabW[i] > 0
                    && inRect(mouseX, mouseY, tabX[i], tabY, tabW[i], tabH)) {
                hoverTab = i;
            }
        }
        hoverClose = inRect(mouseX, mouseY, closeX, closeY, closeW, closeH);
        overflowHoverTab = -1;
        if (overflowOpen) {
            for (int i = 0; i < TABS.length; i++) {
                if (overflowRowY[i] >= 0 && inRect(mouseX, mouseY, tabOverflowX, overflowRowY[i],
                        Math.max(1, overflowPanelW), TAB_OVERFLOW_ROW)) {
                    overflowHoverTab = i;
                }
            }
        }
        hoverChip = -1;
        for (int i = 0; i < chipActiveCount; i++) {
            if (inRect(mouseX, mouseY, chipX[i], chipY[i], chipW[i], CHIP_H)) {
                hoverChip = i;
            }
        }
        hoverMod = -1;
        if (selectedTab == TAB_HUD) {
            for (int i = 0; i < modCount; i++) {
                if (rowY[i] >= 0 && inRect(mouseX, mouseY, rowX, rowY[i], rowW, rowHeight() - 2)) {
                    hoverMod = i;
                }
            }
        }
        hoverOption = -1;
        for (int i = 0; i < optCount; i++) {
            if (optRowY[i] >= 0 && inRect(mouseX, mouseY, optCellX[i], optRowY[i],
                    optCellW[i], optRowH[i])) {
                hoverOption = i;
            }
        }
        if (hoverOption != lastHoverOption) {
            lastHoverOption = hoverOption;
            hoverChangeAt = System.currentTimeMillis();
        }
        hoverSetting = -1;
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            if (settingX[i] >= 0 && inRect(mouseX, mouseY, settingX[i], settingY[i],
                    settingW[i], OPTION_ROW_H)) {
                hoverSetting = i;
            }
        }
        hoverConflictMod = -1;
        if (selectedTab == TAB_HUD) {
            for (int i = 0; i < modCount; i++) {
                if (rowY[i] >= 0 && rowKeyW[i] > 0
                        && inRect(mouseX, mouseY, rowKeyX[i], rowY[i] + 4, rowKeyW[i], 11)) {
                    hoverConflictMod = i;
                }
            }
        }
        hoverProfile = -1;
        hoverPencil = -1;
        if (usesProfileRail()) {
            for (int i = 0; i < profileCount; i++) {
                int ry = profileListY + 1 + i * PROFILE_PITCH;
                if (inRect(mouseX, mouseY, profileListX, ry, profileListW, PROFILE_ROW_H)) {
                    hoverProfile = i;
                }
                if (inRect(mouseX, mouseY, profileListX + PROFILE_PENCIL_X, ry, 10, PROFILE_ROW_H)) {
                    hoverPencil = i;
                }
            }
        }
        hoverSettingsChip = -1;
        if (selectedTab == TAB_SETTINGS) {
            for (int i = 0; i < chipActiveCount; i++) {
                if (inRect(mouseX, mouseY, chipX[i], chipY[i], chipW[i], CHIP_H)) {
                    hoverSettingsChip = i;
                }
            }
        }
        hoverChatSub = -1;
        chatTabHover = -1;
        if (selectedTab == TAB_SETTINGS && settingsChip == SETTINGS_CHAT) {
            for (int i = 0; i < CHAT_SUB_COUNT; i++) {
                if (inRect(mouseX, mouseY, chatSubX[i], chatSubY, chatSubW[i], CHIP_H)) {
                    hoverChatSub = i;
                }
            }
            if (chatPage == CHAT_PAGE_TABS) {
                for (int i = 0; i < OjbsHelper.getChatTabCount(); i++) {
                    if (chatTabRowY[i] >= 0 && inRect(mouseX, mouseY, contentX + 2,
                            chatTabRowY[i], contentW - 8, CHAT_TAB_ROW_H - 2)) {
                        chatTabHover = i;
                    }
                }
            }
        }
        hoverCard = -1;
        hoverCardPill = -1;
        hoverCardStar = -1;
        hoverCardGear = -1;
        if (selectedTab == TAB_MODS && !detailOpen) {
            for (int i = 0; i < modCount; i++) {
                if (cardX[i] < 0) {
                    continue;
                }
                int h = cardCompact ? CARD_H_COMPACT : CARD_H;
                if (!inRect(mouseX, mouseY, cardX[i], cardY[i], cardW, h)) {
                    continue;
                }
                hoverCard = i;
                if (cardCompact) {
                    if (inRect(mouseX, mouseY, cardX[i] + cardW - 23, cardY[i] + 4, 18, 14)) {
                        hoverCardPill = i;
                    }
                } else {
                    if (inRect(mouseX, mouseY, cardX[i], cardY[i] + CARD_H - 20, cardW, 20)) {
                        hoverCardPill = i;
                    }
                    if (inRect(mouseX, mouseY, cardX[i] + 3, cardY[i] + 3, 11, 11)) {
                        hoverCardStar = i;
                    }
                    if (inRect(mouseX, mouseY, cardX[i] + cardW - 16, cardY[i] + CARD_H - 38, 14, 18)) {
                        hoverCardGear = i;
                    }
                }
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
        cosHover = -1;
        if (selectedTab == TAB_COSMETICS && cosSubTab == COS_SUB_ITEMS) {
            for (int slot = 0; slot < COS_MAX_CELLS; slot++) {
                int index = cosCellIndex[slot];
                if (index >= 0 && inRect(mouseX, mouseY, cosCellX[slot], cosCellY[slot],
                        cosCellW, cosCellH)) {
                    cosHover = index;
                }
            }
        }
        if (selectedTab == TAB_HUD && hudEditMode) {
            hudHoverMod = hudModAt(mouseX, mouseY);
        } else {
            hudHoverMod = -1;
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
            String fresh = field(f, 6, "");
            modNew[i] = "1".equals(fresh) || "true".equalsIgnoreCase(fresh);
        }
        for (int i = modCount; i < OjbsHelper.MAX_MODS; i++) {
            modIds[i] = null;
            modNames[i] = null;
            modEnabled[i] = false;
            modNew[i] = false;
            modCategories[i] = null;
            modOptionCounts[i] = 0;
            modKeybinds[i] = null;
        }
        selectedMod = indexOfModId(selectedModId);
        if (selectedMod < 0) {
            selectedMod = modCount > 0 ? 0 : -1;
            selectedModId = selectedMod >= 0 ? modIds[selectedMod] : "";
        }
        computeModClashes();
        conflictName = selectedMod >= 0 ? modClashWith[selectedMod] : "";
        buildCategoryLabels();
        updateStaffTab();
        viewDirty = true;
    }

    /** Staff tab exists only while a staff mod is enabled (research/52 3.2, research/102). */
    private void updateStaffTab() {
        refreshStaffModel();
        boolean any = false;
        for (int k = 0; k < STAFF_MOD_COUNT; k++) {
            if (staffEnabled[k]) {
                any = true;
                break;
            }
        }
        staffTabVisible = any;
        if (selectedTab == TAB_STAFF && !staffTabVisible) {
            selectedTab = TAB_MODS;
        }
    }

    /** ALL + NEW + up to three categories, Lunar's five-chip row (HUD/SERVER/MECHANIC first). */
    private void buildCategoryLabels() {
        chipKind[0] = 0;
        chipLabels[0] = "ALL";
        chipKind[1] = 1;
        chipLabels[1] = "NEW";
        int n = 2;
        // Lunar's own order first, then any other pushed category, deduped case-insensitively.
        String[] prefer = {"HUD", "SERVER", "MECHANIC"};
        for (int p = 0; p < prefer.length && n < MOD_CHIP_COUNT; p++) {
            if (hasCategory(prefer[p])) {
                chipKind[n] = 2;
                chipLabels[n++] = prefer[p];
            }
        }
        for (int i = 0; i < modCount && n < MOD_CHIP_COUNT; i++) {
            String cat = modCategories[i] == null || modCategories[i].length() == 0
                    ? "Misc" : modCategories[i];
            boolean seen = false;
            for (int k = 2; k < n; k++) {
                if (cat.equalsIgnoreCase(chipLabels[k])) {
                    seen = true;
                    break;
                }
            }
            if (!seen) {
                chipKind[n] = 2;
                chipLabels[n++] = cat;
            }
        }
        categoryChipCount = n;
        if (categoryFilter >= categoryChipCount || categoryFilter < 0) {
            categoryFilter = 0;
        }
    }

    private boolean hasCategory(String name) {
        for (int i = 0; i < modCount; i++) {
            if (name.equalsIgnoreCase(modCategories[i])) {
                return true;
            }
        }
        return false;
    }

    private boolean matchesCategory(int i) {
        if (categoryFilter <= 0 || categoryFilter >= categoryChipCount) {
            return true;
        }
        if (chipKind[categoryFilter] == 1) {
            return modNew[i];
        }
        String cat = chipLabels[categoryFilter];
        return cat != null && cat.equalsIgnoreCase(modCategories[i]);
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
        boolean modsTab = selectedTab == TAB_MODS;
        visibleCount = 0;
        for (int i = 0; i < modCount; i++) {
            if (hudOnly && !"HUD".equalsIgnoreCase(modCategories[i])) {
                continue;
            }
            if (hudOnly) {
                if (filterMode == FILTER_ON && !modEnabled[i]) {
                    continue;
                }
                if (filterMode == FILTER_OFF && modEnabled[i]) {
                    continue;
                }
                if (filterHasOptions && modOptionCounts[i] <= 0) {
                    continue;
                }
            }
            if (modsTab && !matchesCategory(i)) {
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
        if (selectedTab == TAB_SETTINGS) {
            syncSettingsOptions();
            return;
        }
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
            parseOptionSpec(i, specs[i]);
            optInert[i] = false;
            optHeader[i] = false;
            optClash[i] = false;
            optClashWith[i] = "";
        }
        buildOptionTree();
        optCursor = 0;
        optScroll = 0;
        optionQuery = "";
        optionSearchFocused = false;
        optFilterDirty = true;
        pickerOption = -1;
        pickerDrag = 0;
        computeOptionClashes();
    }

    /** One option spec row: {@code key|type|value|default|min|max|label}. */
    private void parseOptionSpec(int i, String spec) {
        String[] f = (spec == null ? "" : spec).split("\\|", -1);
        optKey[i] = field(f, 0, "opt" + i);
        String type = field(f, 1, "boolean").toLowerCase(java.util.Locale.ROOT);
        optNumKind[i] = 2;
        if ("byte".equals(type)) {
            optType[i] = TYPE_INT;
            optNumKind[i] = 0;
        } else if ("short".equals(type)) {
            optType[i] = TYPE_INT;
            optNumKind[i] = 1;
        } else if ("int".equals(type) || "integer".equals(type)) {
            optType[i] = TYPE_INT;
            optNumKind[i] = 2;
        } else if ("long".equals(type)) {
            optType[i] = TYPE_INT;
            optNumKind[i] = 3;
        } else if ("float".equals(type)) {
            optType[i] = TYPE_FLOAT;
            optNumKind[i] = 4;
        } else if ("double".equals(type) || "number".equals(type)) {
            optType[i] = TYPE_FLOAT;
            optNumKind[i] = 5;
        } else if ("enum".equals(type) || "choice".equals(type) || "select".equals(type)) {
            optType[i] = TYPE_ENUM;
        } else if ("color".equals(type) || "colour".equals(type)) {
            // Colour used to fall through to BOOLEAN and silently became a toggle.
            // research/49 G-03: 267 options were broken by that coercion.
            optType[i] = TYPE_COLOR;
        } else if ("tristate".equals(type) || "tri-state".equals(type) || "tri".equals(type)) {
            optType[i] = TYPE_TRI_STATE;
        } else if ("multinumber".equals(type) || "multi-number".equals(type)) {
            optType[i] = TYPE_MULTI_NUMBER;
        } else if ("dropdown".equals(type) || "deviceselect".equals(type)
                || "device-select".equals(type) || "nameddropdown".equals(type)
                || "named-dropdown".equals(type) || "navigation".equals(type)) {
            optType[i] = TYPE_DROPDOWN;
        } else if ("multiselect".equals(type) || "multi-select".equals(type)
                || "itemselect".equals(type) || "item-select".equals(type)
                || "crosshair".equals(type)) {
            optType[i] = TYPE_MULTI_SELECT;
        } else if ("scrolllist".equals(type) || "scroll-list".equals(type)) {
            optType[i] = TYPE_SCROLL_LIST;
        } else if ("list".equals(type)) {
            optType[i] = TYPE_LIST;
        } else if ("autotext".equals(type) || "autotext-hotkey".equals(type)
                || "autotexthotkey".equals(type)) {
            optType[i] = TYPE_AUTOTEXT;
        } else if ("sound".equals(type)) {
            optType[i] = TYPE_SOUND;
        } else if ("set".equals(type)) {
            optType[i] = TYPE_SET;
        } else if ("map".equals(type)) {
            optType[i] = TYPE_MAP;
        } else if ("text".equals(type) || "string".equals(type)) {
            optType[i] = TYPE_TEXT;
        } else if ("keybind".equals(type)) {
            optType[i] = TYPE_KEYBIND;
        } else if ("action".equals(type) || "button".equals(type)) {
            optType[i] = TYPE_ACTION;
        } else {
            optType[i] = TYPE_BOOLEAN;
        }
        optValue[i] = field(f, 2, "0");
        optDefault[i] = field(f, 3, optValue[i]);
        optMin[i] = field(f, 4, "0");
        optMax[i] = field(f, 5, "1");
        optLabel[i] = field(f, 6, optKey[i]);
        optVolume[i] = SOUND_VOLUME_DEFAULT;
        // Colour children: a table reload of the same key keeps the session edit, a new
        // key starts from the defaults, and a pushed {value, chroma, speed, type} row
        // overrides both (decode runs after this reset).
        String chromaOwner = loadedOptionModId + "/" + optKey[i];
        boolean keepChroma = chromaOwner.equals(chromaKey[i]);
        chromaKey[i] = chromaOwner;
        if (!keepChroma) {
            chromaOn[i] = false;
            chromaType[i] = CHROMA_WAVE;
            chromaSpeed[i] = CHROMA_SPEED_DEFAULT;
        }
        // The bridge folds every non-numeric wire type onto boolean (OjbsHelper
        // hudWireScreenType), so the real widget is recovered from the value: tagged JSON
        // payloads from wire.rs are exact, then keybind/text by shape.
        decodeTaggedPayload(i);
        normalizeOption(i);
        if (optType[i] == TYPE_BOOLEAN) {
            String v = optValue[i];
            if (!"true".equalsIgnoreCase(v) && !"false".equalsIgnoreCase(v)) {
                // A string/keybind spec coerced by the fixed bridge: recover the widget
                // from the value's shape instead of dropping it to a toggle.
                optType[i] = isKnownKeyName(v) ? TYPE_KEYBIND : TYPE_TEXT;
                if (optType[i] == TYPE_TEXT && looksLikeSoundOption(i)) {
                    // Sound ids are text too; the key names the family when the
                    // bridge dropped the "sound" token.
                    optType[i] = TYPE_SOUND;
                }
            }
        }
        if (optType[i] == TYPE_KEYBIND) {
            optValue[i] = bindStore(optValue[i]);
            optDefault[i] = bindStore(optDefault[i]);
        }
        optRowH[i] = OPTION_ROW_H;
        optExpand[i] = false;
        optListScroll[i] = 0;
        optListPx[i] = 0;
        optListWheel[i] = 0;
        optSearchText[i] = "";
        optAnimFrom[i] = "true".equals(optValue[i]) ? 1.0f : 0.0f;
        optAnimStart[i] = 0L;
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
        if (!wheelSlotsSeeded && emoteCount > 0) {
            // First table: fill the eight wheel slots with the first eight emotes.
            for (int i = 0; i < WHEEL_SLOTS; i++) {
                wheelSlotIds[i] = i < emoteCount ? emoteIds[i] : null;
            }
            wheelSlotsSeeded = true;
        }
        emoteClamp();
    }

    private void normalizeOption(int i) {
        if (optType[i] == TYPE_BOOLEAN) {
            String v = optValue[i];
            if ("1".equals(v) || "on".equalsIgnoreCase(v) || "yes".equalsIgnoreCase(v)) {
                optValue[i] = "true";
            } else if ("0".equals(v) || "off".equalsIgnoreCase(v) || "no".equalsIgnoreCase(v)) {
                optValue[i] = "false";
            } else if (v == null || v.length() == 0) {
                optValue[i] = "true";
            }
            // Anything else is a string/keybind spec the fixed bridge coerced to boolean;
            // syncOptions recovers the soft type from the value's shape.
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
        } else if (optType[i] == TYPE_COLOR) {
            int value = parseColor(optValue[i], 0xFFFFFFFF);
            optValue[i] = formatColorHex(value);
            optDefault[i] = formatColorHex(parseColor(optDefault[i], value));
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
        } else if (optType[i] == TYPE_TRI_STATE) {
            String v = optValue[i] == null ? "" : optValue[i].toLowerCase(java.util.Locale.ROOT);
            if ("1".equals(v) || "true".equals(v) || "on".equals(v)) {
                optValue[i] = "true";
            } else if ("0".equals(v) || "false".equals(v) || "off".equals(v)) {
                optValue[i] = "false";
            } else {
                optValue[i] = "default";
            }
        } else if (optType[i] == TYPE_AUTOTEXT) {
            String v = optValue[i] == null ? "" : optValue[i];
            if (v.indexOf(';') < 0) {
                optValue[i] = bindStore(v) + ";";
            }
        }
    }

    // ---- pushed value payloads and the dotted option tree -------------------------------
    // The 9-field wire form (crates/ojbs-core/src/options/wire.rs) carries collection
    // values as tagged JSON. OjbsHelper folds every non-numeric type onto boolean, so the
    // widget is recovered from the payload here; the reader is bounded by the line cap and
    // a hard nesting limit of 8.

    /** Decodes one tagged payload and switches the row to the widget it names. */
    private void decodeTaggedPayload(int i) {
        String raw = optValue[i];
        if (raw == null) {
            return;
        }
        String s = raw.trim();
        if (s.length() == 0 || (s.charAt(0) != '{' && s.charAt(0) != '[')) {
            return;
        }
        if (s.charAt(0) == '[') {
            optType[i] = TYPE_LIST;
            optValue[i] = joinCsv(jsonArrayText(s, LIST_CHOICE_CAP));
            optDefault[i] = optValue[i];
            return;
        }
        String label = jsonObjectKey(s);
        if ("mn".equals(label)) {
            optType[i] = TYPE_MULTI_NUMBER;
            optValue[i] = joinCsv(jsonArrayText(s, MULTI_FIELD_MAX));
            optDefault[i] = optValue[i];
        } else if ("set".equals(label)) {
            optType[i] = TYPE_SET;
            optValue[i] = joinCsv(jsonArrayText(s, LIST_CHOICE_CAP));
        } else if ("map".equals(label)) {
            // Entries are read from the JSON text when the widget opens; the raw payload
            // is kept so a round trip never has to invent a map encoding.
            optType[i] = TYPE_MAP;
        } else if ("ms".equals(label) || "is".equals(label)) {
            optType[i] = TYPE_MULTI_SELECT;
            optValue[i] = joinCsv(jsonArrayText(s, LIST_CHOICE_CAP));
            optDefault[i] = optValue[i];
        } else if ("snd".equals(label)) {
            String[] items = jsonArrayText(s, 2);
            optType[i] = TYPE_SOUND;
            optValue[i] = items.length > 0 ? items[0] : "";
            optDefault[i] = optValue[i];
            if (items.length > 1) {
                optVolume[i] = clampInt((int) parseDouble(items[1], SOUND_VOLUME_DEFAULT),
                        0, 100);
            }
        } else if ("tri".equals(label)) {
            optType[i] = TYPE_TRI_STATE;
            optValue[i] = jsonValueAfterTag(s);
        } else if ("ath".equals(label)) {
            String v = jsonValueAfterTag(s);
            optType[i] = TYPE_AUTOTEXT;
            optValue[i] = v.indexOf(';') >= 0 ? v : bindStore(v) + ";";
        } else if ("dd".equals(label) || "nd".equals(label) || "ddl".equals(label)) {
            optType[i] = TYPE_DROPDOWN;
            optValue[i] = jsonValueAfterTag(s);
        } else if ("c".equals(label)) {
            String[] items = jsonArrayText(s, 4);
            optType[i] = TYPE_COLOR;
            if (items.length > 0) {
                optValue[i] = formatColorHex((int) parseDouble(items[0], -1));
                optDefault[i] = optValue[i];
            }
            if (items.length > 1) {
                chromaOn[i] = "true".equalsIgnoreCase(items[1])
                        || parseDouble(items[1], 0) != 0;
            }
            if (items.length > 2) {
                chromaSpeed[i] = clampInt((int) parseDouble(items[2], CHROMA_SPEED_DEFAULT),
                        CHROMA_SPEED_MIN, CHROMA_SPEED_MAX);
            }
            if (items.length > 3) {
                chromaType[i] = "shift".equalsIgnoreCase(items[3]) ? CHROMA_SHIFT : CHROMA_WAVE;
            }
        } else if ("k".equals(label) || "mk".equals(label)) {
            String[] items = jsonArrayText(s, 2);
            String key = items.length > 0 ? items[0] : "";
            String mods = items.length > 1 ? items[1] : "";
            optType[i] = TYPE_KEYBIND;
            optValue[i] = bindStore(modifierPrefix(mods) + key);
            optDefault[i] = optValue[i];
        } else if ("e".equals(label)) {
            String[] items = jsonArrayText(s, 2);
            optType[i] = TYPE_ENUM;
            optValue[i] = items.length > 0 ? items[0] : "";
            optDefault[i] = items.length > 1 ? items[1] : optValue[i];
        }
    }

    /** The value of a one-field object, as display text. */
    private static String jsonValueAfterTag(String s) {
        int colon = s.indexOf(':');
        int[] next = new int[1];
        return jsonReadValue(s, colon < 0 ? s.length() : colon + 1, next, 0);
    }

    private static String jsonObjectKey(String s) {
        if (s == null || s.length() < 3 || s.charAt(0) != '{') {
            return "";
        }
        int at = 1;
        while (at < s.length() && Character.isWhitespace(s.charAt(at))) {
            at++;
        }
        if (at >= s.length() || s.charAt(at) != '"') {
            return "";
        }
        StringBuilder out = new StringBuilder();
        jsonReadString(s, at, out);
        return out.toString();
    }

    private static String[] jsonArrayText(String s, int cap) {
        String[] out = new String[Math.max(1, Math.min(cap, 64))];
        int open = s.indexOf('[');
        if (open < 0) {
            return new String[0];
        }
        int[] next = new int[1];
        int count = jsonReadArray(s, open, out, out.length, next, 0);
        String[] trimmed = new String[count];
        System.arraycopy(out, 0, trimmed, 0, count);
        return trimmed;
    }

    /**
     * Reads a JSON array into display texts. Bounded by {@code cap} items and
     * {@code depth <= 8}; a malformed tail just ends the read.
     */
    private static int jsonReadArray(String s, int at, String[] out, int cap, int[] next,
            int depth) {
        int n = s.length();
        while (at < n && Character.isWhitespace(s.charAt(at))) {
            at++;
        }
        if (at >= n || s.charAt(at) != '[' || depth > 8) {
            next[0] = at;
            return 0;
        }
        at++;
        int count = 0;
        while (at < n) {
            while (at < n && Character.isWhitespace(s.charAt(at))) {
                at++;
            }
            if (at < n && s.charAt(at) == ']') {
                at++;
                break;
            }
            String item = jsonReadValue(s, at, next, depth + 1);
            at = next[0];
            if (count < cap) {
                out[count++] = item;
            }
            while (at < n && (Character.isWhitespace(s.charAt(at)) || s.charAt(at) == ',')) {
                at++;
            }
        }
        next[0] = at;
        return count;
    }

    /** Reads one JSON value as display text; {@code next[0]} is the index after it. */
    private static String jsonReadValue(String s, int at, int[] next, int depth) {
        int n = s.length();
        while (at < n && Character.isWhitespace(s.charAt(at))) {
            at++;
        }
        if (at >= n || depth > 8) {
            next[0] = n;
            return "";
        }
        char c = s.charAt(at);
        if (c == '"') {
            StringBuilder out = new StringBuilder();
            at = jsonReadString(s, at, out);
            next[0] = at;
            return out.toString();
        }
        if (c == '[') {
            String[] items = new String[16];
            int count = jsonReadArray(s, at, items, items.length, next, depth);
            return joinCsv(items, count);
        }
        if (c == '{') {
            at++;
            while (at < n && Character.isWhitespace(s.charAt(at))) {
                at++;
            }
            String key = "";
            if (at < n && s.charAt(at) == '"') {
                StringBuilder k = new StringBuilder();
                at = jsonReadString(s, at, k);
                key = k.toString();
            }
            while (at < n && s.charAt(at) != ':') {
                at++;
            }
            if (at < n) {
                at++;
            }
            String inner;
            if ("e".equals(key) || "k".equals(key) || "mk".equals(key) || "snd".equals(key)) {
                // These wrappers repeat the display value as their first array item.
                String[] items = new String[8];
                int count = jsonReadArray(s, at, items, items.length, next, depth + 1);
                at = next[0];
                inner = count > 0 ? items[0] : "";
            } else {
                inner = jsonReadValue(s, at, next, depth + 1);
                at = next[0];
            }
            while (at < n && s.charAt(at) != '}') {
                at++;
            }
            next[0] = at < n ? at + 1 : n;
            return inner;
        }
        int start = at;
        while (at < n && ",]}: \t\r\n".indexOf(s.charAt(at)) < 0) {
            at++;
        }
        next[0] = at;
        String literal = s.substring(start, at).trim();
        return "null".equals(literal) ? "" : literal;
    }

    /** Reads a JSON string body starting at the opening quote; returns the index after it. */
    private static int jsonReadString(String s, int at, StringBuilder out) {
        int n = s.length();
        if (at >= n || s.charAt(at) != '"') {
            return at;
        }
        at++;
        while (at < n) {
            char c = s.charAt(at++);
            if (c == '"') {
                break;
            }
            if (c == '\\' && at < n) {
                char e = s.charAt(at++);
                switch (e) {
                    case 'n': out.append('\n'); break;
                    case 't': out.append('\t'); break;
                    case 'r': out.append('\r'); break;
                    case 'b': out.append('\b'); break;
                    case 'f': out.append('\f'); break;
                    case 'u':
                        if (at + 4 <= n) {
                            try {
                                out.append((char) Integer.parseInt(s.substring(at, at + 4), 16));
                            } catch (NumberFormatException ignored) {
                                // keep the raw text out of the display
                            }
                            at += 4;
                        }
                        break;
                    default: out.append(e); break;
                }
            } else {
                out.append(c);
            }
        }
        return at;
    }

    private static String joinCsv(String[] items) {
        return joinCsv(items, items == null ? 0 : items.length);
    }

    private static String joinCsv(String[] items, int count) {
        StringBuilder out = new StringBuilder();
        int n = Math.min(count, items == null ? 0 : items.length);
        for (int k = 0; k < n; k++) {
            if (items[k] == null || items[k].length() == 0) {
                continue;
            }
            if (out.length() > 0) {
                out.append(',');
            }
            out.append(items[k]);
        }
        return out.toString();
    }

    /** "shift+control" -> "CTRL+SHIFT+" in display order; bindDisplay reorders anyway. */
    private static String modifierPrefix(String mods) {
        if (mods == null) {
            return "";
        }
        String out = "";
        String[] parts = mods.split("\\+");
        for (int k = 0; k < parts.length; k++) {
            String t = parts[k].trim().toLowerCase(java.util.Locale.ROOT);
            if ("shift".equals(t)) {
                out += "SHIFT+";
            } else if ("control".equals(t) || "ctrl".equals(t)) {
                out += "CTRL+";
            } else if ("alt".equals(t)) {
                out += "ALT+";
            }
        }
        return out;
    }

    /** A coerced row whose key names a sound family and whose value is an id, not a key. */
    private boolean looksLikeSoundOption(int i) {
        String key = optKey[i] == null ? "" : optKey[i].toLowerCase(java.util.Locale.ROOT);
        int dot = key.lastIndexOf('.');
        String leaf = dot >= 0 ? key.substring(dot + 1) : key;
        return leaf.equals("sound") || leaf.endsWith("sound") || leaf.endsWith("sounds");
    }

    /**
     * Builds the parent/depth/child table from dotted keys. A key is a child of the
     * nearest earlier option whose key is its longest dotted prefix; without one the
     * dotted depth still indents. Collapsed toggles hide their descendants.
     */
    private void buildOptionTree() {
        for (int i = 0; i < optCount; i++) {
            optParent[i] = -1;
            optDepth[i] = 0;
            optChildCount[i] = 0;
            optTreeOpen[i] = false;
            chevronStart[i] = 0L;
            chevronFrom[i] = 0.0f;
        }
        for (int i = 0; i < optCount; i++) {
            if (optHeader[i] || optKey[i] == null || optKey[i].length() == 0) {
                continue;
            }
            int cut = optKey[i].lastIndexOf('.');
            int depth = 0;
            int parent = -1;
            if (cut > 0) {
                String prefix = optKey[i].substring(0, cut);
                while (prefix.length() > 0 && parent < 0) {
                    parent = findOptionKey(prefix, i);
                    int up = prefix.lastIndexOf('.');
                    prefix = up > 0 ? prefix.substring(0, up) : "";
                }
                if (parent >= 0) {
                    depth = optDepth[parent] + 1;
                } else {
                    depth = dotCount(optKey[i]);
                }
            }
            optDepth[i] = Math.min(depth, MAX_OPTION_DEPTH);
            optParent[i] = parent;
            if (parent >= 0) {
                optChildCount[parent]++;
            }
        }
    }

    /** Nearest earlier non-header option with this exact key, or -1. */
    private int findOptionKey(String key, int before) {
        for (int k = Math.min(before, optCount) - 1; k >= 0; k--) {
            if (!optHeader[k] && key.equals(optKey[k])) {
                return k;
            }
        }
        return -1;
    }

    private static int dotCount(String text) {
        int n = 0;
        for (int k = 0; text != null && k < text.length(); k++) {
            if (text.charAt(k) == '.') {
                n++;
            }
        }
        return n;
    }

    /** True unless a collapsed expandable toggle above this row hides it. */
    private boolean treeRowVisible(int i) {
        int p = optParent[i];
        int guard = 0;
        while (p >= 0 && guard++ <= MAX_OPTION_DEPTH) {
            if (optType[p] == TYPE_BOOLEAN && optChildCount[p] > 0 && !optTreeOpen[p]) {
                return false;
            }
            p = optParent[p];
        }
        return true;
    }

    private boolean isExpandableToggle(int i) {
        return optType[i] == TYPE_BOOLEAN && optChildCount[i] > 0;
    }

    /** Opens or closes one toggle's children and starts the 200 ms chevron turn. */
    private void setTreeOpen(int i, boolean open) {
        if (!isExpandableToggle(i) || optTreeOpen[i] == open) {
            return;
        }
        chevronFrom[i] = chevronPosition(i);
        chevronStart[i] = System.currentTimeMillis();
        optTreeOpen[i] = open;
        optFilterDirty = true;
    }

    /** Chevron angle 0..1, eased out over {@code CHEVRON_ANIM_MS}. */
    private float chevronPosition(int i) {
        float target = optTreeOpen[i] ? 1.0f : 0.0f;
        long start = chevronStart[i];
        if (start <= 0L) {
            return target;
        }
        long elapsed = System.currentTimeMillis() - start;
        if (elapsed >= CHEVRON_ANIM_MS) {
            return target;
        }
        float u = Math.max(0.0f, elapsed / (float) CHEVRON_ANIM_MS);
        float eased = 1.0f - (1.0f - u) * (1.0f - u) * (1.0f - u);
        return chevronFrom[i] + (target - chevronFrom[i]) * eased;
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
            conflictName = modClashWith[index] == null ? "" : modClashWith[index];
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
        hudApplyRingToHelper();
        updateStaffTab();
        computeModClashes();
        conflictName = selectedMod >= 0 && selectedMod < modCount
                ? modClashWith[selectedMod] : "";
        computeOptionClashes();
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
        if (selectedTab == TAB_MODS) {
            return index >= 0 && index < chipActiveCount && chipLabels[index] != null
                    ? chipLabels[index] : "";
        }
        if (selectedTab == TAB_SETTINGS) {
            return index >= 0 && index < SETTINGS_CATS.length ? SETTINGS_CATS[index] : "";
        }
        switch (index) {
            case 0: return "All";
            case 1: return "Enabled";
            case 2: return "Disabled";
            case 3: return "Options";
            default: return "";
        }
    }

    private boolean isChipOn(int index) {
        if (selectedTab == TAB_MODS) {
            return index == categoryFilter;
        }
        if (selectedTab == TAB_SETTINGS) {
            return index == settingsChip;
        }
        switch (index) {
            case 0: return filterMode == FILTER_ALL;
            case 1: return filterMode == FILTER_ON;
            case 2: return filterMode == FILTER_OFF;
            case 3: return filterHasOptions;
            default: return false;
        }
    }

    private void activateChip(int index) {
        if (selectedTab == TAB_MODS) {
            categoryFilter = index;
            viewDirty = true;
            cardScroll = 0;
            return;
        }
        if (selectedTab == TAB_SETTINGS) {
            selectSettingsPage(index);
            return;
        }
        switch (index) {
            case 0: filterMode = FILTER_ALL; break;
            case 1: filterMode = filterMode == FILTER_ON ? FILTER_ALL : FILTER_ON; break;
            case 2: filterMode = filterMode == FILTER_OFF ? FILTER_ALL : FILTER_OFF; break;
            case 3: filterHasOptions = !filterHasOptions; break;
            default: break;
        }
        viewDirty = true;
    }

    private void handleOptionClick(int index, int mouseX, int mouseY, int button) {
        if (textOption >= 0 && textOption != index) {
            commitTextEdit(true);
        }
        if (multiFieldOption >= 0 && multiFieldOption != index) {
            commitMultiField(false);
        }
        if (index < 0 || index >= optCount || optHeader[index]) {
            return;
        }
        optionSearchFocused = false;
        optCursor = index;
        focusArea = AREA_DETAIL;
        int x = optCellX[index];
        int y = optRowY[index];
        int w = optCellW[index];
        boolean expanded = optType[index] == TYPE_COLOR && pickerOption == index
                || isCollectionType(index) && optExpand[index];
        if (expanded && mouseY >= y + OPTION_ROW_H) {
            // The open widget owns everything below its 14 px header.
            if (optType[index] == TYPE_COLOR) {
                pickerClick(mouseX, mouseY);
            } else {
                collectionClick(index, mouseX, mouseY, button);
            }
            return;
        }
        if (optType[index] == TYPE_ACTION) {
            if (settingsChip == SETTINGS_CHAT) {
                applyChatOption(index, optKey[index], optValue[index]);
            }
            return;
        }
        if (button != 0 && (optType[index] == TYPE_ENUM || optType[index] == TYPE_DROPDOWN)) {
            // Right click opens the searchable popup instead of resetting the value.
            openDropdown(index);
            return;
        }
        if (button != 0) {
            resetOption(index);
            return;
        }
        if (optType[index] == TYPE_BOOLEAN) {
            if (isExpandableToggle(index) && mouseX >= optWidgetX[index] + 32) {
                // ExpandableListOptionWidget: x+32 split, toggle track on the left,
                // children on the right.
                setTreeOpen(index, !optTreeOpen[index]);
            } else {
                // The whole row left of the split is the hit box (HoverInfoOptionWidget).
                setOptionValue(index, "true".equals(optValue[index]) ? "false" : "true");
            }
        } else if (optType[index] == TYPE_TRI_STATE) {
            int tx = x + DETAIL_INDENT;
            if (mouseX >= tx && mouseX < tx + TRI_W) {
                int seg = clampInt((int) Math.floor((mouseX - tx) / TRI_SEG), 0, 2);
                setOptionValue(index, seg == 0 ? "false" : (seg == 1 ? "default" : "true"));
            }
        } else if (optType[index] == TYPE_ENUM || optType[index] == TYPE_DROPDOWN) {
            if (!optInert[index] && optValue[index] != null
                    && !optValue[index].equals(optDefault[index])
                    && inRect(mouseX, mouseY, x + w - 9, y + 3, 8, 8)) {
                resetOption(index);
            } else if (inRect(mouseX, mouseY, x + w - 115, y, 13, OPTION_ROW_H)) {
                cycleEnum(index, -1);
            } else if (inRect(mouseX, mouseY, x + w - 30, y, 13, OPTION_ROW_H)) {
                cycleEnum(index, 1);
            } else if (inRect(mouseX, mouseY, x + w - 102, y, 72, OPTION_ROW_H)) {
                // The value text opens the searchable enum popup (the alternative to arrows).
                openDropdown(index);
            } else {
                cycleEnum(index, 1);
            }
        } else if (optType[index] == TYPE_COLOR) {
            int hx = x + w;
            boolean nonDefault = optValue[index] != null && !optValue[index].equals(optDefault[index]);
            if (mouseX >= hx - 10) {
                if (nonDefault) {
                    resetOption(index);
                }
            } else if (mouseX >= hx - 20) {
                toggleSavedColor(parseColor(optValue[index], 0xFFFFFFFF));
            } else if (mouseX >= hx - 68) {
                if (pickerOption != index) {
                    openColorPicker(index);
                }
                pickerHexEditing = true;
                pickerHex = hexValue(parseColor(optValue[index], 0xFFFFFFFF));
            } else if (pickerOption == index) {
                pickerOption = -1;
                pickerDrag = 0;
                pickerHexEditing = false;
            } else {
                openColorPicker(index);
            }
        } else if (optType[index] == TYPE_KEYBIND) {
            if (!optInert[index] && optValue[index] != null
                    && !optValue[index].equals(optDefault[index])
                    && inRect(mouseX, mouseY, x + w - 9, y + 1, 8, 12)) {
                resetHoldOption = index;
                resetHoldStart = System.currentTimeMillis();
                resetHoldFired = false;
                lastMouseX = mouseX;
                lastMouseY = mouseY;
            } else if (inRect(mouseX, mouseY, optWidgetX[index], y + 1, optWidgetW[index], 12)) {
                armCapture(index);
            }
        } else if (optType[index] == TYPE_TEXT) {
            if (inRect(mouseX, mouseY, optWidgetX[index], y + 1, optWidgetW[index], 12)) {
                beginTextEdit(index);
                int rel = Math.max(0, mouseX - (optWidgetX[index] + 4));
                int at = textScroll;
                int used = 0;
                while (at < textOptionBuffer.length()
                        && used + this.q.a(String.valueOf(textOptionBuffer.charAt(at))) <= rel) {
                    used += this.q.a(String.valueOf(textOptionBuffer.charAt(at)));
                    at++;
                }
                textCaret = at;
                textAnchor = at;
                clampTextScroll();
            }
        } else if (optType[index] == TYPE_MULTI_NUMBER) {
            int k = (mouseX - optWidgetX[index]) / (MULTI_FIELD_W + MULTI_FIELD_GAP);
            String[] vals = splitCsv(optValue[index]);
            if (k >= 0 && k < vals.length && k < MULTI_FIELD_MAX) {
                multiFieldOption = index;
                multiFieldIndex = k;
                multiFieldBuffer = vals[k];
            }
        } else if (optType[index] == TYPE_AUTOTEXT) {
            int chipX = Math.max(x + 40, x + w - 90);
            int cmdW = Math.min(140, Math.max(20, chipX - (x + DETAIL_INDENT) - 4));
            int cmdX = chipX - 4 - cmdW;
            if (inRect(mouseX, mouseY, chipX, y + 1, optWidgetW[index], 12)) {
                armCapture(index);
            } else if (inRect(mouseX, mouseY, cmdX, y + 1, cmdW, 12)) {
                beginTextEdit(index, 1);
            } else if (inRect(mouseX, mouseY, x + w - 15, y + 1, 12, 12)) {
                setOptionValue(index, ";" + autoTextCommand(index));
            } else if (inRect(mouseX, mouseY, x + w - 10, y + 1, 10, 12)) {
                toast("Hotkey is locked");
            }
        } else if (optType[index] == TYPE_SOUND) {
            boolean nonDefault = optValue[index] != null
                    && !optValue[index].equals(optDefault[index]);
            if (nonDefault && inRect(mouseX, mouseY, x + w - 22, y + 3, 10, 10)) {
                resetOption(index);
            } else if (soundCatalog().length > 0) {
                boolean back = button == 1 || (button == 0 && Keyboard.isKeyDown(KEY_LSHIFT));
                cycleSound(index, back ? -1 : 1);
            } else if (inRect(mouseX, mouseY, optWidgetX[index], y + 1, optWidgetW[index], 12)) {
                beginTextEdit(index);
            }
        } else if (isCollectionType(index)) {
            if (!optExpand[index]) {
                optExpand[index] = true;
                optListScroll[index] = 0;
                optListPx[index] = 0;
                optListWheel[index] = 0;
            } else if (!isScrollStyleCollection(index) && mouseY < y + 17
                    && mouseX >= x + w - 16) {
                optExpand[index] = false;
            } else if (isScrollStyleCollection(index)
                    && inRect(mouseX, mouseY, x + w - 9, y + 2, 7, 10)) {
                if (optValue[index] != null && !optValue[index].equals(optDefault[index])) {
                    resetOption(index);
                }
            } else if (mouseY < y + 17 && !isScrollStyleCollection(index)) {
                // Search field: focus stays on the row; typing routes to the query.
                optCursor = index;
            } else {
                int top = isScrollStyleCollection(index) ? y + 2 : y + 17;
                int r = (mouseY - top) / LIST_ROW_H;
                int count = collectListRows(index);
                int rowIdx = optListScroll[index] + r;
                if (r >= 0 && rowIdx >= 0 && rowIdx < count) {
                    if (optType[index] == TYPE_SCROLL_LIST) {
                        boolean up = mouseX < x + 8 && (mouseY - top) % LIST_ROW_H < LIST_ROW_H / 2;
                        if (up && rowIdx > 0) {
                            moveListRow(index, rowIdx, rowIdx - 1);
                        } else if (!up && rowIdx < count - 1) {
                            moveListRow(index, rowIdx, rowIdx + 1);
                        }
                    } else if (optType[index] != TYPE_MAP) {
                        // multiSelect/list/set rows toggle (a set row removes its member).
                        toggleCsvValue(index, listRowIds[rowIdx]);
                    }
                }
            }
        } else {
            int trackX = sliderTrackX(index);
            int trackW = optTrackW[index];
            boolean nonDefault = optValue[index] != null && !optValue[index].equals(optDefault[index]);
            int valueW = this.q.a(formatOptionValue(index));
            int valueX = trackX - 8 - valueW;
            if (nonDefault && inRect(mouseX, mouseY, x + w - 9, y + 3, 8, 8)) {
                resetOption(index);
            } else if (inRect(mouseX, mouseY, valueX, y + 2, valueW, 10)) {
                beginTextEdit(index);
            } else if (mouseX >= optWidgetX[index] - 2
                    && mouseX <= optWidgetX[index] + optWidgetW[index] + 2) {
                draggingSlider = true;
                dragOption = index;
                sliderNotchOption = index;
                sliderNotchAt = System.currentTimeMillis();
                updateSlider(index, mouseX);
            }
        }
    }

    private boolean isCollectionType(int index) {
        return optType[index] == TYPE_MULTI_SELECT || optType[index] == TYPE_LIST
                || optType[index] == TYPE_SCROLL_LIST || optType[index] == TYPE_SET
                || optType[index] == TYPE_MAP;
    }

    /** Body clicks of an open collection widget: rows toggle values, scroll list reorders. */
    private void collectionClick(int index, int mouseX, int mouseY, int button) {
        int x = optCellX[index];
        int y = optRowY[index];
        int top = isScrollStyleCollection(index) ? y + 2 : y + 17;
        int r = (mouseY - top) / LIST_ROW_H;
        int count = collectListRows(index);
        int rows = Math.max(1, (y + optRowH[index] - 2 - top) / LIST_ROW_H);
        int maxScroll = Math.max(0, count - rows);
        int px = clampInt(optListPx[index], 0, maxScroll * LIST_ROW_H);
        int scroll = px / LIST_ROW_H;
        int rowIdx = scroll + r;
        if (r < 0 || rowIdx < 0 || rowIdx >= count) {
            return;
        }
        if (optType[index] == TYPE_SCROLL_LIST) {
            boolean up = mouseX < x + 8 && (mouseY - top) % LIST_ROW_H < LIST_ROW_H / 2;
            if (up && rowIdx > 0) {
                moveListRow(index, rowIdx, rowIdx - 1);
            } else if (!up && rowIdx < count - 1) {
                moveListRow(index, rowIdx, rowIdx + 1);
            }
        } else if (optType[index] != TYPE_MAP) {
            toggleCsvValue(index, listRowIds[rowIdx]);
        }
    }

    private void moveListRow(int index, int from, int to) {
        String[] vals = splitCsv(optValue[index]);
        if (from < 0 || from >= vals.length || to < 0 || to >= vals.length) {
            return;
        }
        String tmp = vals[from];
        vals[from] = vals[to];
        vals[to] = tmp;
        StringBuilder out = new StringBuilder();
        for (int k = 0; k < vals.length; k++) {
            if (k > 0) {
                out.append(',');
            }
            out.append(vals[k]);
        }
        setOptionValue(index, out.toString());
    }

    private void toggleCsvValue(int index, String id) {
        String[] vals = splitCsv(optValue[index]);
        int found = -1;
        for (int k = 0; k < vals.length; k++) {
            if (vals[k].equals(id)) {
                found = k;
                break;
            }
        }
        StringBuilder out = new StringBuilder();
        if (found >= 0) {
            for (int k = 0; k < vals.length; k++) {
                if (k == found) {
                    continue;
                }
                if (out.length() > 0) {
                    out.append(',');
                }
                out.append(vals[k]);
            }
        } else {
            out.append(optValue[index] == null ? "" : optValue[index]);
            if (out.length() > 0) {
                out.append(',');
            }
            out.append(id);
        }
        setOptionValue(index, out.toString());
    }

    private void beginTextEdit(int index) {
        beginTextEdit(index, 0);
    }

    /** Starts the 90x12 editor on the option value or on an auto-text command half. */
    private void beginTextEdit(int index, int part) {
        String source = part == 1 ? autoTextCommand(index)
                : (optValue[index] == null ? "" : optValue[index]);
        multiFieldOption = -1;
        textOption = index;
        textPart = part;
        textOptionBuffer = source;
        textOriginal = source;
        textCaret = source.length();
        textAnchor = textCaret;
        textScroll = 0;
        clampTextScroll();
    }

    private void resetOption(int index) {
        if (index < 0 || index >= optCount) {
            return;
        }
        setOptionValue(index, optDefault[index]);
    }

    private void updateSlider(int index, int mouseX) {
        int trackX = sliderTrackX(index);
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
        boolean shift = Keyboard.isKeyDown(KEY_LSHIFT) || Keyboard.isKeyDown(KEY_RSHIFT);
        double value;
        if (fraction <= 0.01) {
            value = min;
        } else if (fraction >= 0.99) {
            value = max;
        } else {
            value = min + fraction * (max - min);
        }
        double step = sliderStep(index, shift);
        // Lunar: NumberRule.method5(round(value/step)*step), clamped by the rule.
        double rounded = Math.round(value / step) * step;
        if (rounded < min) {
            rounded = min;
        } else if (rounded > max) {
            rounded = max;
        }
        if (optType[index] == TYPE_INT) {
            setOptionValue(index, String.valueOf((long) Math.round(rounded)));
        } else {
            setOptionValue(index, formatDec(rounded));
        }
    }

    /**
     * Lunar's step: 0.01 for fractional sliders (the rule rounds), 1 for integers, and
     * Shift precision {@code 10^floor(log10(range)+0.001)/10}.
     */
    private double sliderStep(int index, boolean shift) {
        if (shift) {
            double min = parseDouble(optMin[index], 0.0);
            double max = parseDouble(optMax[index], 1.0);
            return precisionStep(Math.abs(max - min));
        }
        return optType[index] == TYPE_INT ? 1.0 : SLIDER_STEP_DEFAULT;
    }

    private static double precisionStep(double range) {
        if (range <= 0.0 || Double.isNaN(range) || Double.isInfinite(range)) {
            return SLIDER_STEP_DEFAULT;
        }
        double step = Math.pow(10.0, Math.floor(Math.log10(range) + 0.001)) / 10.0;
        return step < 1e-6 ? 1e-6 : step;
    }

    private void nudgeNumber(int index, int direction) {
        nudgeNumber(index, direction,
                Keyboard.isKeyDown(KEY_LSHIFT) || Keyboard.isKeyDown(KEY_RSHIFT));
    }

    private void nudgeNumber(int index, int direction, boolean shift) {
        double min = parseDouble(optMin[index], 0.0);
        double max = parseDouble(optMax[index], 1.0);
        if (max < min) {
            double t = min;
            min = max;
            max = t;
        }
        double value = parseDouble(optValue[index], min);
        double step = sliderStep(index, shift);
        value += direction * step;
        if (value < min) {
            value = min;
        } else if (value > max) {
            value = max;
        }
        setOptionValue(index, optType[index] == TYPE_INT
                ? String.valueOf((long) Math.round(value)) : formatDec(value));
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
        if (index < 0 || index >= OjbsHelper.MAX_OPTION_SPECS) {
            return;
        }
        String stored = value == null ? "" : value;
        if (optType[index] == TYPE_KEYBIND) {
            stored = bindStore(stored);
        }
        if (optType[index] == TYPE_BOOLEAN) {
            // Start the 100 ms knob slide from where it is now.
            optAnimFrom[index] = "true".equals(optValue[index]) ? 1.0f : 0.0f;
            optAnimStart[index] = System.currentTimeMillis();
        }
        optValue[index] = stored;
        boolean bindChanged = isBindOption(index);
        if (selectedTab == TAB_SETTINGS) {
            if (settingsChip == SETTINGS_CHAT) {
                applyChatOption(index, optKey[index], stored);
                if (bindChanged) {
                    computeOptionClashes();
                }
                return;
            }
            // Same edit ring as mod options; the page source is the mod id Rust knows.
            if (settingsPagePushed && settingsSourceModId.length() > 0) {
                OjbsHelper.addModEdit(settingsSourceModId, optKey[index], stored);
            }
            if (bindChanged) {
                computeOptionClashes();
            }
            return;
        }
        if (selectedMod >= 0 && selectedMod < modCount) {
            modTouched[selectedMod] = ++touchClock;
            OjbsHelper.addModEdit(modIds[selectedMod], optKey[index], stored);
            hudApplyRingToHelper();
        }
        if (bindChanged) {
            computeOptionClashes();
        }
    }

    private void assignKeybind(String name) {
        if (selectedMod < 0 || selectedMod >= modCount) {
            return;
        }
        String value = bindStore(name);
        modKeybinds[selectedMod] = value;
        modTouched[selectedMod] = ++touchClock;
        OjbsHelper.addModEdit(modIds[selectedMod], "keybind", value);
        computeModClashes();
        computeOptionClashes();
        conflictName = modClashWith[selectedMod];
    }

    /** True for the six modifier keys the capture treats as chord prefixes. */
    private static boolean isCaptureModifier(int keyCode) {
        return keyCode == KEY_LSHIFT || keyCode == KEY_RSHIFT
                || keyCode == KEY_LCTRL || keyCode == KEY_RCTRL
                || keyCode == KEY_LALT || keyCode == KEY_RALT;
    }

    /** Chord bit of one modifier key, or 0. */
    private static int captureModifierFlag(int keyCode) {
        if (keyCode == KEY_LSHIFT || keyCode == KEY_RSHIFT) {
            return BIND_SHIFT;
        }
        if (keyCode == KEY_LCTRL || keyCode == KEY_RCTRL) {
            return BIND_CTRL;
        }
        if (keyCode == KEY_LALT || keyCode == KEY_RALT) {
            return BIND_ALT;
        }
        return 0;
    }

    /** Arms capture on an option (-1 for the mod keybind) with a clean chord buffer. */
    private void armCapture(int option) {
        capturingKey = true;
        captureOption = option;
        capturePendingKey = -1;
        captureMods = 0;
        captureKeyCount = 0;
    }

    /** Adds one value key to the chord being captured; duplicates and overflow ignored. */
    private void captureChordKey(int keyCode) {
        for (int k = 0; k < captureKeyCount; k++) {
            if (captureKeyCodes[k] == keyCode) {
                return;
            }
        }
        if (captureKeyCount >= MAX_CHORD_KEYS) {
            return;
        }
        captureKeyCodes[captureKeyCount++] = keyCode;
        capturePendingKey = -1;
    }

    /** True while any buffered chord key is still physically down. */
    private boolean captureAnyKeyDown() {
        for (int k = 0; k < captureKeyCount; k++) {
            if (Keyboard.isKeyDown(captureKeyCodes[k])) {
                return true;
            }
        }
        return false;
    }

    /** Modifiers physically down right now, merged into the capture chord at commit. */
    private static int liveModifierFlags() {
        int flags = 0;
        if (Keyboard.isKeyDown(KEY_LCTRL) || Keyboard.isKeyDown(KEY_RCTRL)) {
            flags |= BIND_CTRL;
        }
        if (Keyboard.isKeyDown(KEY_LALT) || Keyboard.isKeyDown(KEY_RALT)) {
            flags |= BIND_ALT;
        }
        if (Keyboard.isKeyDown(KEY_LSHIFT) || Keyboard.isKeyDown(KEY_RSHIFT)) {
            flags |= BIND_SHIFT;
        }
        return flags;
    }

    /** Chord text of the keys and modifiers captured so far (empty before any key). */
    private String capturePreview() {
        if (captureKeyCount == 0) {
            return "";
        }
        String[] keys = new String[captureKeyCount];
        for (int k = 0; k < captureKeyCount; k++) {
            keys[k] = keyName(captureKeyCodes[k]);
        }
        return bindChordText(captureMods | liveModifierFlags(), keys, captureKeyCount);
    }

    /** Commits the buffered chord: accumulated modifiers plus every captured value key. */
    private void commitCaptureChord() {
        if (captureKeyCount == 0) {
            return;
        }
        assignCaptured(capturePreview());
    }

    /** Chord text for one lone key (the 200 ms modifier hold), with its own flag dropped. */
    private String captureChordTextOf(int keyCode) {
        String[] keys = {keyName(keyCode)};
        return bindChordText(captureMods | liveModifierFlags(), keys, 1);
    }

    /** Routes a captured key to the armed option, or to the mod keybind when none is armed. */
    private void assignCaptured(String name) {
        capturePendingKey = -1;
        captureMods = 0;
        captureKeyCount = 0;
        if (captureOption >= 0 && captureOption < optCount) {
            if (optType[captureOption] == TYPE_AUTOTEXT) {
                setOptionValue(captureOption,
                        (name == null ? "" : name) + ";" + autoTextCommand(captureOption));
            } else {
                setOptionValue(captureOption, name == null ? "" : name);
            }
        } else {
            assignKeybind(name);
        }
        capturingKey = false;
        captureOption = -1;
    }

    /**
     * Text editor matching MenuButtonWidget: caret, selection, clipboard, word jumps and
     * horizontal scroll. Enter commits, Esc restores the value the edit began with.
     */
    private boolean textEditKey(char typedChar, int keyCode) {
        if (textOption < 0) {
            return false;
        }
        int max = textMaxLength(textOption);
        boolean shift = Keyboard.isKeyDown(KEY_LSHIFT) || Keyboard.isKeyDown(KEY_RSHIFT);
        boolean ctrl = Keyboard.isKeyDown(KEY_LCTRL) || Keyboard.isKeyDown(KEY_RCTRL);
        int len = textOptionBuffer.length();
        if (keyCode == KEY_ESCAPE) {
            textOptionBuffer = textOriginal;
            commitTextEdit(false);
            return true;
        }
        if (keyCode == KEY_ENTER) {
            commitTextEdit(true);
            return true;
        }
        if (ctrl && keyCode == KEY_A) {
            textAnchor = 0;
            textCaret = len;
            clampTextScroll();
            return true;
        }
        if (ctrl && keyCode == KEY_C) {
            clipboardSet(textSelection());
            return true;
        }
        if (ctrl && keyCode == KEY_X) {
            clipboardSet(textSelection());
            deleteTextSelection();
            clampTextScroll();
            return true;
        }
        if (ctrl && keyCode == KEY_V) {
            insertText(clipboardGet(), max);
            return true;
        }
        if (keyCode == KEY_BACK) {
            if (textCaret != textAnchor) {
                deleteTextSelection();
            } else if (textCaret > 0) {
                int from = ctrl ? wordLeft(textCaret) : textCaret - 1;
                textOptionBuffer = textOptionBuffer.substring(0, from)
                        + textOptionBuffer.substring(textCaret);
                textCaret = from;
                textAnchor = from;
            }
            clampTextScroll();
            return true;
        }
        if (keyCode == KEY_DELETE) {
            if (textCaret != textAnchor) {
                deleteTextSelection();
            } else if (textCaret < len) {
                int to = ctrl ? wordRight(textCaret) : textCaret + 1;
                textOptionBuffer = textOptionBuffer.substring(0, textCaret)
                        + textOptionBuffer.substring(to);
            }
            clampTextScroll();
            return true;
        }
        if (keyCode == KEY_LEFT) {
            moveTextCaret(ctrl ? wordLeft(textCaret) : textCaret - 1, shift);
            return true;
        }
        if (keyCode == KEY_RIGHT) {
            moveTextCaret(ctrl ? wordRight(textCaret) : textCaret + 1, shift);
            return true;
        }
        if (keyCode == KEY_HOME) {
            moveTextCaret(0, shift);
            return true;
        }
        if (keyCode == KEY_END) {
            moveTextCaret(len, shift);
            return true;
        }
        if (typedChar >= 32 && typedChar != 127 && !ctrl) {
            insertText(String.valueOf(typedChar), max);
        }
        return true;
    }

    private int textMaxLength(int index) {
        int declared = parseInt(optMax[index], 0);
        // A max that small is a boolean-ish bound from a coerced spec, not a length.
        return declared >= 16 ? Math.min(declared, 4096) : TEXT_MAX_DEFAULT;
    }

    private String textSelection() {
        int a = Math.min(textAnchor, textCaret);
        int b = Math.max(textAnchor, textCaret);
        return a == b ? "" : textOptionBuffer.substring(a, b);
    }

    private void deleteTextSelection() {
        int a = Math.min(textAnchor, textCaret);
        int b = Math.max(textAnchor, textCaret);
        if (a == b) {
            return;
        }
        textOptionBuffer = textOptionBuffer.substring(0, a) + textOptionBuffer.substring(b);
        textCaret = a;
        textAnchor = a;
    }

    private void insertText(String add, int max) {
        if (add == null || add.length() == 0) {
            return;
        }
        int a = Math.min(textAnchor, textCaret);
        int b = Math.max(textAnchor, textCaret);
        int room = max - (textOptionBuffer.length() - (b - a));
        if (room <= 0) {
            return;
        }
        String part = add.length() > room ? add.substring(0, room) : add;
        textOptionBuffer = textOptionBuffer.substring(0, a) + part + textOptionBuffer.substring(b);
        textCaret = a + part.length();
        textAnchor = textCaret;
        clampTextScroll();
    }

    private void moveTextCaret(int to, boolean select) {
        textCaret = clampInt(to, 0, textOptionBuffer.length());
        if (!select) {
            textAnchor = textCaret;
        }
        clampTextScroll();
    }

    /** Advances the first visible char until the caret is inside the field width. */
    private void clampTextScroll() {
        if (textOption < 0 || this.q == null) {
            return;
        }
        int len = textOptionBuffer.length();
        textCaret = clampInt(textCaret, 0, len);
        int room = Math.max(1, optWidgetW[textOption] - 8);
        if (textScroll > textCaret) {
            textScroll = textCaret;
        }
        while (textScroll < textCaret
                && this.q.a(textOptionBuffer.substring(textScroll, textCaret)) > room) {
            textScroll++;
        }
        if (textScroll > len) {
            textScroll = len;
        }
    }

    private int wordLeft(int from) {
        int p = clampInt(from, 0, textOptionBuffer.length());
        while (p > 0 && !Character.isLetterOrDigit(textOptionBuffer.charAt(p - 1))) {
            p--;
        }
        while (p > 0 && Character.isLetterOrDigit(textOptionBuffer.charAt(p - 1))) {
            p--;
        }
        return p;
    }

    private int wordRight(int from) {
        int p = clampInt(from, 0, textOptionBuffer.length());
        int len = textOptionBuffer.length();
        while (p < len && !Character.isLetterOrDigit(textOptionBuffer.charAt(p))) {
            p++;
        }
        while (p < len && Character.isLetterOrDigit(textOptionBuffer.charAt(p))) {
            p++;
        }
        return p;
    }

    private static String clipboardGet() {
        try {
            Object data = java.awt.Toolkit.getDefaultToolkit().getSystemClipboard()
                    .getData(java.awt.datatransfer.DataFlavor.stringFlavor);
            return data instanceof String ? (String) data : "";
        } catch (Throwable ignored) {
            return "";
        }
    }

    private static void clipboardSet(String text) {
        if (text == null || text.length() == 0) {
            return;
        }
        try {
            java.awt.Toolkit.getDefaultToolkit().getSystemClipboard()
                    .setContents(new java.awt.datatransfer.StringSelection(text), null);
        } catch (Throwable ignored) {
            // No clipboard in this environment: the edit still applies.
        }
    }

    private void commitTextEdit(boolean apply) {
        if (textOption < 0) {
            return;
        }
        int i = textOption;
        if (apply) {
            if (textPart == 1) {
                setOptionValue(i, autoTextKey(i) + ";" + textOptionBuffer);
            } else if (optType[i] == TYPE_INT || optType[i] == TYPE_FLOAT) {
                double min = parseDouble(optMin[i], 0.0);
                double max = parseDouble(optMax[i], 1.0);
                if (max < min) {
                    double t = min;
                    min = max;
                    max = t;
                }
                double v = parseDouble(textOptionBuffer, min);
                v = Math.max(min, Math.min(max, v));
                setOptionValue(i, optType[i] == TYPE_INT
                        ? String.valueOf((long) Math.round(v)) : formatDec(v));
            } else {
                setOptionValue(i, textOptionBuffer);
            }
        }
        textOption = -1;
        textPart = 0;
    }

    /** One 16x12 numeric field: digits, one dot, optional minus; Enter commits, Tab advances. */
    private void multiFieldKey(char typedChar, int keyCode) {
        if (multiFieldOption < 0) {
            return;
        }
        if (keyCode == KEY_ESCAPE) {
            multiFieldOption = -1;
            return;
        }
        if (keyCode == KEY_ENTER || keyCode == KEY_TAB) {
            commitMultiField(keyCode == KEY_TAB);
            return;
        }
        if (keyCode == KEY_BACK) {
            if (multiFieldBuffer.length() > 0) {
                multiFieldBuffer = multiFieldBuffer.substring(0, multiFieldBuffer.length() - 1);
            }
            return;
        }
        if (typedChar >= 32 && typedChar != 127 && multiFieldBuffer.length() < 24
                && (Character.isDigit(typedChar) || typedChar == '-' || typedChar == '.'
                        || typedChar == ',')) {
            multiFieldBuffer += typedChar;
        }
    }

    private void commitMultiField(boolean advance) {
        if (multiFieldOption < 0) {
            return;
        }
        int i = multiFieldOption;
        String[] vals = splitCsv(optValue[i]);
        if (vals.length == 0) {
            vals = new String[]{""};
        }
        int at = clampInt(multiFieldIndex, 0, vals.length - 1);
        vals[at] = multiFieldBuffer.length() == 0 ? "0" : multiFieldBuffer;
        StringBuilder out = new StringBuilder();
        for (int k = 0; k < vals.length; k++) {
            if (k > 0) {
                out.append(',');
            }
            out.append(vals[k]);
        }
        setOptionValue(i, out.toString());
        if (advance && at + 1 < Math.min(vals.length, MULTI_FIELD_MAX)) {
            multiFieldIndex = at + 1;
            multiFieldBuffer = vals[at + 1];
        } else {
            multiFieldOption = -1;
        }
    }

    /** Typing into an open list's search field; arrows and other keys fall through. */
    private boolean collectionSearchKey(char typedChar, int keyCode) {
        int i = optCursor;
        if (i < 0 || i >= optCount) {
            return false;
        }
        if (keyCode == KEY_ESCAPE) {
            optExpand[i] = false;
            return true;
        }
        String query = optSearchText[i] == null ? "" : optSearchText[i];
        if (keyCode == KEY_BACK) {
            if (query.length() > 0) {
                optSearchText[i] = query.substring(0, query.length() - 1);
            }
            optListScroll[i] = 0;
            return true;
        }
        if (keyCode == KEY_ENTER) {
            int count = collectListRows(i);
            if (optType[i] == TYPE_MULTI_SELECT && query.length() > 0
                    && csvContains(optDefault[i], query)) {
                toggleCsvValue(i, query);
            } else if (count == 1) {
                toggleCsvValue(i, listRowIds[0]);
            } else if ((optType[i] == TYPE_LIST || optType[i] == TYPE_SET)
                    && query.length() > 0) {
                String base = optValue[i] == null ? "" : optValue[i];
                setOptionValue(i, base.length() == 0 ? query : base + "," + query);
                optSearchText[i] = "";
            }
            return true;
        }
        if (typedChar >= 32 && typedChar != 127) {
            optSearchText[i] = query + typedChar;
            optListScroll[i] = 0;
            return true;
        }
        return false;
    }

    private void openDropdown(int i) {
        if (i < 0 || i >= optCount) {
            return;
        }
        dropdownOption = i;
        dropdownQuery = "";
        pickerOption = -1;
        pickerDrag = 0;
        String[] choices = optChoices(i);
        int at = 0;
        for (int k = 0; k < choices.length; k++) {
            if (choices[k].equals(optValue[i])) {
                at = k;
                break;
            }
        }
        dropdownHover = at;
        dropdownScroll = clampInt(at - 2, 0, Math.max(0, choices.length - DD_MAX_ROWS));
        positionDropdown(i);
        dropdownMove(0);
    }

    /** Keys of the enum popup; typing filters, arrows walk, Enter picks, Esc closes. */
    private void dropdownKey(char typedChar, int keyCode) {
        if (dropdownOption < 0) {
            return;
        }
        dropdownFiltered();
        if (keyCode == KEY_ESCAPE) {
            dropdownOption = -1;
        } else if (keyCode == KEY_UP) {
            dropdownMove(-1);
        } else if (keyCode == KEY_DOWN) {
            dropdownMove(1);
        } else if (keyCode == KEY_PAGE_UP) {
            dropdownMove(-Math.max(1, dropdownRows));
        } else if (keyCode == KEY_PAGE_DOWN) {
            dropdownMove(Math.max(1, dropdownRows));
        } else if (keyCode == KEY_HOME) {
            dropdownHover = dropdownChoiceCount == 0 ? -1 : 0;
            dropdownScroll = 0;
        } else if (keyCode == KEY_END) {
            dropdownHover = dropdownChoiceCount == 0 ? -1 : dropdownChoiceCount - 1;
            dropdownScroll = Math.max(0, dropdownChoiceCount - dropdownRows);
        } else if (keyCode == KEY_ENTER) {
            if (dropdownHover >= 0 && dropdownHover < dropdownChoiceCount) {
                setOptionValue(dropdownOption, dropdownChoices[dropdownHover]);
            }
            dropdownOption = -1;
        } else if (keyCode == KEY_BACK) {
            if (dropdownQuery.length() > 0) {
                dropdownQuery = dropdownQuery.substring(0, dropdownQuery.length() - 1);
            }
            dropdownFiltered();
            dropdownScroll = 0;
            dropdownHover = dropdownChoiceCount == 0 ? -1 : 0;
        } else if (typedChar >= 32 && typedChar != 127 && dropdownQuery.length() < MAX_SEARCH) {
            dropdownQuery += typedChar;
            dropdownFiltered();
            dropdownScroll = 0;
            dropdownHover = dropdownChoiceCount == 0 ? -1 : 0;
        }
        if (dropdownOption >= 0) {
            positionDropdown(dropdownOption);
        }
    }

    /** One click of the enum popup: a row picks, the search field keeps it open. */
    private boolean dropdownClick(int mouseX, int mouseY) {
        if (dropdownOption < 0) {
            return false;
        }
        if (!inRect(mouseX, mouseY, dropdownX, dropdownY, dropdownW, dropdownH)) {
            dropdownOption = -1;
            return false;
        }
        dropdownFiltered();
        int barX = dropdownX + dropdownW - 6;
        int barH = dropdownRows * DD_ROW_H;
        if (dropdownChoiceCount > dropdownRows
                && inRect(mouseX, mouseY, barX, dropdownRowTop, LIST_BAR_W, barH)) {
            // Dragging the enum scrollbar: map the click to a content offset.
            int content = dropdownChoiceCount * DD_ROW_H;
            int thumbH = Math.max(Math.min(barH * barH / content, barH), Math.min(LIST_THUMB_MIN,
                    barH / 2));
            int max = dropdownChoiceCount - dropdownRows;
            int u = (mouseY - dropdownRowTop - thumbH / 2) * max
                    / Math.max(1, barH - thumbH);
            dropdownScroll = clampInt(u, 0, max);
            return true;
        }
        int row = (mouseY - dropdownRowTop) / DD_ROW_H;
        int choice = dropdownScroll + row;
        if (row >= 0 && row < dropdownRows && choice >= 0 && choice < dropdownChoiceCount) {
            setOptionValue(dropdownOption, dropdownChoices[choice]);
            dropdownOption = -1;
        }
        return true;
    }

    private void profileRenameKey(char typedChar, int keyCode) {
        if (keyCode == KEY_ENTER) {
            profileCommitRename();
            return;
        }
        if (keyCode == KEY_ESCAPE) {
            profileEditing = false;
            profileEditIndex = -1;
            return;
        }
        if (keyCode == KEY_BACK) {
            if (profileEditText.length() > 0) {
                profileEditText = profileEditText.substring(0, profileEditText.length() - 1);
            }
            return;
        }
        if (typedChar >= 32 && typedChar != 127 && profileEditText.length() < 20) {
            profileEditText += typedChar;
        }
    }

    private void moveOptionCursor(int delta) {
        if (optFilterCount == 0) {
            return;
        }
        ensureOptFilter();
        int position = 0;
        for (int k = 0; k < optFilterCount; k++) {
            if (optFilter[k] == optCursor) {
                position = k;
                break;
            }
        }
        position = nearestSelectable(clampInt(position + delta, 0, optFilterCount - 1));
        optCursor = optFilter[position];
        int row = optRowIndex[optCursor] >= 0 ? optRowIndex[optCursor] : position;
        if (row < optScroll) {
            optScroll = row;
        }
        if (row >= optScroll + optVisibleRows) {
            optScroll = row - optVisibleRows + 1;
        }
        clampScroll();
    }

    /** Nearest non-header entry at or after {@code position}, else before it. */
    private int nearestSelectable(int position) {
        for (int k = position; k < optFilterCount; k++) {
            if (!optHeader[optFilter[k]]) {
                return k;
            }
        }
        for (int k = position - 1; k >= 0; k--) {
            if (!optHeader[optFilter[k]]) {
                return k;
            }
        }
        return position;
    }

    private void adjustCursorOption(int direction) {
        if (optFilterCount == 0) {
            return;
        }
        int i = optCursor;
        if (i < 0 || i >= optCount || optInert[i] || optHeader[i]) {
            return;
        }
        if (optType[i] == TYPE_BOOLEAN) {
            if (isExpandableToggle(i) && direction > 0 && !optTreeOpen[i]) {
                setTreeOpen(i, true);
            } else if (isExpandableToggle(i) && direction < 0 && optTreeOpen[i]) {
                setTreeOpen(i, false);
            } else {
                setOptionValue(i, "true".equals(optValue[i]) ? "false" : "true");
            }
        } else if (optType[i] == TYPE_SOUND) {
            if (soundCatalog().length > 0) {
                cycleSound(i, direction);
            } else {
                beginTextEdit(i);
            }
        } else if (optType[i] == TYPE_ENUM || optType[i] == TYPE_DROPDOWN) {
            cycleEnum(i, direction);
        } else if (optType[i] == TYPE_COLOR) {
            cycleColorSwatch(i, direction);
        } else if (optType[i] == TYPE_INT || optType[i] == TYPE_FLOAT) {
            nudgeNumber(i, direction);
        } else if (optType[i] == TYPE_TRI_STATE) {
            int seg = (triSegment(i) + direction + 3) % 3;
            setOptionValue(i, seg == 0 ? "false" : (seg == 1 ? "default" : "true"));
        } else if (isCollectionType(i)) {
            optExpand[i] = !optExpand[i];
            optListScroll[i] = 0;
        } else if (optType[i] == TYPE_MULTI_NUMBER) {
            String[] vals = splitCsv(optValue[i]);
            if (vals.length > 0) {
                multiFieldOption = i;
                multiFieldIndex = 0;
                multiFieldBuffer = vals[0];
            }
        } else if (optType[i] == TYPE_AUTOTEXT) {
            armCapture(i);
        }
    }

    /** Arrow keys on a colour row walk the default swatch set. */
    private void cycleColorSwatch(int index, int direction) {
        int current = parseColor(optValue[index], 0xFFFFFFFF);
        int at = 0;
        for (int k = 0; k < PICKER_DEFAULT_SWATCHES; k++) {
            if (PICKER_DEFAULTS[k] == current) {
                at = k;
                break;
            }
        }
        int next = ((at + direction) % PICKER_DEFAULT_SWATCHES + PICKER_DEFAULT_SWATCHES)
                % PICKER_DEFAULT_SWATCHES;
        setOptionValue(index, formatColorHex(PICKER_DEFAULTS[next]));
    }

    private void activateCursorOption() {
        if (optFilterCount == 0) {
            return;
        }
        int i = optCursor;
        if (i < 0 || i >= optCount || optInert[i] || optHeader[i]) {
            return;
        }
        if (optType[i] == TYPE_ACTION) {
            if (settingsChip == SETTINGS_CHAT) {
                applyChatOption(i, optKey[i], optValue[i]);
            }
            return;
        }
        if (optType[i] == TYPE_BOOLEAN) {
            setOptionValue(i, "true".equals(optValue[i]) ? "false" : "true");
        } else if (optType[i] == TYPE_SOUND) {
            if (soundCatalog().length > 0) {
                cycleSound(i, 1);
            } else {
                beginTextEdit(i);
            }
        } else if (optType[i] == TYPE_ENUM || optType[i] == TYPE_DROPDOWN) {
            openDropdown(i);
        } else if (optType[i] == TYPE_COLOR) {
            if (pickerOption == i) {
                pickerOption = -1;
                pickerDrag = 0;
            } else {
                openColorPicker(i);
            }
        } else if (optType[i] == TYPE_KEYBIND) {
            armCapture(i);
        } else if (optType[i] == TYPE_TEXT) {
            beginTextEdit(i);
        } else if (optType[i] == TYPE_TRI_STATE) {
            int seg = (triSegment(i) + 1) % 3;
            setOptionValue(i, seg == 0 ? "false" : (seg == 1 ? "default" : "true"));
        } else if (optType[i] == TYPE_MULTI_NUMBER) {
            String[] vals = splitCsv(optValue[i]);
            if (vals.length > 0) {
                multiFieldOption = i;
                multiFieldIndex = 0;
                multiFieldBuffer = vals[0];
            }
        } else if (optType[i] == TYPE_AUTOTEXT) {
            armCapture(i);
        } else if (isCollectionType(i)) {
            optExpand[i] = !optExpand[i];
            optListScroll[i] = 0;
        }
    }

    // ---- HUD layout editor ---------------------------------------------------------------

    private boolean isHudMod(int index) {
        return index >= 0 && index < modCount && "HUD".equalsIgnoreCase(modCategories[index]);
    }

    private int hudEntryFor(String id) {
        if (id == null) {
            return -1;
        }
        for (int i = 0; i < hudEntryCount; i++) {
            if (id.equals(hudEntryIds[i])) {
                return i;
            }
        }
        return -1;
    }

    private int hudEntryEnsure(String id) {
        int at = hudEntryFor(id);
        if (at >= 0) {
            return at;
        }
        if (id == null || hudEntryCount >= OjbsHelper.MAX_MODS) {
            return -1;
        }
        at = hudEntryCount++;
        hudEntryIds[at] = id;
        hudEntryAnchor[at] = 2; // topRight only as the fallback when the config says nothing
        hudEntryDx[at] = 0;
        hudEntryDy[at] = 0;
        hudEntryHidden[at] = false;
        hudEntryScale[at] = 1.0f;
        hudEntryDirty[at] = false;
        hudSeedEntry(at);
        return at;
    }

    /** Entries follow the mod table; ids are stable so a re-push never scrambles them. */
    private void hudSyncEntries() {
        for (int i = 0; i < modCount; i++) {
            if (isHudMod(i)) {
                hudEntryEnsure(modIds[i]);
            }
        }
    }

    /**
     * Re-reads every entry from the live HUD state. Runs when the editor opens so the canvas
     * shows the configured layout instead of every element stacked at topRight,0,0, and again
     * after a profile import.
     */
    private void hudSeedFromConfig() {
        for (int i = 0; i < hudEntryCount; i++) {
            hudSeedEntry(i);
        }
        hudApplyRingToHelper();
    }

    /**
     * Seeds one entry from the live config: the helper's HUD state first (anchor, inward
     * offset, enabled flag, scale), then the pushed option table ({@code lunarAnchor},
     * {@code x}, {@code y}, {@code hidden}, {@code scale}), which is newer when present.
     */
    private void hudSeedEntry(int entry) {
        if (entry < 0 || entry >= hudEntryCount) {
            return;
        }
        String id = hudEntryIds[entry];
        String eid = hudHelperElementId(id);
        int anchor = 2;
        int dx = 0;
        int dy = 0;
        boolean hidden = false;
        double scale = 1.0;
        if (eid != null) {
            anchor = hudAnchorIndex(OjbsHelper.getHudElementAnchor(eid));
            dx = Math.round(OjbsHelper.getHudElementX(eid));
            dy = Math.round(OjbsHelper.getHudElementY(eid));
            hidden = !OjbsHelper.isHudElementEnabled(eid);
        }
        // The helper falls back to generic specs when nothing was pushed, and its
        // getHudElementScale returns the resolved scale, not the stored option, so the
        // option table is read only for mods that actually carry one.
        int modIndex = hudModIndexForId(id);
        boolean hasSpecs = modIndex >= 0 && modOptionCounts[modIndex] > 0;
        String[] specs = hasSpecs ? OjbsHelper.getOptionSpec(id) : new String[0];
        for (int s = 0; s < specs.length; s++) {
            String[] f = specs[s] == null ? new String[0] : specs[s].split("\\|", -1);
            if (f.length < 3) {
                continue;
            }
            String key = f[0];
            String value = f[2];
            if ("lunarAnchor".equals(key) || "anchor".equals(key)) {
                int a = hudAnchorIndex(value);
                if (a >= 0) {
                    anchor = a;
                }
            } else if ("x".equals(key) || "dx".equals(key)) {
                dx = parseInt(value, dx);
            } else if ("y".equals(key) || "dy".equals(key)) {
                dy = parseInt(value, dy);
            } else if ("hidden".equals(key)) {
                hidden = "true".equalsIgnoreCase(value);
            } else if ("scale".equals(key)) {
                scale = parseDouble(value, scale);
            }
        }
        hudEntryAnchor[entry] = clampInt(anchor, 0, ANCHOR_COUNT - 1);
        hudEntryDx[entry] = dx;
        hudEntryDy[entry] = dy;
        hudEntryHidden[entry] = hidden;
        hudEntryScale[entry] = clampScale((float) scale);
        hudEntryDirty[entry] = false;
    }

    /** Helper HUD element id for one mod id, or null when the mod has no draw path. */
    private String hudHelperElementId(String modId) {
        if (modId == null) {
            return null;
        }
        String norm = hudNorm(modId);
        if (norm.length() == 0) {
            return null;
        }
        int count = OjbsHelper.getHudElementCount();
        for (int i = 0; i < count; i++) {
            String eid = OjbsHelper.getHudElementId(i);
            if (eid == null) {
                continue;
            }
            if (eid.equalsIgnoreCase(modId) || hudNorm(eid).equals(norm)) {
                return eid;
            }
        }
        return null;
    }

    /** Lower-case alphanumerics only: {@code armorstatus} matches {@code armor-status}. */
    private static String hudNorm(String value) {
        if (value == null) {
            return "";
        }
        StringBuilder out = new StringBuilder(value.length());
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
                out.append(c);
            } else if (c >= 'A' && c <= 'Z') {
                out.append((char) (c + 32));
            }
        }
        return out.toString();
    }

    /** Index in {@link #ANCHOR_IDS}; the legacy plain bottom centre folds to the left pair. */
    private static int hudAnchorIndex(String name) {
        if (name == null) {
            return -1;
        }
        String trimmed = name.trim();
        if (LEGACY_ANCHOR_BOTTOM_CENTER.equals(trimmed)) {
            return 7;
        }
        for (int i = 0; i < ANCHOR_COUNT; i++) {
            if (ANCHOR_IDS[i].equals(trimmed)) {
                return i;
            }
        }
        return -1;
    }

    private static float clampScale(float scale) {
        if (!(scale >= HUD_SCALE_MIN)) {
            return HUD_SCALE_MIN;
        }
        return scale > HUD_SCALE_MAX ? HUD_SCALE_MAX : scale;
    }

    private String hudEntryIdForMod(int modIndex) {
        return modIndex >= 0 && modIndex < modCount ? modIds[modIndex] : null;
    }

    /**
     * Lunar anchor origin inside the canvas, int pixels: pad 2, centre, and the bottom-centre
     * pair straddling the hotbar centre by 30 px. Index order matches
     * {@code OjbsHelper.HUD_ANCHOR_*}.
     */
    private int hudAnchorX(int anchor, int w) {
        switch (anchor) {
            case 0:
            case 3:
            case 6:
                return hudAreaX + HUD_PAD;
            case 1:
            case 4:
                return hudAreaX + (hudAreaW - w) / 2;
            case 7:
                return hudAreaX + hudAreaW / 2 - w + HUD_BOTTOM_CENTER_REACH;
            case 8:
                return hudAreaX + hudAreaW / 2 - HUD_BOTTOM_CENTER_REACH;
            case 9:
                return hudAreaX + hudAreaW - w - HUD_PAD;
            default:
                return hudAreaX + hudAreaW - w - HUD_PAD;
        }
    }

    private int hudAnchorY(int anchor, int h) {
        if (anchor <= 2) {
            return hudAreaY + HUD_PAD;
        }
        if (anchor <= 5) {
            return hudAreaY + (hudAreaH - h) / 2;
        }
        return hudAreaY + hudAreaH - h - HUD_PAD;
    }

    /** One pass over the HUD rows; boxes are the draggable stand-ins for live elements. */
    private void hudLayout() {
        if (this.q == null || selectedTab != TAB_HUD) {
            return;
        }
        int fh = this.q.a;
        hudCanvasX = contentX;
        hudCanvasY = contentY;
        hudCanvasW = contentW;
        hudCanvasH = contentH;
        // Two stacked bars on the canvas edge: primary actions (RESET / ADD / DONE / ?) and
        // the profile/preset strip above them. The layout area gets what is left.
        hudBarY = hudCanvasY + hudCanvasH - HUD_ACTION_H;
        hudProfileRowY = hudBarY - HUD_PROFILE_H - 1;
        hudInspectorY = hudCanvasY + fh + 2;
        hudAreaX = hudCanvasX;
        hudAreaY = hudInspectorY + fh + 2;
        hudAreaW = hudCanvasW;
        hudAreaH = Math.max(12, hudProfileRowY - 3 - hudAreaY);
        hudBarGap = 3;
        hudBarBtnX = hudCanvasX;
        hudBarBtnW = Math.max(12, (hudCanvasW - hudBarGap * (HUD_ACTION_LABELS.length - 1))
                / HUD_ACTION_LABELS.length);
        hudProfileBtnW = Math.max(10, (hudCanvasW - hudBarGap * 5) / 6);
        hudSyncEntries();
        for (int i = 0; i < modCount; i++) {
            hudBoxX[i] = -1;
            hudBoxY[i] = -1;
            hudBoxW[i] = 0;
            hudBoxH[i] = HUD_BOX_H;
        }
        for (int i = 0; i < modCount; i++) {
            if (!isHudMod(i)) {
                continue;
            }
            int entry = hudEntryFor(modIds[i]);
            if (entry < 0) {
                continue;
            }
            float scale = hudEntryScale[entry];
            int w = hudBoxWidthFor(i, scale);
            int h = hudBoxHeightFor(scale);
            hudBoxW[i] = w;
            hudBoxH[i] = h;
            hudBoxX[i] = hudAnchorX(hudEntryAnchor[entry], w) + hudEntryDx[entry];
            hudBoxY[i] = hudAnchorY(hudEntryAnchor[entry], h) + hudEntryDy[entry];
        }
        int primary = hudPrimary;
        hudGearX = -1;
        hudHideX = -1;
        hudScaleX = -1;
        if (primary >= 0 && primary < modCount && hudBoxX[primary] >= 0) {
            int hx = hudBoxX[primary] + hudBoxW[primary];
            hudGearX = clampInt(hx - HUD_HANDLE * 2 - 2, hudAreaX,
                    Math.max(hudAreaX, hudAreaX + hudAreaW - HUD_HANDLE * 2 - 2));
            hudGearY = clampInt(hudBoxY[primary] - HUD_HANDLE - 1, hudAreaY,
                    Math.max(hudAreaY, hudAreaY + hudAreaH - HUD_HANDLE));
            hudHideX = hudGearX + HUD_HANDLE + 2;
            hudHideY = hudGearY;
            hudScaleX = clampInt(hx - HUD_SCALE_HANDLE, hudAreaX,
                    Math.max(hudAreaX, hudAreaX + hudAreaW - HUD_SCALE_HANDLE));
            hudScaleY = clampInt(hudBoxY[primary] + hudBoxH[primary] - HUD_SCALE_HANDLE,
                    hudAreaY, Math.max(hudAreaY, hudAreaY + hudAreaH - HUD_SCALE_HANDLE));
        }
    }

    private void drawHudEditor() {
        if (hudCanvasW <= 8 || hudCanvasH <= 8) {
            return;
        }
        hudProfileEnsure();
        roundRect(hudCanvasX, hudCanvasY, hudCanvasW, hudCanvasH, RADIUS_CARD,
                (ED_SURFACE & 0x00FFFFFF) | 0x30000000);
        this.q.a("HUD Layout", hudCanvasX + 2, hudCanvasY + 2, ED_TEXT);
        String profile = hudProfileNames[hudProfileIndex] == null
                ? "Default" : hudProfileNames[hudProfileIndex];
        String right = fit(profile + " - L close", Math.max(1, hudCanvasW / 2));
        this.q.a(right, hudCanvasX + hudCanvasW - 4 - this.q.a(right), hudCanvasY + 2, ED_TEXT_DIM);
        drawHudInspector();

        if (hudGridVisible) {
            for (int gx = hudAreaX; gx <= hudAreaX + hudAreaW; gx += HUD_GRID) {
                fill(gx, hudAreaY, 1, hudAreaH, ED_GRID);
            }
            for (int gy = hudAreaY; gy <= hudAreaY + hudAreaH; gy += HUD_GRID) {
                fill(hudAreaX, gy, hudAreaW, 1, ED_GRID);
            }
        }
        for (int a = 0; a < ANCHOR_COUNT; a++) {
            int ax = hudAnchorX(a, 0);
            int ay = hudAnchorY(a, 0);
            fill(ax - 1, ay - 1, 3, 3, withAlpha(ED_TEXT_DIM, 0x60));
        }

        drawHudZones();
        for (int i = 0; i < modCount; i++) {
            if (!isHudMod(i) || hudBoxX[i] < 0) {
                continue;
            }
            drawHudBox(i);
        }
        if (hudGuideX >= 0) {
            fill(hudGuideX - 2, hudAreaY, 5, hudAreaH, withAlpha(HUD_ANCHOR_GUIDE_COLOR, 0x1E));
            dashedLine(hudGuideX, hudAreaY, hudAreaH, true, 4, 4, HUD_ANCHOR_GUIDE_COLOR);
        }
        if (hudGuideY >= 0) {
            fill(hudAreaX, hudGuideY - 2, hudAreaW, 5, withAlpha(HUD_ANCHOR_GUIDE_COLOR, 0x1E));
            dashedLine(hudAreaX, hudGuideY, hudAreaW, false, 4, 4, HUD_ANCHOR_GUIDE_COLOR);
        }
        drawHudMeasure();
        drawHudHandles();
        drawHudBar();
        drawHudHelp();

        int fh = this.q.a;
        int hintY = hudProfileRowY - fh - 1;
        if (!hudHelpVisible && hintY > hudAreaY + hudAreaH - fh) {
            String hint = "drag - Ctrl multi - arrows nudge - R reset - Del hide - G grid - S snap";
            this.q.a(fit(hint, hudCanvasW), hudCanvasX + 2, hintY, ED_TEXT_DIM);
        }
    }

    /**
     * LiquidBounce's 3x3 anchor zones while an element is dragged: zone border 15 % white
     * (accent when active), fill 3 % (18 % active), one dot per zone - 8 px idle at 55 %,
     * 14 px active with a ring - growing over {@link #MOTION_FAST_MS}. Zones sit under the
     * boxes so the dragged element stays readable.
     */
    private void drawHudZones() {
        if (!hudDragging || hudDragMod < 0) {
            return;
        }
        int zw = hudAreaW / 3;
        int zh = hudAreaH / 3;
        if (zw <= 0 || zh <= 0) {
            return;
        }
        float grow = motionProgress(hudZoneSince, MOTION_FAST_MS);
        for (int z = 0; z < 9; z++) {
            int zx = hudAreaX + (z % 3) * zw;
            int zy = hudAreaY + (z / 3) * zh;
            boolean active = z == hudZoneActive;
            roundRect(zx + 1, zy + 1, zw - 2, zh - 2, 2,
                    active ? withAlpha(ED_ACCENT, 0x2E) : withAlpha(ED_TEXT, 0x08));
            roundedOutline(zx + 1, zy + 1, zw - 2, zh - 2, 2,
                    active ? ED_ACCENT : withAlpha(ED_TEXT, 0x26));
        }
        for (int z = 0; z < 9; z++) {
            int cx = hudAreaX + (z % 3) * zw + zw / 2;
            int cy = hudAreaY + (z / 3) * zh + zh / 2;
            boolean active = z == hudZoneActive;
            int size = active
                    ? HUD_ZONE_DOT + Math.round((HUD_ZONE_DOT_ACTIVE - HUD_ZONE_DOT) * grow)
                    : HUD_ZONE_DOT;
            if (active) {
                roundedOutline(cx - size / 2 - 2, cy - size / 2 - 2, size + 4, size + 4, 3,
                        withAlpha(ED_ACCENT, 0x40 + Math.round(0x40 * grow)));
            }
            roundRect(cx - size / 2, cy - size / 2, size, size, 2,
                    withAlpha(active ? ED_ACCENT : ED_TEXT, active ? 0xFF : 0x8C));
        }
    }

    /**
     * OneConfig's measurement overlay while dragging: per side, the gap to the nearest
     * neighbour (or the 4 px screen padding), a dashed 3/3 line at 45 % and a 16 px badge
     * (5 px pad, radius 3) at 90 %. Gaps of 6 px or less are skipped as noise.
     */
    private void drawHudMeasure() {
        if (!hudDragging || hudDragMod < 0 || hudDragMod >= modCount) {
            return;
        }
        int x = hudBoxX[hudDragMod];
        int y = hudBoxY[hudDragMod];
        int w = hudBoxW[hudDragMod];
        int h = hudBoxH[hudDragMod] > 0 ? hudBoxH[hudDragMod] : HUD_BOX_H;
        if (x < 0 || y < 0) {
            return;
        }
        int left = hudAreaX + HUD_SNAP_PAD;
        int right = hudAreaX + hudAreaW - HUD_SNAP_PAD;
        int top = hudAreaY + HUD_SNAP_PAD;
        int bottom = hudAreaY + hudAreaH - HUD_SNAP_PAD;
        for (int i = 0; i < modCount; i++) {
            if (i == hudDragMod || !isHudMod(i) || hudBoxX[i] < 0) {
                continue;
            }
            int ox = hudBoxX[i];
            int oy = hudBoxY[i];
            int ow = hudBoxW[i];
            int oh = hudBoxH[i] > 0 ? hudBoxH[i] : HUD_BOX_H;
            if (oy < y + h && oy + oh > y) {
                if (ox + ow <= x && ox + ow > left) {
                    left = ox + ow;
                }
                if (ox >= x + w && ox < right) {
                    right = ox;
                }
            }
            if (ox < x + w && ox + ow > x) {
                if (oy + oh <= y && oy + oh > top) {
                    top = oy + oh;
                }
                if (oy >= y + h && oy < bottom) {
                    bottom = oy;
                }
            }
        }
        int midY = y + h / 2;
        int midX = x + w / 2;
        int dim = withAlpha(ED_ACCENT, 0x73);
        if (x - left > 6) {
            dashedLine(left, midY, x - left, false, HUD_MEASURE_DASH, HUD_MEASURE_GAP, dim);
            drawMeasureBadge(left + (x - left) / 2, midY, x - left);
        }
        if (right - (x + w) > 6) {
            dashedLine(x + w, midY, right - (x + w), false, HUD_MEASURE_DASH, HUD_MEASURE_GAP, dim);
            drawMeasureBadge(x + w + (right - (x + w)) / 2, midY, right - (x + w));
        }
        if (y - top > 6) {
            dashedLine(midX, top, y - top, true, HUD_MEASURE_DASH, HUD_MEASURE_GAP, dim);
            drawMeasureBadge(midX, top + (y - top) / 2, y - top);
        }
        if (bottom - (y + h) > 6) {
            dashedLine(midX, y + h, bottom - (y + h), true, HUD_MEASURE_DASH, HUD_MEASURE_GAP, dim);
            drawMeasureBadge(midX, y + h + (bottom - (y + h)) / 2, bottom - (y + h));
        }
    }

    /** 16 px measurement badge: accent plate, 5 px pad, radius 3, on-accent text. */
    private void drawMeasureBadge(int cx, int cy, int value) {
        String label = String.valueOf(value);
        int tw = this.q.a(label);
        int w = tw + HUD_BADGE_PAD * 2;
        int x = clampInt(cx - w / 2, hudAreaX, Math.max(hudAreaX, hudAreaX + hudAreaW - w));
        int y = clampInt(cy - HUD_BADGE_H / 2, hudAreaY,
                Math.max(hudAreaY, hudAreaY + hudAreaH - HUD_BADGE_H));
        roundRect(x, y, w, HUD_BADGE_H, HUD_BADGE_RADIUS, withAlpha(ED_ACCENT, 0xE6));
        this.q.a(label, x + HUD_BADGE_PAD, y + (HUD_BADGE_H - this.q.a) / 2 + 1, ED_ON_ACCENT);
    }

    /** Bounded dashed run: {@code dash} on, {@code gap} off, clipped to {@code len}. */
    private void dashedLine(int x, int y, int len, boolean vertical, int dash, int gap, int argb) {
        int stride = Math.max(1, dash + gap);
        for (int at = 0; at < len; at += stride) {
            int run = Math.min(dash, len - at);
            if (vertical) {
                fill(x, y + at, 1, run, argb);
            } else {
                fill(x + at, y, run, 1, argb);
            }
        }
    }

    /** 8x8 gear/X handles and the 5x5 aqua scale handle on the primary selection. */
    private void drawHudHandles() {
        if (hudGearX < 0) {
            return;
        }
        boolean gearHover = inRect(lastMouseX, lastMouseY, hudGearX - 1, hudGearY - 1,
                HUD_HANDLE + 2, HUD_HANDLE + 2);
        boolean hideHover = inRect(lastMouseX, lastMouseY, hudHideX - 1, hudHideY - 1,
                HUD_HANDLE + 2, HUD_HANDLE + 2);
        roundRect(hudGearX, hudGearY, HUD_HANDLE, HUD_HANDLE, 2,
                gearHover ? ED_ACCENT : ED_SURFACE_RAISED);
        roundedOutline(hudGearX, hudGearY, HUD_HANDLE, HUD_HANDLE, 2,
                gearHover ? withAlpha(WHITE, 0xC0) : ED_BORDER);
        drawGearGlyph(hudGearX + 2, hudGearY + 2, gearHover ? ED_ON_ACCENT : ED_TEXT);

        roundRect(hudHideX, hudHideY, HUD_HANDLE, HUD_HANDLE, 2,
                hideHover ? ED_DANGER : ED_SURFACE_RAISED);
        roundedOutline(hudHideX, hudHideY, HUD_HANDLE, HUD_HANDLE, 2,
                hideHover ? withAlpha(WHITE, 0xC0) : ED_BORDER);
        drawCross(hudHideX + 1, hudHideY + 1, HUD_HANDLE - 2, hideHover ? WHITE : ED_TEXT_DIM);

        if (hudScaleX >= 0) {
            boolean scaleHover = inRect(lastMouseX, lastMouseY, hudScaleX - 1, hudScaleY - 1,
                    HUD_SCALE_HANDLE + 2, HUD_SCALE_HANDLE + 2);
            fill(hudScaleX, hudScaleY, HUD_SCALE_HANDLE, HUD_SCALE_HANDLE, ED_SCALE);
            if (scaleHover) {
                roundedOutline(hudScaleX - 1, hudScaleY - 1, HUD_SCALE_HANDLE + 2,
                        HUD_SCALE_HANDLE + 2, 2, WHITE);
            }
        }
    }

    /** Primary action bar plus the profile/preset strip (research/90 top-10 item 2). */
    private void drawHudBar() {
        for (int b = 0; b < HUD_ACTION_LABELS.length; b++) {
            int bx = hudBarBtnX + b * (hudBarBtnW + hudBarGap);
            boolean hover = inRect(lastMouseX, lastMouseY, bx, hudBarY, hudBarBtnW, HUD_ACTION_H);
            roundRect(bx, hudBarY, hudBarBtnW, HUD_ACTION_H, RADIUS_CHIP,
                    hover ? withAlpha(ED_ACCENT, 0x8C) : withAlpha(ED_SURFACE_RAISED, 0xC0));
            roundedOutline(bx, hudBarY, hudBarBtnW, HUD_ACTION_H, RADIUS_CHIP,
                    hover ? ED_ACCENT : ED_BORDER);
            String label = HUD_ACTION_LABELS[b];
            this.q.a(label, bx + (hudBarBtnW - this.q.a(label)) / 2,
                    hudBarY + (HUD_ACTION_H - this.q.a) / 2 + 1, hover ? WHITE : ED_TEXT);
        }
        String[] labels = {"Save", "Next", "New", "Import", "Export", "Preset"};
        for (int b = 0; b < labels.length; b++) {
            int bx = hudBarBtnX + b * (hudProfileBtnW + hudBarGap);
            boolean hover = inRect(lastMouseX, lastMouseY, bx, hudProfileRowY,
                    hudProfileBtnW, HUD_PROFILE_H);
            roundRect(bx, hudProfileRowY, hudProfileBtnW, HUD_PROFILE_H, RADIUS_CHIP,
                    hover ? withAlpha(ED_ACCENT, 0x60) : withAlpha(ED_TEXT, 0x0F));
            String label = b == labels.length - 1 ? HUD_PRESET_NAMES[hudPresetIndex] : labels[b];
            String shown = fit(label, hudProfileBtnW - 4);
            this.q.a(shown, bx + (hudProfileBtnW - this.q.a(shown)) / 2, hudProfileRowY + 2,
                    hover ? WHITE : ED_TEXT_DIM);
        }
    }

    /** Shortcut plate: first open, then toggled by ?; fades in over {@link #MOTION_STD_MS}. */
    private void drawHudHelp() {
        if (!hudHelpVisible) {
            return;
        }
        String[] lines = {
            "drag move - Ctrl multi - arrows nudge - R reset",
            "[ ] anchor - +/- scale - G grid - S snap - Alt no snap",
            "Ctrl+Z/Y undo - Del hide - ADD unhide - DONE/L close"
        };
        float t = motionProgress(hudHelpSince, MOTION_STD_MS);
        int alpha = Math.round(0xE6 * t);
        int w = 0;
        for (int i = 0; i < lines.length; i++) {
            w = Math.max(w, this.q.a(lines[i]));
        }
        w += 8;
        int h = lines.length * 9 + 5;
        int x = hudCanvasX + 2;
        int y = Math.max(hudAreaY, hudProfileRowY - h - 2);
        roundRect(x, y, w, h, 3, withAlpha(ED_SURFACE, alpha));
        roundedOutline(x, y, w, h, 3, ED_BORDER);
        for (int i = 0; i < lines.length; i++) {
            this.q.a(lines[i], x + 4, y + 3 + i * 9, withAlpha(ED_TEXT_DIM, alpha));
        }
    }

    /**
     * Numeric inspector for the primary selection: anchor name, dx, dy, scale and a dummy
     * content string, so an element with no live data is still judgeable while editing.
     * With nothing selected it is the key hint line.
     */
    private void drawHudInspector() {
        int y = hudInspectorY;
        int entry = hudEntryFor(hudEntryIdForMod(hudPrimary));
        String line;
        int color = ED_TEXT_DIM;
        if (entry >= 0 && hudPrimary >= 0) {
            String preview = hudPreviewText(hudEntryIds[entry]);
            line = modNames[hudPrimary] + "  " + ANCHOR_IDS[hudEntryAnchor[entry]]
                    + "  x" + hudEntryDx[entry] + "  y" + hudEntryDy[entry]
                    + "  x" + hudScaleLabel(hudEntryScale[entry])
                    + (preview.length() > 0 ? "  " + preview : "");
            color = ED_ACCENT;
        } else {
            line = "click an element - Ctrl multi - RMB snap - [/] anchor - +/- scale";
        }
        this.q.a(fit(line, Math.max(1, hudCanvasW - 4)), hudCanvasX + 2, y, color);
    }

    /** One-char-per-hundred scale label without String.format in the draw loop. */
    private String hudScaleLabel(float scale) {
        int v = Math.round(scale * 100.0f);
        int frac = v % 100;
        return (v / 100) + "." + (frac < 10 ? "0" : "") + frac;
    }

    /** Representative content for an element, drawn when the live HUD has no data. */
    private String hudPreviewText(String id) {
        String n = hudNorm(id);
        if ("armorstatus".equals(n)) {
            return "Prot IV 32/64";
        }
        if ("potioneffects".equals(n)) {
            return "Speed II 1:23";
        }
        if ("scoreboard".equals(n)) {
            return "Objective 3 rows";
        }
        if ("stafflist".equals(n)) {
            return "Staff 2";
        }
        if ("ping".equals(n)) {
            return "12 ms";
        }
        if ("fps".equals(n)) {
            return "60 FPS";
        }
        if ("cps".equals(n)) {
            return "0 | 0 CPS";
        }
        if ("keystrokes".equals(n)) {
            return "W A S D";
        }
        if ("coordinates".equals(n)) {
            return "X 12 Y 64 Z -3";
        }
        if ("clock".equals(n)) {
            return "12:34";
        }
        if ("serveraddress".equals(n)) {
            return "play.example.net";
        }
        if ("memory".equals(n)) {
            return "245/4096 MB";
        }
        if ("velocity".equals(n)) {
            return "0.12 m/s";
        }
        if ("reach".equals(n)) {
            return "3.00";
        }
        if ("itemcounter".equals(n)) {
            return "64x Stone";
        }
        if ("chat".equals(n)) {
            return "<player> hi";
        }
        return "";
    }

    private void drawHudBox(int modIndex) {
        int x = hudBoxX[modIndex];
        int y = hudBoxY[modIndex];
        int w = hudBoxW[modIndex];
        int h = hudBoxH[modIndex] > 0 ? hudBoxH[modIndex] : HUD_BOX_H;
        int entry = hudEntryFor(modIds[modIndex]);
        boolean hidden = entry >= 0 && hudEntryHidden[entry];
        boolean selected = entry >= 0 && hudIsSelected(modIds[modIndex]);
        boolean hover = modIndex == hudHoverMod;
        int radius = Math.max(1, Math.min(RADIUS_CHIP, Math.min(w, h) / 2));
        int fillColor = hidden
                ? withAlpha(ED_TEXT, 0x18)
                : (selected ? withAlpha(ED_ACCENT, 0x3E)
                        : (hover ? withAlpha(ED_ACCENT, 0x33) : withAlpha(ED_TEXT, 0x14)));
        roundRect(x, y, w, h, radius, fillColor);
        roundedOutline(x, y, w, h, radius,
                selected ? ED_ACCENT
                        : (hover ? withAlpha(ED_ACCENT, 0x80) : withAlpha(ED_ACCENT, 0x33)));
        if (selected) {
            // Second 1 px outline reads as Lunar's 1.5-2 px selected stroke.
            roundedOutline(x + 1, y + 1, w - 2, h - 2, Math.max(1, radius - 1),
                    withAlpha(ED_ACCENT, 0x66));
        }
        if (entry >= 0 && (hudEntryAnchor[entry] != 2 || hudEntryDx[entry] != 0)) {
            fill(x, y, 2, h, selected ? ED_ACCENT : withAlpha(ED_ACCENT, 0x80));
        }
        int fh = this.q.a;
        String name = hidden ? modNames[modIndex] + " (hidden)" : modNames[modIndex];
        String preview = selected ? hudPreviewText(modIds[modIndex]) : "";
        String label = preview.length() > 0 ? name + "  " + preview : name;
        this.q.a(fit(label, w - 4), x + 2, y + (h - fh) / 2 + 1,
                hidden ? ED_TEXT_DIM : (selected ? WHITE : ED_TEXT));
    }

    private void drawGearGlyph(int x, int y) {
        drawGearGlyph(x, y, TEXT_DIM);
    }

    private void drawGearGlyph(int x, int y, int argb) {
        fill(x + 1, y, 2, 1, argb);
        fill(x, y + 1, 1, 2, argb);
        fill(x + 3, y + 1, 1, 2, argb);
        fill(x + 1, y + 3, 2, 1, argb);
        fill(x + 1, y + 1, 2, 2, argb);
        fill(x + 1, y + 1, 1, 1, ED_SURFACE_RAISED);
    }

    /** Topmost HUD box under the cursor, reverse draw order, 8 px hit padding. */
    private int hudModAt(int mouseX, int mouseY) {
        for (int i = modCount - 1; i >= 0; i--) {
            if (!isHudMod(i) || hudBoxX[i] < 0) {
                continue;
            }
            if (inRect(mouseX, mouseY, hudBoxX[i] - HUD_HIT_PAD, hudBoxY[i] - HUD_HIT_PAD,
                    hudBoxW[i] + HUD_HIT_PAD * 2,
                    (hudBoxH[i] > 0 ? hudBoxH[i] : HUD_BOX_H) + HUD_HIT_PAD * 2)) {
                return i;
            }
        }
        return -1;
    }

    private boolean hudIsSelected(String id) {
        return hudSelectionSlot(id) >= 0;
    }

    private int hudSelectionSlot(String id) {
        for (int i = 0; i < hudSelectCount; i++) {
            if (id != null && id.equals(hudSelectedIds[i])) {
                return i;
            }
        }
        return -1;
    }

    private void hudClearSelection() {
        for (int i = 0; i < hudSelectCount; i++) {
            hudSelectedIds[i] = null;
        }
        hudSelectCount = 0;
    }

    /**
     * Ctrl-style selection: {@code add} toggles the id, a plain select replaces the set.
     * The id list is bounded by {@link #HUD_SELECT_CAP}.
     */
    private void hudSelect(String id, boolean add) {
        if (id == null) {
            return;
        }
        int at = -1;
        for (int i = 0; i < hudSelectCount; i++) {
            if (id.equals(hudSelectedIds[i])) {
                at = i;
                break;
            }
        }
        if (add) {
            if (at >= 0) {
                for (int i = at; i < hudSelectCount - 1; i++) {
                    hudSelectedIds[i] = hudSelectedIds[i + 1];
                }
                hudSelectedIds[--hudSelectCount] = null;
                return;
            }
        } else {
            hudClearSelection();
        }
        if (hudSelectCount < HUD_SELECT_CAP) {
            hudSelectedIds[hudSelectCount++] = id;
        }
    }

    private void hudSelectAll() {
        hudClearSelection();
        for (int i = 0; i < modCount && hudSelectCount < HUD_SELECT_CAP; i++) {
            if (isHudMod(i)) {
                hudSelectedIds[hudSelectCount++] = modIds[i];
            }
        }
    }

    private void hudMousePress(int mouseX, int mouseY, int mouseButton) {
        hudHoverMod = hudModAt(mouseX, mouseY);
        if (mouseButton == 0 && hudScaleX >= 0
                && inRect(mouseX, mouseY, hudScaleX - 1, hudScaleY - 1,
                        HUD_SCALE_HANDLE + 2, HUD_SCALE_HANDLE + 2)) {
            hudBeginScale(mouseX);
            return;
        }
        if (hudGearX >= 0 && inRect(mouseX, mouseY, hudGearX - 1, hudGearY - 1,
                HUD_HANDLE + 2, HUD_HANDLE + 2)) {
            hudCloseEditor();
            focusArea = AREA_DETAIL;
            return;
        }
        if (hudHideX >= 0 && inRect(mouseX, mouseY, hudHideX - 1, hudHideY - 1,
                HUD_HANDLE + 2, HUD_HANDLE + 2)) {
            hudHideSelected();
            return;
        }
        if (hudHoverMod < 0) {
            if (mouseButton == 0) {
                hudClearSelection();
                hudPrimary = -1;
            }
            return;
        }
        String id = modIds[hudHoverMod];
        hudPrimary = hudHoverMod;
        focusArea = AREA_DETAIL;
        if (mouseButton == 1) {
            hudPressMod = hudHoverMod;
            hudPressX = mouseX;
            hudPressY = mouseY;
            hudPressMillis = System.currentTimeMillis();
            return;
        }
        if (mouseButton != 0) {
            return;
        }
        boolean ctrl = Keyboard.isKeyDown(KEY_LCTRL) || Keyboard.isKeyDown(KEY_RCTRL);
        if (ctrl) {
            hudSelect(id, true);
            return;
        }
        // Pressing an already-selected element keeps the group so the drag moves it.
        if (!hudIsSelected(id)) {
            hudSelect(id, false);
        }
        hudDragArmed = true;
        hudDragMod = hudHoverMod;
        hudPressX = mouseX;
        hudPressY = mouseY;
    }

    /** Starts a grouped drag: one undo step captures the whole selection before it moves. */
    private void hudBeginDrag() {
        hudDragging = true;
        hudPushUndo(false);
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            hudDragStartDx[k] = entry >= 0 ? hudEntryDx[entry] : 0;
            hudDragStartDy[k] = entry >= 0 ? hudEntryDy[entry] : 0;
        }
    }

    private void hudDragMove(int mouseX, int mouseY) {
        if (hudScaleDrag) {
            hudScaleTo(mouseX);
            return;
        }
        if (hudDragArmed && !hudDragging) {
            if (Math.abs(mouseX - hudPressX) < HUD_DRAG_THRESHOLD
                    && Math.abs(mouseY - hudPressY) < HUD_DRAG_THRESHOLD) {
                return;
            }
            hudBeginDrag();
        }
        if (!hudDragging) {
            return;
        }
        int rawDx = mouseX - hudPressX;
        int rawDy = mouseY - hudPressY;
        hudGuideX = -1;
        hudGuideY = -1;
        int adjustX = 0;
        int adjustY = 0;
        if (hudDragMod >= 0 && hudDragMod < modCount && hudBoxX[hudDragMod] >= 0) {
            int slot = hudSelectionSlot(modIds[hudDragMod]);
            if (slot < 0) {
                slot = 0;
            }
            int entry = hudEntryFor(modIds[hudDragMod]);
            if (entry >= 0) {
                int boxH = hudBoxH[hudDragMod] > 0 ? hudBoxH[hudDragMod] : HUD_BOX_H;
                int baseX = hudAnchorX(hudEntryAnchor[entry], hudBoxW[hudDragMod])
                        + hudDragStartDx[slot] + rawDx;
                int baseY = hudAnchorY(hudEntryAnchor[entry], boxH)
                        + hudDragStartDy[slot] + rawDy;
                adjustX = hudSnapAdjustX(baseX, hudBoxW[hudDragMod], hudDragMod);
                adjustY = hudSnapAdjustY(baseY, boxH, hudDragMod);
                int zone = hudZoneAt(baseX + adjustX, baseY + adjustY,
                        hudBoxW[hudDragMod], boxH);
                if (zone != hudZoneActive) {
                    hudZoneActive = zone;
                    hudZoneSince = System.currentTimeMillis();
                }
            }
        }
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            if (entry < 0) {
                continue;
            }
            hudEntryDx[entry] = hudDragStartDx[k] + rawDx + adjustX;
            hudEntryDy[entry] = hudDragStartDy[k] + rawDy + adjustY;
            hudEntryDirty[entry] = true;
            hudClampEntry(entry);
        }
    }

    private void hudBeginScale(int mouseX) {
        int entry = hudEntryFor(hudEntryIdForMod(hudPrimary));
        if (entry < 0 || hudPrimary < 0 || hudPrimary >= modCount) {
            return;
        }
        hudPushUndo(false);
        hudScaleDrag = true;
        hudScaleMod = hudPrimary;
        hudScaleStart = hudEntryScale[entry];
        hudScalePressX = mouseX;
        // Pivot is the box corner captured at press: the element grows away from it.
        hudScalePivotX = hudBoxX[hudPrimary];
        hudScalePivotY = hudBoxY[hudPrimary];
    }

    /**
     * Scale drag with Lunar's pivot: the pressed corner stays fixed while the element grows,
     * so the anchor edge never drifts. 0.5 px dead zone, 0.01 rounding, clamped 0.25..5.0.
     */
    private void hudScaleTo(int mouseX) {
        int entry = hudEntryFor(hudEntryIdForMod(hudScaleMod));
        if (entry < 0 || hudScaleMod < 0 || hudScaleMod >= modCount) {
            return;
        }
        float delta = mouseX - hudScalePressX;
        if (Math.abs(delta) < HUD_SCALE_DEAD) {
            return;
        }
        float raw = hudScaleStart + delta * HUD_SCALE_STEP;
        float scale = clampScale(Math.round(raw * 100.0f) / 100.0f);
        hudEntryScale[entry] = scale;
        hudEntryDirty[entry] = true;
        int w = hudBoxWidthFor(hudScaleMod, scale);
        int h = hudBoxHeightFor(scale);
        hudBoxW[hudScaleMod] = w;
        hudBoxH[hudScaleMod] = h;
        hudEntryDx[entry] = hudScalePivotX - hudAnchorX(hudEntryAnchor[entry], w);
        hudEntryDy[entry] = hudScalePivotY - hudAnchorY(hudEntryAnchor[entry], h);
        hudClampEntry(entry);
    }

    /** Box size for a scale, shared by layout, clamping and the scale pivot. */
    private int hudBoxWidthFor(int modIndex, float scale) {
        int textW = this.q == null || modIndex < 0 ? HUD_BOX_MIN_W : this.q.a(modNames[modIndex]) + 8;
        return clampInt(Math.round(textW * scale), HUD_BOX_MIN_W,
                Math.max(HUD_BOX_MIN_W, hudAreaW));
    }

    private int hudBoxHeightFor(float scale) {
        return clampInt(Math.round(HUD_BOX_H * scale), 8, Math.max(8, hudAreaH));
    }

    private void hudEndDrag() {
        if (hudScaleDrag) {
            hudFlushEntries(false);
            hudScaleDrag = false;
            hudScaleMod = -1;
        }
        if (hudDragging) {
            hudApplyDropZone();
            hudFlushEntries(false);
        }
        hudDragging = false;
        hudDragArmed = false;
        hudDragMod = -1;
        hudGuideX = -1;
        hudGuideY = -1;
        hudZoneActive = -1;
    }

    /**
     * On drop, the active 3x3 zone becomes the selection's anchor. Offsets are recomputed
     * from the element's drawn rect, so the element keeps its position and only its anchor
     * changes - a re-dock, never a teleport.
     */
    private void hudApplyDropZone() {
        if (hudZoneActive < 0 || hudDragMod < 0 || hudDragMod >= modCount) {
            return;
        }
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            if (entry < 0) {
                continue;
            }
            int w = hudBoxWidthFor(hudModIndexForId(hudSelectedIds[k]), hudEntryScale[entry]);
            int h = hudBoxHeightFor(hudEntryScale[entry]);
            int bx = hudAnchorX(hudEntryAnchor[entry], w) + hudEntryDx[entry];
            int by = hudAnchorY(hudEntryAnchor[entry], h) + hudEntryDy[entry];
            int anchor = hudAnchorForZone(hudZoneActive, bx + w / 2);
            hudEntryAnchor[entry] = anchor;
            hudEntryDx[entry] = bx - hudAnchorX(anchor, w);
            hudEntryDy[entry] = by - hudAnchorY(anchor, h);
            hudEntryDirty[entry] = true;
            hudClampEntry(entry);
        }
    }

    /** 3x3 zone under a box centre, row-major 0..8, clamped to the canvas. */
    private int hudZoneAt(int boxX, int boxY, int boxW, int boxH) {
        int cx = boxX + boxW / 2;
        int cy = boxY + boxH / 2;
        int col = clampInt((cx - hudAreaX) * 3 / Math.max(1, hudAreaW), 0, 2);
        int row = clampInt((cy - hudAreaY) * 3 / Math.max(1, hudAreaH), 0, 2);
        return row * 3 + col;
    }

    /** Zone -> one of Lunar's ten anchors; the bottom-centre cell splits by box centre. */
    private int hudAnchorForZone(int zone, int boxCentreX) {
        if (zone == 7) {
            return boxCentreX < hudAreaX + hudAreaW / 2 ? 7 : 8;
        }
        return zone <= 6 ? zone : 9;
    }

    /** RMB release inside 250 ms and 3 px resets the pressed element to its closest anchor. */
    private void hudReleasePress(int mouseX, int mouseY, int mouseButton) {
        int pressed = hudPressMod;
        hudPressMod = -1;
        if (pressed < 0 || mouseButton != 1) {
            return;
        }
        long elapsed = System.currentTimeMillis() - hudPressMillis;
        if (elapsed > HUD_RMB_RESET_MS
                || Math.abs(mouseX - hudPressX) >= HUD_DRAG_THRESHOLD
                || Math.abs(mouseY - hudPressY) >= HUD_DRAG_THRESHOLD) {
            return;
        }
        int entry = hudEntryFor(modIds[pressed]);
        if (entry < 0) {
            return;
        }
        hudPushUndo(false);
        hudResetEntryToClosest(entry, pressed);
        hudFlushEntries(false);
    }

    /**
     * Snap search per axis: screen padded edges (4 px), screen centre, the ten anchors, every
     * other element's edges / centres, then equal-gap candidates at 2 px touch. When nothing
     * magnetic is in range the position falls back to the 8 px grid. Closest wins, ties
     * resolve with {@link #HUD_ALIGN_EPSILON} so two candidates on one line never fight.
     * Guides stay live until the drag commits (the model itself moves). Alt disables.
     */
    private int hudSnapAdjustX(int boxX, int boxW, int selfMod) {
        if (!hudSnapEnabled || hudAltDown()) {
            return 0;
        }
        int best = 0;
        int bestDist = Integer.MAX_VALUE;

        int padLeft = hudAreaX + HUD_SNAP_PAD;
        int padRight = hudAreaX + hudAreaW - HUD_SNAP_PAD;
        int d = Math.abs(boxX - padLeft);
        if (d <= HUD_SNAP_CENTER && d < bestDist) {
            bestDist = d;
            best = padLeft - boxX;
            hudGuideX = padLeft;
        }
        d = Math.abs(boxX + boxW - padRight);
        if (d <= HUD_SNAP_CENTER && d + HUD_ALIGN_EPSILON < bestDist) {
            bestDist = d;
            best = padRight - (boxX + boxW);
            hudGuideX = padRight;
        }
        int screenCentre = hudAreaX + hudAreaW / 2;
        d = Math.abs(boxX + boxW / 2 - screenCentre);
        if (d <= HUD_SNAP_CENTER && d + HUD_ALIGN_EPSILON < bestDist) {
            bestDist = d;
            best = screenCentre - (boxX + boxW / 2);
            hudGuideX = screenCentre;
        }

        for (int a = 0; a < ANCHOR_COUNT; a++) {
            int origin = hudAnchorX(a, boxW);
            int edge = Math.abs(boxX - origin);
            if (edge <= HUD_SNAP_EDGE && edge + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = edge;
                best = origin - boxX;
                hudGuideX = origin;
            }
            int centre = Math.abs((boxX + boxW / 2) - (origin + boxW / 2));
            if (centre <= HUD_SNAP_CENTER && centre + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = centre;
                best = origin - boxX;
                hudGuideX = origin + boxW / 2;
            }
        }
        for (int i = 0; i < modCount; i++) {
            if (i == selfMod || !isHudMod(i) || hudBoxX[i] < 0) {
                continue;
            }
            int ox = hudBoxX[i];
            int ow = hudBoxW[i];
            for (int c = 0; c < 3; c++) {
                int mine = c == 0 ? boxX : (c == 1 ? boxX + boxW : boxX + boxW / 2);
                for (int t = 0; t < 3; t++) {
                    int theirs = t == 0 ? ox : (t == 1 ? ox + ow : ox + ow / 2);
                    int dd = Math.abs(mine - theirs);
                    int limit = c == 2 || t == 2 ? HUD_SNAP_CENTER : HUD_SNAP_EDGE;
                    if (dd <= limit && dd + HUD_ALIGN_EPSILON < bestDist) {
                        bestDist = dd;
                        best = theirs - mine;
                        hudGuideX = theirs;
                    }
                }
            }
            // Equal-gap: keep the same 2 px touch on either side of a neighbour.
            int gapRight = ox - HUD_MERGE_TOUCH - boxW;
            d = Math.abs(boxX - gapRight);
            if (d <= HUD_SNAP_EDGE && d + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = d;
                best = gapRight - boxX;
                hudGuideX = ox - HUD_MERGE_TOUCH;
            }
            int gapLeft = ox + ow + HUD_MERGE_TOUCH;
            d = Math.abs(boxX - gapLeft);
            if (d <= HUD_SNAP_EDGE && d + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = d;
                best = gapLeft - boxX;
                hudGuideX = ox + ow + HUD_MERGE_TOUCH;
            }
        }
        if (bestDist == Integer.MAX_VALUE) {
            int rel = boxX - hudAreaX;
            int grid = Math.round(rel / (float) HUD_GRID) * HUD_GRID;
            if (Math.abs(grid - rel) <= HUD_GRID / 2) {
                best = hudAreaX + grid - boxX;
                hudGuideX = hudAreaX + grid;
            }
        }
        return best;
    }

    /** Y twin of {@link #hudSnapAdjustX}: same pool, same thresholds, same grid fallback. */
    private int hudSnapAdjustY(int boxY, int boxH, int selfMod) {
        if (!hudSnapEnabled || hudAltDown()) {
            return 0;
        }
        int best = 0;
        int bestDist = Integer.MAX_VALUE;

        int padTop = hudAreaY + HUD_SNAP_PAD;
        int padBottom = hudAreaY + hudAreaH - HUD_SNAP_PAD;
        int d = Math.abs(boxY - padTop);
        if (d <= HUD_SNAP_CENTER && d < bestDist) {
            bestDist = d;
            best = padTop - boxY;
            hudGuideY = padTop;
        }
        d = Math.abs(boxY + boxH - padBottom);
        if (d <= HUD_SNAP_CENTER && d + HUD_ALIGN_EPSILON < bestDist) {
            bestDist = d;
            best = padBottom - (boxY + boxH);
            hudGuideY = padBottom;
        }
        int screenCentre = hudAreaY + hudAreaH / 2;
        d = Math.abs(boxY + boxH / 2 - screenCentre);
        if (d <= HUD_SNAP_CENTER && d + HUD_ALIGN_EPSILON < bestDist) {
            bestDist = d;
            best = screenCentre - (boxY + boxH / 2);
            hudGuideY = screenCentre;
        }

        for (int a = 0; a < ANCHOR_COUNT; a++) {
            int origin = hudAnchorY(a, boxH);
            int edge = Math.abs(boxY - origin);
            if (edge <= HUD_SNAP_EDGE && edge + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = edge;
                best = origin - boxY;
                hudGuideY = origin;
            }
            int centre = Math.abs((boxY + boxH / 2) - (origin + boxH / 2));
            if (centre <= HUD_SNAP_CENTER && centre + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = centre;
                best = origin - boxY;
                hudGuideY = origin + boxH / 2;
            }
        }
        for (int i = 0; i < modCount; i++) {
            if (i == selfMod || !isHudMod(i) || hudBoxY[i] < 0) {
                continue;
            }
            int oy = hudBoxY[i];
            int oh = hudBoxH[i] > 0 ? hudBoxH[i] : HUD_BOX_H;
            for (int c = 0; c < 3; c++) {
                int mine = c == 0 ? boxY : (c == 1 ? boxY + boxH : boxY + boxH / 2);
                for (int t = 0; t < 3; t++) {
                    int theirs = t == 0 ? oy : (t == 1 ? oy + oh : oy + oh / 2);
                    int dd = Math.abs(mine - theirs);
                    int limit = c == 2 || t == 2 ? HUD_SNAP_CENTER : HUD_SNAP_EDGE;
                    if (dd <= limit && dd + HUD_ALIGN_EPSILON < bestDist) {
                        bestDist = dd;
                        best = theirs - mine;
                        hudGuideY = theirs;
                    }
                }
            }
            int gapBelow = oy - HUD_MERGE_TOUCH - boxH;
            d = Math.abs(boxY - gapBelow);
            if (d <= HUD_SNAP_EDGE && d + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = d;
                best = gapBelow - boxY;
                hudGuideY = oy - HUD_MERGE_TOUCH;
            }
            int gapAbove = oy + oh + HUD_MERGE_TOUCH;
            d = Math.abs(boxY - gapAbove);
            if (d <= HUD_SNAP_EDGE && d + HUD_ALIGN_EPSILON < bestDist) {
                bestDist = d;
                best = gapAbove - boxY;
                hudGuideY = oy + oh + HUD_MERGE_TOUCH;
            }
        }
        if (bestDist == Integer.MAX_VALUE) {
            int rel = boxY - hudAreaY;
            int grid = Math.round(rel / (float) HUD_GRID) * HUD_GRID;
            if (Math.abs(grid - rel) <= HUD_GRID / 2) {
                best = hudAreaY + grid - boxY;
                hudGuideY = hudAreaY + grid;
            }
        }
        return best;
    }

    /** Alt suspends snapping for the frame, matching the editor convention. */
    private boolean hudAltDown() {
        return Keyboard.isKeyDown(KEY_LALT) || Keyboard.isKeyDown(KEY_RALT);
    }

    /** Cubic ease-out over {@code durationMs}: (w-1)^3 + 1, PanelStudio's curve. */
    private float motionProgress(long since, int durationMs) {
        long elapsed = System.currentTimeMillis() - since;
        if (elapsed <= 0) {
            return 0f;
        }
        if (elapsed >= durationMs) {
            return 1f;
        }
        float w = elapsed / (float) durationMs;
        float inv = w - 1f;
        return inv * inv * inv + 1f;
    }

    /** Same RGB, new alpha: the one way this file derives palette variants. */
    private static int withAlpha(int argb, int alpha) {
        return (argb & 0x00FFFFFF) | ((alpha & 0xFF) << 24);
    }

    private void hudClampEntry(int entry) {
        if (entry < 0 || entry >= hudEntryCount) {
            return;
        }
        if (hudAreaW <= 0 || hudAreaH <= 0) {
            return;
        }
        int anchor = hudEntryAnchor[entry];
        int mod = hudModIndexForId(hudEntryIds[entry]);
        int w = mod >= 0 && hudBoxW[mod] > 0 ? hudBoxW[mod] : HUD_BOX_MIN_W;
        int h = mod >= 0 && hudBoxH[mod] > 0 ? hudBoxH[mod] : HUD_BOX_H;
        int minX = hudAreaX - hudAnchorX(anchor, w);
        int maxX = hudAreaX + hudAreaW - w - hudAnchorX(anchor, w);
        int minY = hudAreaY - hudAnchorY(anchor, h);
        int maxY = hudAreaY + hudAreaH - h - hudAnchorY(anchor, h);
        hudEntryDx[entry] = clampInt(hudEntryDx[entry], minX, Math.max(minX, maxX));
        hudEntryDy[entry] = clampInt(hudEntryDy[entry], minY, Math.max(minY, maxY));
    }

    private void hudMoveSelected(int dx, int dy) {
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            if (entry < 0) {
                continue;
            }
            hudEntryDx[entry] += dx;
            hudEntryDy[entry] += dy;
            hudEntryDirty[entry] = true;
            hudClampEntry(entry);
        }
        hudFlushEntries(false);
    }

    private boolean hudEnsureSelection() {
        if (hudSelectCount > 0) {
            return true;
        }
        int target = hudPrimary >= 0 ? hudPrimary : selectedMod;
        if (target >= 0 && target < modCount && isHudMod(target)) {
            hudSelect(hudEntryIdForMod(target), false);
        }
        return hudSelectCount > 0;
    }

    /** Anchor cycle for the selection; the ten Lunar anchors wrap in enum order. */
    private void hudCycleAnchor(int direction) {
        if (!hudEnsureSelection()) {
            return;
        }
        hudPushUndo(false);
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            if (entry < 0) {
                continue;
            }
            hudEntryAnchor[entry] = (hudEntryAnchor[entry] + direction + ANCHOR_COUNT)
                    % ANCHOR_COUNT;
            hudEntryDirty[entry] = true;
            hudClampEntry(entry);
        }
        hudFlushEntries(false);
    }

    private void hudScaleSelected(float delta) {
        if (!hudEnsureSelection()) {
            return;
        }
        hudPushUndo(true, HUD_STEP_SCALE);
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            if (entry < 0) {
                continue;
            }
            hudEntryScale[entry] = clampScale(hudEntryScale[entry] + delta);
            hudEntryDirty[entry] = true;
            hudClampEntry(entry);
        }
        hudFlushEntries(false);
    }

    private void hudResetSelected() {
        if (!hudEnsureSelection()) {
            return;
        }
        hudPushUndo(false);
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            if (entry >= 0) {
                hudResetEntryToClosest(entry, hudModIndexForId(hudSelectedIds[k]));
            }
        }
        hudFlushEntries(false);
    }

    /** Detail-header position reset: nearest anchor, zero offsets, one undo step. */
    private void resetHudPosition() {
        if (selectedMod < 0 || selectedMod >= modCount) {
            return;
        }
        int entry = hudEntryFor(modIds[selectedMod]);
        if (entry < 0) {
            return;
        }
        hudPushUndo(false);
        hudResetEntryToClosest(entry, selectedMod);
        hudFlushEntries(false);
        toast("Position reset");
    }

    /** Nearest anchor to the element's current drawn rect, then zero offsets. */
    private void hudResetEntryToClosest(int entry, int modIndex) {
        if (entry < 0) {
            return;
        }
        int w = modIndex >= 0 && hudBoxW[modIndex] > 0 ? hudBoxW[modIndex] : HUD_BOX_MIN_W;
        int h = modIndex >= 0 && hudBoxH[modIndex] > 0 ? hudBoxH[modIndex] : HUD_BOX_H;
        int x = hudAnchorX(hudEntryAnchor[entry], w) + hudEntryDx[entry];
        int y = hudAnchorY(hudEntryAnchor[entry], h) + hudEntryDy[entry];
        int best = hudEntryAnchor[entry];
        int bestDist = Integer.MAX_VALUE;
        for (int a = 0; a < ANCHOR_COUNT; a++) {
            int ax = hudAnchorX(a, w);
            int ay = hudAnchorY(a, h);
            int dist = Math.abs(ax - x) + Math.abs(ay - y);
            if (dist < bestDist) {
                bestDist = dist;
                best = a;
            }
        }
        hudEntryAnchor[entry] = best;
        hudEntryDx[entry] = 0;
        hudEntryDy[entry] = 0;
        hudEntryDirty[entry] = true;
    }

    private int hudModIndexForId(String id) {
        for (int i = 0; i < modCount; i++) {
            if (id != null && id.equals(modIds[i])) {
                return i;
            }
        }
        return -1;
    }

    private void hudHideSelected() {
        if (hudSelectCount == 0) {
            return;
        }
        hudPushUndo(false);
        for (int k = 0; k < hudSelectCount; k++) {
            int entry = hudEntryFor(hudSelectedIds[k]);
            if (entry >= 0) {
                hudEntryHidden[entry] = !hudEntryHidden[entry];
                hudEntryDirty[entry] = true;
            }
        }
        hudFlushEntries(true);
    }

    // ---- grouped undo/redo ----------------------------------------------------------------

    private String hudSerialize() {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < hudEntryCount; i++) {
            if (hudEntryIds[i] == null) {
                continue;
            }
            if (out.length() > 0) {
                out.append(';');
            }
            out.append(hudEntryIds[i]).append(',')
                    .append(hudEntryAnchor[i]).append(',')
                    .append(hudEntryDx[i]).append(',')
                    .append(hudEntryDy[i]).append(',')
                    .append(hudEntryHidden[i] ? 1 : 0).append(',')
                    .append(hudScaleLabel(hudEntryScale[i]));
        }
        return out.toString();
    }

    private void hudRestore(String snapshot) {
        hudEntryCount = 0;
        for (int i = 0; i < OjbsHelper.MAX_MODS; i++) {
            hudEntryIds[i] = null;
        }
        if (snapshot != null && snapshot.length() > 0) {
            String[] rows = snapshot.split(";", -1);
            for (int r = 0; r < rows.length && hudEntryCount < OjbsHelper.MAX_MODS; r++) {
                String[] f = rows[r].split(",", -1);
                if (f.length < 4 || f[0] == null || f[0].length() == 0) {
                    continue;
                }
                int at = hudEntryEnsure(f[0]);
                if (at < 0) {
                    break;
                }
                hudEntryAnchor[at] = clampInt(parseInt(f[1], 2), 0, ANCHOR_COUNT - 1);
                hudEntryDx[at] = parseInt(f[2], 0);
                hudEntryDy[at] = parseInt(f[3], 0);
                hudEntryHidden[at] = f.length > 4 && "1".equals(f[4]);
                hudEntryScale[at] = clampScale((float) parseDouble(f.length > 5 ? f[5] : "1", 1.0));
                hudClampEntry(at);
            }
        }
        for (int i = 0; i < hudEntryCount; i++) {
            hudEntryDirty[i] = true;
        }
        for (int i = 0; i < hudSelectCount; i++) {
            if (hudEntryFor(hudSelectedIds[i]) < 0) {
                for (int j = i; j < hudSelectCount - 1; j++) {
                    hudSelectedIds[j] = hudSelectedIds[j + 1];
                }
                hudSelectedIds[--hudSelectCount] = null;
                i--;
            }
        }
        if (hudEntryFor(hudEntryIdForMod(hudPrimary)) < 0) {
            hudPrimary = -1;
        }
        hudFlushEntries(true);
    }

    private void hudPushUndo(boolean burst) {
        hudPushUndo(burst, 0);
    }

    /**
     * Captures the pre-gesture state. {@code burst} folds repeated gestures of the same kind
     * and selection inside {@link #HUD_NUDGE_BURST_MS} into one step (a poor man's Lunar
     * stepId); drags and discrete actions always push. A snapshot identical to the newest
     * entry is dropped - the 1e-3 float tolerance applied at the serialised precision -
     * unless an undo happened since (redo is then invalidated by the new edit).
     */
    private void hudPushUndo(boolean burst, int kind) {
        long now = System.currentTimeMillis();
        String snapshot = hudSerialize();
        if (hudRedoCount == 0 && hudUndoCount > 0 && snapshot.equals(hudUndo[hudUndoCount - 1])) {
            return;
        }
        String key = burst ? kind + ":" + hudSelectionKey() : "";
        if (burst && hudLastStepBurst && key.equals(hudLastStepKey)
                && now - hudLastStepMillis <= HUD_NUDGE_BURST_MS
                && hudUndoCount > 0) {
            hudLastStepMillis = now;
            return;
        }
        if (hudUndoCount >= HUD_UNDO_CAP) {
            System.arraycopy(hudUndo, 1, hudUndo, 0, HUD_UNDO_CAP - 1);
            hudUndoCount = HUD_UNDO_CAP - 1;
        }
        hudUndo[hudUndoCount++] = snapshot;
        hudRedoCount = 0;
        hudLastStepMillis = now;
        hudLastStepBurst = burst;
        hudLastStepKey = key;
    }

    private String hudSelectionKey() {
        StringBuilder key = new StringBuilder();
        for (int i = 0; i < hudSelectCount; i++) {
            if (i > 0) {
                key.append(',');
            }
            key.append(hudSelectedIds[i]);
        }
        return key.toString();
    }

    private void hudUndo() {
        if (hudUndoCount == 0) {
            return;
        }
        String current = hudSerialize();
        String snapshot = hudUndo[--hudUndoCount];
        hudUndo[hudUndoCount] = null;
        if (hudRedoCount < HUD_UNDO_CAP) {
            hudRedo[hudRedoCount++] = current;
        }
        hudLastStepBurst = false;
        hudRestore(snapshot);
    }

    private void hudRedo() {
        if (hudRedoCount == 0) {
            return;
        }
        String current = hudSerialize();
        String snapshot = hudRedo[--hudRedoCount];
        hudRedo[hudRedoCount] = null;
        if (hudUndoCount < HUD_UNDO_CAP) {
            hudUndo[hudUndoCount++] = current;
        }
        hudLastStepBurst = false;
        hudRestore(snapshot);
    }

    /** Pushes dirty placement rows into the shared edit ring and applies them live. */
    private void hudFlushEntries(boolean hiddenToo) {
        for (int i = 0; i < hudEntryCount; i++) {
            String id = hudEntryIds[i];
            if (id == null || !hudEntryDirty[i]) {
                continue;
            }
            pushHudEntry(i, hiddenToo);
            hudApplyEntryToHelper(i);
            hudEntryDirty[i] = false;
        }
    }

    /**
     * Save: a dense {@code panelIndex} for the whole layout, then the dirty rows (anchor,
     * x, y, scale, hidden), then the ring is applied to the live HUD. Pushing every row would
     * overflow the 64-entry ring, so unchanged rows are not re-sent.
     */
    private void hudSaveEntries() {
        int order = 0;
        for (int i = 0; i < hudEntryCount; i++) {
            if (hudEntryIds[i] == null) {
                continue;
            }
            // Zero is the default order, so it is not pushed.
            if (order > 0) {
                OjbsHelper.addModEdit(hudEntryIds[i], "panelIndex", String.valueOf(order));
            }
            order++;
        }
        hudFlushEntries(true);
        hudApplyEntriesToHelper();
        hudApplyRingToHelper();
    }

    private void pushHudEntry(int i, boolean hiddenToo) {
        String id = hudEntryIds[i];
        OjbsHelper.addModEdit(id, "lunarAnchor", ANCHOR_IDS[hudEntryAnchor[i]]);
        OjbsHelper.addModEdit(id, "x", String.valueOf(hudEntryDx[i]));
        OjbsHelper.addModEdit(id, "y", String.valueOf(hudEntryDy[i]));
        OjbsHelper.addModEdit(id, "scale", hudScaleLabel(hudEntryScale[i]));
        if (hiddenToo) {
            OjbsHelper.addModEdit(id, "hidden", String.valueOf(hudEntryHidden[i]));
        }
    }

    /** Mirrors one editor row into the helper's HUD state (the setHudElement* bridge). */
    private void hudApplyEntryToHelper(int entry) {
        if (entry < 0 || entry >= hudEntryCount) {
            return;
        }
        String eid = hudHelperElementId(hudEntryIds[entry]);
        if (eid == null) {
            return;
        }
        OjbsHelper.setHudElementAnchor(eid, ANCHOR_IDS[hudEntryAnchor[entry]]);
        OjbsHelper.setHudElementOffset(eid, hudEntryDx[entry], hudEntryDy[entry]);
        OjbsHelper.setHudElementScale(eid, hudEntryScale[entry]);
        OjbsHelper.setHudElementEnabled(eid, !hudEntryHidden[entry]);
    }

    /** Every editor row, applied on editor open and close so the HUD matches the canvas. */
    private void hudApplyEntriesToHelper() {
        for (int i = 0; i < hudEntryCount; i++) {
            hudApplyEntryToHelper(i);
        }
    }

    /**
     * Applies the pending edit ring to the helper HUD - the drain this checkout was missing.
     * The ring is left intact: Rust is still the persistence path, so consuming it here
     * would throw away the only copy of the edit.
     */
    private void hudApplyRingToHelper() {
        String[] edits = OjbsHelper.getModEdits();
        for (int i = 0; i < edits.length; i++) {
            String edit = edits[i];
            if (edit == null) {
                continue;
            }
            String[] f = edit.split("\\|", 3);
            if (f.length < 3) {
                continue;
            }
            String eid = hudHelperElementId(f[0]);
            if (eid == null) {
                continue;
            }
            String key = f[1];
            String value = f[2];
            if ("lunarAnchor".equals(key) || "anchor".equals(key)) {
                OjbsHelper.setHudElementAnchor(eid, value);
            } else if ("x".equals(key) || "dx".equals(key)) {
                OjbsHelper.setHudElementOffset(eid, (float) parseDouble(value, OjbsHelper.getHudElementX(eid)),
                        OjbsHelper.getHudElementY(eid));
            } else if ("y".equals(key) || "dy".equals(key)) {
                OjbsHelper.setHudElementOffset(eid, OjbsHelper.getHudElementX(eid),
                        (float) parseDouble(value, OjbsHelper.getHudElementY(eid)));
            } else if ("scale".equals(key)) {
                OjbsHelper.setHudElementScale(eid, (float) parseDouble(value, 1.0));
            } else if ("hidden".equals(key)) {
                OjbsHelper.setHudElementEnabled(eid, !"true".equalsIgnoreCase(value));
            } else if ("enabled".equals(key)) {
                OjbsHelper.setHudElementEnabled(eid, "true".equalsIgnoreCase(value));
            } else if ("background".equals(key)) {
                OjbsHelper.setHudElementBackground(eid, "true".equalsIgnoreCase(value));
            } else if ("border".equals(key)) {
                OjbsHelper.setHudElementBorder(eid, "true".equalsIgnoreCase(value));
            } else if ("textShadow".equals(key) || "shadow".equals(key)) {
                OjbsHelper.setHudElementTextShadow(eid, "true".equalsIgnoreCase(value));
            } else if ("roundedCorners".equals(key) || "rounded".equals(key)) {
                OjbsHelper.setHudElementRoundedCorners(eid, "true".equalsIgnoreCase(value));
            } else if ("chroma".equals(key)) {
                OjbsHelper.setHudElementChroma(eid, "true".equalsIgnoreCase(value));
            } else if ("chromaSpeed".equals(key)) {
                OjbsHelper.setHudElementChromaSpeed(eid, parseInt(value, 40));
            } else if ("chromaType".equals(key)) {
                OjbsHelper.setHudElementChromaType(eid, value);
            }
        }
    }

    // ---- profiles and presets ------------------------------------------------------------

    private void hudProfileEnsure() {
        if (hudProfileCount > 0) {
            return;
        }
        hudProfileNames[0] = "Default";
        hudProfileData[0] = "";
        hudProfileCount = 1;
        hudProfileIndex = 0;
    }

    private void hudProfileSwitch(int delta) {
        hudProfileEnsure();
        hudProfileData[hudProfileIndex] = hudSerialize();
        hudProfileIndex = ((hudProfileIndex + delta) % hudProfileCount + hudProfileCount)
                % hudProfileCount;
        hudPushUndo(false);
        String data = hudProfileData[hudProfileIndex];
        hudRestore(data == null ? "" : data);
    }

    /** Clone-on-create, capped at eight profiles like Lunar's profile list. */
    private void hudProfileNew() {
        hudProfileEnsure();
        if (hudProfileCount >= HUD_PROFILE_CAP) {
            return;
        }
        hudProfileData[hudProfileIndex] = hudSerialize();
        hudProfileNames[hudProfileCount] = "Profile " + (hudProfileCount + 1);
        hudProfileData[hudProfileCount] = hudSerialize();
        hudProfileIndex = hudProfileCount;
        hudProfileCount++;
    }

    /**
     * The helper exposes no profile path, so export travels through the existing edit ring
     * in bounded chunks (each value is capped at 64 chars by the bridge) for Rust to persist.
     */
    private void hudProfileExport() {
        hudProfileEnsure();
        String data = hudSerialize();
        hudProfileData[hudProfileIndex] = data;
        int total = (data.length() + HUD_EXPORT_CHUNK - 1) / HUD_EXPORT_CHUNK;
        if (total > HUD_EXPORT_CHUNKS) {
            total = HUD_EXPORT_CHUNKS;
        }
        // Newest-first: the ring drops its oldest entry, so writing the tail first keeps
        // every chunk of this export alive even when the ring already held other edits.
        for (int chunk = total - 1; chunk >= 0; chunk--) {
            int at = chunk * HUD_EXPORT_CHUNK;
            String part = data.substring(at, Math.min(data.length(), at + HUD_EXPORT_CHUNK));
            OjbsHelper.addModEdit("hud", "export-" + chunk, chunk + ":" + part);
        }
        OjbsHelper.addModEdit("hud", "export-count", String.valueOf(total));
    }

    /** Reassembles the newest export from the edit ring and applies it as a layout. */
    private void hudProfileImport() {
        String[] edits = OjbsHelper.getModEdits();
        int chunks = -1;
        for (int i = edits.length - 1; i >= 0 && chunks < 0; i--) {
            if (edits[i] != null && edits[i].startsWith("hud|export-count|")) {
                chunks = parseInt(edits[i].substring("hud|export-count|".length()), -1);
            }
        }
        if (chunks <= 0) {
            return;
        }
        StringBuilder data = new StringBuilder();
        for (int k = 0; k < chunks && k < HUD_EXPORT_CHUNKS; k++) {
            String prefix = "hud|export-" + k + "|";
            for (int i = edits.length - 1; i >= 0; i--) {
                if (edits[i] != null && edits[i].startsWith(prefix)) {
                    String value = edits[i].substring(prefix.length());
                    int colon = value.indexOf(':');
                    data.append(colon >= 0 ? value.substring(colon + 1) : value);
                    break;
                }
            }
        }
        if (data.length() == 0) {
            return;
        }
        hudPushUndo(false);
        hudRestore(data.toString());
    }

    /**
     * Deterministic layout presets: the names mirror Lunar's profile presets, the anchor
     * patterns are ours (no real preset data is exposed by the helper).
     */
    private void hudPresetApply() {
        hudPresetIndex = (hudPresetIndex + 1) % HUD_PRESET_NAMES.length;
        hudPushUndo(false);
        for (int i = 0; i < hudEntryCount; i++) {
            hudEntryAnchor[i] = hudPresetAnchor(hudPresetIndex, i);
            hudEntryDx[i] = 0;
            hudEntryDy[i] = 0;
            hudEntryDirty[i] = true;
            hudClampEntry(i);
        }
        hudFlushEntries(false);
    }

    private int hudPresetAnchor(int preset, int ordinal) {
        switch (preset) {
            case 1: { // Arena PvP: corner spread
                int[] pattern = {0, 2, 3, 5, 6, 9};
                return pattern[ordinal % pattern.length];
            }
            case 2: // Skyblock: stacked top-left
                return 0;
            case 3: { // UHC: centre and bottom-centre cluster
                int[] pattern = {4, 8, 7, 9};
                return pattern[ordinal % pattern.length];
            }
            default: // Default: stacked top-right
                return 2;
        }
    }

    private boolean hudBarClick(int mouseX, int mouseY, int mouseButton) {
        if (inRect(mouseX, mouseY, hudBarBtnX, hudBarY, hudCanvasW, HUD_ACTION_H)) {
            if (mouseButton != 0) {
                return true;
            }
            int slot = (mouseX - hudBarBtnX) / Math.max(1, hudBarBtnW + hudBarGap);
            switch (slot) {
                case 0: hudResetSelected(); break;
                case 1: hudAddElement(); break;
                case 2: hudCloseEditor(); break;
                case 3:
                    hudHelpVisible = !hudHelpVisible;
                    hudHelpSeen = true;
                    hudHelpSince = System.currentTimeMillis();
                    break;
                default: break;
            }
            return true;
        }
        if (!inRect(mouseX, mouseY, hudBarBtnX, hudProfileRowY, hudCanvasW, HUD_PROFILE_H)) {
            return false;
        }
        if (mouseButton != 0) {
            return true;
        }
        hudProfileEnsure();
        int slot = (mouseX - hudBarBtnX) / Math.max(1, hudProfileBtnW + hudBarGap);
        switch (slot) {
            case 0: hudProfileData[hudProfileIndex] = hudSerialize(); hudSaveEntries(); break;
            case 1: hudProfileSwitch(1); break;
            case 2: hudProfileNew(); break;
            case 3: hudProfileImport(); break;
            case 4: hudProfileExport(); break;
            case 5: hudPresetApply(); break;
            default: break;
        }
        return true;
    }

    private void hudOpenEditor() {
        hudEditMode = true;
        hudSeedFromConfig();
        hudHelpSince = System.currentTimeMillis();
        if (!hudHelpSeen) {
            hudHelpVisible = true;
        }
    }

    /** DONE / L / ESC: commits the canvas to the helper and stows the help plate. */
    private void hudCloseEditor() {
        hudDiscardGesture();
        hudEditMode = false;
        hudApplyEntriesToHelper();
        hudApplyRingToHelper();
        hudHelpSeen = true;
        hudHelpVisible = false;
    }

    /** Drops in-flight gesture state without touching the placement model. */
    private void hudDiscardGesture() {
        hudDragging = false;
        hudDragArmed = false;
        hudScaleDrag = false;
        hudScaleMod = -1;
        hudPressMod = -1;
        hudGuideX = -1;
        hudGuideY = -1;
        hudZoneActive = -1;
        pickerOption = -1;
        pickerDrag = 0;
        optionSearchFocused = false;
    }

    /**
     * ADD: the first hidden element comes back and is selected; with nothing hidden the
     * selection walks to the next HUD row. Bounded by the mod table.
     */
    private void hudAddElement() {
        for (int i = 0; i < hudEntryCount; i++) {
            if (hudEntryHidden[i] && hudEntryIds[i] != null) {
                hudEntryHidden[i] = false;
                hudEntryDirty[i] = true;
                hudPrimary = hudModIndexForId(hudEntryIds[i]);
                hudSelect(hudEntryIds[i], false);
                hudFlushEntries(true);
                return;
            }
        }
        if (modCount <= 0) {
            return;
        }
        int start = hudPrimary >= 0 ? hudPrimary : -1;
        for (int step = 1; step <= modCount; step++) {
            int i = ((start + step) % modCount + modCount) % modCount;
            if (isHudMod(i)) {
                hudPrimary = i;
                hudSelect(modIds[i], false);
                return;
            }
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
                // Esc clears to KEY_NONE (a reset to default is a separate action).
                assignCaptured("");
            } else if (keyCode == KEY_DELETE) {
                captureMods = 0;
                captureKeyCount = 0;
                capturePendingKey = -1;
            } else if (keyCode == KEY_BACK) {
                if (captureKeyCount > 0) {
                    captureKeyCount--;
                }
            } else if (keyCode == KEY_ENTER) {
                commitCaptureChord();
            } else if (isCaptureModifier(keyCode)) {
                // Modifiers accumulate into the chord; a lone one commits after 200 ms.
                captureMods |= captureModifierFlag(keyCode);
                capturePendingKey = keyCode;
                capturePendingSince = System.currentTimeMillis();
            } else if (keyCode != 0) {
                captureChordKey(keyCode);
            }
            return;
        }
        if (multiFieldOption >= 0) {
            multiFieldKey(typedChar, keyCode);
            return;
        }
        if (textOption >= 0) {
            textEditKey(typedChar, keyCode);
            return;
        }
        if (optCursor >= 0 && optCursor < optCount && isCollectionType(optCursor)
                && optExpand[optCursor] && !optionSearchFocused
                && collectionSearchKey(typedChar, keyCode)) {
            return;
        }
        if (dropdownOption >= 0) {
            dropdownKey(typedChar, keyCode);
            return;
        }
        if (profileEditing) {
            profileRenameKey(typedChar, keyCode);
            return;
        }
        if (selectedTab == TAB_WAYPOINTS && keyWaypointsText(typedChar, keyCode)) {
            return;
        }
        if (pickerHexKey(typedChar, keyCode)) {
            return;
        }
        if (pickerOption >= 0 && keyCode == KEY_ESCAPE) {
            pickerOption = -1;
            pickerDrag = 0;
            pickerHexEditing = false;
            return;
        }
        if (wheelActive) {
            if (keyCode == KEY_LEFT) {
                wheelPageStep(-1);
            } else if (keyCode == KEY_RIGHT) {
                wheelPageStep(1);
            } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                playWheelEmote(wheelPageEmote(wheelSector));
            }
            return;
        }
        boolean shift = Keyboard.isKeyDown(KEY_LSHIFT) || Keyboard.isKeyDown(KEY_RSHIFT);
        boolean ctrl = Keyboard.isKeyDown(KEY_LCTRL) || Keyboard.isKeyDown(KEY_RCTRL);
        if (selectedTab == TAB_HUD && hudEditMode && ctrl && !optionSearchFocused
                && focusArea != AREA_SEARCH) {
            if (keyCode == KEY_Z) {
                hudUndo();
                return;
            }
            if (keyCode == KEY_Y) {
                hudRedo();
                return;
            }
            if (keyCode == KEY_A) {
                hudSelectAll();
                return;
            }
            if (keyCode == KEY_X) {
                hudHideSelected();
                return;
            }
        }
        if (selectedTab == TAB_HUD && keyCode == KEY_L && !optionSearchFocused
                && focusArea != AREA_SEARCH) {
            if (hudEditMode) {
                hudCloseEditor();
            } else {
                hudDiscardGesture();
                hudOpenEditor();
            }
            return;
        }
        if (selectedTab == TAB_HUD && hudEditMode && focusArea != AREA_SEARCH
                && !optionSearchFocused && hudEditorKey(keyCode, shift)) {
            return;
        }
        if (optionSearchFocused && keyCode == KEY_ESCAPE) {
            optionSearchFocused = false;
            optionQuery = "";
            optFilterDirty = true;
            return;
        }
        if (selectedTab == TAB_WEBUI && webSubTab == WEB_SUB_SHARE && shareFieldFocused
                && keyCode == KEY_ESCAPE) {
            shareFieldFocused = false;
            return;
        }
        if (keyCode == KEY_ESCAPE) {
            handleEscape();
            return;
        }
        if (keyCode == KEY_TAB) {
            cycleFocus(shift ? -1 : 1);
            return;
        }
        if (focusArea == AREA_TABS) {
            if (keyCode == KEY_LEFT) {
                switchTab(nextVisibleTab(selectedTab, -1));
            } else if (keyCode == KEY_RIGHT) {
                switchTab(nextVisibleTab(selectedTab, 1));
            } else if (keyCode == KEY_ENTER && areaCount() > 1) {
                focusArea = 1;
                if (selectedTab == TAB_SETTINGS) {
                    focusArea = AREA_CHIPS;   // settings has no search rail
                } else if (selectedTab == TAB_WAYPOINTS || selectedTab == TAB_STAFF) {
                    focusArea = AREA_LIST;
                }
            }
            return;
        }
        switch (selectedTab) {
            case TAB_MODS:
            case TAB_HUD:
            case TAB_STAFF:
                keyMods(typedChar, keyCode);
                break;
            case TAB_WAYPOINTS:
                keyWaypoints(keyCode);
                break;
            case TAB_EMOTES:
                keyEmotes(keyCode);
                break;
            case TAB_COSMETICS:
                keyCosmetics(typedChar, keyCode);
                break;
            case TAB_SETTINGS:
                keySettings(typedChar, keyCode);
                break;
            case TAB_WEBUI:
                keyWebUi(typedChar, keyCode);
                break;
            default:
                break;
        }
        if (viewDirty) {
            rebuildView();
        }
    }

    /**
     * HUD editor keys while the canvas has focus: arrows nudge (5 px, Shift = 1 px fine
     * step), R resets the selection to its closest anchor, Delete hides it, G toggles the
     * grid and S the snap.
     */
    private boolean hudEditorKey(int keyCode, boolean shift) {
        if (keyCode == KEY_UP || keyCode == KEY_DOWN || keyCode == KEY_LEFT || keyCode == KEY_RIGHT) {
            if (focusArea != AREA_DETAIL) {
                return false;
            }
            int step = shift ? 1 : HUD_NUDGE;
            int dx = keyCode == KEY_LEFT ? -step : (keyCode == KEY_RIGHT ? step : 0);
            int dy = keyCode == KEY_UP ? -step : (keyCode == KEY_DOWN ? step : 0);
            if (!hudEnsureSelection()) {
                return true;
            }
            hudPushUndo(true, HUD_STEP_NUDGE);
            hudMoveSelected(dx, dy);
            return true;
        }
        if (keyCode == KEY_LBRACKET || keyCode == KEY_RBRACKET) {
            hudCycleAnchor(keyCode == KEY_RBRACKET ? 1 : -1);
            return true;
        }
        if (keyCode == KEY_MINUS || keyCode == KEY_EQUALS) {
            float step = shift ? HUD_SCALE_STEP : HUD_SCALE_STEP * 5.0f;
            hudScaleSelected(keyCode == KEY_EQUALS ? step : -step);
            return true;
        }
        if (keyCode == KEY_R) {
            hudResetSelected();
            return true;
        }
        if (keyCode == KEY_DELETE) {
            hudHideSelected();
            return true;
        }
        if (keyCode == KEY_G) {
            hudGridVisible = !hudGridVisible;
            return true;
        }
        if (keyCode == KEY_S) {
            hudSnapEnabled = !hudSnapEnabled;
            return true;
        }
        if (keyCode == KEY_H) {
            hudHelpVisible = !hudHelpVisible;
            hudHelpSeen = true;
            hudHelpSince = System.currentTimeMillis();
            return true;
        }
        return false;
    }

    /** Typing in the per-page option search; shared by the Mods detail and Settings pages. */
    private boolean optionSearchKey(char typedChar, int keyCode) {
        if (!optionSearchFocused) {
            return false;
        }
        if (keyCode == KEY_ESCAPE) {
            optionSearchFocused = false;
            optionQuery = "";
            optFilterDirty = true;
        } else if (keyCode == KEY_ENTER) {
            optionSearchFocused = false;
        } else if (keyCode == KEY_BACK) {
            if (optionQuery.length() > 0) {
                optionQuery = optionQuery.substring(0, optionQuery.length() - 1);
                optFilterDirty = true;
            }
        } else if (typedChar >= 32 && typedChar != 127 && optionQuery.length() < MAX_SEARCH) {
            optionQuery += typedChar;
            optFilterDirty = true;
        }
        return true;
    }

    private void keyMods(char typedChar, int keyCode) {
        if (optionSearchKey(typedChar, keyCode)) {
            return;
        }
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
            int count = Math.max(1, chipActiveCount);
            if (keyCode == KEY_LEFT) {
                focusChip = (focusChip + count - 1) % count;
            } else if (keyCode == KEY_RIGHT) {
                focusChip = (focusChip + 1) % count;
            } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                activateChip(focusChip);
            }
            return;
        }
        if (focusArea == AREA_LIST) {
            if (selectedTab == TAB_MODS || selectedTab == TAB_SETTINGS
                    || selectedTab == TAB_WAYPOINTS || selectedTab == TAB_STAFF) {
                if (keyCode == KEY_UP) {
                    profileSwitch(profileIndex - 1);
                } else if (keyCode == KEY_DOWN) {
                    profileSwitch(profileIndex + 1);
                } else if (keyCode == KEY_ENTER) {
                    profileBeginRename(profileIndex);
                }
                return;
            }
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
            if (selectedTab == TAB_MODS && !detailOpen) {
                if (visibleCount == 0) {
                    return;
                }
                int pos = 0;
                for (int k = 0; k < visibleCount; k++) {
                    if (visible[k] == selectedMod) {
                        pos = k;
                        break;
                    }
                }
                int cols = Math.max(1, cardCols);
                if (keyCode == KEY_LEFT) {
                    pos--;
                } else if (keyCode == KEY_RIGHT) {
                    pos++;
                } else if (keyCode == KEY_UP) {
                    pos -= cols;
                } else if (keyCode == KEY_DOWN) {
                    pos += cols;
                } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                    detailOpen = true;
                    return;
                } else {
                    return;
                }
                pos = clampInt(pos, 0, visibleCount - 1);
                selectMod(visible[pos]);
                int row = pos / cols;
                if (row < cardScroll) {
                    cardScroll = row;
                }
                if (row >= cardScroll + cardVisibleRows) {
                    cardScroll = row - cardVisibleRows + 1;
                }
                return;
            }
            if (typedChar == '/' && !capturingKey) {
                optionSearchFocused = true;
                return;
            }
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

    private void keySettings(char typedChar, int keyCode) {
        if (optionSearchKey(typedChar, keyCode)) {
            return;
        }
        if (settingsChip == SETTINGS_CHAT && chatPage == CHAT_PAGE_TABS
                && chatTabEditField >= 0) {
            chatTabEditKey(typedChar, keyCode);
            return;
        }
        if (focusArea == AREA_CHIPS) {
            int count = Math.max(1, chipActiveCount);
            if (keyCode == KEY_LEFT) {
                focusChip = (focusChip + count - 1) % count;
            } else if (keyCode == KEY_RIGHT) {
                focusChip = (focusChip + 1) % count;
            } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                selectSettingsPage(focusChip);
            }
            return;
        }
        if (focusArea == AREA_LIST) {
            if (keyCode == KEY_UP) {
                profileSwitch(profileIndex - 1);
            } else if (keyCode == KEY_DOWN) {
                profileSwitch(profileIndex + 1);
            } else if (keyCode == KEY_ENTER) {
                profileBeginRename(profileIndex);
            }
            return;
        }
        if (focusArea == AREA_DETAIL) {
            if (settingsChip == SETTINGS_CHAT && chatPage == CHAT_PAGE_TABS) {
                int count = OjbsHelper.getChatTabCount();
                if (keyCode == KEY_UP) {
                    chatTabSel = clampInt(chatTabSel - 1, 0, Math.max(0, count - 1));
                } else if (keyCode == KEY_DOWN) {
                    chatTabSel = clampInt(chatTabSel + 1, 0, Math.max(0, count - 1));
                } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                    chatTabButton(5);
                } else if (keyCode == KEY_DELETE) {
                    chatTabButton(6);
                }
                return;
            }
            if (typedChar == '/' && !capturingKey) {
                optionSearchFocused = true;
            } else if (keyCode == KEY_UP) {
                moveOptionCursor(-1);
            } else if (keyCode == KEY_DOWN) {
                moveOptionCursor(1);
            } else if (keyCode == KEY_LEFT) {
                adjustCursorOption(-1);
            } else if (keyCode == KEY_RIGHT) {
                adjustCursorOption(1);
            } else if (keyCode == KEY_ENTER || keyCode == KEY_SPACE) {
                activateCursorOption();
            } else if (keyCode == KEY_DELETE && optCursor >= 0 && optCursor < optCount
                    && !optInert[optCursor]) {
                resetOption(optCursor);
            }
            return;
        }
        // The four menu-local settings sit under the General option table.
        if (keyCode == KEY_UP) {
            settingCursor = (settingCursor + OjbsHelper.SETTING_COUNT - 1) % OjbsHelper.SETTING_COUNT;
        } else if (keyCode == KEY_DOWN) {
            settingCursor = (settingCursor + 1) % OjbsHelper.SETTING_COUNT;
        } else if (keyCode == KEY_LEFT || keyCode == KEY_RIGHT || keyCode == KEY_ENTER
                || keyCode == KEY_SPACE) {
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
        if ((selectedTab == TAB_WAYPOINTS || selectedTab == TAB_STAFF) && focusArea == AREA_SEARCH) {
            focusArea = AREA_LIST;
        }
        if (selectedTab == TAB_SETTINGS && focusArea == AREA_SEARCH) {
            focusArea = AREA_CHIPS;
        }
        if (selectedTab == TAB_COSMETICS && focusArea == AREA_CHIPS) {
            focusArea = AREA_LIST;
        }
        if (focusArea == AREA_CHIPS) {
            if (focusChip < 0 || focusChip >= Math.max(1, chipActiveCount)) {
                focusChip = 0;
            }
        }
    }

    /** Next tab in {@code dir} that is actually visible (staff hides without a staff mod). */
    private int nextVisibleTab(int from, int dir) {
        int i = from;
        for (int n = 0; n < TABS.length; n++) {
            i = (i + dir + TABS.length) % TABS.length;
            if (tabVisible(i)) {
                return i;
            }
        }
        return from;
    }

    private int areaCount() {
        switch (selectedTab) {
            case TAB_MODS:
            case TAB_HUD:
                return 5;
            case TAB_SETTINGS:
                return 4;
            case TAB_COSMETICS:
                return 5;
            default:
                return 2;
        }
    }

    private void switchTab(int index) {
        if (index < 0 || index >= TABS.length || index == selectedTab || !tabVisible(index)) {
            return;
        }
        selectedTab = index;
        overflowOpen = false;
        focusArea = AREA_TABS;
        capturingKey = false;
        captureOption = -1;
        capturePendingKey = -1;
        draggingSlider = false;
        dragOption = -1;
        pickerOption = -1;
        pickerDrag = 0;
        pickerHexEditing = false;
        optionSearchFocused = false;
        dropdownOption = -1;
        textOption = -1;
        detailOpen = false;
        profileEditing = false;
        profileEditIndex = -1;
        hudDragging = false;
        hudDragArmed = false;
        hudPressMod = -1;
        chatTabEditField = -1;
        optScroll = 0;
        optCursor = 0;
        layout();
        viewDirty = true;
        rebuildView();
        if (this.q != null) {
            layoutRail();
            layoutLists();
            layoutOptions();
            layoutEmotes();
        }
    }

    private void handleEscape() {
        if (overflowOpen) {
            overflowOpen = false;
            return;
        }
        if (selectedTab == TAB_WAYPOINTS && keyWaypointsEscape()) {
            return;
        }
        if (chatTabEditField >= 0) {
            chatTabEditField = -1;
            return;
        }
        if (capturingKey) {
            capturingKey = false;
            captureOption = -1;
            return;
        }
        if (dropdownOption >= 0) {
            dropdownOption = -1;
            return;
        }
        if (textOption >= 0) {
            textOption = -1;
            return;
        }
        if (profileEditing) {
            profileEditing = false;
            profileEditIndex = -1;
            return;
        }
        if (selectedTab == TAB_MODS && detailOpen) {
            detailOpen = false;
            return;
        }
        if (hudEditMode) {
            hudCloseEditor();
            return;
        }
        if (selectedTab == TAB_COSMETICS && focusArea == AREA_SEARCH) {
            focusArea = AREA_LIST;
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

        if (wheelActive) {
            wheelMousePress(mouseX, mouseY, mouseButton);
            return;
        }
        if (capturingKey) {
            if (mouseButton == 0) {
                // Lunar: left click while armed clears to KEY_NONE.
                assignCaptured("");
            } else {
                // KEY_MOUSE(n+1) travels as the "MOUSE<n+1>" suffix the Rust importer keeps.
                String[] keys = {"MOUSE" + (mouseButton + 1)};
                assignCaptured(bindChordText(captureMods, keys, 1));
            }
            return;
        }
        if (inRect(mouseX, mouseY, closeX, closeY, closeW, closeH)) {
            closeScreen();
            return;
        }
        if (inRect(mouseX, mouseY, tabOverflowX, tabY, tabOverflowW, tabH)) {
            overflowOpen = !overflowOpen;
            return;
        }
        if (overflowOpen) {
            for (int i = 0; i < TABS.length; i++) {
                if (overflowRowY[i] >= 0 && inRect(mouseX, mouseY, tabOverflowX, overflowRowY[i],
                        Math.max(1, overflowPanelW), TAB_OVERFLOW_ROW)) {
                    overflowOpen = false;
                    switchTab(i);
                    return;
                }
            }
            overflowOpen = false;
        }
        for (int i = 0; i < TABS.length; i++) {
            if (!tabVisible(i) || tabW[i] <= 0) {
                continue;
            }
            if (inRect(mouseX, mouseY, tabX[i], tabY, tabW[i], tabH)) {
                switchTab(i);
                return;
            }
        }
        switch (selectedTab) {
            case TAB_MODS:
                mouseMods(mouseX, mouseY, mouseButton);
                break;
            case TAB_HUD:
                mouseMods(mouseX, mouseY, mouseButton);
                break;
            case TAB_EMOTES:
                mouseEmotes(mouseX, mouseY);
                break;
            case TAB_COSMETICS:
                mouseCosmetics(mouseX, mouseY, mouseButton);
                break;
            case TAB_SETTINGS:
                mouseSettings(mouseX, mouseY, mouseButton);
                break;
            case TAB_WAYPOINTS:
                mouseWaypoints(mouseX, mouseY, mouseButton);
                break;
            case TAB_STAFF:
                mouseStaff(mouseX, mouseY, mouseButton);
                break;
            case TAB_APOLLO:
                for (int i = 0; i < APOLLO_SECTIONS; i++) {
                    if (inRect(mouseX, mouseY, railX + PAD, apolloRowY(i), railW - PAD * 2, 14)) {
                        apolloSection = i;
                        focusArea = 1;
                        return;
                    }
                }
                apolloContentClick(mouseX, mouseY);
                break;
            case TAB_WEBUI:
                mouseWebUi(mouseX, mouseY);
                break;
            default:
                break;
        }
        if (viewDirty) {
            rebuildView();
        }
    }

    private void mouseMods(int mouseX, int mouseY, int mouseButton) {
        if (selectedTab == TAB_MODS) {
            if (profileRailClick(mouseX, mouseY, mouseButton)) {
                return;
            }
            mouseModsTab(mouseX, mouseY, mouseButton);
            return;
        }
        // HUD tab: rail (search, chips, sort, mod rows) then the detail or the layout editor.
        if (inRect(mouseX, mouseY, searchX, searchY, searchW, searchH)) {
            optionSearchFocused = false;
            focusArea = AREA_SEARCH;
            return;
        }
        if (inRect(mouseX, mouseY, optSearchX, optSearchY, optSearchW, optSearchH) && !hudEditMode) {
            optionSearchFocused = true;
            focusArea = AREA_DETAIL;
            return;
        }
        for (int i = 0; i < chipActiveCount; i++) {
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
            if (rowKeyW[i] > 0
                    && inRect(mouseX, mouseY, rowKeyX[i], rowY[i] + 4, rowKeyW[i], 11)) {
                selectMod(i);
                if (mouseButton == 1) {
                    assignKeybind("");
                    toast("Keybind reset");
                } else {
                    armCapture(-1);
                    focusArea = AREA_DETAIL;
                }
                return;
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
        if (hudEditMode) {
            if (hudBarClick(mouseX, mouseY, mouseButton)) {
                return;
            }
            hudMousePress(mouseX, mouseY, mouseButton);
            return;
        }
        mouseModDetail(mouseX, mouseY, mouseButton, false);
    }

    /** Mods tab: card grid, or the detail page when one is open. */
    private void mouseModsTab(int mouseX, int mouseY, int mouseButton) {
        if (detailOpen) {
            mouseModDetail(mouseX, mouseY, mouseButton, true);
            return;
        }        for (int i = 0; i < chipActiveCount; i++) {
            if (inRect(mouseX, mouseY, chipX[i], chipY[i], chipW[i], CHIP_H)) {
                focusArea = AREA_CHIPS;
                focusChip = i;
                activateChip(i);
                return;
            }
        }
        if (inRect(mouseX, mouseY, sortX, sortY, sortW, sortH)) {
            if (mouseButton == 1) {
                sortMode = (sortMode + SORT_COUNT - 1) % SORT_COUNT;
            } else {
                sortMode = (sortMode + 1) % SORT_COUNT;
            }
            viewDirty = true;
            return;
        }
        if (inRect(mouseX, mouseY, layoutBtnX, layoutBtnY, layoutBtnW, layoutBtnH)) {
            cardCompact = !cardCompact;
            cardScroll = 0;
            return;
        }
        if (inRect(mouseX, mouseY, searchX, searchY, searchW, searchH)) {
            optionSearchFocused = false;
            focusArea = AREA_SEARCH;
            return;
        }
        for (int i = 0; i < modCount; i++) {
            if (cardX[i] < 0) {
                continue;
            }
            int h = cardCompact ? CARD_H_COMPACT : CARD_H;
            if (!inRect(mouseX, mouseY, cardX[i], cardY[i], cardW, h)) {
                continue;
            }
            if (cardCompact) {
                if (inRect(mouseX, mouseY, cardX[i] + cardW - 23, cardY[i] + 4, 18, 14)) {
                    toggleMod(i);
                    return;
                }
            } else {
                if (inRect(mouseX, mouseY, cardX[i], cardY[i] + CARD_H - 20, cardW, 20)) {
                    toggleMod(i);
                    return;
                }
                if (inRect(mouseX, mouseY, cardX[i] + 3, cardY[i] + 3, 11, 11)) {
                    modFavourite[i] = !modFavourite[i];
                    return;
                }
                if (inRect(mouseX, mouseY, cardX[i] + cardW - 16, cardY[i] + CARD_H - 38, 14, 18)) {
                    selectMod(i);
                    detailOpen = true;
                    focusArea = AREA_DETAIL;
                    return;
                }
            }
            selectMod(i);
            detailOpen = true;
            focusArea = AREA_DETAIL;
            return;
        }
        focusArea = AREA_DETAIL;
    }

    /**
     * Shared detail click: header icons, option search, colour picker overlay, then one
     * packed option cell. {@code canClose} false routes the back chevron to the rail.
     */
    private void mouseModDetail(int mouseX, int mouseY, int mouseButton, boolean canClose) {
        if (selectedMod < 0 || selectedMod >= modCount) {
            detailOpen = false;
            focusArea = AREA_DETAIL;
            return;
        }
        if (textOption >= 0) {
            commitTextEdit(true);
        }
        if (dropdownClick(mouseX, mouseY)) {
            return;
        }
        if (inRect(mouseX, mouseY, contentX, contentY + 3, 25, 18)) {
            if (canClose) {
                detailOpen = false;
            } else {
                focusArea = AREA_LIST;
            }
            return;
        }
        if (inRect(mouseX, mouseY, resetBtnX, resetBtnY, DETAIL_ICON, DETAIL_ICON)) {
            int changed = 0;
            for (int i = 0; i < optCount && changed < OjbsHelper.MAX_MOD_EDITS; i++) {
                if (optValue[i] == null || !optValue[i].equals(optDefault[i])) {
                    resetOption(i);
                    changed++;
                }
            }
            toast(changed == 0 ? "Already at defaults" : "Defaults restored");
            return;
        }
        if (posIconX >= 0 && inRect(mouseX, mouseY, posIconX, posIconY, DETAIL_ICON, DETAIL_ICON)) {
            resetHudPosition();
            return;
        }
        if (inRect(mouseX, mouseY, keyIconX, keyIconY, DETAIL_ICON, DETAIL_ICON)) {
            dropdownOption = -1;
            if (mouseButton == 1) {
                assignKeybind("");
                toast("Keybind reset");
            } else {
                armCapture(-1);
                focusArea = AREA_DETAIL;
            }
            return;
        }
        if (inRect(mouseX, mouseY, optSearchX, optSearchY, optSearchW, optSearchH)) {
            optionSearchFocused = true;
            focusArea = AREA_DETAIL;
            return;
        }
        if (pickerOption >= 0 && pickerClick(mouseX, mouseY)) {
            return;
        }
        if (mouseOptionRow(mouseX, mouseY, mouseButton)) {
            return;
        }
        focusArea = AREA_DETAIL;
    }

    /** Waypoints / staff placeholder: one button opens the matching mod's option page. */
    private void mouseAux(int mouseX, int mouseY) {
        if (profileRailClick(mouseX, mouseY, 0)) {
            return;
        }
        int mod = auxModFor(selectedTab);
        if (mod < 0) {
            return;
        }
        if (inRect(mouseX, mouseY, contentX, contentY + 60, Math.min(120, contentW), 14)) {
            switchTab(TAB_MODS);
            selectMod(mod);
            detailOpen = true;
            focusArea = AREA_DETAIL;
        }
    }

    private void mouseSettings(int mouseX, int mouseY, int mouseButton) {
        if (profileRailClick(mouseX, mouseY, mouseButton)) {
            return;
        }
        if (textOption >= 0) {
            commitTextEdit(true);
        }
        int sheetCloseX = contentX + contentW - 24;
        int sheetCloseY = contentY + SETTINGS_TAB_TOP;
        if (inRect(mouseX, mouseY, sheetCloseX, sheetCloseY, CLOSE_SIZE, CLOSE_SIZE)) {
            closeScreen();
            return;
        }
        for (int i = 0; i < chipActiveCount; i++) {
            if (inRect(mouseX, mouseY, chipX[i], chipY[i], chipW[i], CHIP_H)) {
                focusChip = i;
                selectSettingsPage(i);
                focusArea = AREA_CHIPS;
                return;
            }
        }
        if (settingsChip == SETTINGS_CHAT) {
            if (mouseChatPage(mouseX, mouseY, mouseButton)) {
                return;
            }
        }
        if ((settingsChip != SETTINGS_CHAT || chatPage == CHAT_PAGE_OPTIONS)
                && inRect(mouseX, mouseY, optSearchX, optSearchY, optSearchW, optSearchH)) {
            optionSearchFocused = true;
            focusArea = AREA_DETAIL;
            return;
        }
        if (dropdownClick(mouseX, mouseY)) {
            return;
        }
        if (pickerOption >= 0 && pickerClick(mouseX, mouseY)) {
            return;
        }
        for (int i = 0; i < OjbsHelper.SETTING_COUNT; i++) {
            if (settingX[i] >= 0
                    && inRect(mouseX, mouseY, settingX[i], settingY[i], settingW[i], OPTION_ROW_H)) {
                settingCursor = i;
                OjbsHelper.setSetting(i, !OjbsHelper.getSetting(i));
                focusArea = AREA_DETAIL;
                return;
            }
        }
        if (mouseOptionRow(mouseX, mouseY, mouseButton)) {
            return;
        }
        focusArea = AREA_DETAIL;
    }

    /** Chat page clicks: OPTIONS/TABS chips, tab rows (edit zones) and the tab action bar. */
    private boolean mouseChatPage(int mouseX, int mouseY, int mouseButton) {
        for (int i = 0; i < CHAT_SUB_COUNT; i++) {
            if (inRect(mouseX, mouseY, chatSubX[i], chatSubY, chatSubW[i], CHIP_H)) {
                chatPage = i;
                chatTabEditField = -1;
                dropdownOption = -1;
                pickerOption = -1;
                optionSearchFocused = false;
                loadedOptionModId = "";
                optScroll = 0;
                optCursor = 0;
                layoutSettingsTab();
                return true;
            }
        }
        if (chatPage != CHAT_PAGE_TABS) {
            return false;
        }
        if (chatTabEditField >= 0) {
            chatTabCommitEdit();
        }
        for (int i = 0; i < OjbsHelper.getChatTabCount(); i++) {
            int ry = chatTabRowY[i];
            if (ry < 0 || !inRect(mouseX, mouseY, contentX + 2, ry, contentW - 8,
                    CHAT_TAB_ROW_H - 2)) {
                continue;
            }
            if (mouseButton == 1) {
                if (i > 0) {
                    OjbsHelper.removeChatTab(i);
                    chatTabSel = clampInt(chatTabSel, 0,
                            Math.max(0, OjbsHelper.getChatTabCount() - 1));
                }
                return true;
            }
            chatTabSel = i;
            if (mouseY - ry < 11) {
                if (i > 0) {
                    chatTabBeginEdit(CHAT_TAB_FIELD_NAME);
                }
            } else if (mouseX < contentX + contentW / 2) {
                chatTabBeginEdit(CHAT_TAB_FIELD_PREFIX);
            } else {
                chatTabBeginEdit(CHAT_TAB_FIELD_PATTERNS);
            }
            return true;
        }
        for (int i = 0; i < CHAT_TAB_BTN_COUNT; i++) {
            if (inRect(mouseX, mouseY, chatTabBtnX[i], chatTabBarY, chatTabBtnW[i],
                    CHAT_TAB_BAR_H - 2)) {
                chatTabButton(i);
                return true;
            }
        }
        return true;
    }

    /** Shared option-row click for the mod detail pane and the settings pages. */
    private boolean mouseOptionRow(int mouseX, int mouseY, int mouseButton) {
        for (int r = 0; r < optVisibleRows; r++) {
            int row = optScroll + r;
            if (row >= optPackRowCount) {
                break;
            }
            for (int k = 0; k < 2; k++) {
                int i = k == 0 ? optPackRowA[row] : optPackRowB[row];
                if (i < 0 || optRowY[i] < 0) {
                    continue;
                }
                if (!inRect(mouseX, mouseY, optCellX[i], optRowY[i], optCellW[i], optRowH[i])) {
                    continue;
                }
                if (optHeader[i]) {
                    return true;
                }
                if (optInert[i]) {
                    toast(settingsChip == SETTINGS_CHAT
                            ? "Not exposed by the helper yet"
                            : "Reference row - option table not pushed");
                    return true;
                }
                handleOptionClick(i, mouseX, mouseY, mouseButton);
                focusArea = AREA_DETAIL;
                return true;
            }
        }
        return false;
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
            cosPreviewDrag = false;
            if (wheelActive && wheelDragFrom >= 0) {
                wheelMouseRelease(mouseX, mouseY);
                consecutiveErrors = 0;
                return;
            }
            if (resetHoldOption >= 0) {
                if (!resetHoldFired) {
                    resetOption(resetHoldOption);
                }
                resetHoldOption = -1;
                resetHoldFired = false;
            }
            if (pickerDrag >= 1 && pickerDrag <= 3) {
                commitPicker();
            } else if (pickerDrag == 4) {
                if (pickerOption >= 0) {
                    pushChromaEdit(pickerOption);
                }
                pickerDrag = 0;
            } else {
                pickerDrag = 0;
            }
            if (hudDragging || hudDragArmed || hudScaleDrag) {
                hudEndDrag();
            }
            if (hudPressMod >= 0) {
                hudReleasePress(mouseX, mouseY, mouseButton);
            }
            if (sliderNotchOption >= 0) {
                sliderNotchAt = System.currentTimeMillis();
            }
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
            if (cosPreviewDrag) {
                cosYaw += (mouseX - cosPreviewDragX) * COS_ROTATE_STEP;
                cosYaw = cosYaw % 360.0f;
                if (cosYaw < 0) {
                    cosYaw += 360.0f;
                }
                cosPitch = Math.max(-COS_PITCH_LIMIT, Math.min(COS_PITCH_LIMIT,
                        cosPitch + (mouseY - cosPreviewDragY) * COS_ROTATE_STEP));
                cosPreviewDragX = mouseX;
                cosPreviewDragY = mouseY;
                cosRequestPreview(false);
                consecutiveErrors = 0;
                return;
            }
            if (wheelActive && wheelDragFrom >= 0) {
                layout();
                layoutEmotes();
                wheelDragTo = wheelSectorAt(mouseX, mouseY);
                consecutiveErrors = 0;
                return;
            }
            if (hudDragArmed || hudDragging || hudScaleDrag) {
                layout();
                syncMods();
                layoutRail();
                layoutLists();
                layoutOptions();
                hudDragMove(mouseX, mouseY);
                consecutiveErrors = 0;
                return;
            }
            if (pickerDrag != 0 && pickerOption >= 0) {
                layout();
                syncOptions();
                layoutOptions();
                pickerDragAt(mouseX, mouseY);
                consecutiveErrors = 0;
                return;
            }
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
            if (dropdownOption >= 0) {
                // The enum popup is modal over the option list: the wheel walks its rows.
                dropdownMove(wheel > 0 ? -1 : 1);
                consecutiveErrors = 0;
                return;
            }
            // An open list widget takes the wheel first: 5 px quantiser over its own offset.
            for (int i = 0; i < optCount; i++) {
                if (optRowY[i] < 0 || !optExpand[i] || !isCollectionType(i)) {
                    continue;
                }
                int top = isScrollStyleCollection(i) ? optRowY[i] + 2 : optRowY[i] + 17;
                if (!inRect(mouseX, mouseY, optCellX[i], top, optCellW[i],
                        Math.max(1, optRowH[i] - (top - optRowY[i]) - 2))) {
                    continue;
                }
                int rows = Math.max(1, (optRowY[i] + optRowH[i] - 2 - top) / LIST_ROW_H);
                int count = collectListRows(i);
                int maxPx = Math.max(0, count - rows) * LIST_ROW_H;
                optListWheel[i] += wheel / 3;
                int n = Math.round(optListWheel[i] / 5.0f);
                optListWheel[i] -= n * 5;
                optListPx[i] = clampInt(optListPx[i] - n * 5, 0, maxPx);
                consecutiveErrors = 0;
                return;
            }
            if (wheelActive) {
                // Radial wheel is modal over the menu: scroll pages through the slots.
                wheelPageStep(wheel > 0 ? -1 : 1);
                consecutiveErrors = 0;
                return;
            }
            int step = wheel > 0 ? -3 : 3;
            if (selectedTab == TAB_MODS) {
                if (detailOpen && inRect(mouseX, mouseY, contentX, optionTop, contentW,
                        optionBottom - optionTop)) {
                    optScroll = clampInt(optScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, optMaxScroll));
                } else if (inRect(mouseX, mouseY, cardAreaX, cardAreaY, cardAreaW, cardAreaH)) {
                    cardScroll = clampInt(cardScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, cardRowCount - cardVisibleRows));
                }
            } else if (selectedTab == TAB_HUD) {
                if (inRect(mouseX, mouseY, railX, listTop, railW, listBottom - listTop)) {
                    listScroll = clampInt(listScroll + step, 0,
                            Math.max(0, visibleCount - listVisibleRows));
                } else if (!hudEditMode && inRect(mouseX, mouseY, contentX, optionTop, contentW,
                        optionBottom - optionTop)) {
                    optScroll = clampInt(optScroll + step, 0,
                            Math.max(0, optMaxScroll));
                } else if (focusArea == AREA_LIST) {
                    listScroll = clampInt(listScroll + step, 0,
                            Math.max(0, visibleCount - listVisibleRows));
                } else if (!hudEditMode && focusArea == AREA_DETAIL) {
                    optScroll = clampInt(optScroll + step, 0,
                            Math.max(0, optMaxScroll));
                }
            } else if (selectedTab == TAB_WAYPOINTS) {
                if (inRect(mouseX, mouseY, wpRailX, wpGroupListTop, wpRailW,
                        Math.max(0, wpGroupListBottom - wpGroupListTop))) {
                    wpGroupScroll = clampInt(wpGroupScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, wpGroupCount + 1 - Math.max(1, wpGroupVisibleRows)));
                } else if (inRect(mouseX, mouseY, wpListX, wpListY, wpListW, wpListH)) {
                    wpListScroll = clampInt(wpListScroll + step, 0,
                            Math.max(0, wpOrderCount - Math.max(1, wpListVisibleRows)));
                }
            } else if (selectedTab == TAB_SETTINGS) {
                if (settingsChip == SETTINGS_CHAT && chatPage == CHAT_PAGE_TABS
                        && chatTabListTop >= 0 && inRect(mouseX, mouseY, contentX,
                                chatTabListTop, contentW,
                                Math.max(0, chatTabListBottom - chatTabListTop))) {
                    chatTabScroll = clampInt(chatTabScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, OjbsHelper.getChatTabCount() - 1));
                } else if (inRect(mouseX, mouseY, contentX, settingsOptionsTop, contentW,
                        Math.max(0, settingsOptionsBottom - settingsOptionsTop))) {
                    optScroll = clampInt(optScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, optMaxScroll));
                }
            } else if (selectedTab == TAB_WEBUI) {
                if (webSubTab == WEB_SUB_SHARE) {
                    if (inRect(mouseX, mouseY, contentX + 1, shareListTop,
                            Math.max(1, contentW - 8),
                            Math.max(0, shareListBottom - shareListTop))) {
                        shareScroll = clampInt(shareScroll + (wheel > 0 ? -1 : 1), 0,
                                Math.max(0, shareListCount - shareRowsVisible));
                    }
                } else if (webSubTab == WEB_SUB_SKINS) {
                    if (inRect(mouseX, mouseY, contentX + 1, skinListTop,
                            Math.max(1, contentW - 8),
                            Math.max(0, skinListBottom - skinListTop))) {
                        skinScroll = clampInt(skinScroll + (wheel > 0 ? -1 : 1), 0,
                                Math.max(0, skinCount - skinRowsVisible));
                    }
                } else if (inRect(mouseX, mouseY, webRowX, webRowTop, webRowW,
                        Math.max(0, webRowBottom - webRowTop))) {
                    webRouteScroll = clampInt(webRouteScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, WEB_ROUTES.length - webRowsVisible));
                }
            }
            if (selectedTab == TAB_COSMETICS) {
                int railView = Math.max(1, (cosRailBottom - cosRailTop) / cosRailRowH);
                if (cosSubTab == COS_SUB_ITEMS && cosPreviewW > 0
                        && inRect(mouseX, mouseY, cosPreviewX, cosPreviewY, cosPreviewW,
                                cosPreviewH)) {
                    cosZoom = Math.max(COS_ZOOM_MIN, Math.min(COS_ZOOM_MAX,
                            cosZoom + (wheel > 0 ? COS_ZOOM_STEP : -COS_ZOOM_STEP)));
                    cosRequestPreview(false);
                } else if (cosRailTop >= 0 && inRect(mouseX, mouseY, railX, cosRailTop, railW,
                        Math.max(0, cosRailBottom - cosRailTop))) {
                    cosRailScroll = clampInt(cosRailScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, cosRailRows - railView));
                } else if (cosSubTab == COS_SUB_OUTFITS || cosSubTab == COS_SUB_WARDROBE) {
                    cosOutfitScroll = clampInt(cosOutfitScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, cosOutfitCount - Math.max(1, cosOutfitRowsVisible)));
                } else if (cosSubTab == COS_SUB_ITEMS
                        && inRect(mouseX, mouseY, cosGridX, cosGridY, cosGridW, cosGridH)) {
                    cosGridScroll = clampInt(cosGridScroll + (wheel > 0 ? -1 : 1), 0,
                            Math.max(0, cosRowCount - Math.max(1, cosRowsVisible)));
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
            return formatDec(parseDouble(optValue[index], 0.0));
        }
        return optValue[index];
    }

    /** Number-rule display: integers plain, fractions up to four decimals with zeros trimmed. */
    private static String formatDec(double value) {
        if (Double.isNaN(value) || Double.isInfinite(value)) {
            return "0";
        }
        if (value == Math.rint(value) && Math.abs(value) < 1e15) {
            return String.valueOf((long) value);
        }
        String s = String.format(java.util.Locale.ROOT, "%.4f", value);
        int end = s.length();
        while (end > 0 && s.charAt(end - 1) == '0') {
            end--;
        }
        if (end > 0 && s.charAt(end - 1) == '.') {
            end--;
        }
        return s.substring(0, end);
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

    // ---- colour conversion ---------------------------------------------------------------

    private static final char[] HEX_DIGITS = "0123456789ABCDEF".toCharArray();

    /**
     * Parses a colour option value. Accepted forms: {@code #AARRGGBB}, {@code #RRGGBB},
     * {@code 0x...}, a signed or unsigned decimal int32, or Lunar's
     * {@code {"value":<int>,"chroma":<bool>}} object text. A bare all-digit string is read
     * as decimal; hex needs a prefix or a letter.
     */
    private static int parseColor(String value, int fallback) {
        if (value == null) {
            return fallback;
        }
        String text = value.trim();
        if (text.length() == 0) {
            return fallback;
        }
        if (text.charAt(0) == '{') {
            int key = text.indexOf("\"value\"");
            if (key < 0) {
                return fallback;
            }
            int colon = text.indexOf(':', key + 7);
            if (colon < 0) {
                return fallback;
            }
            int end = colon + 1;
            while (end < text.length()) {
                char c = text.charAt(end);
                if (c == ',' || c == '}') {
                    break;
                }
                end++;
            }
            return parseColor(text.substring(colon + 1, end), fallback);
        }
        boolean hex = false;
        if (text.startsWith("#")) {
            text = text.substring(1);
            hex = true;
        } else if (text.startsWith("0x") || text.startsWith("0X")) {
            text = text.substring(2);
            hex = true;
        }
        if (text.length() == 0) {
            return fallback;
        }
        boolean signed = text.charAt(0) == '-';
        if (!hex) {
            for (int i = signed ? 1 : 0; i < text.length(); i++) {
                if (hexDigit(text.charAt(i)) < 0) {
                    return fallback;
                }
                if (text.charAt(i) >= 'a' && text.charAt(i) <= 'f'
                        || text.charAt(i) >= 'A' && text.charAt(i) <= 'F') {
                    hex = true;
                }
            }
        }
        try {
            if (hex) {
                long parsed = Long.parseLong(text, 16);
                if (text.length() == 6) {
                    parsed |= 0xFF000000L;
                }
                if (signed) {
                    parsed = -parsed;
                }
                return (int) parsed;
            }
            return (int) Long.parseLong(text);
        } catch (NumberFormatException ignored) {
            return fallback;
        }
    }

    private static String formatColorHex(int argb) {
        char[] out = new char[9];
        out[0] = '#';
        for (int i = 0; i < 8; i++) {
            out[i + 1] = HEX_DIGITS[(argb >>> ((7 - i) * 4)) & 0xF];
        }
        return new String(out);
    }

    /** Eight upper-case value chars, no leading {@code #} (the header renders it). */
    private static String hexValue(int argb) {
        char[] out = new char[8];
        for (int i = 0; i < 8; i++) {
            out[i] = HEX_DIGITS[(argb >>> ((7 - i) * 4)) & 0xF];
        }
        return new String(out);
    }

    /**
     * Chroma hue from Gui2Extension: {@code f = (100.1 - speed)/100};
     * WAVE {@code (now + position*2e7*f) / (1e10*f)} and SHIFT {@code now / (1e10*f)}.
     * Time is nanoseconds so a cycle is about ten seconds at speed 40.
     */
    private static int chromaHue(int speed, int type, int position) {
        float f = (100.1f - speed) / 100.0f;
        if (f <= 0.0f) {
            f = 0.001f;
        }
        double now = System.nanoTime();
        double hue = type == CHROMA_SHIFT
                ? (now / (1.0E10 * f)) % 1.0
                : ((now + position * 2.0E7 * f) / (1.0E10 * f)) % 1.0;
        int deg = (int) Math.round(hue * 360.0);
        return ((deg % 360) + 360) % 360;
    }

    /** Display-only chroma transform: keeps alpha, rotates hue, keeps saturation/brightness. */
    private int chromaArgb(int argb, int speed, int type, int position) {
        hsvFromArgb(argb, scratchHsv);
        return hsvToArgb(chromaHue(speed, type, position), scratchHsv[1], scratchHsv[2],
                (argb >>> 24) & 0xFF);
    }

    private static int hexDigit(char c) {
        if (c >= '0' && c <= '9') {
            return c - '0';
        }
        if (c >= 'a' && c <= 'f') {
            return c - 'a' + 10;
        }
        if (c >= 'A' && c <= 'F') {
            return c - 'A' + 10;
        }
        return -1;
    }

    /** HSVA (h 0..359, s/v/a 0..255) to packed ARGB. Integer in, integer out. */
    private static int hsvToArgb(int h, int s, int v, int a) {
        int hue = ((h % 360) + 360) % 360;
        float ss = s / 255.0f;
        float vv = v / 255.0f;
        float hh = hue / 60.0f;
        int sector = (int) Math.floor(hh);
        float f = hh - sector;
        float p = vv * (1.0f - ss);
        float q = vv * (1.0f - ss * f);
        float t = vv * (1.0f - ss * (1.0f - f));
        float r;
        float g;
        float b;
        switch (sector % 6) {
            case 0: r = vv; g = t; b = p; break;
            case 1: r = q; g = vv; b = p; break;
            case 2: r = p; g = vv; b = t; break;
            case 3: r = p; g = q; b = vv; break;
            case 4: r = t; g = p; b = vv; break;
            default: r = vv; g = p; b = q; break;
        }
        return ((a & 0xFF) << 24) | (toByte(r) << 16) | (toByte(g) << 8) | toByte(b);
    }

    private static int toByte(float unit) {
        int value = Math.round(unit * 255.0f);
        return value < 0 ? 0 : (value > 255 ? 255 : value);
    }

    /** ARGB to {hue 0..359, saturation 0..255, brightness 0..255}. No allocation. */
    private static void hsvFromArgb(int argb, int[] out) {
        int r = (argb >>> 16) & 0xFF;
        int g = (argb >>> 8) & 0xFF;
        int b = argb & 0xFF;
        int max = Math.max(r, Math.max(g, b));
        int min = Math.min(r, Math.min(g, b));
        int delta = max - min;
        int hue = 0;
        if (delta > 0) {
            if (max == r) {
                hue = 60 * (g - b) / delta;
            } else if (max == g) {
                hue = 60 * (b - r) / delta + 120;
            } else {
                hue = 60 * (r - g) / delta + 240;
            }
        }
        hue = ((hue % 360) + 360) % 360;
        out[0] = hue;
        out[1] = max == 0 ? 0 : delta * 255 / max;
        out[2] = max;
    }


    private static String keyName(int key) {
        return key >= 0 && key < KEY_NAMES.length ? KEY_NAMES[key] : "KEY" + key;
    }

    /** True when the text reads like a keybind ("V", "LCTRL", "SHIFT+A", "MOUSE4", "NONE"). */
    private static boolean isKnownKeyName(String value) {
        if (value == null) {
            return false;
        }
        String v = value.trim().toUpperCase(java.util.Locale.ROOT);
        if (v.length() == 0) {
            return false;
        }
        if ("NONE".equals(v)) {
            return true;
        }
        if (v.indexOf('+') >= 0) {
            String[] parts = v.split("\\+");
            for (int i = 0; i < parts.length; i++) {
                if (!isKnownKeyToken(parts[i].trim())) {
                    return false;
                }
            }
            return true;
        }
        return isKnownKeyToken(v);
    }

    private static boolean isKnownKeyToken(String token) {
        if (token.length() == 0) {
            return false;
        }
        // Pushed Lunar values are KEY_* enum names; capture writes bare names.
        String t = token.startsWith("KEY_") ? token.substring(4) : token;
        if (t.length() == 0 || "NONE".equals(t)) {
            return true;
        }
        if (t.startsWith("MOUSE")) {
            return true;
        }
        // Capture writes modifier aliases ("CTRL+SHIFT+A"), not the LWJGL "LCTRL" names.
        if ("CTRL".equals(t) || "SHIFT".equals(t) || "ALT".equals(t)) {
            return true;
        }
        for (int i = 0; i < KEY_NAMES.length; i++) {
            if (t.equals(KEY_NAMES[i])) {
                return true;
            }
        }
        return false;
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
