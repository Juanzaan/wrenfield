import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;

import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.GL11;

/**
 * ojbs in-world cosmetics renderer — default package, compiled with {@code --release 8}
 * (major 52). No nested classes: Boot defines exactly the bytes embedded by the agent, so
 * any inner class would be invisible to the dedicated child ClassLoader.
 *
 * Phase 1: textured cloak / wings quads for the local player and nearby players whose
 * Route A appearance data resolved to a local decode-able WebP texture. Phase 2 adds posed
 * GeckoLib model quads and the Apollo beam / border / waypoint 3D pass plus its 2D label
 * sub-pass. The agent's background worker decodes assets and poses models, then pushes the
 * scene via {@code ojbs.ingame.Boot.setWorldTexture / clearWorldAttachments / setWorldModel /
 * addWorldAttachment} and the waypoint set via {@code Boot.clearWaypoints / setBeam /
 * setBorder / setHighlight / setLabel}; {@link OjbsHelper#onFrame(Object)} calls
 * {@link #render(ave)} once per frame at the {@code ave.h()V} (updateDisplay) breakpoint,
 * after the world and vanilla HUD have drawn and before {@code Display.update()} swaps
 * buffers.
 *
 * The world pass saves and restores its own GL state and matrices; any failure is caught,
 * counted, and after {@link #MAX_ERRORS} consecutive failures the in-world renderer disables
 * itself for the life of the JVM without touching the HUD helper.
 *
 * The per-entity hook ({@link #onEntityRender(Object, double, double, double, float)}) is
 * called from the agent's {@code biu.a(Lpk;DDDFFZ)Z} (RenderManager) breakpoint: it anchors
 * the same attachments on the entity pass and draws a wireframe box per hooked player when
 * {@code -Dojbs.entityDebug=true}.
 *
 * Verified against 1.8.9.jar (see research/25-render-pipeline-bible.md):
 *   ave.d / ave.e           int display width/height (pixels)
 *   ave.f                   bdb WorldClient; inherited adm.f is List&lt;pk&gt; playerEntities,
 *                           adm.t is anm WorldProvider (q()I = dimension id)
 *   ave.m                   axu current screen (world cosmetics hidden while a screen is open)
 *   ave.o                   bfk EntityRenderer (private a(FZ)F returns FOV in degrees)
 *   ave.t                   avh GameSettings (aI = FOV setting, degrees; fallback)
 *   ave.Y                   avl Timer (c = partialTicks; via reflection)
 *   bhc.a                   TileEntityRendererDispatcher singleton; static b/c/d are the
 *                           camera/player feet X/Y/Z. a.h / a.i are dispatcher fields and are
 *                           NOT the camera yaw/pitch.
 *   auz                     ActiveRenderInfo; static f = camera yaw, g = camera pitch (private,
 *                           read reflectively after the per-frame render-info update)
 *   wn.bI()                 eye height
 *   pk.p/q/r prev pos, pk.s/t/u current pos, pk.y/A yaw, pk.z/B pitch, pk.aK() UUID
 *   pr.aI/aJ                render yaw offset current/previous
 *   wn.cd()                 GameProfile (UUID fallback)
 */
public final class OjbsWorld {

    public static final String VERSION = "0.1.0";

    private static final int MAX_ERRORS = 5;

    // Cosmetic textures, attachments and modelled cosmetics grow without fixed caps.
    // (Waypoint primitive arrays below keep their own fixed buffers.)
    /**
     * Attachments farther than this from the camera eye are dropped (blocks). The server view
     * distance is 64+; anything beyond is a stale entity position or a corrupt push.
     */
    private static final double MAX_ATTACH_DISTANCE = 64.0;
    private static final double MAX_ATTACH_DISTANCE_SQ = MAX_ATTACH_DISTANCE * MAX_ATTACH_DISTANCE;
    /**
     * Attachments closer than this to the eye are the camera's own body (first person) or an
     * entity inside it; drawing them puts geometry across the near plane and fills the screen.
     */
    private static final double MIN_ATTACH_DISTANCE = 0.35;
    private static final double MIN_ATTACH_DISTANCE_SQ = MIN_ATTACH_DISTANCE * MIN_ATTACH_DISTANCE;
    /** Player body height for the eye-to-body distance test (blocks). */
    private static final double PLAYER_BODY_HEIGHT = 1.8;
    /** Largest accepted posed-model corner offset from its anchor (blocks = 128 model units). */
    private static final float MAX_MODEL_EXTENT = 8.0f;
    private static final int MAX_BEAMS = 64;
    private static final int MAX_BORDERS = 8;
    private static final int MAX_HIGHLIGHTS = 64;
    private static final int MAX_LABELS = 64;
    private static final int MAX_LABEL_CHARS = 32;
    private static final int MAX_TEXT_PX = 220;
    private static final int MAX_BEAM_HEIGHT = 256;
    private static final int MAX_BORDER_SPAN = 512;
    private static final float MAX_LINE_WIDTH = 4.0f;
    /** Cap on UUIDs remembered as drawn by the entity hook (and logged once in debug). */
    private static final int MAX_DRAWN_UUIDS = 128;
    private static final int MAX_LOGGED_ENTITIES = 64;
    /** Player box drawn by the debug wireframe (blocks). */
    private static final double DEBUG_BOX_WIDTH = 0.7;
    private static final double DEBUG_BOX_HEIGHT = 1.8;

    private static final int GL_CLAMP_TO_EDGE = 33071;
    private static final double NEAR = 0.05;
    private static final double FAR = 512.0;
    private static final double MIN_DEPTH = 0.05;
    private static final double MAX_DEPTH = 512.0;
    /** Waypoint dimension sentinel: matches every world (legacy setters without a dimension). */
    private static final int DIM_ANY = Integer.MIN_VALUE;
    /** Returned when the current world's dimension cannot be read; filtering then fails open. */
    private static final int DIM_UNKNOWN = Integer.MAX_VALUE;
    /** Wall fill alpha multiplier for borders drawn with walls enabled. */
    private static final float BORDER_WALL_ALPHA = 0.08f;
    /** Inner beam core is half the outer column width. */
    private static final double BEAM_CORE_SCALE = 0.5;
    /** Box corner edge template: 12 edges, 24 vertex indices. */
    private static final int[] EDGE = {0, 1, 1, 2, 2, 3, 3, 0, 4, 5, 5, 6, 6, 7, 7, 4, 0, 4, 1, 5, 2, 6, 3, 7};

    // Texture table indexed by agent-assigned slot; growable, no slot/frame/dimension caps.
    private static byte[][] texRgba = new byte[16][];
    private static int[] texWidth = new int[16];
    private static int[] texHeight = new int[16];
    private static int[] texFrames = new int[16];
    private static int[] texFrametime = new int[16];
    private static int[][] texGlIds = new int[16][];
    private static boolean[] texDirty = new boolean[16];
    private static boolean[] texBroken = new boolean[16];
    private static int texCount;

    // Each attachment is Object[] { String uuid, String kind, Integer slot, Long cosmeticId }.
    private static final List<Object[]> attachments = new ArrayList<Object[]>();
    private static final Map<String, List<Object[]>> byUuid = new HashMap<String, List<Object[]>>();

    // Growable parallel arrays for posed GeckoLib models, indexed by agent-assigned model slot.
    private static int[] modelTexture = new int[8];
    private static int[] modelQuadCount = new int[8];
    private static float[] modelAnchorY = new float[8];
    private static float[][] modelPositions = new float[8][];
    private static float[][] modelUvs = new float[8][];

    // Apollo 3D waypoint state: bounded flat arrays, replaced whenever the agent pushes.
    private static final int[] beamX = new int[MAX_BEAMS];
    private static final int[] beamY = new int[MAX_BEAMS];
    private static final int[] beamZ = new int[MAX_BEAMS];
    private static final int[] beamColor = new int[MAX_BEAMS];
    private static final boolean[] beamThrough = new boolean[MAX_BEAMS];
    private static final int[] beamDimension = new int[MAX_BEAMS];
    private static int beamCount;

    private static final int[] borderMinX = new int[MAX_BORDERS];
    private static final int[] borderMinZ = new int[MAX_BORDERS];
    private static final int[] borderMaxX = new int[MAX_BORDERS];
    private static final int[] borderMaxZ = new int[MAX_BORDERS];
    private static final int[] borderColor = new int[MAX_BORDERS];
    private static final boolean[] borderWalls = new boolean[MAX_BORDERS];
    private static final int[] borderDimension = new int[MAX_BORDERS];
    private static int borderCount;

    private static final int[] highlightX = new int[MAX_HIGHLIGHTS];
    private static final int[] highlightY = new int[MAX_HIGHLIGHTS];
    private static final int[] highlightZ = new int[MAX_HIGHLIGHTS];
    private static final int[] highlightColor = new int[MAX_HIGHLIGHTS];
    private static final float[] highlightWidth = new float[MAX_HIGHLIGHTS];
    private static final int[] highlightDimension = new int[MAX_HIGHLIGHTS];
    private static int highlightCount;

    private static final String[] labelText = new String[MAX_LABELS];
    private static final double[] labelX = new double[MAX_LABELS];
    private static final double[] labelY = new double[MAX_LABELS];
    private static final double[] labelZ = new double[MAX_LABELS];
    private static final int[] labelColor = new int[MAX_LABELS];
    private static final boolean[] labelShowDistance = new boolean[MAX_LABELS];
    private static final int[] labelDimension = new int[MAX_LABELS];
    private static int labelCount;

    // Placed 2D label rectangles for overlap rejection (fixed, never allocated per frame).
    private static final int[] placedX0 = new int[MAX_LABELS];
    private static final int[] placedY0 = new int[MAX_LABELS];
    private static final int[] placedX1 = new int[MAX_LABELS];
    private static final int[] placedY1 = new int[MAX_LABELS];

    // Reused text scratch for "<name> 42m" composition (no per-frame builder allocation).
    private static final StringBuilder textScratch = new StringBuilder(MAX_LABEL_CHARS + 16);
    private static final StringBuilder suffixScratch = new StringBuilder(16);

    // Render-thread scratch for sorting / projection / box corners (preallocated).
    private static final double[] sortKey = new double[MAX_BEAMS + MAX_LABELS];
    private static final int[] sortId = new int[MAX_BEAMS + MAX_LABELS];
    private static final double[] labelScreenX = new double[MAX_LABELS];
    private static final double[] labelScreenY = new double[MAX_LABELS];
    private static final double[] projectOut = new double[3];
    private static final double[] boxX = new double[8];
    private static final double[] boxY = new double[8];
    private static final double[] boxZ = new double[8];
    private static final double[] quadScratch = new double[24];
    private static final double[] clipScratch = new double[24];

    // Current waypoint pass parameters (render thread only; avoids parameter soup).
    private static double passEyeX;
    private static double passEyeY;
    private static double passEyeZ;
    private static double passCosT;
    private static double passSinT;
    private static double passCosP;
    private static double passSinP;
    private static float passYaw;
    private static float passPitch;
    private static double passTanHalf;
    private static double passAspect;
    private static int passWidth;
    private static int passHeight;
    private static int passDimension = DIM_UNKNOWN;

    private static boolean disabled;
    private static int consecutiveErrors;
    private static boolean errorLogged;
    private static boolean disabledLogged;
    private static boolean badTextureLogged;
    private static boolean uploadFailLogged;
    // Entity hook state (agent breakpoint on the RenderManager per-entity dispatcher).
    private static boolean entityDebug = readEntityDebug();
    private static boolean entityDisabled;
    private static int entityErrors;
    private static boolean entityErrorLogged;
    private static boolean entityDisabledLogged;
    /** UUIDs drawn by the entity hook this frame; the player-list pass skips them. */
    private static final Set<String> drawnThisFrame = new HashSet<String>();
    /** UUIDs already logged by the debug hook (bounded). */
    private static final Set<String> loggedEntities = new HashSet<String>();
    private static boolean profileHandlesTried;
    private static Field profileField;
    private static Method profileGetter;
    private static Method profileGetName;
    private static Method profileGetId;
    private static boolean fovReflectionTried;
    private static Method fovMethod;
    private static boolean timerReflectionTried;
    private static Field timerField;
    private static Field timerPartialField;
    private static boolean auzReflectionTried;
    private static Field auzYawField;
    private static Field auzPitchField;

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

    private static void ensureTextureSlot(int slot) {
        if (slot < texRgba.length) {
            return;
        }
        int next = Math.max(slot + 1, texRgba.length * 2);
        texRgba = Arrays.copyOf(texRgba, next);
        texWidth = Arrays.copyOf(texWidth, next);
        texHeight = Arrays.copyOf(texHeight, next);
        texFrames = Arrays.copyOf(texFrames, next);
        texFrametime = Arrays.copyOf(texFrametime, next);
        texGlIds = Arrays.copyOf(texGlIds, next);
        texDirty = Arrays.copyOf(texDirty, next);
        texBroken = Arrays.copyOf(texBroken, next);
    }

    private static void ensureModelSlot(int slot) {
        if (slot < modelTexture.length) {
            return;
        }
        int next = Math.max(slot + 1, modelTexture.length * 2);
        modelTexture = Arrays.copyOf(modelTexture, next);
        modelQuadCount = Arrays.copyOf(modelQuadCount, next);
        modelAnchorY = Arrays.copyOf(modelAnchorY, next);
        modelPositions = Arrays.copyOf(modelPositions, next);
        modelUvs = Arrays.copyOf(modelUvs, next);
    }

    /**
     * Register (or replace) one decoded texture for the scene. {@code rgba} is the
     * concatenation of {@code frames} top-down RGBA8 frames, each
     * {@code width * height * 4} bytes. Uploads lazily on the render thread.
     * No slot/frame/dimension caps; length and positive-dimension checks only.
     */
    public static void setTexture(int slot, int width, int height, int frames, int frametime, byte[] rgba) {
        if (slot < 0) {
            logBadTexture("texture slot " + slot + " out of range");
            return;
        }
        if (rgba == null || width <= 0 || height <= 0 || frames <= 0) {
            logBadTexture("rejected texture slot " + slot + " (" + width + "x" + height
                    + " x" + frames + " frames)");
            return;
        }
        long pixels = (long) width * (long) height;
        if (pixels > Long.MAX_VALUE / 4L / (long) frames) {
            logBadTexture("texture slot " + slot + " dimensions overflow");
            return;
        }
        long expected = pixels * 4L * (long) frames;
        if (expected != (long) rgba.length) {
            logBadTexture("texture slot " + slot + " byte length " + rgba.length
                    + " != expected " + expected);
            return;
        }
        ensureTextureSlot(slot);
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

    /** Drop every queued attachment (and posed model) before the agent pushes a new scene. */
    public static void clearAttachments() {
        attachments.clear();
        byUuid.clear();
        for (int i = 0; i < modelPositions.length; i++) {
            modelPositions[i] = null;
            modelUvs[i] = null;
            modelQuadCount[i] = 0;
            modelTexture[i] = 0;
            modelAnchorY[i] = 0.0f;
        }
    }

    /**
     * Register one posed model: {@code positions} is {@code quadCount * 4} corners of
     * {@code x,y,z} (model space, block units) and {@code uvs} is {@code quadCount * 4}
     * corners of normalized {@code u,v}. Parallel arrays only (no objects on the wire).
     */
    public static boolean setModel(int slot, int textureSlot, int quadCount, float anchorY,
            float[] positions, float[] uvs) {
        if (slot < 0 || textureSlot < 0) {
            return false;
        }
        if (quadCount <= 0) {
            return false;
        }
        if (positions == null || (long) positions.length != (long) quadCount * 12L) {
            return false;
        }
        if (uvs == null || (long) uvs.length != (long) quadCount * 8L) {
            return false;
        }
        if (!isSaneModelOffset(anchorY)) {
            return false;
        }
        for (int i = 0; i < positions.length; i++) {
            if (!isSaneModelOffset(positions[i])) {
                return false;
            }
        }
        for (int i = 0; i < uvs.length; i++) {
            if (Float.isNaN(uvs[i]) || Float.isInfinite(uvs[i])) {
                return false;
            }
        }
        ensureModelSlot(slot);
        ensureTextureSlot(textureSlot);
        modelTexture[slot] = textureSlot;
        modelQuadCount[slot] = quadCount;
        modelAnchorY[slot] = anchorY;
        modelPositions[slot] = positions;
        modelUvs[slot] = uvs;
        return true;
    }

    /** A posed-model coordinate is usable only when finite and within the model extent cap. */
    private static boolean isSaneModelOffset(float value) {
        return !Float.isNaN(value) && !Float.isInfinite(value)
                && value >= -MAX_MODEL_EXTENT && value <= MAX_MODEL_EXTENT;
    }

    /** Drop every queued 3D waypoint primitive before a fresh push. */
    public static void clearWaypoints() {
        beamCount = 0;
        borderCount = 0;
        highlightCount = 0;
        for (int i = 0; i < MAX_LABELS; i++) {
            labelText[i] = null;
        }
        labelCount = 0;
    }

    /**
     * Queue one beacon beam column at a block position. The legacy signature matches every
     * dimension; use {@link #setBeam(int, int, int, int, boolean, int)} to filter by world.
     */
    public static boolean setBeam(int x, int y, int z, int color, boolean throughBlocks) {
        return setBeam(x, y, z, color, throughBlocks, DIM_ANY);
    }

    /** Queue one beacon beam column, drawn only when {@code dimension} matches the world. */
    public static boolean setBeam(int x, int y, int z, int color, boolean throughBlocks,
            int dimension) {
        if (beamCount >= MAX_BEAMS) {
            return false;
        }
        beamX[beamCount] = x;
        beamY[beamCount] = y;
        beamZ[beamCount] = z;
        beamColor[beamCount] = color;
        beamThrough[beamCount] = throughBlocks;
        beamDimension[beamCount] = dimension;
        beamCount++;
        return true;
    }

    /** Queue one world border (X/Z cuboid, full world height) without wall fill. */
    public static boolean setBorder(int minX, int minZ, int maxX, int maxZ, int color) {
        return setBorder(minX, minZ, maxX, maxZ, color, false, DIM_ANY);
    }

    /** Queue one world border; {@code walls} adds a translucent fill behind the edges. */
    public static boolean setBorder(int minX, int minZ, int maxX, int maxZ, int color,
            boolean walls) {
        return setBorder(minX, minZ, maxX, maxZ, color, walls, DIM_ANY);
    }

    /** Queue one world border drawn only when {@code dimension} matches the world. */
    public static boolean setBorder(int minX, int minZ, int maxX, int maxZ, int color,
            boolean walls, int dimension) {
        if (borderCount >= MAX_BORDERS) {
            return false;
        }
        int x0 = Math.min(minX, maxX);
        int x1 = Math.max(minX, maxX);
        int z0 = Math.min(minZ, maxZ);
        int z1 = Math.max(minZ, maxZ);
        if (x1 - x0 > MAX_BORDER_SPAN) {
            x1 = x0 + MAX_BORDER_SPAN;
        }
        if (z1 - z0 > MAX_BORDER_SPAN) {
            z1 = z0 + MAX_BORDER_SPAN;
        }
        borderMinX[borderCount] = x0;
        borderMinZ[borderCount] = z0;
        borderMaxX[borderCount] = x1;
        borderMaxZ[borderCount] = z1;
        borderColor[borderCount] = color;
        borderWalls[borderCount] = walls;
        borderDimension[borderCount] = dimension;
        borderCount++;
        return true;
    }

    /** Queue one highlighted block box, matching every dimension. */
    public static boolean setHighlight(int x, int y, int z, int color, float lineWidth) {
        return setHighlight(x, y, z, color, lineWidth, DIM_ANY);
    }

    /** Queue one highlighted block box, drawn only when {@code dimension} matches the world. */
    public static boolean setHighlight(int x, int y, int z, int color, float lineWidth,
            int dimension) {
        if (highlightCount >= MAX_HIGHLIGHTS) {
            return false;
        }
        highlightX[highlightCount] = x;
        highlightY[highlightCount] = y;
        highlightZ[highlightCount] = z;
        highlightColor[highlightCount] = color;
        highlightWidth[highlightCount] = clamp(lineWidth, 1.0f, MAX_LINE_WIDTH);
        highlightDimension[highlightCount] = dimension;
        highlightCount++;
        return true;
    }

    /** Queue one 3D-anchored label (drawn in the 2D sub-pass when on screen and in front). */
    public static boolean setLabel(String text, double x, double y, double z, int color) {
        return setLabel(text, x, y, z, color, false, DIM_ANY);
    }

    /**
     * Queue one 3D-anchored label; {@code showDistance} appends the eye distance as
     * {@code "<name> 42m"} at draw time.
     */
    public static boolean setLabel(String text, double x, double y, double z, int color,
            boolean showDistance) {
        return setLabel(text, x, y, z, color, showDistance, DIM_ANY);
    }

    /** Queue one label drawn only when {@code dimension} matches the world. */
    public static boolean setLabel(String text, double x, double y, double z, int color,
            boolean showDistance, int dimension) {
        if (text == null || labelCount >= MAX_LABELS) {
            return false;
        }
        String value = text.length() > MAX_LABEL_CHARS ? text.substring(0, MAX_LABEL_CHARS) : text;
        if (value.isEmpty()) {
            return false;
        }
        labelText[labelCount] = value;
        labelX[labelCount] = x;
        labelY[labelCount] = y;
        labelZ[labelCount] = z;
        labelColor[labelCount] = color;
        labelShowDistance[labelCount] = showDistance;
        labelDimension[labelCount] = dimension;
        labelCount++;
        return true;
    }

    private static float clamp(float value, float min, float max) {
        if (!(value == value)) {
            return min;
        }
        return value < min ? min : (value > max ? max : value);
    }

    /**
     * Queue one attachment on player {@code uuid}: {@code cloak}/{@code wings} draw texture
     * {@code slot}, {@code model} draws posed model {@code slot}.
     */
    public static void addAttachment(String uuid, String kind, int slot, long cosmeticId) {
        if (uuid == null || kind == null || slot < 0) {
            return;
        }
        String key = uuid.trim().toLowerCase(Locale.ROOT);
        if (key.isEmpty()) {
            return;
        }
        String k = "model".equals(kind) ? "model"
                : ("wings".equals(kind) || "dragon_wings".equals(kind) ? "wings" : "cloak");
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
        if (slot < 0 || slot >= texGlIds.length) {
            return;
        }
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
        if (slot < 0 || slot >= texRgba.length || texBroken[slot] || texRgba[slot] == null) {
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
        long frameBytesLong = (long) width * (long) height * 4L;
        if (frameBytesLong <= 0 || frameBytesLong > Integer.MAX_VALUE) {
            texBroken[slot] = true;
            texDirty[slot] = true;
            logBadTexture("texture slot " + slot + " frame " + width + "x" + height
                    + " too large for one GL upload");
            return null;
        }
        int frameBytes = (int) frameBytesLong;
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
        if (slot < 0 || slot >= texFrames.length) {
            return 0;
        }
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

    private static void resolveActiveRenderInfo() {
        if (auzReflectionTried) {
            return;
        }
        auzReflectionTried = true;
        try {
            Field yaw = auz.class.getDeclaredField("f");
            yaw.setAccessible(true);
            Field pitch = auz.class.getDeclaredField("g");
            pitch.setAccessible(true);
            auzYawField = yaw;
            auzPitchField = pitch;
        } catch (Throwable t) {
            auzYawField = null;
            auzPitchField = null;
        }
    }

    private static float activeRenderYaw(float fallback) {
        resolveActiveRenderInfo();
        if (auzYawField != null) {
            try {
                float value = auzYawField.getFloat(null);
                if (!Float.isNaN(value) && !Float.isInfinite(value)) {
                    return value;
                }
            } catch (Throwable ignored) {
            }
        }
        return fallback;
    }

    private static float activeRenderPitch(float fallback) {
        resolveActiveRenderInfo();
        if (auzPitchField != null) {
            try {
                float value = auzPitchField.getFloat(null);
                if (value >= -90.0f && value <= 90.0f) {
                    return value;
                }
            } catch (Throwable ignored) {
            }
        }
        return fallback;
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

    /**
     * Resolve the {@code wn} GameProfile field/getter and the authlib profile accessors once.
     * Reflection avoids a compile-time dependency on authlib's GameProfile.
     */
    private static void resolveProfileHandles() {
        if (profileHandlesTried) {
            return;
        }
        profileHandlesTried = true;
        try {
            profileGetter = wn.class.getMethod("cd");
        } catch (Throwable t) {
            profileGetter = null;
        }
        try {
            profileField = wn.class.getDeclaredField("bH");
            profileField.setAccessible(true);
        } catch (Throwable t) {
            profileField = null;
        }
        try {
            Class<?> profileClass = Class.forName("com.mojang.authlib.GameProfile");
            profileGetName = profileClass.getMethod("getName");
            profileGetId = profileClass.getMethod("getId");
        } catch (Throwable t) {
            profileGetName = null;
            profileGetId = null;
        }
    }

    /** The GameProfile of a player entity, or null (cached handles, never throws). */
    private static Object profileOf(pk e) {
        if (!(e instanceof wn)) {
            return null;
        }
        resolveProfileHandles();
        try {
            if (profileGetter != null) {
                return profileGetter.invoke(e);
            }
            if (profileField != null) {
                return profileField.get(e);
            }
        } catch (Throwable ignored) {
        }
        return null;
    }

    private static String uuidOf(pk e) {
        try {
            UUID id = e.aK();
            if (id != null) {
                return id.toString().toLowerCase(Locale.ROOT);
            }
        } catch (Throwable ignored) {
        }
        Object profile = profileOf(e);
        if (profile != null && profileGetId != null) {
            try {
                Object profileId = profileGetId.invoke(profile);
                if (profileId instanceof UUID) {
                    return profileId.toString().toLowerCase(Locale.ROOT);
                }
            } catch (Throwable ignored) {
            }
        }
        return null;
    }

    /** Bounded display name from the GameProfile, or null. */
    private static String nameOf(pk e) {
        Object profile = profileOf(e);
        if (profile == null || profileGetName == null) {
            return null;
        }
        try {
            Object name = profileGetName.invoke(profile);
            if (name instanceof String) {
                String value = ((String) name).trim();
                if (!value.isEmpty()) {
                    return value.length() > 64 ? value.substring(0, 64) : value;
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
        boolean hasAttachments = !attachments.isEmpty() && texCount > 0;
        boolean hasWaypoints = beamCount > 0 || borderCount > 0 || highlightCount > 0
                || labelCount > 0;
        if (!hasAttachments && !hasWaypoints) {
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
            // auz.f/g are the active camera yaw/pitch; fall back to the interpolated view
            // entity rotation when ActiveRenderInfo has not been updated (or is unreadable).
            float fallbackYaw = 0.0f;
            float fallbackPitch = 0.0f;
            if (view != null) {
                fallbackYaw = view.A + (view.y - view.A) * pt;
                fallbackPitch = view.B + (view.z - view.B) * pt;
            }
            float camYaw = activeRenderYaw(fallbackYaw);
            float camPitch = activeRenderPitch(fallbackPitch);
            drawWorld(mc, pt, fov, dw, dh, camX, camY, camZ, camYaw, camPitch);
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
            // LWJGL 2 requires 16 elements for glGetInteger regardless of the queried state.
            intBuf = BufferUtils.createIntBuffer(16);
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
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_DEPTH_WRITEMASK, intBuf);
        boolean prevDepthMask = intBuf.get(0) != 0;
        floatBuf.clear();
        GL11.glGetFloat(GL11.GL_CURRENT_COLOR, floatBuf);
        float prevR = floatBuf.get(0);
        float prevG = floatBuf.get(1);
        float prevB = floatBuf.get(2);
        float prevA = floatBuf.get(3);
        floatBuf.clear();
        GL11.glGetFloat(GL11.GL_LINE_WIDTH, floatBuf);
        float prevLineWidth = floatBuf.get(0);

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

            drawAttachments(mc, pt, camX, camY, camZ);
            renderWaypoints(mc, dw, dh, fov, camX, camY, camZ, camYaw, camPitch);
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
            GL11.glDepthMask(prevDepthMask);
            GL11.glLineWidth(prevLineWidth);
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

    private static void drawAttachments(ave mc, float pt, double camX, double camY, double camZ) {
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
            double px = e.p + (e.s - e.p) * pt;
            double py = e.q + (e.t - e.q) * pt;
            double pz = e.r + (e.u - e.r) * pt;
            if (!isFinite(px) || !isFinite(py) || !isFinite(pz)) {
                continue;
            }
            // Eye to the player's vertical body segment: 0 when the camera is inside the body
            // (first person: the camera entity itself), which must never draw its own
            // cosmetics across the near plane. Also caps the range at MAX_ATTACH_DISTANCE.
            double dx = px - camX;
            double dz = pz - camZ;
            double nearestY = Math.max(py, Math.min(camY, py + PLAYER_BODY_HEIGHT));
            double dy = nearestY - camY;
            double distSq = dx * dx + dy * dy + dz * dz;
            if (!(distSq >= MIN_ATTACH_DISTANCE_SQ) || !(distSq <= MAX_ATTACH_DISTANCE_SQ)) {
                continue;
            }
            String uuid = uuidOf(e);
            // The entity hook already drew this player earlier in the same frame.
            if (uuid == null || drawnThisFrame.contains(uuid)) {
                continue;
            }
            List<Object[]> list = byUuid.get(uuid);
            if (list == null || list.isEmpty()) {
                continue;
            }
            float yaw = entityYaw(e, pt);
            if (!isFinite(yaw)) {
                continue;
            }
            // Crouch compensation (research/20 §2.4: legacy versions translate y +0.2).
            boolean sneaking = e.av();
            if (sneaking) {
                GL11.glPushMatrix();
                GL11.glTranslatef(0.0f, 0.2f, 0.0f);
            }
            try {
                drawAttachmentList(list, px, py, pz, yaw);
            } finally {
                if (sneaking) {
                    GL11.glPopMatrix();
                }
            }
        }
        drawnThisFrame.clear();
    }

    /** Interpolated render yaw: body yaw for players, entity yaw otherwise. */
    private static float entityYaw(pk e, float pt) {
        if (e instanceof pr) {
            pr player = (pr) e;
            return player.aJ + (player.aI - player.aJ) * pt;
        }
        return e.A + (e.y - e.A) * pt;
    }

    /** Draw one player's queued attachments (cloak/wings quads or posed models). */
    private static void drawAttachmentList(List<Object[]> list, double px, double py, double pz,
            float yaw) {
        for (int a = 0; a < list.size(); a++) {
            Object[] att = list.get(a);
            String kind = (String) att[1];
            int slot = ((Integer) att[2]).intValue();
            if ("model".equals(kind)) {
                drawModel(slot, px, py, pz, yaw);
                continue;
            }
            int[] ids = ensureUploaded(slot);
            if (ids == null || ids.length == 0) {
                continue;
            }
            int fi = frameIndex(slot);
            if (fi < 0 || fi >= ids.length || ids[fi] <= 0) {
                continue;
            }
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, ids[fi]);
            drawQuad(kind, px, py, pz, yaw);
        }
    }

    /**
     * Per-entity hook from the agent's {@code biu.a(Lpk;DDDFFZ)Z} (RenderManager dispatcher)
     * breakpoint. Runs on the render thread inside the world pass with the camera matrix
     * already applied, so the interpolated camera-relative {@code (x, y, z)} are drawable
     * as-is. Draws the player's attached cosmetics from the same {@link #byUuid} scene data
     * as the per-frame list pass (which then skips them) and, with
     * {@code -Dojbs.entityDebug=true}, one wireframe box per hooked player.
     * Never throws; after {@link #MAX_ERRORS} consecutive failures it disables itself.
     */
    public static void onEntityRender(Object entityObj, double x, double y, double z,
            float partialTicks) {
        if (disabled || entityDisabled || !(entityObj instanceof pk)) {
            return;
        }
        try {
            pk e = (pk) entityObj;
            if (!isFinite(x) || !isFinite(y) || !isFinite(z)) {
                return;
            }
            String uuid = (e instanceof wn) ? uuidOf(e) : null;
            if (uuid == null) {
                return;
            }
            List<Object[]> list = byUuid.get(uuid);
            boolean hasAttachment = list != null && !list.isEmpty() && texCount > 0;
            if (!hasAttachment && !entityDebug) {
                return;
            }
            float pt = isFinite(partialTicks) ? partialTicks : 1.0f;
            float yaw = entityYaw(e, pt);
            if (!isFinite(yaw)) {
                return;
            }
            GL11.glPushAttrib(GL11.GL_ALL_ATTRIB_BITS);
            GL11.glPushMatrix();
            try {
                // Crouch compensation, same as the player-list pass.
                if (e.av()) {
                    GL11.glTranslatef(0.0f, 0.2f, 0.0f);
                }
                if (hasAttachment) {
                    GL11.glEnable(GL11.GL_TEXTURE_2D);
                    GL11.glEnable(GL11.GL_BLEND);
                    GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
                    GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
                    drawAttachmentList(list, x, y, z, yaw);
                    rememberDrawn(uuid);
                }
                if (entityDebug) {
                    logEntityOnce(uuid, nameOf(e));
                    drawEntityDebugBox(uuid, x, y, z);
                }
            } finally {
                GL11.glPopMatrix();
                GL11.glPopAttrib();
            }
            entityErrors = 0;
        } catch (Throwable t) {
            entityErrors++;
            if (!entityErrorLogged) {
                entityErrorLogged = true;
                System.err.println("[ojbs-world] entity hook failed (disables after "
                        + MAX_ERRORS + " consecutive errors): " + t);
            }
            if (entityErrors >= MAX_ERRORS && !entityDisabled) {
                entityDisabled = true;
                if (!entityDisabledLogged) {
                    entityDisabledLogged = true;
                    System.err.println("[ojbs-world] entity hook disabled after "
                            + entityErrors + " consecutive failures");
                }
            }
        }
    }

    private static void rememberDrawn(String uuid) {
        if (drawnThisFrame.size() >= MAX_DRAWN_UUIDS) {
            drawnThisFrame.clear();
        }
        drawnThisFrame.add(uuid);
    }

    /** One wireframe player box at the hook position, coloured from the UUID hash. */
    private static void drawEntityDebugBox(String uuid, double x, double y, double z) {
        int color = 0xFF000000 | (uuid.hashCode() & 0xFFFFFF);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glDisable(GL11.GL_LIGHTING);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glDisable(GL11.GL_DEPTH_TEST);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glLineWidth(2.0f);
        double half = DEBUG_BOX_WIDTH * 0.5;
        drawBoxEdges(x - half, y, z - half, x + half, y + DEBUG_BOX_HEIGHT, z + half, color);
        GL11.glLineWidth(1.0f);
    }

    /** One line per player the debug hook sees (bounded, never per frame). */
    private static void logEntityOnce(String uuid, String name) {
        if (loggedEntities.size() >= MAX_LOGGED_ENTITIES || loggedEntities.contains(uuid)) {
            return;
        }
        loggedEntities.add(uuid);
        System.err.println("[ojbs-world] entity hook: " + (name == null ? "?" : name) + " " + uuid);
    }

    /** Debug flag from {@code -Dojbs.entityDebug=true} (never throws). */
    private static boolean readEntityDebug() {
        try {
            return Boolean.parseBoolean(System.getProperty("ojbs.entityDebug", "false"));
        } catch (Throwable t) {
            return false;
        }
    }

    /** Toggle the entity-hook wireframe box at runtime. */
    public static void setEntityDebug(boolean enabled) {
        entityDebug = enabled;
    }

    public static boolean isEntityDebug() {
        return entityDebug;
    }

    private static boolean isFinite(double value) {
        return !Double.isNaN(value) && !Double.isInfinite(value);
    }

    private static boolean isFinite(float value) {
        return !Float.isNaN(value) && !Float.isInfinite(value);
    }

    /**
     * Draw one posed model anchored on a player, all quads. Back-face culling is off
     * (Bedrock quads are single-sided) and alpha blending is on, matching the phase-1 quad path.
     */
    private static void drawModel(int slot, double px, double py, double pz, float yawDeg) {
        if (slot < 0 || slot >= modelQuadCount.length) {
            return;
        }
        int quads = modelQuadCount[slot];
        float[] positions = modelPositions[slot];
        float[] uvs = modelUvs[slot];
        if (quads <= 0 || positions == null || uvs == null) {
            return;
        }
        if ((long) positions.length < (long) quads * 12L || (long) uvs.length < (long) quads * 8L) {
            return;
        }
        int texSlot = modelTexture[slot];
        int[] ids = ensureUploaded(texSlot);
        if (ids == null || ids.length == 0) {
            return;
        }
        int fi = frameIndex(texSlot);
        if (fi < 0 || fi >= ids.length || ids[fi] <= 0) {
            return;
        }
        float anchor = modelAnchorY[slot];
        if (!isSaneModelOffset(anchor)) {
            return;
        }
        int draw = quads;
        // Fail closed before any vertex is emitted: one non-finite or oversized corner drops
        // the whole model (a bogus quad rasterizes as a screen-filling polygon).
        for (int i = 0; i < draw * 12; i++) {
            if (!isSaneModelOffset(positions[i])) {
                return;
            }
        }
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, ids[fi]);
        GL11.glPushMatrix();
        try {
            GL11.glTranslatef((float) px, (float) (py + anchor), (float) pz);
            GL11.glRotatef(-yawDeg, 0.0f, 1.0f, 0.0f);
            GL11.glBegin(GL11.GL_QUADS);
            for (int q = 0; q < draw; q++) {
                int p = q * 12;
                int t = q * 8;
                for (int c = 0; c < 4; c++) {
                    GL11.glTexCoord2f(uvs[t + c * 2], uvs[t + c * 2 + 1]);
                    GL11.glVertex3d(positions[p + c * 3], positions[p + c * 3 + 1],
                            positions[p + c * 3 + 2]);
                }
            }
            GL11.glEnd();
        } finally {
            GL11.glPopMatrix();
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

    // ------------------------------------------------------------------------------------------
    // Apollo 3D pass: beams, borders, block highlights and the 2D label sub-pass.
    // ------------------------------------------------------------------------------------------

    /**
     * Project a world point into the current view. Fills {@code out = {screenX, screenY, depth}}
     * and returns false when the point is behind (or past) the camera. Pure: matches the
     * world→view→NDC derivation in {@code research/11-waypoint-3d-math.md} §1-2.
     */
    public static boolean projectPoint(double x, double y, double z,
            double eyeX, double eyeY, double eyeZ, float yawDeg, float pitchDeg,
            double tanHalf, double aspect, int width, int height, double[] out) {
        if (out == null || out.length < 3 || width <= 0 || height <= 0 || !(tanHalf > 0.0)) {
            return false;
        }
        double yaw = Math.toRadians(yawDeg);
        double pitch = Math.toRadians(pitchDeg);
        double cosT = Math.cos(yaw);
        double sinT = Math.sin(yaw);
        double cosP = Math.cos(pitch);
        double sinP = Math.sin(pitch);
        double dx = x - eyeX;
        double dy = y - eyeY;
        double dz = z - eyeZ;
        double rv = -cosT * dx - sinT * dz;
        double zv0 = sinT * dx - cosT * dz;
        double yv = cosP * dy - sinP * zv0;
        double zv = sinP * dy + cosP * zv0;
        double depth = -zv;
        out[2] = depth;
        if (!(depth > MIN_DEPTH) || depth > MAX_DEPTH) {
            return false;
        }
        double xNdc = rv / (depth * tanHalf * aspect);
        double yNdc = yv / (depth * tanHalf);
        if (!(xNdc == xNdc) || !(yNdc == yNdc)) {
            return false;
        }
        out[0] = (xNdc + 1.0) * 0.5 * width;
        out[1] = (1.0 - yNdc) * 0.5 * height;
        return true;
    }

    private static void renderWaypoints(ave mc, int dw, int dh, float fov,
            double eyeX, double eyeY, double eyeZ, float yawDeg, float pitchDeg) {
        if (beamCount == 0 && borderCount == 0 && highlightCount == 0 && labelCount == 0) {
            return;
        }
        if (dw <= 0 || dh <= 0) {
            return;
        }
        float safeFov = (fov > 1.0f && fov < 179.0f) ? fov : 70.0f;
        double tanHalf = Math.tan(Math.toRadians(safeFov) * 0.5);
        if (!(tanHalf > 1.0e-4)) {
            return;
        }
        passEyeX = eyeX;
        passEyeY = eyeY;
        passEyeZ = eyeZ;
        passYaw = yawDeg;
        passPitch = pitchDeg;
        passTanHalf = tanHalf;
        passAspect = (double) dw / (double) dh;
        passWidth = dw;
        passHeight = dh;
        passDimension = currentDimension(mc);
        double yaw = Math.toRadians(yawDeg);
        double pitch = Math.toRadians(pitchDeg);
        passCosT = Math.cos(yaw);
        passSinT = Math.sin(yaw);
        passCosP = Math.cos(pitch);
        passSinP = Math.sin(pitch);

        if (intBuf == null) {
            // LWJGL 2 requires 16 elements for glGetInteger regardless of the queried state.
            intBuf = BufferUtils.createIntBuffer(16);
            floatBuf = BufferUtils.createFloatBuffer(16);
        }
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_MATRIX_MODE, intBuf);
        int prevMode = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_TEXTURE_BINDING_2D, intBuf);
        int prevTex = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_BLEND_SRC, intBuf);
        int prevSrc = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_BLEND_DST, intBuf);
        int prevDst = intBuf.get(0);
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_DEPTH_WRITEMASK, intBuf);
        boolean prevMask = intBuf.get(0) != 0;
        floatBuf.clear();
        GL11.glGetFloat(GL11.GL_CURRENT_COLOR, floatBuf);
        float prevR = floatBuf.get(0);
        float prevG = floatBuf.get(1);
        float prevB = floatBuf.get(2);
        float prevA = floatBuf.get(3);
        floatBuf.clear();
        GL11.glGetFloat(GL11.GL_LINE_WIDTH, floatBuf);
        float prevLine = floatBuf.get(0);
        boolean prevBlend = GL11.glIsEnabled(GL11.GL_BLEND);
        boolean prevDepth = GL11.glIsEnabled(GL11.GL_DEPTH_TEST);
        boolean prevLighting = GL11.glIsEnabled(GL11.GL_LIGHTING);
        boolean prevFog = GL11.glIsEnabled(GL11.GL_FOG);
        boolean prevAlpha = GL11.glIsEnabled(GL11.GL_ALPHA_TEST);
        boolean prevCull = GL11.glIsEnabled(GL11.GL_CULL_FACE);
        boolean prevTexture = GL11.glIsEnabled(GL11.GL_TEXTURE_2D);

        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        try {
            GL11.glDisable(GL11.GL_LIGHTING);
            GL11.glDisable(GL11.GL_FOG);
            GL11.glDisable(GL11.GL_ALPHA_TEST);
            GL11.glDisable(GL11.GL_CULL_FACE);
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glDepthMask(false);
            drawBeams();
            drawBoxes();
            drawLabels(mc);
        } finally {
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPopMatrix();
            GL11.glMatrixMode(prevMode);
            restoreEnabled(GL11.GL_BLEND, prevBlend);
            restoreEnabled(GL11.GL_DEPTH_TEST, prevDepth);
            restoreEnabled(GL11.GL_LIGHTING, prevLighting);
            restoreEnabled(GL11.GL_FOG, prevFog);
            restoreEnabled(GL11.GL_ALPHA_TEST, prevAlpha);
            restoreEnabled(GL11.GL_CULL_FACE, prevCull);
            restoreEnabled(GL11.GL_TEXTURE_2D, prevTexture);
            GL11.glDepthMask(prevMask);
            GL11.glLineWidth(prevLine);
            GL11.glBlendFunc(prevSrc, prevDst);
            GL11.glColor4f(prevR, prevG, prevB, prevA);
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, prevTex);
        }
    }

    /** Eye-space depth for a world point under the current pass parameters (positive = in front). */
    private static double depthAt(double x, double y, double z) {
        double dx = x - passEyeX;
        double dy = y - passEyeY;
        double dz = z - passEyeZ;
        double zv0 = passSinT * dx - passCosT * dz;
        return -(passSinP * dy + passCosP * zv0);
    }

    /**
     * Current world dimension from {@code ave.f} ({@code bdb}) → {@code adm.t}
     * ({@code anm WorldProvider}) → {@code q()I}. The world name is not on the waypoint
     * wire, so identity is the provider id; an unreadable id fails open.
     */
    private static int currentDimension(ave mc) {
        if (mc == null || mc.f == null || mc.f.t == null) {
            return DIM_UNKNOWN;
        }
        try {
            return mc.f.t.q();
        } catch (Throwable t) {
            return DIM_UNKNOWN;
        }
    }

    private static boolean dimensionVisible(int dimension, int current) {
        return dimension == DIM_ANY || current == DIM_UNKNOWN || dimension == current;
    }

    private static void drawBeams() {
        if (beamCount == 0) {
            return;
        }
        for (int i = 0; i < beamCount; i++) {
            double dx = beamX[i] + 0.5 - passEyeX;
            double dy = beamY[i] + 1.0 - passEyeY;
            double dz = beamZ[i] + 0.5 - passEyeZ;
            sortKey[i] = dx * dx + dy * dy + dz * dz;
            sortId[i] = i;
        }
        sortFarFirst(beamCount);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE);
        for (int s = 0; s < beamCount; s++) {
            int i = sortId[s];
            if (!dimensionVisible(beamDimension[i], passDimension)) {
                continue;
            }
            if (beamY[i] < 0 || beamY[i] >= 256) {
                continue;
            }
            double cx = beamX[i] + 0.5;
            double cz = beamZ[i] + 0.5;
            double hw = 0.1;
            if (Math.hypot(cx - passEyeX, cz - passEyeZ) < hw + MIN_DEPTH) {
                continue;
            }
            if (beamThrough[i]) {
                GL11.glDisable(GL11.GL_DEPTH_TEST);
            } else {
                GL11.glEnable(GL11.GL_DEPTH_TEST);
            }
            double y0 = beamY[i];
            double y1 = Math.min(256.0, y0 + MAX_BEAM_HEIGHT);
            float r = colorR(beamColor[i]);
            float g = colorG(beamColor[i]);
            float b = colorB(beamColor[i]);
            float alpha = colorA(beamColor[i]);
            drawBeamColumn(cx, y0, cz, y1, hw, r, g, b, alpha);
        }
    }

    private static void drawBeamColumn(double cx, double y0, double cz, double y1, double hw,
            float r, float g, float b, float alpha) {
        double xm = cx - hw;
        double xp = cx + hw;
        double zm = cz - hw;
        double zp = cz + hw;
        drawBeamSide(xm, y0, zm, xp, y0, zm, xp, y1, zm, xm, y1, zm, r, g, b, alpha, y0, y1);
        drawBeamSide(xp, y0, zm, xp, y0, zp, xp, y1, zp, xp, y1, zm, r, g, b, alpha, y0, y1);
        drawBeamSide(xp, y0, zp, xm, y0, zp, xm, y1, zp, xp, y1, zp, r, g, b, alpha, y0, y1);
        drawBeamSide(xm, y0, zp, xm, y0, zm, xm, y1, zm, xm, y1, zp, r, g, b, alpha, y0, y1);

        // Hot inner core: half width, brighter, additive on top of the outer column.
        double chw = hw * BEAM_CORE_SCALE;
        float cr = brighten(r);
        float cg = brighten(g);
        float cb = brighten(b);
        double cxm = cx - chw;
        double cxp = cx + chw;
        double czm = cz - chw;
        double czp = cz + chw;
        drawBeamSide(cxm, y0, czm, cxp, y0, czm, cxp, y1, czm, cxm, y1, czm,
                cr, cg, cb, alpha, y0, y1);
        drawBeamSide(cxp, y0, czm, cxp, y0, czp, cxp, y1, czp, cxp, y1, czm,
                cr, cg, cb, alpha, y0, y1);
        drawBeamSide(cxp, y0, czp, cxm, y0, czp, cxm, y1, czp, cxp, y1, czp,
                cr, cg, cb, alpha, y0, y1);
        drawBeamSide(cxm, y0, czp, cxm, y0, czm, cxm, y1, czm, cxm, y1, czp,
                cr, cg, cb, alpha, y0, y1);
    }

    private static float brighten(float channel) {
        float value = channel * 1.6f + 0.15f;
        return value > 1.0f ? 1.0f : value;
    }

    private static void drawBeamSide(double ax, double ay, double az,
            double bx, double by, double bz, double cx, double cy, double cz,
            double dx, double dy, double dz, float r, float g, float b, float alpha,
            double y0, double y1) {
        quadScratch[0] = ax;
        quadScratch[1] = ay;
        quadScratch[2] = az;
        quadScratch[3] = bx;
        quadScratch[4] = by;
        quadScratch[5] = bz;
        quadScratch[6] = cx;
        quadScratch[7] = cy;
        quadScratch[8] = cz;
        quadScratch[9] = dx;
        quadScratch[10] = dy;
        quadScratch[11] = dz;
        double da = depthAt(ax, ay, az);
        double db = depthAt(bx, by, bz);
        double dc = depthAt(cx, cy, cz);
        double dd = depthAt(dx, dy, dz);
        if (da < MIN_DEPTH && db < MIN_DEPTH && dc < MIN_DEPTH && dd < MIN_DEPTH) {
            return;
        }
        int count;
        if (da >= MIN_DEPTH && db >= MIN_DEPTH && dc >= MIN_DEPTH && dd >= MIN_DEPTH) {
            for (int i = 0; i < 12; i++) {
                clipScratch[i] = quadScratch[i];
            }
            count = 4;
        } else {
            count = clipNearPlane(4);
        }
        if (count < 3) {
            return;
        }
        if (count == 4) {
            GL11.glBegin(GL11.GL_QUADS);
            for (int i = 0; i < 4; i++) {
                emitBeamVertex(i, r, g, b, alpha, y0, y1);
            }
            GL11.glEnd();
        } else {
            GL11.glBegin(GL11.GL_TRIANGLES);
            for (int i = 1; i < count - 1; i++) {
                emitBeamVertex(0, r, g, b, alpha, y0, y1);
                emitBeamVertex(i, r, g, b, alpha, y0, y1);
                emitBeamVertex(i + 1, r, g, b, alpha, y0, y1);
            }
            GL11.glEnd();
        }
    }

    private static void emitBeamVertex(int i, float r, float g, float b, float alpha,
            double y0, double y1) {
        double y = clipScratch[i * 3 + 1];
        double t = y1 > y0 ? (y - y0) / (y1 - y0) : 0.0;
        if (t < 0.0) {
            t = 0.0;
        } else if (t > 1.0) {
            t = 1.0;
        }
        GL11.glColor4f(r, g, b, (float) (alpha * (1.0 - 0.65 * t)));
        GL11.glVertex3d(clipScratch[i * 3], y, clipScratch[i * 3 + 2]);
    }

    /** Sutherland-Hodgman clip of the polygon in {@link #quadScratch} against depth = NEAR. */
    private static int clipNearPlane(int count) {
        int out = 0;
        for (int i = 0; i < count; i++) {
            int j = (i + 1) % count;
            double xi = quadScratch[i * 3];
            double yi = quadScratch[i * 3 + 1];
            double zi = quadScratch[i * 3 + 2];
            double xj = quadScratch[j * 3];
            double yj = quadScratch[j * 3 + 1];
            double zj = quadScratch[j * 3 + 2];
            double di = depthAt(xi, yi, zi);
            double dj = depthAt(xj, yj, zj);
            boolean inI = di >= MIN_DEPTH;
            boolean inJ = dj >= MIN_DEPTH;
            if (inI && out < 8) {
                clipScratch[out * 3] = xi;
                clipScratch[out * 3 + 1] = yi;
                clipScratch[out * 3 + 2] = zi;
                out++;
            }
            if (inI != inJ && out < 8) {
                double t = (MIN_DEPTH - di) / (dj - di);
                clipScratch[out * 3] = xi + (xj - xi) * t;
                clipScratch[out * 3 + 1] = yi + (yj - yi) * t;
                clipScratch[out * 3 + 2] = zi + (zj - zi) * t;
                out++;
            }
        }
        return out;
    }

    private static void drawBoxes() {
        if (borderCount == 0 && highlightCount == 0) {
            return;
        }
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_DEPTH_TEST);
        GL11.glDepthMask(true);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glLineWidth(1.0f);
        // Wall fills first, behind the edge lines, with depth writes off (translucent).
        GL11.glDepthMask(false);
        for (int i = 0; i < borderCount; i++) {
            if (borderWalls[i] && dimensionVisible(borderDimension[i], passDimension)) {
                drawBorderWalls(borderMinX[i], borderMinZ[i], borderMaxX[i], borderMaxZ[i],
                        borderColor[i]);
            }
        }
        GL11.glDepthMask(true);
        for (int i = 0; i < borderCount; i++) {
            if (!dimensionVisible(borderDimension[i], passDimension)) {
                continue;
            }
            drawBoxEdges(borderMinX[i], 0.0, borderMinZ[i], borderMaxX[i], 256.0, borderMaxZ[i],
                    borderColor[i]);
        }
        for (int i = 0; i < highlightCount; i++) {
            if (!dimensionVisible(highlightDimension[i], passDimension)) {
                continue;
            }
            GL11.glLineWidth(highlightWidth[i]);
            drawBoxEdges(highlightX[i] - 0.002, highlightY[i] - 0.002, highlightZ[i] - 0.002,
                    highlightX[i] + 1.002, highlightY[i] + 1.002, highlightZ[i] + 1.002,
                    highlightColor[i]);
        }
        GL11.glLineWidth(1.0f);
    }

    /**
     * Translucent wall fill for one border plane: two triangles per side, four sides
     * (8 triangles / 24 vertices). Bounded by the {@link #MAX_BORDER_SPAN} clamp applied in
     * {@link #setBorder(int, int, int, int, int, boolean, int)}.
     */
    private static void drawBorderWalls(int x0, int z0, int x1, int z1, int color) {
        if (x1 == x0 && z1 == z0) {
            return;
        }
        GL11.glColor4f(colorR(color), colorG(color), colorB(color),
                colorA(color) * BORDER_WALL_ALPHA);
        GL11.glBegin(GL11.GL_TRIANGLES);
        wallSide(x0, z0, x1, z0);
        wallSide(x1, z0, x1, z1);
        wallSide(x1, z1, x0, z1);
        wallSide(x0, z1, x0, z0);
        GL11.glEnd();
    }

    /** Two triangles (6 vertices) for one vertical border wall from (ax,az) to (bx,bz). */
    private static void wallSide(double ax, double az, double bx, double bz) {
        GL11.glVertex3d(ax, 0.0, az);
        GL11.glVertex3d(bx, 0.0, bz);
        GL11.glVertex3d(bx, 256.0, bz);
        GL11.glVertex3d(ax, 0.0, az);
        GL11.glVertex3d(bx, 256.0, bz);
        GL11.glVertex3d(ax, 256.0, az);
    }

    private static void drawBoxEdges(double x0, double y0, double z0, double x1, double y1,
            double z1, int color) {
        boxX[0] = x0;
        boxY[0] = y0;
        boxZ[0] = z0;
        boxX[1] = x1;
        boxY[1] = y0;
        boxZ[1] = z0;
        boxX[2] = x1;
        boxY[2] = y0;
        boxZ[2] = z1;
        boxX[3] = x0;
        boxY[3] = y0;
        boxZ[3] = z1;
        boxX[4] = x0;
        boxY[4] = y1;
        boxZ[4] = z0;
        boxX[5] = x1;
        boxY[5] = y1;
        boxZ[5] = z0;
        boxX[6] = x1;
        boxY[6] = y1;
        boxZ[6] = z1;
        boxX[7] = x0;
        boxY[7] = y1;
        boxZ[7] = z1;
        GL11.glColor4f(colorR(color), colorG(color), colorB(color), colorA(color));
        GL11.glBegin(GL11.GL_LINES);
        for (int e = 0; e < EDGE.length; e += 2) {
            int i = EDGE[e];
            int j = EDGE[e + 1];
            GL11.glVertex3d(boxX[i], boxY[i], boxZ[i]);
            GL11.glVertex3d(boxX[j], boxY[j], boxZ[j]);
        }
        GL11.glEnd();
    }

    private static void drawLabels(ave mc) {
        if (labelCount == 0 || mc == null || mc.k == null) {
            return;
        }
        int visible = 0;
        for (int i = 0; i < labelCount; i++) {
            sortKey[i] = -1.0;
            sortId[i] = i;
            if (!projectPoint(labelX[i], labelY[i], labelZ[i], passEyeX, passEyeY, passEyeZ,
                    passYaw, passPitch, passTanHalf, passAspect, passWidth, passHeight,
                    projectOut)) {
                continue;
            }
            labelScreenX[i] = projectOut[0];
            labelScreenY[i] = projectOut[1];
            double dx = labelX[i] - passEyeX;
            double dy = labelY[i] - passEyeY;
            double dz = labelZ[i] - passEyeZ;
            sortKey[i] = dx * dx + dy * dy + dz * dz;
            visible++;
        }
        if (visible == 0) {
            return;
        }
        sortFarFirst(labelCount);
        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glOrtho(0, passWidth, passHeight, 0, 1000, 3000);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glTranslatef(0.0f, 0.0f, -2000.0f);
        try {
            GL11.glDisable(GL11.GL_DEPTH_TEST);
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            int placed = 0;
            for (int s = 0; s < labelCount && placed < MAX_LABELS; s++) {
                if (sortKey[s] < 0.0) {
                    continue;
                }
                int i = sortId[s];
                if (!dimensionVisible(labelDimension[i], passDimension)) {
                    continue;
                }
                double sx = labelScreenX[i];
                double sy = labelScreenY[i];
                if (sx < -64.0 || sx > passWidth + 64.0 || sy < -64.0 || sy > passHeight + 64.0) {
                    continue;
                }
                double dx = labelX[i] - passEyeX;
                double dy = labelY[i] - passEyeY;
                double dz = labelZ[i] - passEyeZ;
                String text = fitLabel(mc.k, labelText[i], labelShowDistance[i],
                        Math.sqrt(dx * dx + dy * dy + dz * dz));
                if (text == null || text.isEmpty()) {
                    continue;
                }
                int w = mc.k.a(text);
                int fh = mc.k.a;
                int x = (int) Math.round(sx - w / 2.0);
                int y = (int) Math.round(sy) - fh - 3;
                if (overlapsPlaced(x, y, x + w, y + fh, placed)) {
                    continue;
                }
                placedX0[placed] = x;
                placedY0[placed] = y;
                placedX1[placed] = x + w;
                placedY1[placed] = y + fh;
                placed++;
                mc.k.a(text, (float) x, (float) y, labelColor[i]);
            }
        } finally {
            GL11.glMatrixMode(GL11.GL_PROJECTION);
            GL11.glPopMatrix();
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPopMatrix();
        }
    }

    /**
     * Pixel-width truncation of one label (bounded by {@link #MAX_TEXT_PX}) plus the optional
     * distance suffix. The suffix is composed in the reused {@link #textScratch} /
     * {@link #suffixScratch}; the one {@code String} it returns per drawn distance label is
     * the only per-frame allocation in this path.
     */
    private static String fitLabel(avn font, String text, boolean showDistance, double distance) {
        if (text == null) {
            return null;
        }
        String value = text;
        if (showDistance && !Double.isNaN(distance) && !Double.isInfinite(distance)) {
            int blocks = (int) Math.floor(distance);
            if (blocks < 0) {
                blocks = 0;
            }
            suffixScratch.setLength(0);
            suffixScratch.append(' ').append(blocks).append('m');
            int suffixLen = suffixScratch.length();
            int keep = Math.min(text.length(), Math.max(1, MAX_LABEL_CHARS - suffixLen));
            textScratch.setLength(0);
            textScratch.append(text, 0, keep).append(suffixScratch);
            value = textScratch.toString();
        } else if (value.length() > MAX_LABEL_CHARS) {
            value = value.substring(0, MAX_LABEL_CHARS);
        }
        if (font.a(value) <= MAX_TEXT_PX) {
            return value;
        }
        String cut = value;
        while (cut.length() > 1 && font.a(cut + "\u2026") > MAX_TEXT_PX) {
            cut = cut.substring(0, cut.length() - 1);
        }
        return cut + "\u2026";
    }

    /** AABB overlap reject against the already-placed label rectangles. */
    private static boolean overlapsPlaced(int x0, int y0, int x1, int y1, int count) {
        for (int i = 0; i < count; i++) {
            if (x0 < placedX1[i] && x1 > placedX0[i] && y0 < placedY1[i] && y1 > placedY0[i]) {
                return true;
            }
        }
        return false;
    }

    /** Insertion sort of the first {@code n} entries of sortKey/sortId, farthest first. */
    private static void sortFarFirst(int n) {
        for (int i = 1; i < n; i++) {
            double key = sortKey[i];
            int id = sortId[i];
            int j = i - 1;
            while (j >= 0 && sortKey[j] < key) {
                sortKey[j + 1] = sortKey[j];
                sortId[j + 1] = sortId[j];
                j--;
            }
            sortKey[j + 1] = key;
            sortId[j + 1] = id;
        }
    }

    private static float colorR(int argb) {
        return ((argb >> 16) & 0xFF) / 255.0f;
    }

    private static float colorG(int argb) {
        return ((argb >> 8) & 0xFF) / 255.0f;
    }

    private static float colorB(int argb) {
        return (argb & 0xFF) / 255.0f;
    }

    private static float colorA(int argb) {
        int a = (argb >>> 24) & 0xFF;
        return a == 0 ? 1.0f : a / 255.0f;
    }
}
