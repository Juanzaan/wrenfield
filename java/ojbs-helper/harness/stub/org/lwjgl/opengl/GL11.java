package org.lwjgl.opengl;

import java.nio.ByteBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.util.ArrayList;
import java.util.List;

/**
 * Recording stand-in for LWJGL 2's GL11, placed before the unsealed LWJGL jar on the
 * harness classpath. Only the entry points the helper's HUD path calls are implemented;
 * geometry is counted per framebuffer so the harness can prove the FBO cache receives
 * content before it is composited to the screen.
 *
 * <p>For the parity dump the stub also records the exact geometry the helper submits:
 * every {@code GL_QUADS} as a flat {@code "rect"} op, every {@code GL_TRIANGLES} /
 * {@code GL_TRIANGLE_FAN} as {@code "tri"} ops (the batched panel/disc stream), and every
 * text run (see {@link #recordText}) as a {@code "text"} op. {@link #textCacheDisabled}
 * makes {@link #glGenLists} return 0 so the helper's font display-list cache falls back to
 * direct {@code FontRenderer.a(text, x, y, ...)} calls - the only path that reports the
 * real on-screen position through the recorder.
 */
public final class GL11 {
    public static final int GL_ALPHA_TEST = 3008;
    public static final int GL_BLEND = 3042;
    public static final int GL_BLEND_DST = 3040;
    public static final int GL_BLEND_SRC = 3041;
    public static final int GL_COLOR_BUFFER_BIT = 16384;
    public static final int GL_COMPILE = 4864;
    public static final int GL_CULL_FACE = 2884;
    public static final int GL_CURRENT_COLOR = 2816;
    public static final int GL_DEPTH_TEST = 2929;
    public static final int GL_FOG = 2912;
    public static final int GL_LIGHTING = 2896;
    public static final int GL_LINE_WIDTH = 2849;
    public static final int GL_LINES = 1;
    public static final int GL_MATRIX_MODE = 2976;
    public static final int GL_MODELVIEW = 5888;
    public static final int GL_NEAREST = 9728;
    public static final int GL_ONE = 1;
    public static final int GL_ONE_MINUS_SRC_ALPHA = 771;
    public static final int GL_PROJECTION = 5889;
    public static final int GL_QUADS = 7;
    public static final int GL_RGBA = 6408;
    public static final int GL_SCISSOR_TEST = 3089;
    public static final int GL_SRC_ALPHA = 770;
    public static final int GL_TEXTURE_2D = 3553;
    public static final int GL_TEXTURE_BINDING_2D = 32873;
    public static final int GL_TEXTURE_MAG_FILTER = 10240;
    public static final int GL_TEXTURE_MIN_FILTER = 10241;
    public static final int GL_TRIANGLE_FAN = 6;
    public static final int GL_TRIANGLE_STRIP = 5;
    public static final int GL_TRIANGLES = 4;
    public static final int GL_UNSIGNED_BYTE = 5121;

    public static int vertices;
    public static int quads;
    /** Quads submitted while a non-zero framebuffer was bound (HUD cache content). */
    public static int fboQuads;
    /** Quads submitted while framebuffer 0 was bound (the composite blit + direct HUD). */
    public static int screenQuads;
    public static int textureBinds;
    public static int displayListsCreated;
    public static int displayListsCalled;

    /** Framebuffer currently bound, kept in step by EXTFramebufferObject. */
    public static int currentFbo;

    /**
     * When true, {@link #glGenLists} returns 0 so the helper never caches text in display
     * lists and every text run is drawn through the recorder at its real position.
     */
    public static boolean textCacheDisabled;

    private static int mode;
    private static int verticesThisBegin;
    private static int nextList = 1;

    // ---- draw-op recording (parity dump) ------------------------------------------------
    /** One recorded draw op: a flat rect, a text run, or a triangle. */
    public static final class Op {
        public final String kind; // "rect", "text" or "tri"
        public final float x;
        public final float y;
        public final float w; // rect width; tri: unused
        public final float h; // rect height; tri: unused
        public final float x2; // tri: second vertex x
        public final float y2; // tri: second vertex y
        public final float x3; // tri: third vertex x
        public final float y3; // tri: third vertex y
        public final int argb;
        public final String text;
        public final boolean shadow;
        public final int element;
        public final int seq;

        Op(String kind, float x, float y, float w, float h, float x2, float y2,
                float x3, float y3, int argb, String text, boolean shadow, int element,
                int seq) {
            this.kind = kind;
            this.x = x;
            this.y = y;
            this.w = w;
            this.h = h;
            this.x2 = x2;
            this.y2 = y2;
            this.x3 = x3;
            this.y3 = y3;
            this.argb = argb;
            this.text = text;
            this.shadow = shadow;
            this.element = element;
            this.seq = seq;
        }
    }

    /** Recorded draw ops in submission order (see {@link #reset}). */
    public static final List<Op> ops = new ArrayList<Op>();
    private static int seq;
    private static int currentColor = -1;

    /** Colour of the vertex stream (tracked from {@link #glColor4f}). */
    private static float currentR = 1.0f;
    private static float currentG = 1.0f;
    private static float currentB = 1.0f;
    private static float currentA = 1.0f;

    private static final int MAX_VERTS = 1 << 16;
    private static final float[] vertX = new float[MAX_VERTS];
    private static final float[] vertY = new float[MAX_VERTS];
    private static int vertCount;

    private GL11() {
    }

    public static void reset() {
        vertices = 0;
        quads = 0;
        fboQuads = 0;
        screenQuads = 0;
        textureBinds = 0;
        displayListsCreated = 0;
        displayListsCalled = 0;
        currentFbo = 0;
        mode = 0;
        verticesThisBegin = 0;
        ops.clear();
        seq = 0;
        currentColor = -1;
        currentR = 1.0f;
        currentG = 1.0f;
        currentB = 1.0f;
        currentA = 1.0f;
        vertCount = 0;
        textCacheDisabled = false;
    }

    /** Record a text run at the current element index. Called by the recording font. */
    public static void recordText(float x, float y, int argb, String text, boolean shadow,
            int element) {
        ops.add(new Op("text", x, y, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f, argb, text, shadow,
                element, seq++));
    }

    /** The HUD element drawing right now ({@code OjbsHelper.hudCurrentElement}), -1 outside. */
    private static java.lang.reflect.Field hudCurrentElementField;
    private static boolean hudCurrentElementProbed;

    private static int currentElement() {
        if (!hudCurrentElementProbed) {
            hudCurrentElementProbed = true;
            try {
                hudCurrentElementField = Class.forName("OjbsHelper")
                        .getDeclaredField("hudCurrentElement");
                hudCurrentElementField.setAccessible(true);
            } catch (Throwable t) {
                hudCurrentElementField = null;
            }
        }
        if (hudCurrentElementField == null) {
            return -1;
        }
        try {
            return hudCurrentElementField.getInt(null);
        } catch (Throwable t) {
            return -1;
        }
    }

    /** ARGB packed from the four {@code glColor4f} channels. */
    private static int colorArgbf() {
        int r = Math.round(currentR * 255.0f);
        int g = Math.round(currentG * 255.0f);
        int b = Math.round(currentB * 255.0f);
        int a = Math.round(currentA * 255.0f);
        if (r < 0) r = 0; else if (r > 255) r = 255;
        if (g < 0) g = 0; else if (g > 255) g = 255;
        if (b < 0) b = 0; else if (b > 255) b = 255;
        if (a < 0) a = 0; else if (a > 255) a = 255;
        return (a << 24) | (r << 16) | (g << 8) | b;
    }

    public static void glBegin(int m) {
        mode = m;
        verticesThisBegin = 0;
        vertCount = 0;
    }

    public static void glEnd() {
        int color = colorArgbf();
        int element = currentElement();
        switch (mode) {
            case GL_QUADS:
                int complete = vertCount / 4;
                quads += complete;
                if (currentFbo != 0) {
                    fboQuads += complete;
                } else {
                    screenQuads += complete;
                }
                for (int q = 0; q < complete; q++) {
                    int base = q * 4;
                    float minX = Float.MAX_VALUE;
                    float minY = Float.MAX_VALUE;
                    float maxX = -Float.MAX_VALUE;
                    float maxY = -Float.MAX_VALUE;
                    for (int v = 0; v < 4; v++) {
                        float vx = vertX[base + v];
                        float vy = vertY[base + v];
                        if (vx < minX) minX = vx;
                        if (vy < minY) minY = vy;
                        if (vx > maxX) maxX = vx;
                        if (vy > maxY) maxY = vy;
                    }
                    ops.add(new Op("rect", minX, minY, maxX - minX, maxY - minY, 0.0f, 0.0f,
                            0.0f, 0.0f, color, null, false, element, seq++));
                }
                break;
            case GL_TRIANGLES:
            case GL_TRIANGLE_FAN: {
                if (mode == GL_TRIANGLES) {
                    int tris = vertCount / 3;
                    for (int t = 0; t < tris; t++) {
                        int base = t * 3;
                        ops.add(new Op("tri", vertX[base], vertY[base], 0.0f, 0.0f,
                                vertX[base + 1], vertY[base + 1], vertX[base + 2],
                                vertY[base + 2], color, null, false, element, seq++));
                    }
                } else if (vertCount >= 3) {
                    for (int v = 1; v + 1 < vertCount; v++) {
                        ops.add(new Op("tri", vertX[0], vertY[0], 0.0f, 0.0f, vertX[v],
                                vertY[v], vertX[v + 1], vertY[v + 1], color, null, false,
                                element, seq++));
                    }
                }
                break;
            }
            default:
                break;
        }
        mode = 0;
    }

    public static void glVertex2f(float x, float y) {
        vertices++;
        verticesThisBegin++;
        if (vertCount < MAX_VERTS) {
            vertX[vertCount] = x;
            vertY[vertCount] = y;
            vertCount++;
        }
    }

    public static void glVertex3f(float x, float y, float z) {
        glVertex2f(x, y);
    }

    public static void glTexCoord2f(float s, float t) {
    }

    public static void glColor4f(float r, float g, float b, float a) {
        currentR = r;
        currentG = g;
        currentB = b;
        currentA = a;
        currentColor = colorArgbf();
    }

    public static void glEnable(int cap) {
    }

    public static void glDisable(int cap) {
    }

    public static void glBlendFunc(int src, int dst) {
    }

    public static void glBindTexture(int target, int texture) {
        textureBinds++;
    }

    public static int glGenTextures() {
        return 1;
    }

    public static void glDeleteTextures(int texture) {
    }

    public static void glTexParameteri(int target, int name, int value) {
    }

    public static void glTexImage2D(int target, int level, int internal, int w, int h,
            int border, int format, int type, ByteBuffer pixels) {
    }

    public static void glGetInteger(int name, IntBuffer out) {
        int value = name == GL_TEXTURE_BINDING_2D ? 0 : 0;
        while (out.hasRemaining()) {
            out.put(value);
        }
        out.rewind();
    }

    public static void glGetFloat(int name, FloatBuffer out) {
        while (out.hasRemaining()) {
            out.put(1.0f);
        }
        out.rewind();
    }

    public static boolean glIsEnabled(int cap) {
        return false;
    }

    public static void glMatrixMode(int m) {
    }

    public static void glPushMatrix() {
    }

    public static void glPopMatrix() {
    }

    public static void glLoadIdentity() {
    }

    public static void glOrtho(double l, double r, double b, double t, double n, double f) {
    }

    public static void glTranslatef(float x, float y, float z) {
    }

    public static void glScalef(float x, float y, float z) {
    }

    public static void glRotatef(float angle, float x, float y, float z) {
    }

    public static void glLineWidth(float width) {
    }

    public static int glGenLists(int range) {
        if (textCacheDisabled) {
            return 0;
        }
        int list = nextList;
        nextList += range;
        displayListsCreated += range;
        return list;
    }

    public static void glDeleteLists(int list, int range) {
    }

    public static void glNewList(int list, int mode) {
    }

    public static void glEndList() {
    }

    public static void glCallList(int list) {
        displayListsCalled++;
        // A compiled text list replays its glyph quads; count one quad per call so the
        // harness sees geometry even when a recorder compiles instead of drawing.
        quads++;
        if (currentFbo != 0) {
            fboQuads++;
        } else {
            screenQuads++;
        }
        vertices += 4;
    }

    public static void glClearColor(float r, float g, float b, float a) {
    }

    public static void glClear(int mask) {
    }

    public static void glScissor(int x, int y, int w, int h) {
    }
}
