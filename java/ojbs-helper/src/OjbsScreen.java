/**
 * ojbs mod-menu shell — default package, compiled with {@code --release 8} (major 52).
 *
 * Extends {@code axu} (GuiScreen). Vanilla displays it through {@code ave.a((axu) screen)}:
 * mouse grab is released, gameplay input is suppressed while open, and the screen receives
 * the scaled mouse/keyboard events via the standard axu callbacks.
 *
 * Verified against 1.8.9.jar:
 *   axu.<init>()V (public no-arg)
 *   axu.j Lave (protected, mc)  axu.q Lavn (protected, fontRenderer)
 *   axu.l I / axu.m I (public width/height, scaled GUI units)
 *   axu.a(Lave;II)V sets j,k,q,l,m then calls b() (initGui)
 *   axu.a(IIF)V drawScreen, axu.b()V initGui,
 *   axu.a(CI)V keyTyped (protected), axu.a(III)V mouseClicked (protected),
 *   axu.m()V onGuiClosed
 *   avp.a(IIIII)V static drawRect(x1,y1,x2,y2,argb)
 *   avn.a(Ljava/lang/String;FFI)I drawStringWithShadow
 *   ave.a(Laxu;)V displayGuiScreen, ave.n()V setIngameFocus
 */
public class OjbsScreen extends axu {

    private static final String[] TABS = {"HUD", "Mods", "Cosmetics"};
    private static final String[] TAB_HINTS = {
        "HUD modules coming soon.",
        "Mods coming soon.",
        "No appearance data yet (run with cosmetics=on)"
    };

    private static final int ACCENT = 0xFF4E96FF;
    private static final int TEXT = 0xFFE8EAED;
    private static final int TEXT_DIM = 0xFF9AA3B2;
    private static final int BACKDROP = 0xC0101010;
    private static final int PANEL_BG = 0xF012141A;
    private static final int PANEL_BORDER = 0xFF262C38;
    private static final int TAB_BG = 0xFF1A1E27;
    private static final int TAB_BG_SELECTED = 0xFF263041;

    private final int[] tabX = new int[TABS.length];
    private final int[] tabW = new int[TABS.length];
    private int tabY;
    private int tabH;
    private int panelX;
    private int panelY;
    private int panelW;
    private int panelH;
    private int selectedTab;

    @Override
    public void b() {
        layout();
    }

    @Override
    public void a(int mouseX, int mouseY, float partialTicks) {
        if (this.q == null || this.l <= 0 || this.m <= 0) {
            return;
        }
        layout();

        // Full-screen dim backdrop, then the centred panel.
        avp.a(0, 0, this.l, this.m, BACKDROP);
        avp.a(panelX, panelY, panelX + panelW, panelY + panelH, PANEL_BG);
        avp.a(panelX, panelY, panelX + panelW, panelY + 1, ACCENT);
        avp.a(panelX, panelY + panelH - 1, panelX + panelW, panelY + panelH, PANEL_BORDER);
        avp.a(panelX, panelY, panelX + 1, panelY + panelH, PANEL_BORDER);
        avp.a(panelX + panelW - 1, panelY, panelX + panelW, panelY + panelH, PANEL_BORDER);

        // Title row.
        this.q.a("ojbs", (float) (panelX + 12), (float) (panelY + 10), ACCENT);
        String ver = "v" + OjbsHelper.VERSION;
        this.q.a(ver, (float) (panelX + panelW - 12 - this.q.a(ver)), (float) (panelY + 11), TEXT_DIM);

        // Tab strip.
        for (int i = 0; i < TABS.length; i++) {
            boolean selected = i == selectedTab;
            avp.a(tabX[i], tabY, tabX[i] + tabW[i], tabY + tabH, selected ? TAB_BG_SELECTED : TAB_BG);
            if (selected) {
                avp.a(tabX[i], tabY + tabH - 1, tabX[i] + tabW[i], tabY + tabH, ACCENT);
            }
            int tw = this.q.a(TABS[i]);
            this.q.a(TABS[i], (float) (tabX[i] + (tabW[i] - tw) / 2), (float) (tabY + 4),
                    selected ? 0xFFFFFFFF : TEXT_DIM);
        }

        // Content area: Cosmetics tab shows the Route A appearance panel when available.
        drawContent();

        // Footer hint.
        String hint = "ESC to close";
        int hw = this.q.a(hint);
        this.q.a(hint, (float) (panelX + (panelW - hw) / 2), (float) (panelY + panelH - 16), TEXT_DIM);
    }

    @Override
    protected void a(char typedChar, int keyCode) {
        if (keyCode == 1) {
            // Same close path as axu.keyTyped: clear the screen, then restore in-game focus
            // if no other screen (pause menu, etc.) took over.
            this.j.a((axu) null);
            if (this.j.m == null) {
                this.j.n();
            }
        }
    }

    @Override
    protected void a(int mouseX, int mouseY, int mouseButton) {
        if (mouseButton != 0) {
            return;
        }
        layout();
        for (int i = 0; i < TABS.length; i++) {
            if (mouseX >= tabX[i] && mouseX < tabX[i] + tabW[i]
                    && mouseY >= tabY && mouseY < tabY + tabH) {
                selectedTab = i;
                return;
            }
        }
    }

    @Override
    public void m() {
        // No state to flush yet; the helper owns the hotkey debounce.
    }

    /**
     * Draws the selected tab's body. HUD/Mods keep their placeholder line; Cosmetics renders
     * {@link OjbsHelper#getCosmeticsPanel()} line by line, clipped to the content area with a
     * "... (+N more)" tail and per-line pixel-width ellipsis. Empty data shows a placeholder.
     */
    private void drawContent() {
        int contentX = panelX + 12;
        int contentW = panelW - 24;
        int contentTop = tabY + tabH + 12;
        int contentBottom = panelY + panelH - 22;
        if (selectedTab != 2) {
            int tab = (selectedTab >= 0 && selectedTab < TABS.length) ? selectedTab : 0;
            this.q.a(TAB_HINTS[tab], (float) (panelX + 12), (float) (tabY + tabH + 14), TEXT);
            return;
        }
        String raw = OjbsHelper.getCosmeticsPanel();
        if (raw == null || raw.trim().isEmpty()) {
            this.q.a(TAB_HINTS[2], (float) (panelX + 12), (float) (tabY + tabH + 14), TEXT_DIM);
            return;
        }
        String[] lines = raw.split("\n", -1);
        int lineH = this.q.a + 2;
        int maxLines = Math.max(1, (contentBottom - contentTop) / lineH + 1);
        int total = lines.length;
        boolean overflow = total > maxLines;
        int shown = overflow ? Math.max(1, maxLines - 1) : total;
        int y = contentTop;
        for (int i = 0; i < shown; i++) {
            String line = lines[i] == null ? "" : lines[i];
            this.q.a(fit(line, contentW), (float) contentX, (float) y, i == 0 ? TEXT : TEXT_DIM);
            y += lineH;
        }
        if (overflow) {
            String more = "... (+" + (total - shown) + " more)";
            this.q.a(fit(more, contentW), (float) contentX, (float) y, TEXT_DIM);
        }
    }

    /** Shortens {@code text} with a trailing "..." until it fits {@code maxWidth} pixels. */
    private String fit(String text, int maxWidth) {
        if (this.q == null || maxWidth <= 0) {
            return text;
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

    /** Pure arithmetic layout recomputed from the current scaled size; no allocations. */
    private void layout() {
        int pw = Math.min(320, this.l - 16);
        int ph = Math.min(180, this.m - 16);
        if (pw < 80) {
            pw = this.l;
        }
        if (ph < 80) {
            ph = this.m;
        }
        panelW = Math.max(40, pw);
        panelH = Math.max(40, ph);
        panelX = (this.l - panelW) / 2;
        panelY = (this.m - panelH) / 2;

        tabY = panelY + 26;
        tabH = 16;
        int x = panelX + 12;
        for (int i = 0; i < TABS.length; i++) {
            int w = this.q != null ? Math.max(46, this.q.a(TABS[i]) + 16) : 46;
            tabX[i] = x;
            tabW[i] = w;
            x += w + 4;
        }
    }
}
