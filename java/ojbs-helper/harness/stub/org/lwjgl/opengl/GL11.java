package org.lwjgl.opengl;

import java.nio.ByteBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/**
 * Recording stand-in for LWJGL 2's GL11, placed before the unsealed LWJGL jar on the
 * harness classpath. Only the entry points the helper's HUD path calls are implemented;
 * geometry is counted per framebuffer so the harness can prove the FBO cache receives
 * content before it is composited to the screen.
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

    private static int mode;
    private static int verticesThisBegin;
    private static int nextList = 1;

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
    }

    public static void glBegin(int m) {
        mode = m;
        verticesThisBegin = 0;
    }

    public static void glEnd() {
        if (mode == GL_QUADS) {
            int complete = verticesThisBegin / 4;
            quads += complete;
            if (currentFbo != 0) {
                fboQuads += complete;
            } else {
                screenQuads += complete;
            }
        }
        mode = 0;
    }

    public static void glVertex2f(float x, float y) {
        vertices++;
        verticesThisBegin++;
    }

    public static void glVertex3f(float x, float y, float z) {
        vertices++;
        verticesThisBegin++;
    }

    public static void glTexCoord2f(float s, float t) {
    }

    public static void glColor4f(float r, float g, float b, float a) {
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
