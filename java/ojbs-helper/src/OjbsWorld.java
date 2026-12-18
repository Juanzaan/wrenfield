import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;

import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.GL11;

/**
 * ojbs in-world cosmetics renderer — default package, compiled with {@code --release 8}
 * (major 52). No nested classes: Boot defines exactly the bytes embedded by the agent, so
 * any inner class would be invisible to the dedicated child ClassLoader.
 *
 * Phase 1: textured cloak / wings quads for the local player and nearby players whose
 * Route A appearance data resolved to a local decode-able WebP texture. The agent's
 * background worker decodes WebP/mcmeta strips and pushes the scene via
 * {@code ojbs.ingame.Boot.setWorldTexture / clearWorldAttachments / addWorldAttachment};
 * {@link OjbsHelper#onFrame(Object)} calls {@link #render(ave)} once per frame at the
 * {@code ave.h()V} (updateDisplay) breakpoint, after the world and vanilla HUD have drawn and
 * before {@code Display.update()} swaps buffers.
 *
 * The world pass saves and restores its own GL state and matrices; any failure is caught,
 * counted, and after {@link #MAX_ERRORS} consecutive failures the in-world renderer disables
 * itself for the life of the JVM without touching the HUD helper.
 *
 * Verified against 1.8.9.jar:
 *   ave.d / ave.e           int display width/height (pixels)
 *   ave.f                   bdb WorldClient; inherited adm.f is List&lt;pk&gt; playerEntities
 *   ave.m                   axu current screen (world cosmetics hidden while a screen is open)
 *   ave.o                   bfk EntityRenderer (private a(FZ)F returns FOV in degrees)
 *   ave.t                   avh GameSettings (aI = FOV setting, degrees; fallback)
 *   ave.Y                   avl Timer (c = partialTicks; via reflection)
 *   bhc.a                   ActiveRenderInfo instance; h = camera yaw, i = camera pitch,
 *                           g = render view entity; static b/c/d = camera feet X/Y/Z
 *   wn.bI()                 eye height
 *   pk.p/q/r prev pos, pk.s/t/u current pos, pk.y/A yaw, pk.z/B pitch, pk.aK() UUID
 *   pr.aI/aJ                render yaw offset current/previous
 *   wn.cd()                 GameProfile (UUID fallback)
 */
public final class OjbsWorld {

    public static final String VERSION = "0.1.0";

    private static final int MAX_TEXTURE_SLOTS = 64;
    private static final int MAX_FRAMES = 64;
    private static final int MAX_DIMENSION = 4096;
    private static final int MAX_ATTACHMENTS = 128;
    private static final int MAX_ERRORS = 5;

    private static final int GL_CLAMP_TO_EDGE = 33071;
    private static final double NEAR = 0.05;
    private static final double FAR = 512.0;

    // Texture table indexed by agent-assigned slot (0..MAX_TEXTURE_SLOTS-1).
    private static final byte[][] texRgba = new byte[MAX_TEXTURE_SLOTS][];
    private static final int[] texWidth = new int[MAX_TEXTURE_SLOTS];
    private static final int[] texHeight = new int[MAX_TEXTURE_SLOTS];
    private static final int[] texFrames = new int[MAX_TEXTURE_SLOTS];
    private static final int[] texFrametime = new int[MAX_TEXTURE_SLOTS];
    private static final int[][] texGlIds = new int[MAX_TEXTURE_SLOTS][];
    private static final boolean[] texDirty = new boolean[MAX_TEXTURE_SLOTS];
    private static final boolean[] texBroken = new boolean[MAX_TEXTURE_SLOTS];
    private static int texCount;

    // Each attachment is Object[] { String uuid, String kind, Integer slot, Long cosmeticId }.
    private static final List<Object[]> attachments = new ArrayList<Object[]>();
    private static final Map<String, List<Object[]>> byUuid = new HashMap<String, List<Object[]>>();

    private static boolean disabled;
    private static int consecutiveErrors;
    private static boolean errorLogged;
    private static boolean disabledLogged;
    private static boolean badTextureLogged;
    private static boolean uploadFailLogged;
    private static boolean fovReflectionTried;
    private static Method fovMethod;
    private static boolean timerReflectionTried;
    private static Field timerField;
    private static Field timerPartialField;

    // Render-thread scratch buffers (lazy; never allocated in <clinit>).
    private static IntBuffer intBuf;
    private static FloatBuffer floatBuf;

    private OjbsWorld() {
    }

    public static boolean isDisabled() {
        return disabled;
    }

    public static void resetFailureState() {
        disabled = false;
        consecutiveErrors = 0;
        errorLogged = false;
        disabledLogged = false;
    }

    /**
     * Register (or replace) one decoded texture for the scene. {@code rgba} is the
     * concatenation of {@code frames} top-down RGBA8 frames, each
     * {@code width * height * 4} bytes. Uploads lazily on the render thread.
     */
    public static void setTexture(int slot, int width, int height, int frames, int frametime, byte[] rgba) {
        if (slot < 0 || slot >= MAX_TEXTURE_SLOTS) {
            logBadTexture("texture slot " + slot + " out of range");
            return;
        }
        if (rgba == null || width <= 0 || height <= 0 || frames <= 0 || frames > MAX_FRAMES
                || width > MAX_DIMENSION || height > MAX_DIMENSION) {
            logBadTexture("rejected texture slot " + slot + " (" + width + "x" + height
                    + " x" + frames + " frames)");
            return;
        }
        long expected = (long) width * (long) height * 4L * (long) frames;
        if (expected != rgba.length) {
            logBadTexture("texture slot " + slot + " byte length " + rgba.length
                    + " != expected " + expected);
            return;
        }
        if (texRgba[slot] == null && texCount >= MAX_TEXTURE_SLOTS) {
            logBadTexture("texture cap reached (" + MAX_TEXTURE_SLOTS + "), ignoring slot " + slot);
            return;
        }
        releaseQuietly(slot);
        if (texRgba[slot] == null) {
            texCount++;
        }
        int ft = frametime <= 0 ? 1 : Math.min(frametime, 1000);
        texRgba[slot] = rgba;
        texWidth[slot] = width;
        texHeight[slot] = height;
        texFrames[slot] = frames;
        texFrametime[slot] = ft;
        texDirty[slot] = true;
        texBroken[slot] = false;
    }

    /** Drop every queued attachment before the agent pushes a new scene. */
    public static void clearAttachments() {
        attachments.clear();
        byUuid.clear();
    }

    /** Queue one attachment: draw texture {@code slot} on player {@code uuid} ({@code cloak}/{@code wings}). */
    public static void addAttachment(String uuid, String kind, int slot, long cosmeticId) {
        if (uuid == null || kind == null || slot < 0 || slot >= MAX_TEXTURE_SLOTS
                || attachments.size() >= MAX_ATTACHMENTS) {
            return;
        }
        String key = uuid.trim().toLowerCase(Locale.ROOT);
        if (key.isEmpty()) {
            return;
        }
        String k = "wings".equals(kind) || "dragon_wings".equals(kind) ? "wings" : "cloak";
        List<Object[]> list = byUuid.get(key);
        if (list == null) {
            list = new ArrayList<Object[]>(2);
            byUuid.put(key, list);
        }
        for (int i = 0; i < list.size(); i++) {
            Object[] existing = list.get(i);
            if (((Integer) existing[2]).intValue() == slot
                    && ((Long) existing[3]).longValue() == cosmeticId
                    && existing[1].equals(k)) {
                return;
            }
        }
        Object[] a = new Object[] { key, k, Integer.valueOf(slot), Long.valueOf(cosmeticId) };
        list.add(a);
        attachments.add(a);
    }

    private static void logBadTexture(String message) {
        if (!badTextureLogged) {
            badTextureLogged = true;
            System.err.println("[ojbs-world] " + message + " (further texture warnings suppressed)");
        }
    }

    private static void logUploadOnce(Throwable t) {
        if (!uploadFailLogged) {
            uploadFailLogged = true;
            System.err.println("[ojbs-world] texture upload failed: " + t);
        }
    }

    private static void releaseQuietly(int slot) {
        int[] ids = texGlIds[slot];
        texGlIds[slot] = null;
        texDirty[slot] = true;
        if (ids == null) {
            return;
        }
        for (int i = 0; i < ids.length; i++) {
            if (ids[i] > 0) {
                try {
                    GL11.glDeleteTextures(ids[i]);
                } catch (Throwable ignored) {
                    // context may be gone during shutdown
                }
            }
        }
    }

    private static int[] ensureUploaded(int slot) {
        if (texBroken[slot] || texRgba[slot] == null) {
            return null;
        }
        int[] current = texGlIds[slot];
        if (!texDirty[slot] && current != null) {
            return current;
        }
        if (current != null) {
            releaseQuietly(slot);
        }
        int width = texWidth[slot];
        int height = texHeight[slot];
        int frames = texFrames[slot];
        byte[] rgba = texRgba[slot];
        int frameBytes = width * height * 4;
        int[] ids = new int[frames];
        int created = 0;
        try {
            ByteBuffer buf = BufferUtils.createByteBuffer(frameBytes);
            for (int i = 0; i < frames; i++) {
                buf.clear();
                buf.put(rgba, i * frameBytes, frameBytes);
                buf.flip();
                int id = GL11.glGenTextures();
                if (id <= 0) {
                    throw new IllegalStateException("glGenTextures returned " + id);
                }
                ids[i] = id;
                created++;
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
                GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, width, height, 0,
                        GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, buf);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, GL11.GL_LINEAR);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, GL11.GL_LINEAR);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            }
            texGlIds[slot] = ids;
            texDirty[slot] = false;
            return ids;
        } catch (Throwable ex) {
            texBroken[slot] = true;
            texDirty[slot] = true;
            for (int i = 0; i < created; i++) {
                try {
                    if (ids[i] > 0) {
                        GL11.glDeleteTextures(ids[i]);
                    }
                } catch (Throwable ignored) {
                }
            }
            logUploadOnce(ex);
            return null;
        }
    }

    private static int frameIndex(int slot) {
        int frames = texFrames[slot];
        if (frames <= 1) {
            return 0;
        }
        long tick = System.currentTimeMillis() / 50L;
        int ft = texFrametime[slot] <= 0 ? 1 : texFrametime[slot];
        return (int) Math.floorMod(tick / ft, (long) frames);
    }

    private static float partialTicks(ave mc) {
        if (!timerReflectionTried) {
            timerReflectionTried = true;
            try {
                timerField = ave.class.getDeclaredField("Y");
                timerField.setAccessible(true);
                timerPartialField = avl.class.getDeclaredField("c");
                timerPartialField.setAccessible(true);
            } catch (Throwable t) {
                timerField = null;
                timerPartialField = null;
            }
        }
        if (timerField != null && timerPartialField != null) {
            try {
                Object timer = timerField.get(mc);
                if (timer != null) {
                    float pt = timerPartialField.getFloat(timer);
                    if (pt >= 0.0f && pt <= 1.5f) {
                        return pt;
                    }
                }
            } catch (Throwable ignored) {
            }
        }
        return 1.0f;
    }

    private static float resolveFov(ave mc, float pt) {
        if (!fovReflectionTried) {
            fovReflectionTried = true;
            try {
                Method m = bfk.class.getDeclaredMethod("a", float.class, boolean.class);
                m.setAccessible(true);
                fovMethod = m;
            } catch (Throwable t) {
                fovMethod = null;
            }
        }
        if (fovMethod != null && mc.o != null) {
            try {
                Object result = fovMethod.invoke(mc.o, Float.valueOf(pt), Boolean.TRUE);
                if (result instanceof Float) {
                    float f = ((Float) result).floatValue();
                    if (f > 1.0f && f < 180.0f) {
                        return f;
                    }
                }
            } catch (Throwable ignored) {
            }
        }
        float setting = mc.t != null ? mc.t.aI : 70.0f;
        return (setting > 1.0f && setting <= 180.0f) ? setting : 70.0f;
    }

    private static String uuidOf(pk e) {
        try {
            UUID id = e.aK();
            if (id != null) {
                return id.toString().toLowerCase(Locale.ROOT);
            }
            if (e instanceof wn) {
                try {
                    // Reflection avoids a compile-time dependency on authlib's GameProfile.
                    Object profile = e.getClass().getMethod("cd").invoke(e);
                    if (profile != null) {
                        Object profileId = profile.getClass().getMethod("getId").invoke(profile);
                        if (profileId instanceof UUID) {
                            return profileId.toString().toLowerCase(Locale.ROOT);
                        }
                    }
                } catch (Throwable ignored) {
                }
            }
        } catch (Throwable ignored) {
        }
        return null;
    }

    /**
     * In-world pass; call on the render thread with the GL context current. Never throws.
     */
    public static void render(ave mc) {
        if (disabled || mc == null || mc.f == null || mc.o == null || mc.m != null) {
            return;
        }
        if (attachments.isEmpty() || texCount == 0) {
            return;
        }
        bhc info = bhc.a;
        if (info == null) {
            return;
        }
        try {
            int dw = mc.d;
            int dh = mc.e;
            if (dw <= 0 || dh <= 0) {
                return;
            }
            float pt = partialTicks(mc);
            float fov = resolveFov(mc, pt);
            double camX = bhc.b;
            double camY = bhc.c;
            double camZ = bhc.d;
            pk view = info.g;
            if (view instanceof wn) {
                camY += ((wn) view).bI();
            } else {
                camY += 1.62;
            }
            drawWorld(mc, pt, fov, dw, dh, camX, camY, camZ, info.h, info.i);
            consecutiveErrors = 0;
        } catch (Throwable t) {
            consecutiveErrors++;
            if (!errorLogged) {
                errorLogged = true;
                System.err.println("[ojbs-world] render failed (disables after " + MAX_ERRORS
                        + " consecutive errors): " + t);
            }
            if (consecutiveErrors >= MAX_ERRORS) {
                disabled = true;
                if (!disabledLogged) {
                    disabledLogged = true;
                    System.err.println("[ojbs-world] in-world renderer disabled after "
                            + consecutiveErrors + " consecutive failures");
                }
            }
        }
    }

    private static void drawWorld(ave mc, float pt, float fov, int dw, int dh,
            double camX, double camY, double camZ, float camYaw, float camPitch) {
        if (intBuf == null) {
            intBuf = BufferUtils.createIntBuffer(4);
            floatBuf = BufferUtils.createFloatBuffer(16);
        }

        // Save GL state.
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_MATRIX_MODE, intBuf);
        int prevMatrixMode = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_TEXTURE_BINDING_2D, intBuf);
        int prevTextureId = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_BLEND_SRC, intBuf);
        int prevBlendSrc = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_BLEND_DST, intBuf);
        int prevBlendDst = intBuf.get(0);
        floatBuf.clear();
        GL11.glGetFloat(GL11.GL_CURRENT_COLOR, floatBuf);
        float prevR = floatBuf.get(0);
        float prevG = floatBuf.get(1);
        float prevB = floatBuf.get(2);
        float prevA = floatBuf.get(3);

        boolean prevBlend = GL11.glIsEnabled(GL11.GL_BLEND);
        boolean prevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
        boolean prevLighting = GL11.glIsEnabled(GL11.GL_LIGHTING);
        boolean prevFog = GL11.glIsEnabled(GL11.GL_FOG);
        boolean prevAlpha = GL11.glIsEnabled(GL11.GL_ALPHA_TEST);
        boolean prevCull = GL11.glIsEnabled(GL11.GL_CULL_FACE);
        boolean prevTexture = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);

        // Own projection (world FOV/aspect) and camera transform. Minecraft's camera
        // convention: pitch about X, yaw + 180 about Y, translate by -eye.
        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        double aspect = (double) dw / (double) dh;
        double halfH = Math.tan(Math.toRadians(fov) * 0.5) * NEAR;
        double halfW = halfH * aspect;
        GL11.glFrustum(-halfW, halfW, -halfH, halfH, NEAR, FAR);

        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        try {
            GL11.glRotatef(camPitch, 1.0f, 0.0f, 0.0f);
            GL11.glRotatef(camYaw + 180.0f, 0.0f, 1.0f, 0.0f);
            GL11.glTranslatef((float) -camX, (float) -camY, (float) -camZ);

            GL11.glDisable(GL11.GL_LIGHTING);
            GL11.glDisable(GL11.GL_FOG);
            GL11.glDisable(GL11.GL_ALPHA_TEST);
            GL11.glDisable(GL11.GL_CULL_FACE);
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glEnable(GL11.GL_DEPTH_TEST);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);

            drawAttachments(mc, pt);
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
            GL11.glColor4f(prevR, prevG, prevB, prevA);
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, prevTextureId);
        }
    }

    private static void restoreEnabled(int cap, boolean enabled) {
        if (enabled) {
            GL11.glEnable(cap);
        } else {
            GL11.glDisable(cap);
        }
    }

    private static void drawAttachments(ave mc, float pt) {
        List<pk> players = mc.f.f;
        if (players == null) {
            return;
        }
        int count = players.size();
        for (int i = 0; i < count; i++) {
            pk e = players.get(i);
            if (e == null) {
                continue;
            }
            String uuid = uuidOf(e);
            if (uuid == null) {
                continue;
            }
            List<Object[]> list = byUuid.get(uuid);
            if (list == null || list.isEmpty()) {
                continue;
            }
            double px = e.p + (e.s - e.p) * pt;
            double py = e.q + (e.t - e.q) * pt;
            double pz = e.r + (e.u - e.r) * pt;
            float yaw;
            if (e instanceof pr) {
                pr player = (pr) e;
                yaw = player.aJ + (player.aI - player.aJ) * pt;
            } else {
                yaw = e.A + (e.y - e.A) * pt;
            }
            for (int a = 0; a < list.size(); a++) {
                Object[] att = list.get(a);
                int slot = ((Integer) att[2]).intValue();
                int[] ids = ensureUploaded(slot);
                if (ids == null || ids.length == 0) {
                    continue;
                }
                int fi = frameIndex(slot);
                if (fi < 0 || fi >= ids.length) {
                    continue;
                }
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, ids[fi]);
                drawQuad((String) att[1], px, py, pz, yaw);
            }
        }
    }

    private static void drawQuad(String kind, double px, double py, double pz, float yawDeg) {
        double yaw = Math.toRadians(yawDeg);
        double fx = -Math.sin(yaw);
        double fz = Math.cos(yaw);
        double rx = -Math.cos(yaw);
        double rz = -Math.sin(yaw);

        double w;
        double h;
        double topY;
        double backTop;
        double backBottom;
        if ("wings".equals(kind)) {
            w = 1.65;
            h = 0.85;
            topY = 1.48;
            backTop = 0.16;
            backBottom = 0.19;
        } else {
            w = 0.65;
            h = 1.0;
            topY = 1.42;
            backTop = 0.14;
            backBottom = 0.16;
        }
        double hw = w * 0.5;
        double topX = px - fx * backTop;
        double topZ = pz - fz * backTop;
        double topYY = py + topY;
        double botX = px - fx * backBottom;
        double botZ = pz - fz * backBottom;
        double botYY = py + topY - h;

        double blx = botX - rx * hw;
        double blz = botZ - rz * hw;
        double brx = botX + rx * hw;
        double brz = botZ + rz * hw;
        double trx = topX + rx * hw;
        double trz = topZ + rz * hw;
        double tlx = topX - rx * hw;
        double tlz = topZ - rz * hw;

        // Texture memory rows are top-down, so image top maps to t=0.
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glTexCoord2f(0.0f, 1.0f);
        GL11.glVertex3d(blx, botYY, blz);
        GL11.glTexCoord2f(1.0f, 1.0f);
        GL11.glVertex3d(brx, botYY, brz);
        GL11.glTexCoord2f(1.0f, 0.0f);
        GL11.glVertex3d(trx, topYY, trz);
        GL11.glTexCoord2f(0.0f, 0.0f);
        GL11.glVertex3d(tlx, topYY, tlz);
        GL11.glEnd();
    }
}
