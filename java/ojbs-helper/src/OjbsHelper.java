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
 *   public static int frameCount;                     static field I
 *   public static boolean hudEnabled;                 static field Z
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

    private static boolean disabled;
    private static int consecutiveErrors;
    private static boolean errorLogged;
    private static boolean disabledLogged;

    private static boolean hotkeyHeld;
    private static long lastFrameNanos;
    private static double smoothedFrameNanos;
    private static int fps;

    private static final StringBuilder STATS = new StringBuilder(32);

    // Scratch buffers for GL state save/restore. Allocated once, bounded, shared by the
    // render thread only (onFrame is called from the Minecraft render thread).
    private static final FloatBuffer COLOR_BUF = BufferUtils.createFloatBuffer(16);
    private static final FloatBuffer LINE_BUF = BufferUtils.createFloatBuffer(4);
    private static final IntBuffer INT_BUF = BufferUtils.createIntBuffer(4);

    private OjbsHelper() {
    }

    public static void setHudEnabled(boolean enabled) {
        hudEnabled = enabled;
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
            consecutiveErrors = 0;
        } catch (Throwable t) {
            consecutiveErrors++;
            if (!errorLogged) {
                errorLogged = true;
                System.err.println("[ojbs] onFrame failed (disables after " + MAX_CONSECUTIVE_ERRORS
                        + " consecutive errors): " + t);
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

        // --- save state -----------------------------------------------------------------
        INT_BUF.clear();
        GL11.glGetInteger(GL11.GL_MATRIX_MODE, INT_BUF);
        int prevMatrixMode = INT_BUF.get(0);

        boolean prevBlend = GL11.glIsEnabled(GL11.GL_BLEND);
        boolean prevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
        boolean prevLighting = GL11.glIsEnabled(GL11.GL_LIGHTING);
        boolean prevFog = GL11.glIsEnabled(GL11.GL_FOG);
        boolean prevAlpha = GL11.glIsEnabled(GL11.GL_ALPHA_TEST);
        boolean prevTexture = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);
        boolean prevCull = GL11.glIsEnabled(GL11.GL_CULL_FACE);

        INT_BUF.clear();
        GL11.glGetInteger(GL11.GL_TEXTURE_BINDING_2D, INT_BUF);
        int prevTextureId = INT_BUF.get(0);
        INT_BUF.clear();
        GL11.glGetInteger(GL11.GL_BLEND_SRC, INT_BUF);
        int prevBlendSrc = INT_BUF.get(0);
        INT_BUF.clear();
        GL11.glGetInteger(GL11.GL_BLEND_DST, INT_BUF);
        int prevBlendDst = INT_BUF.get(0);

        COLOR_BUF.clear();
        GL11.glGetFloat(GL11.GL_CURRENT_COLOR, COLOR_BUF);
        float prevR = COLOR_BUF.get(0);
        float prevG = COLOR_BUF.get(1);
        float prevB = COLOR_BUF.get(2);
        float prevA = COLOR_BUF.get(3);

        LINE_BUF.clear();
        GL11.glGetFloat(GL11.GL_LINE_WIDTH, LINE_BUF);
        float prevLineWidth = LINE_BUF.get(0);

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

            drawHudContent(fr);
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

    private static void drawHudContent(avn fr) {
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
        fr.a(brand, (float) tx, (float) ty, ACCENT);
        fr.a(stats, (float) (tx + brandW + gap), (float) ty, TEXT);
    }

    private static void restoreEnabled(int cap, boolean enabled) {
        if (enabled) {
            GL11.glEnable(cap);
        } else {
            GL11.glDisable(cap);
        }
    }
}
