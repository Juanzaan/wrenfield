package org.lwjgl.opengl;

/** Recording stand-in for LWJGL's EXT_framebuffer_object binding. */
public final class EXTFramebufferObject {
    public static final int GL_FRAMEBUFFER_EXT = 36160;
    public static final int GL_COLOR_ATTACHMENT0_EXT = 36064;
    public static final int GL_FRAMEBUFFER_COMPLETE_EXT = 36053;
    public static final int GL_FRAMEBUFFER_BINDING_EXT = 36006;

    public static int nextId = 1;
    public static int binds;
    public static int lastBoundFbo;

    private EXTFramebufferObject() {
    }

    public static void reset() {
        nextId = 1;
        binds = 0;
        lastBoundFbo = 0;
    }

    public static int glGenFramebuffersEXT() {
        return nextId++;
    }

    public static void glDeleteFramebuffersEXT(int id) {
    }

    public static void glBindFramebufferEXT(int target, int id) {
        binds++;
        lastBoundFbo = id;
        GL11.currentFbo = id;
    }

    public static void glFramebufferTexture2DEXT(int target, int attachment, int texTarget,
            int texture, int level) {
    }

    public static int glCheckFramebufferStatusEXT(int target) {
        return GL_FRAMEBUFFER_COMPLETE_EXT;
    }
}
