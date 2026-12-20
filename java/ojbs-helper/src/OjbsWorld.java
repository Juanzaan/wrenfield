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
import org.lwjgl.input.Mouse;
import org.lwjgl.opengl.GL11;

/**
 * ojbs in-world cosmetics renderer — default package, compiled with {@code --release 8}
 * (major 52). No nested classes: Boot defines exactly the bytes embedded by the agent, so
 * any inner class would be invisible to the dedicated child ClassLoader.
 *
 * Phase 1: textured cloak / wings / head quads for the local player and nearby players whose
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
 * The same frame pass also carries the Apollo in-world modules (research/50): hologram
 * billboards, marker flags, the height-limit plane and HUD box and the vignette overlay,
 * plus the per-entity glow outline, coloured fire, rainbow-sheep box and TNT countdown in
 * the entity hook. The agent pushes their data through {@code setHolograms}, {@code
 * setMarkers}, {@code setNametags}, {@code setGlowColors}, {@code setLimbMasks},
 * {@code setEntityOverrides}, {@code setHeightLimit}, {@code setTntCountdown} and
 * {@code setVignette}; the nametag and model hooks read back through {@code
 * getNametagLines} / {@code getNametagVisibility} and {@code isBodyPartHidden} /
 * {@code isArmorPieceHidden}. Every store is fixed-size and every setter is null-safe.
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
 *   pr.aK/aL                rotationYawHead (head yaw) current/previous
 *   bet.l()                 AbstractClientPlayer skin type ("slim" = Alex model)
 *   bmz.b(UUID)             default skin type for a player UUID
 *   wn.cd()                 GameProfile (UUID fallback)
 */
public final class OjbsWorld {

    static {
        // ojbs.Hooks runs in the game/app loader and cannot see this child-loader class by
        // name; it reaches the renderer through this registered Class and cached Methods.
        // Reflective because the relocated ojbs.Hooks name does not exist at compile time.
        try {
            Class.forName("ojbs.Hooks")
                    .getMethod("registerRenderer", Class.class)
                    .invoke(null, OjbsWorld.class);
        } catch (Throwable ignored) {
        }
    }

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

    // ---- Apollo in-world state -------------------------------------------------------------
    // Fixed-size parallel stores pushed whole by the agent through the setters further down.
    // No locks: the push happens on the render thread between frames (same rule as the
    // waypoint arrays), so the draw pass always sees a complete set. Every getter is
    // null-safe and every array is bounded.

    /** Holograms kept per push; each is one billboard of up to {@link #MAX_HOLOGRAM_LINES} lines. */
    private static final int MAX_HOLOGRAMS = 16;
    private static final int MAX_HOLOGRAM_LINES = 8;
    private static final int MAX_HOLOGRAM_CHARS = 128;
    /** Markers kept per push; Lunar's own marker list cap is 12 (research/50 section 3). */
    private static final int MAX_MARKERS = 12;
    private static final int MAX_MARKER_CHARS = 96;
    private static final int MAX_MARKER_ICON_CHARS = 96;
    private static final int MAX_NAMETAG_ENTRIES = 64;
    private static final int MAX_NAMETAG_LINES = 8;
    /** HCF roster cap for setHcfData (mirrors ojbs-core hcf::MAX_ROSTER_ENTRIES). */
    private static final int MAX_HCF_ENTRIES = 64;
    private static final int MAX_HCF_PLAYER_CHARS = 32;
    private static final int MAX_HCF_FACTION_CHARS = 48;
    /** Team marker cap for setTeamMarkers (wire rows, one per teammate). */
    private static final int MAX_TEAM_MARKERS = 64;
    private static final int MAX_TEAM_NAME_CHARS = 32;
    private static final double TEAM_MARKER_DEFAULT_HEIGHT = 60.0;
    private static final double TEAM_MARKER_MIN_HEIGHT = 1.0;
    private static final double TEAM_MARKER_MAX_HEIGHT = 256.0;
    private static final double TEAM_MARKER_DEFAULT_MAX_DISTANCE = 64.0;
    private static final double TEAM_MARKER_MIN_DISTANCE = 4.0;
    private static final double TEAM_MARKER_MAX_DISTANCE = 512.0;
    /** Team nametag anchor above the teammate's feet (research/11 section 5). */
    private static final double TEAM_LABEL_ANCHOR_Y = 2.2;
    /** Team health bar geometry in GUI pixels. */
    private static final int TEAM_HEALTH_BAR_WIDTH = 40;
    private static final int TEAM_HEALTH_BAR_HEIGHT = 4;
    private static final int TEAM_HEALTH_BG = 0xB0000000;
    private static final int TEAM_HEALTH_HIGH = 0xFF55FF55;
    private static final int TEAM_HEALTH_MID = 0xFFFFFF55;
    private static final int TEAM_HEALTH_LOW = 0xFFFF5555;
    /** Cross-dimension indicator: edge margin and diamond radius (GUI pixels). */
    private static final double TEAM_INDICATOR_MARGIN = 18.0;
    private static final float TEAM_INDICATOR_RADIUS = 4.0f;
    /** Team beam half-width, matching setBeam's 0.1 column. */
    private static final double TEAM_BEAM_HALF_WIDTH = 0.1;
    /** Default team marker colour when the wire colour is absent or zero. */
    private static final int TEAM_DEFAULT_COLOR = 0xFFFFFFFF;
    private static final int HCF_STATE_UNKNOWN = 0;
    private static final int HCF_STATE_SAFE = 1;
    private static final int HCF_STATE_CAUTION = 2;
    private static final int HCF_STATE_RAIDABLE = 3;
    private static final int HCF_STATE_FROZEN = 4;
    private static final int HCF_STATE_MAX = 5;
    /** HCF nametag palette: faction aqua, DTR green/yellow/red, frozen aqua, unknown grey. */
    private static final String HCF_FACTION_COLOR = "\u00a7b";
    private static final String HCF_SEPARATOR_COLOR = "\u00a77";
    private static final String HCF_COLOR_SAFE = "\u00a7a";
    private static final String HCF_COLOR_CAUTION = "\u00a7e";
    private static final String HCF_COLOR_RAIDABLE = "\u00a7c";
    private static final String HCF_COLOR_FROZEN = "\u00a7b";
    private static final String HCF_COLOR_UNKNOWN = "\u00a77";
    private static final int MAX_GLOW_ENTRIES = 64;
    private static final int MAX_LIMB_ENTRIES = 64;
    private static final int MAX_OVERRIDE_ENTRIES = 64;
    private static final int MAX_TNT_ENTRIES = 16;
    private static final int MAX_APOLLO_KEY_CHARS = 64;
    private static final double MAX_WORLD_COORD = 3.0E7;

    /** Hologram text scale: 1.6 * 0.016666668 (research/50 section 2). */
    private static final float HOLOGRAM_TEXT_SCALE = 0.026666669f;
    /** Vanilla nametag text scale: 1.6 * 0.016666668 (RendererLivingEntity.renderName). */
    private static final float NAMETAG_TEXT_SCALE = 0.02666667f;
    /** Vanilla nametag line pitch in local text space (font height 9 + 1). */
    private static final float NAMETAG_LINE_PITCH = 10.0f;
    /** Vanilla sneaking nametag extra Y in local text space (post-scale, so downward). */
    private static final float NAMETAG_SNEAK_OFFSET = 9.374999f;
    /** Vertical pitch between hologram lines (blocks). */
    private static final double HOLOGRAM_LINE_PITCH = 0.25;
    /** Distance beyond which Apollo billboards are not drawn (blocks, squared below). */
    private static final double APOLLO_MAX_DISTANCE = 128.0;
    private static final double APOLLO_MAX_DISTANCE_SQ = APOLLO_MAX_DISTANCE * APOLLO_MAX_DISTANCE;
    /** Marker cull radius in chunks (avh's render distance has no stable readable name). */
    private static final int MARKER_CULL_CHUNKS = 12;
    /** Marker distance falloff divisor from research/50 section 3. */
    private static final float MARKER_DISTANCE_FALLOFF = 325.0f;
    /** TNT countdown text: the artifact's 0.5 on the shared 2x billboard base. */
    private static final float TNT_TEXT_SCALE = 0.5f;
    /** TNT fuse clamp (the artifact's tnt-ticks default). */
    private static final int TNT_MAX_TICKS = 80;
    /** Marker flag circumradius for the sqrt(3) triangle (side 8 / sqrt(3)). */
    private static final float MARKER_TRIANGLE_RADIUS = 4.618802f;

    /** Apollo BodyPart values 1..6 as bits 0..5. */
    public static final int BODY_PART_HEAD = 1;
    public static final int BODY_PART_TORSO = 1 << 1;
    public static final int BODY_PART_LEFT_ARM = 1 << 2;
    public static final int BODY_PART_RIGHT_ARM = 1 << 3;
    public static final int BODY_PART_LEFT_LEG = 1 << 4;
    public static final int BODY_PART_RIGHT_LEG = 1 << 5;
    /** Apollo ArmorPiece values 1..4 as bits 8..11. */
    public static final int ARMOR_PIECE_HELMET = 1 << 8;
    public static final int ARMOR_PIECE_CHESTPLATE = 1 << 9;
    public static final int ARMOR_PIECE_LEGGINGS = 1 << 10;
    public static final int ARMOR_PIECE_BOOTS = 1 << 11;

    /** Marker flag styles (Apollo oneof order). */
    public static final int MARKER_STYLE_NORMAL = 0;
    public static final int MARKER_STYLE_DANGER = 1;
    public static final int MARKER_STYLE_INFO = 2;
    public static final int MARKER_STYLE_INTEREST = 3;

    /** Marker icon kinds (optional trailing wire fields, see {@link #setMarkers(String[])}). */
    public static final int MARKER_ICON_NONE = 0;
    public static final int MARKER_ICON_ITEM = 1;
    public static final int MARKER_ICON_BLOCK = 2;
    public static final int MARKER_ICON_HEAD = 3;
    public static final int MARKER_ICON_ENTITY = 4;

    /** Nametag visibility values (Apollo enum). */
    public static final int NAMETAG_VISIBILITY_UNSPECIFIED = 0;
    public static final int NAMETAG_VISIBILITY_NONE = 1;
    public static final int NAMETAG_VISIBILITY_SHOWN = 2;
    public static final int NAMETAG_VISIBILITY_HIDDEN = 3;

    /** Entity override kinds for {@link #setEntityOverrides(String[])}. */
    public static final int ENTITY_OVERRIDE_FIRE = 1;
    public static final int ENTITY_OVERRIDE_RAINBOW_SHEEP = 2;
    public static final int ENTITY_OVERRIDE_FLIP = 3;

    // Holograms: one billboard each; lines[0] is the top line.
    private static final String[] holoId = new String[MAX_HOLOGRAMS];
    private static final double[] holoX = new double[MAX_HOLOGRAMS];
    private static final double[] holoY = new double[MAX_HOLOGRAMS];
    private static final double[] holoZ = new double[MAX_HOLOGRAMS];
    private static final String[][] holoLines = new String[MAX_HOLOGRAMS][];
    private static final boolean[] holoThrough = new boolean[MAX_HOLOGRAMS];
    private static final boolean[] holoBackground = new boolean[MAX_HOLOGRAMS];
    private static final boolean[] holoShadow = new boolean[MAX_HOLOGRAMS];
    private static int holoCount;

    // Markers (Lunar cap 12); hover is render-thread only, eased toward the mouse test.
    private static final String[] markerId = new String[MAX_MARKERS];
    private static final double[] markerX = new double[MAX_MARKERS];
    private static final double[] markerY = new double[MAX_MARKERS];
    private static final double[] markerZ = new double[MAX_MARKERS];
    private static final int[] markerStyle = new int[MAX_MARKERS];
    private static final int[] markerColor = new int[MAX_MARKERS];
    private static final float[] markerScale = new float[MAX_MARKERS];
    private static final boolean[] markerShowDistance = new boolean[MAX_MARKERS];
    private static final String[] markerOwner = new String[MAX_MARKERS];
    private static final String[] markerTitle = new String[MAX_MARKERS];
    private static final int[] markerIconKind = new int[MAX_MARKERS];
    private static final String[] markerIconValue = new String[MAX_MARKERS];
    private static final int[] markerIconSlot = new int[MAX_MARKERS];
    private static final float[] markerHover = new float[MAX_MARKERS];
    private static int markerCount;
    // GUI scale for the marker scale formula, recomputed only when the display resizes.
    private static int cachedGuiScale = 1;
    private static int cachedGuiScaleWidth = -1;
    private static int cachedGuiScaleHeight = -1;

    // Nametag overrides: uuid -> replacement lines (+ Apollo visibility enum).
    private static final String[] nametagUuid = new String[MAX_NAMETAG_ENTRIES];
    private static final String[][] nametagLines = new String[MAX_NAMETAG_ENTRIES][];
    private static final int[] nametagVisibility = new int[MAX_NAMETAG_ENTRIES];
    private static int nametagCount;

    // HCF/factions roster pushed by setHcfData: lowercase player name -> faction/DTR/lives/state.
    private static final String[] hcfPlayer = new String[MAX_HCF_ENTRIES];
    private static final String[] hcfFaction = new String[MAX_HCF_ENTRIES];
    private static final float[] hcfDtr = new float[MAX_HCF_ENTRIES];
    private static final int[] hcfLives = new int[MAX_HCF_ENTRIES];
    private static final int[] hcfState = new int[MAX_HCF_ENTRIES];
    private static int hcfCount;
    // Own-faction values from setHcfSelf (HUD queries + third-person self nametag fallback).
    private static String hcfSelfFaction;
    private static float hcfSelfDtr = Float.NaN;
    private static int hcfSelfLives = -1;
    private static final StringBuilder hcfScratch = new StringBuilder(MAX_HCF_FACTION_CHARS + 48);

    // Team markers pushed by setTeamMarkers:
    // uuid|name|x|y|z|health|maxHealth|colorArgb|dimension
    private static final String[] teamUuid = new String[MAX_TEAM_MARKERS];
    private static final String[] teamName = new String[MAX_TEAM_MARKERS];
    private static final double[] teamX = new double[MAX_TEAM_MARKERS];
    private static final double[] teamY = new double[MAX_TEAM_MARKERS];
    private static final double[] teamZ = new double[MAX_TEAM_MARKERS];
    private static final float[] teamHealth = new float[MAX_TEAM_MARKERS];
    private static final float[] teamMaxHealth = new float[MAX_TEAM_MARKERS];
    private static final int[] teamColor = new int[MAX_TEAM_MARKERS];
    private static final int[] teamDimension = new int[MAX_TEAM_MARKERS];
    private static int teamCount;
    private static double teamMarkerHeight = TEAM_MARKER_DEFAULT_HEIGHT;
    private static double teamMarkerMaxDistance = TEAM_MARKER_DEFAULT_MAX_DISTANCE;
    private static boolean teamMarkerScaleX8;
    private static final double[] teamLocalPos = new double[3];

    // Glow colours: uuid -> ARGB (Integer.MIN_VALUE = glow on, default colour).
    private static final String[] glowUuid = new String[MAX_GLOW_ENTRIES];
    private static final int[] glowColor = new int[MAX_GLOW_ENTRIES];
    private static int glowCount;

    // Limb masks: player uuid -> body-part / armor bitmask.
    private static final String[] limbUuid = new String[MAX_LIMB_ENTRIES];
    private static final int[] limbMask = new int[MAX_LIMB_ENTRIES];
    private static int limbCount;

    // Entity overrides: uuid + kind -> value (coloured-fire ARGB; unused for sheep/flip).
    private static final String[] overrideUuid = new String[MAX_OVERRIDE_ENTRIES];
    private static final int[] overrideKind = new int[MAX_OVERRIDE_ENTRIES];
    private static final int[] overrideValue = new int[MAX_OVERRIDE_ENTRIES];
    private static int overrideCount;

    // TNT countdowns: entity uuid -> remaining fuse ticks.
    private static final String[] tntUuid = new String[MAX_TNT_ENTRIES];
    private static final int[] tntTicks = new int[MAX_TNT_ENTRIES];
    private static int tntCount;

    // Height limit (world plane + HUD box) and vignette overlay; the agent resolves per world.
    private static int heightLimit = Integer.MIN_VALUE;
    private static String heightLimitName;
    private static float vignetteOpacity;
    private static int vignetteColor = 0xFFFFFFFF;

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
    // Entity pose inputs (head yaw/pitch, slim skin); every handle is optional.
    private static boolean poseHandlesTried;
    private static Field headYawField;
    private static Field prevHeadYawField;
    private static Field renderYawOffsetField;
    private static Field prevRenderYawOffsetField;
    private static Field headPitchField;
    private static Field prevHeadPitchField;
    private static Method skinTypeMethod;
    private static Method defaultSkinTypeMethod;
    // Local-player position handles for team marker distance (pk.s/t/u = current X/Y/Z).
    private static boolean localPosHandlesTried;
    private static Field localPosXField;
    private static Field localPosYField;
    private static Field localPosZField;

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
        drawnThisFrame.clear();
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

    // ---- Locker 3D preview ----------------------------------------------------------------
    // The agent builds the preview with ojbs_render::preview and pushes the quads here; the
    // Locker screen projects them. One row per quad, painter order (farthest first), camera
    // space (camera at the origin looking down -Z, so more negative is farther):
    //   p|order|part|kind|depth|x1|y1|z1|x2|y2|z2|x3|y3|z3|x4|y4|z4|u1|v1|...|u4|v4
    // 25 pipe-separated fields: the header (5), four xyz corners (12) and four uv corners (8).
    // Bounded at MAX_PREVIEW_QUADS rows; OjbsWorld only stores the snapshot, it never parses.
    private static final int MAX_PREVIEW_QUADS = 4096;
    private static final int MAX_PREVIEW_ROW_CHARS = 512;
    private static volatile String[] previewQuads = new String[0];
    private static volatile int previewRevision;

    /** Replaces the Locker preview rows (bounded, rows longer than the wire form dropped). */
    public static boolean setPreviewQuads(String[] rows) {
        if (rows == null) {
            return false;
        }
        int count = Math.min(rows.length, MAX_PREVIEW_QUADS);
        String[] copy = new String[count];
        int n = 0;
        for (int i = 0; i < count; i++) {
            String row = rows[i];
            if (row == null || row.length() == 0 || row.length() > MAX_PREVIEW_ROW_CHARS) {
                continue;
            }
            copy[n++] = row;
        }
        if (n != copy.length) {
            String[] trimmed = new String[n];
            System.arraycopy(copy, 0, trimmed, 0, n);
            copy = trimmed;
        }
        previewQuads = copy;
        previewRevision++;
        return true;
    }

    /** Copy of the current preview rows (never null; empty when none were pushed). */
    public static String[] getPreviewQuads() {
        String[] rows = previewQuads;
        String[] copy = new String[rows.length];
        System.arraycopy(rows, 0, copy, 0, rows.length);
        return copy;
    }

    /** Bumped on every accepted {@link #setPreviewQuads(String[])}. */
    public static int getPreviewRevision() {
        return previewRevision;
    }

    /**
     * Drains the {@code preview|request|...} entries out of the shared edit ring and returns
     * them oldest first. The ring folds '|' inside a value, so the request payload is
     * ';'-separated: {@code preview|request|<id>;<preset>;<yaw>;<pitch>;<zoom>}. Every other
     * pending edit is put back unchanged (the ring keeps one entry per id+key), so the HUD
     * and profile paths still see their entries. Never throws.
     */
    public static String[] drainPreviewEdits() {
        String[] edits;
        try {
            edits = OjbsHelper.getModEdits();
        } catch (Throwable t) {
            return new String[0];
        }
        if (edits == null || edits.length == 0) {
            return new String[0];
        }
        int previews = 0;
        for (int i = 0; i < edits.length; i++) {
            if (edits[i] != null && edits[i].startsWith("preview|")) {
                previews++;
            }
        }
        if (previews == 0) {
            return new String[0];
        }
        String[] out = new String[previews];
        int n = 0;
        OjbsHelper.clearModEdits();
        for (int i = 0; i < edits.length; i++) {
            String edit = edits[i];
            if (edit == null) {
                continue;
            }
            if (edit.startsWith("preview|")) {
                out[n++] = edit;
                continue;
            }
            int first = edit.indexOf('|');
            int second = first < 0 ? -1 : edit.indexOf('|', first + 1);
            if (second < 0) {
                continue;
            }
            OjbsHelper.addModEdit(edit.substring(0, first), edit.substring(first + 1, second),
                    edit.substring(second + 1));
        }
        return out;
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
     * Queue one attachment on player {@code uuid}: {@code cloak}/{@code wings}/{@code head}
     * draw texture {@code slot} on the matching flat quad, {@code model} draws posed model
     * {@code slot}.
     */
    public static void addAttachment(String uuid, String kind, int slot, long cosmeticId) {
        if (uuid == null || kind == null || slot < 0) {
            return;
        }
        String key = uuid.trim().toLowerCase(Locale.ROOT);
        if (key.isEmpty()) {
            return;
        }
        String k = normalizeAttachmentKind(kind);
        List<Object[]> list = byUuid.get(key);
        if (list == null) {
            list = new ArrayList<Object[]>(2);
            byUuid.put(key, list);
        }
        for (int i = 0; i < list.size(); i++) {
            Object[] existing = list.get(i);
            // Same draw path and slot = identical geometry; a second copy only double-blends.
            if (((Integer) existing[2]).intValue() == slot && existing[1].equals(k)) {
                return;
            }
        }
        Object[] a = new Object[] { key, k, Integer.valueOf(slot), Long.valueOf(cosmeticId) };
        list.add(a);
        attachments.add(a);
    }

    /**
     * Wire token -> draw path. Flat quads are {@code cloak} (back), {@code wings} (wide
     * back) and {@code head} (everything worn on the head: hats, masks, glasses,
     * bandannas, halos, neckwear); {@code model} is the posed GeckoLib path. Any future
     * or unknown token falls back to the flat back quad instead of disappearing.
     */
    private static String normalizeAttachmentKind(String kind) {
        if ("model".equals(kind)) {
            return "model";
        }
        if ("wings".equals(kind) || "dragon_wings".equals(kind)) {
            return "wings";
        }
        if ("head".equals(kind) || "hat".equals(kind) || "mask".equals(kind)
                || "bandanna".equals(kind) || "glasses".equals(kind)
                || "halo".equals(kind) || "neckwear".equals(kind)) {
            return "head";
        }
        return "cloak";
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
        if (!hasAttachments && !hasWaypoints && !hasApolloWorldPass()) {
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

    /** Lazy scratch buffers: LWJGL 2 requires 16 elements for glGetInteger regardless of state. */
    private static void ensureBuffers() {
        if (intBuf == null) {
            intBuf = BufferUtils.createIntBuffer(16);
            floatBuf = BufferUtils.createFloatBuffer(16);
        }
    }

    private static void drawWorld(ave mc, float pt, float fov, int dw, int dh,
            double camX, double camY, double camZ, float camYaw, float camPitch) {
        if (intBuf == null) {
            ensureBuffers();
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
            renderApollo(mc, dw, dh, fov, camX, camY, camZ, camYaw, camPitch);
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
            drawnThisFrame.clear();
            return;
        }
        int count = players.size();
        for (int i = 0; i < count; i++) {
            pk e = players.get(i);
            if (e == null || e.ax()) {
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
            double distSq = bodyDistanceSq(px - camX, py - camY, pz - camZ);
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
                drawAttachmentList(list, e, pt, px, py, pz, yaw);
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

    /** Draw one player's queued attachments (flat quads or posed models). */
    private static void drawAttachmentList(List<Object[]> list, pk entity, float partialTicks,
            double px, double py, double pz, float yaw) {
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
            // Stagger co-planar flat layers so a second cosmetic of the same kind on one
            // player cannot z-fight the first (index is stable inside one push).
            drawQuad(kind, entity, partialTicks, px, py, pz, yaw, a * 0.012);
        }
    }

    /**
     * Per-entity hook from the agent's {@code biu.a(Lpk;DDDFFZ)Z} (RenderManager dispatcher)
     * breakpoint. Runs on the render thread inside the world pass with the camera matrix
     * already applied, so the interpolated camera-relative {@code (x, y, z)} are drawable
     * as-is. Draws the player's attached cosmetics from the same {@link #byUuid} scene data
     * as the per-frame list pass (which then skips them), the Apollo per-entity overlays
     * (glow outline, coloured fire, rainbow sheep box, TNT countdown) and, with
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
            if (!isFinite(x) || !isFinite(y) || !isFinite(z) || e.ax()) {
                return;
            }
            // Remember the entity for the model hook helpers (applyLimbMasks(model) and the
            // stencil outline) even when this entity carries no Apollo data of its own.
            modelEntity = e;
            String uuid = uuidOf(e);
            List<Object[]> list = (uuid != null && e instanceof wn) ? byUuid.get(uuid) : null;
            // The dispatcher also serves the inventory player preview (0,0,0 under a GUI
            // matrix) and can be entered with the camera inside a body; reject those before
            // any world-space draw. The view-distance cap applies to attachments only.
            double bodyDistSq = bodyDistanceSq(x, y, z);
            if (!(bodyDistSq >= MIN_ATTACH_DISTANCE_SQ)) {
                return;
            }
            if (e instanceof tv) {
                if (isRainbowSheep(uuid)) {
                    applyRainbowSheep((tv) e, uuid);
                } else {
                    restoreRainbowSheep((tv) e, uuid);
                }
            }
            boolean inRange = bodyDistSq <= MAX_ATTACH_DISTANCE_SQ;
            boolean hasAttachment = list != null && !list.isEmpty() && texCount > 0
                    && inRange && !drawnThisFrame.contains(uuid);
            boolean hasApollo = uuid != null && hasApolloEntityData(uuid, e);
            if (!hasAttachment && !entityDebug && !hasApollo) {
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
                    // The entity pass runs with entity lighting and fog on; the textures are
                    // unlit quads (the per-frame pass disables the same state).
                    GL11.glDisable(GL11.GL_LIGHTING);
                    GL11.glDisable(GL11.GL_FOG);
                    GL11.glDisable(GL11.GL_ALPHA_TEST);
                    GL11.glDisable(GL11.GL_CULL_FACE);
                    GL11.glEnable(GL11.GL_TEXTURE_2D);
                    GL11.glEnable(GL11.GL_BLEND);
                    GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
                    GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
                    drawAttachmentList(list, e, pt, x, y, z, yaw);
                    rememberDrawn(uuid);
                }
                if (hasApollo) {
                    drawApolloEntityOverlay(uuid, e, x, y, z);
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
        drawnThisFrame.add(uuid);
    }

    /**
     * Squared distance from the camera eye (the origin in camera-relative coordinates) to the
     * player's vertical body segment. Zero when the camera is inside the body, which is the
     * first-person self, an entity standing in the camera, and the inventory player preview
     * (which enters the same dispatcher at (0,0,0) under a GUI matrix).
     */
    private static double bodyDistanceSq(double x, double y, double z) {
        double nearestY = Math.max(y, Math.min(0.0, y + PLAYER_BODY_HEIGHT));
        return x * x + nearestY * nearestY + z * z;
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

    /** Boolean system property, or {@code fallback} when absent/unreadable. Never throws. */
    private static boolean readBooleanProperty(String key, boolean fallback) {
        try {
            String value = System.getProperty(key);
            return value == null ? fallback : Boolean.parseBoolean(value.trim());
        } catch (Throwable t) {
            return fallback;
        }
    }

    /** Float system property clamped to {@code min..max}; fallback when invalid. Never throws. */
    private static float readFloatProperty(String key, float fallback, float min, float max) {
        try {
            String value = System.getProperty(key);
            if (value == null) {
                return fallback;
            }
            float parsed = Float.parseFloat(value.trim());
            if (Float.isNaN(parsed) || Float.isInfinite(parsed)) {
                return fallback;
            }
            return parsed < min ? min : (parsed > max ? max : parsed);
        } catch (Throwable t) {
            return fallback;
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
            // RendererLivingEntity.rotateCorpse: rotate(180 - bodyYaw). The model space has
            // the face at -Z, so this turns it to face the player's yaw; -yaw alone leaves
            // every model 180 degrees around, on the wrong side of the player.
            GL11.glRotatef(180.0f - yawDeg, 0.0f, 1.0f, 0.0f);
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

    /**
     * One flat attachment quad. Headwear goes through the live head transform
     * ({@link #drawHeadQuad}); the back and wing quads stay body-yaw billboards. When the
     * head transform cannot be built the head falls back to the upright quad, so a bad
     * pose read never removes the cosmetic.
     */
    private static void drawQuad(String kind, pk entity, float partialTicks, double px,
            double py, double pz, float yawDeg, double layerOffset) {
        if ("head".equals(kind)
                && drawHeadQuad(entity, partialTicks, px, py, pz, yawDeg, layerOffset)) {
            return;
        }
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
        } else if ("head".equals(kind)) {
            // Fallback only (the head transform above normally draws): upright quad at the
            // vanilla head pivot, on the head axis.
            w = 0.5;
            h = 0.5;
            topY = 1.85;
            backTop = 0.0;
            backBottom = 0.0;
        } else {
            w = 0.65;
            h = 1.0;
            topY = 1.42;
            backTop = 0.14;
            backBottom = 0.16;
        }
        backTop += layerOffset;
        backBottom += layerOffset;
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

    // ---- Head-anchored flat cosmetics -------------------------------------------------------
    //
    // ModelRenderer renders one part as T(pivot * 0.0625) * Rz * Ry * Rx and
    // RendererLivingEntity renders the model under
    // R_y(180 - bodyYaw) * S(-1, -1, 1) * T(0, -1.5078125, 0). Both are read from the
    // 1.8.9 bytecode: bct#a(F)V for the part transform (c/d/e pivot, f/g/h angles) and
    // bjl#a(T,DDDFF)V for the model placement. The flat head quad is authored in the same
    // head space and mapped through that exact chain.

    /** One model unit in blocks: the scale every ModelRenderer part is rendered with. */
    private static final float MODEL_UNIT = 0.0625f;
    /** Model-space origin above the feet: RendererLivingEntity's post-flip translate. */
    private static final float MODEL_ORIGIN_Y = 1.5078125f;
    /** Bound on a reflected head pivot, model units (the vanilla head pivot is 0). */
    private static final float MAX_HEAD_PIVOT = 64.0f;
    /** Quad plane in head units: head box front (-4), clear of the 0.5-unit hat layer. */
    private static final float HEAD_QUAD_Z = -4.75f;
    /** Quad extents in head units: exactly the 8x8 front face of the head box. */
    private static final float HEAD_QUAD_HALF_WIDTH = 4.0f;
    private static final float HEAD_QUAD_TOP = -8.0f;
    private static final float HEAD_QUAD_BOTTOM = 0.0f;

    // Rest-pose head parts, built once and never mutated: bbj is the 64x32 ModelBiped,
    // bbr the 64x64 ModelPlayer (classic or slim arms).
    private static boolean headProbeFailed;
    private static bbj headProbeLegacy;
    private static bbr headProbeModern;
    private static bbr headProbeSlim;

    /**
     * Rest-pose head part ({@code bbj.e}) for the model the entity renders with:
     * ModelBiped (64x32) for non-players, ModelPlayer (64x64) for players, slim when the
     * skin is Alex. Cached; null when the model classes cannot be built (the caller then
     * falls back to the vanilla zero pivot).
     */
    private static bct headPart(pk entity) {
        if (headProbeFailed) {
            return null;
        }
        try {
            if (!(entity instanceof pr)) {
                if (headProbeLegacy == null) {
                    headProbeLegacy = new bbj(0.0f);
                }
                return headProbeLegacy.e;
            }
            if (isSlimModel(entity)) {
                if (headProbeSlim == null) {
                    headProbeSlim = new bbr(0.0f, true);
                }
                return headProbeSlim.e;
            }
            if (headProbeModern == null) {
                headProbeModern = new bbr(0.0f, false);
            }
            return headProbeModern.e;
        } catch (Throwable t) {
            headProbeFailed = true;
            return null;
        }
    }

    /** Bounded finite pivot coordinate; unreadable values fall back to the vanilla 0. */
    private static float headPivot(bct head, int axis) {
        if (head == null) {
            return 0.0f;
        }
        float value = axis == 0 ? head.c : (axis == 1 ? head.d : head.e);
        return isFinite(value) && value >= -MAX_HEAD_PIVOT && value <= MAX_HEAD_PIVOT
                ? value : 0.0f;
    }

    /** Four world-space head-quad corners, filled and validated before any vertex. */
    private static final float[] headQuadScratch = new float[12];

    /**
     * Draws one head-anchored flat quad through the head transform and returns true.
     * Returns false without emitting anything when an input is unreadable, so the caller
     * keeps the upright fallback.
     *
     * <p>Head-space point {@code v} (model units) goes through
     * {@code T(pivot/16) * Ry(headYaw) * Rx(headPitch)}; the resulting block-space point
     * {@code p} sits in the entity frame {@code R_y(180 - bodyYaw) * S(-1,-1,1)} at the
     * model origin: {@code world = pos + (-p.x, -p.y, p.z)} in that rotated frame, plus
     * {@link #MODEL_ORIGIN_Y}. {@code bct.i} (mirror) reverses the quad's U.
     */
    private static boolean drawHeadQuad(pk entity, float partialTicks, double px, double py,
            double pz, float bodyYawDeg, double layerOffset) {
        if (entity == null || !isFinite(px) || !isFinite(py) || !isFinite(pz)
                || !isFinite(bodyYawDeg)) {
            return false;
        }
        bct head = headPart(entity);
        float pivotX = headPivot(head, 0);
        float pivotY = headPivot(head, 1);
        float pivotZ = headPivot(head, 2);
        boolean mirrored = head != null && head.i;
        float headYaw = getHeadYaw(entity, partialTicks);
        float headPitch = getHeadPitch(entity, partialTicks);
        if (!isFinite(headYaw) || !isFinite(headPitch)) {
            return false;
        }
        double yaw = Math.toRadians(headYaw);
        double pitch = Math.toRadians(headPitch);
        float cosYaw = (float) Math.cos(yaw);
        float sinYaw = (float) Math.sin(yaw);
        float cosPitch = (float) Math.cos(pitch);
        float sinPitch = (float) Math.sin(pitch);
        double body = Math.toRadians(bodyYawDeg);
        float rightX = (float) -Math.cos(body);
        float rightZ = (float) -Math.sin(body);
        float backX = (float) Math.sin(body);
        float backZ = (float) -Math.cos(body);
        float localZ = HEAD_QUAD_Z * MODEL_UNIT - (float) layerOffset;
        for (int i = 0; i < 4; i++) {
            float localX = i == 1 || i == 2 ? HEAD_QUAD_HALF_WIDTH : -HEAD_QUAD_HALF_WIDTH;
            float localY = i < 2 ? HEAD_QUAD_TOP : HEAD_QUAD_BOTTOM;
            // ModelRenderer post-multiplies Rz * Ry * Rx, so X rotates first.
            float y1 = localY * cosPitch - localZ * sinPitch;
            float z1 = localY * sinPitch + localZ * cosPitch;
            float x2 = localX * cosYaw + z1 * sinYaw;
            float y2 = y1;
            float z2 = -localX * sinYaw + z1 * cosYaw;
            float mx = (pivotX + x2) * MODEL_UNIT;
            float my = (pivotY + y2) * MODEL_UNIT;
            float mz = (pivotZ + z2) * MODEL_UNIT;
            double wx = px - (double) mx * rightX + (double) mz * backX;
            double wy = py + MODEL_ORIGIN_Y - my;
            double wz = pz - (double) mx * rightZ + (double) mz * backZ;
            if (!isFinite(wx) || !isFinite(wy) || !isFinite(wz)) {
                return false;
            }
            headQuadScratch[i * 3] = (float) wx;
            headQuadScratch[i * 3 + 1] = (float) wy;
            headQuadScratch[i * 3 + 2] = (float) wz;
        }
        GL11.glBegin(GL11.GL_QUADS);
        for (int i = 0; i < 4; i++) {
            float u = i == 0 || i == 3 ? 0.0f : 1.0f;
            float v = i < 2 ? 0.0f : 1.0f;
            GL11.glTexCoord2f(mirrored ? 1.0f - u : u, v);
            GL11.glVertex3f(headQuadScratch[i * 3], headQuadScratch[i * 3 + 1],
                    headQuadScratch[i * 3 + 2]);
        }
        GL11.glEnd();
        return true;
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
        if (!beginPass(mc, dw, dh, fov, eyeX, eyeY, eyeZ, yawDeg, pitchDeg)) {
            return;
        }

        ensureBuffers();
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

    // ------------------------------------------------------------------------------------------
    // Apollo in-world passes (research/50-apollo-render-passes-re.md).
    //
    // Pass ownership:
    //   render()/drawWorld()   holograms, markers, height-limit plane, vignette,
    //                          height-limit HUD box
    //   onEntityRender()       glow outline, coloured fire, rainbow sheep, TNT countdown
    //   model pass (agent)     limb masks through isBodyPartHidden / isArmorPieceHidden
    //   nametag hook (agent)   nametag lines through getNametagLines / getNametagVisibility
    //
    // Every setter replaces a whole bounded set; every getter is null-safe; every draw path
    // restores the GL state it touches. Nothing here throws.
    //
    // Pass notes:
    //   - glow: a stencil silhouette (model written to stencil, scaled model drawn with
    //     GL_NOTEQUAL) when the full model-render pair (applyModelRender/restoreModelRender)
    //     is armed and the framebuffer has stencil bits; a stencil-less scaled prepass
    //     silhouette when it has none; the expanded box when that pair is not armed at all.
    //     The limb pair does not carry the pose floats, so it never starts the stencil; if
    //     both pairs are armed the limb callbacks yield to the model-render entry
    //   - coloured fire: a tinted additive billboard at the entity, not a tint of the vanilla
    //     fire quads (the fire overlay's own renderer is not reachable from this hook)
    //   - rainbow sheep: the fleece colour is rotated through EntitySheep#setFleeceColor and
    //     restored when the override clears; flip is applied as a 180-degree pitch in the
    //     model hook
    //   - limb masks: the ModelRenderer showModel flags are saved, cleared around the model
    //     render and restored by applyLimbMasks / restoreLimbMasks
    //   - nametags: renderNametagOverride cancels the vanilla line and draws the replacement
    //     lines itself; it needs the nametag hook (see the helper section)
    // ------------------------------------------------------------------------------------------

    /**
     * Fills the shared pass parameters used by the waypoint and Apollo world passes.
     * Returns false when the viewport or FOV cannot produce a usable projection.
     */
    private static boolean beginPass(ave mc, int dw, int dh, float fov, double eyeX,
            double eyeY, double eyeZ, float yawDeg, float pitchDeg) {
        if (dw <= 0 || dh <= 0) {
            return false;
        }
        float safeFov = (fov > 1.0f && fov < 179.0f) ? fov : 70.0f;
        double tanHalf = Math.tan(Math.toRadians(safeFov) * 0.5);
        if (!(tanHalf > 1.0e-4)) {
            return false;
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
        return true;
    }

    /** True when the per-frame world pass has Apollo work to draw. */
    private static boolean hasApolloWorldPass() {
        return holoCount > 0 || markerCount > 0 || heightLimit != Integer.MIN_VALUE
                || vignetteOpacity > 0.0f || teamCount > 0;
    }

    // ---- Apollo parsing helpers ------------------------------------------------------------

    /** Trims one pushed text field, strips CR, and caps it; null when nothing is left. */
    private static String cleanApolloText(String value, int max) {
        if (value == null) {
            return null;
        }
        String clean = value.replace('\r', ' ').trim();
        if (clean.isEmpty()) {
            return null;
        }
        return clean.length() > max ? clean.substring(0, max) : clean;
    }

    /** Field at {@code index} of a split row, or "" when the row is short. */
    private static String field(String[] fields, int index) {
        return fields != null && index >= 0 && index < fields.length ? fields[index] : "";
    }

    private static int parseInt(String value, int fallback) {
        try {
            return Integer.parseInt(value.trim());
        } catch (NumberFormatException nfe) {
            return fallback;
        }
    }

    private static float parseFloat(String value, float fallback) {
        try {
            float f = Float.parseFloat(value.trim());
            return isFinite(f) ? f : fallback;
        } catch (NumberFormatException nfe) {
            return fallback;
        }
    }

    private static double parseCoord(String value) {
        try {
            double d = Double.parseDouble(value.trim());
            return isFinite(d) ? d : Double.NaN;
        } catch (NumberFormatException nfe) {
            return Double.NaN;
        }
    }

    private static boolean parseFlag(String value) {
        if (value == null) {
            return false;
        }
        String v = value.trim();
        return "true".equalsIgnoreCase(v) || "1".equals(v);
    }

    private static boolean isWorldCoord(double value) {
        return isFinite(value) && value >= -MAX_WORLD_COORD && value <= MAX_WORLD_COORD;
    }

    /** Normalises a pushed UUID / id key; null when blank. */
    private static String keyOf(String value) {
        String clean = cleanApolloText(value, MAX_APOLLO_KEY_CHARS);
        return clean == null ? null : clean.toLowerCase(Locale.ROOT);
    }

    private static int indexOfKey(String[] keys, int count, String key) {
        if (key == null) {
            return -1;
        }
        for (int i = 0; i < count; i++) {
            if (key.equals(keys[i])) {
                return i;
            }
        }
        return -1;
    }

    /** Lines after the first '\n' of one entry, cleaned and capped; null when none survive. */
    private static String[] splitLines(String entry, int firstNewline, int maxLines,
            int maxChars) {
        if (entry == null || maxLines <= 0) {
            return null;
        }
        String[] kept = new String[maxLines];
        int count = 0;
        int start = firstNewline < 0 ? entry.length() : firstNewline + 1;
        while (start <= entry.length() && count < maxLines) {
            int next = entry.indexOf('\n', start);
            String line = entry.substring(start, next < 0 ? entry.length() : next);
            String clean = cleanApolloText(line, maxChars);
            if (clean != null) {
                kept[count++] = clean;
            }
            if (next < 0) {
                break;
            }
            start = next + 1;
        }
        if (count == 0) {
            return null;
        }
        String[] out = new String[count];
        System.arraycopy(kept, 0, out, 0, count);
        return out;
    }

    // ---- Apollo setters (the agent-side contract) ------------------------------------------

    /**
     * Replaces the hologram billboard set. Wire shape, one array element per hologram:
     * <pre>
     *   id|x|y|z|flags\nline0\nline1...
     * </pre>
     * flags bit0 = show through walls, bit1 = background, bit2 = shadow. Lines are drawn at
     * {@code y + 1 + i*0.25} with line 0 on top (the artifact draws the first line highest),
     * scale 0.0266667, centred, optional black 0.25-alpha background.
     * A null array clears. Capped at {@link #MAX_HOLOGRAMS} entries,
     * {@link #MAX_HOLOGRAM_LINES} lines each, {@link #MAX_HOLOGRAM_CHARS} chars per line.
     * Malformed entries (blank id, non-finite or out-of-world coordinates) are dropped.
     * Never throws.
     */
    public static void setHolograms(String[] entries) {
        holoCount = 0;
        for (int i = 0; i < MAX_HOLOGRAMS; i++) {
            holoId[i] = null;
            holoLines[i] = null;
        }
        if (entries == null) {
            return;
        }
        for (int n = 0; n < entries.length && holoCount < MAX_HOLOGRAMS; n++) {
            String entry = entries[n];
            if (entry == null) {
                continue;
            }
            int nl = entry.indexOf('\n');
            String head = nl < 0 ? entry : entry.substring(0, nl);
            String[] f = head.split("\\|", -1);
            if (f.length < 5) {
                continue;
            }
            String id = keyOf(f[0]);
            double x = parseCoord(f[1]);
            double y = parseCoord(f[2]);
            double z = parseCoord(f[3]);
            if (id == null || !isWorldCoord(x) || !isWorldCoord(y) || !isWorldCoord(z)) {
                continue;
            }
            String[] lines = splitLines(entry, nl, MAX_HOLOGRAM_LINES, MAX_HOLOGRAM_CHARS);
            if (lines == null) {
                continue;
            }
            int flags = parseInt(f[4], 0);
            int slot = indexOfKey(holoId, holoCount, id);
            if (slot < 0) {
                slot = holoCount++;
            }
            holoId[slot] = id;
            holoX[slot] = x;
            holoY[slot] = y;
            holoZ[slot] = z;
            holoLines[slot] = lines;
            holoThrough[slot] = (flags & 1) != 0;
            holoBackground[slot] = (flags & 2) != 0;
            holoShadow[slot] = (flags & 4) != 0;
        }
    }

    /**
     * Replaces the marker billboard set. Wire shape, one element per marker:
     * <pre>
     *   id|x|y|z|style|color|scale|showDistance|owner|title[|iconKind|iconValue|iconSlot]
     * </pre>
     * style 0 NORMAL, 1 DANGER, 2 INFO, 3 INTEREST; color is decimal ARGB (0 = style
     * default); scale is clamped to [0.1, 8] (unparsable or <= 0 uses 1); showDistance is
     * true/1; owner and title are free text. A null array clears. Capped at
     * {@link #MAX_MARKERS} (Lunar's own list cap) and {@link #MAX_MARKER_CHARS} per text
     * field. World scale follows Lunar: {@code (scale+0.05)*(1+hover*0.25) - distance/325},
     * then {@code /guiScale*2}; text alpha is {@code 186 + 69*hover}. Never throws.
     *
     * <p>The three icon fields are optional and backward compatible: entries with ten
     * fields behave exactly as before. {@code iconKind} is {@code item}, {@code block},
     * {@code head} (or {@code player}), {@code entity}, or the numeric
     * {@link #MARKER_ICON_ITEM}..{@link #MARKER_ICON_ENTITY} values; {@code iconValue} is
     * the item/block id, the player UUID or the entity id (free text, capped at
     * {@link #MAX_MARKER_ICON_CHARS}); {@code iconSlot} is a texture slot previously pushed
     * through {@link #setTexture(int, int, int, int, int, byte[])} holding the pre-rendered
     * icon. When the slot resolves the icon is drawn as an 8x8 textured quad; otherwise the
     * kind's fallback letter (I/B/H/E) is drawn in the marker colour.
     */
    public static void setMarkers(String[] entries) {
        markerCount = 0;
        for (int i = 0; i < MAX_MARKERS; i++) {
            markerId[i] = null;
            markerTitle[i] = null;
            markerOwner[i] = null;
            markerIconKind[i] = MARKER_ICON_NONE;
            markerIconValue[i] = null;
            markerIconSlot[i] = -1;
            markerHover[i] = 0.0f;
        }
        if (entries == null) {
            return;
        }
        for (int n = 0; n < entries.length && markerCount < MAX_MARKERS; n++) {
            String entry = entries[n];
            if (entry == null) {
                continue;
            }
            String[] f = entry.split("\\|", -1);
            if (f.length < 6) {
                continue;
            }
            String id = keyOf(f[0]);
            double x = parseCoord(f[1]);
            double y = parseCoord(f[2]);
            double z = parseCoord(f[3]);
            if (id == null || !isWorldCoord(x) || !isWorldCoord(y) || !isWorldCoord(z)) {
                continue;
            }
            int style = parseInt(f[4], MARKER_STYLE_NORMAL);
            if (style < MARKER_STYLE_NORMAL || style > MARKER_STYLE_INTEREST) {
                style = MARKER_STYLE_NORMAL;
            }
            float scale = parseFloat(field(f, 6), 1.0f);
            if (!isFinite(scale) || scale <= 0.0f) {
                scale = 1.0f;
            }
            if (scale < 0.1f) {
                scale = 0.1f;
            } else if (scale > 8.0f) {
                scale = 8.0f;
            }
            int slot = indexOfKey(markerId, markerCount, id);
            if (slot < 0) {
                slot = markerCount++;
            }
            markerId[slot] = id;
            markerX[slot] = x;
            markerY[slot] = y;
            markerZ[slot] = z;
            markerStyle[slot] = style;
            markerColor[slot] = parseInt(f[5], 0);
            markerScale[slot] = scale;
            markerShowDistance[slot] = parseFlag(field(f, 7));
            markerOwner[slot] = cleanApolloText(field(f, 8), MAX_MARKER_CHARS);
            markerTitle[slot] = cleanApolloText(field(f, 9), MAX_MARKER_CHARS);
            markerIconKind[slot] = parseMarkerIconKind(field(f, 10));
            markerIconValue[slot] = markerIconKind[slot] == MARKER_ICON_NONE ? null
                    : cleanApolloText(field(f, 11), MAX_MARKER_ICON_CHARS);
            markerIconSlot[slot] = markerIconKind[slot] == MARKER_ICON_NONE ? -1
                    : parseInt(field(f, 12), -1);
            markerHover[slot] = 0.0f;
        }
    }

    /** Wire token -> {@link #MARKER_ICON_NONE}..{@link #MARKER_ICON_ENTITY} (unknown = none). */
    private static int parseMarkerIconKind(String value) {
        String v = value == null ? "" : value.trim().toLowerCase(Locale.ROOT);
        if (v.isEmpty() || "0".equals(v) || "none".equals(v)) {
            return MARKER_ICON_NONE;
        }
        if ("item".equals(v) || "1".equals(v)) {
            return MARKER_ICON_ITEM;
        }
        if ("block".equals(v) || "2".equals(v)) {
            return MARKER_ICON_BLOCK;
        }
        if ("head".equals(v) || "player".equals(v) || "3".equals(v)) {
            return MARKER_ICON_HEAD;
        }
        if ("entity".equals(v) || "4".equals(v)) {
            return MARKER_ICON_ENTITY;
        }
        return MARKER_ICON_NONE;
    }

    /**
     * Replaces the nametag override map. Wire shape:
     * <pre>
     *   uuid|visibility\nline0\nline1...
     * </pre>
     * visibility is the Apollo enum value ({@link #NAMETAG_VISIBILITY_UNSPECIFIED},
     * {@link #NAMETAG_VISIBILITY_NONE}, {@link #NAMETAG_VISIBILITY_SHOWN},
     * {@link #NAMETAG_VISIBILITY_HIDDEN}); the lines are the replacement nametag lines
     * (adventure JSON is resolved upstream). A null array clears. Capped at
     * {@link #MAX_NAMETAG_ENTRIES} players and {@link #MAX_NAMETAG_LINES} lines each. The
     * 1.8.9 nametag hook consumes {@link #getNametagLines(String)} and
     * {@link #getNametagVisibility(String)}. Never throws.
     */
    public static void setNametags(String[] entries) {
        nametagCount = 0;
        for (int i = 0; i < MAX_NAMETAG_ENTRIES; i++) {
            nametagUuid[i] = null;
            nametagLines[i] = null;
            nametagVisibility[i] = NAMETAG_VISIBILITY_UNSPECIFIED;
        }
        if (entries == null) {
            return;
        }
        for (int n = 0; n < entries.length && nametagCount < MAX_NAMETAG_ENTRIES; n++) {
            String entry = entries[n];
            if (entry == null) {
                continue;
            }
            int nl = entry.indexOf('\n');
            String head = nl < 0 ? entry : entry.substring(0, nl);
            String[] f = head.split("\\|", -1);
            String uuid = keyOf(field(f, 0));
            if (uuid == null) {
                continue;
            }
            String[] lines = splitLines(entry, nl, MAX_NAMETAG_LINES, MAX_HOLOGRAM_CHARS);
            int slot = indexOfKey(nametagUuid, nametagCount, uuid);
            if (slot < 0) {
                slot = nametagCount++;
            }
            nametagUuid[slot] = uuid;
            nametagLines[slot] = lines;
            nametagVisibility[slot] = parseInt(field(f, 1), NAMETAG_VISIBILITY_UNSPECIFIED);
        }
    }

    /**
     * Replaces the HCF/factions roster used to append the faction + DTR line to nametags.
     * Wire shape, one player per element (matches ojbs-core hcf::HcfRosterEntry::wire_row):
     * <pre>
     *   player|faction|dtr|lives|state
     * </pre>
     * dtr is the one-decimal value or empty for MAX/FREEZE/unknown; lives is decimal or
     * empty; state is safe|caution|raidable|frozen|max|unknown (green/yellow/red aliases
     * accepted, and a numeric dtr derives the state when the field is empty). A null array
     * clears. Capped at {@link #MAX_HCF_ENTRIES} (64); duplicate players replace in place;
     * fields are stripped of colour codes/controls and truncated; malformed rows are
     * skipped. Never throws.
     */
    public static void setHcfData(String[] rows) {
        hcfCount = 0;
        for (int i = 0; i < MAX_HCF_ENTRIES; i++) {
            hcfPlayer[i] = null;
            hcfFaction[i] = null;
            hcfDtr[i] = Float.NaN;
            hcfLives[i] = -1;
            hcfState[i] = HCF_STATE_UNKNOWN;
        }
        if (rows == null) {
            return;
        }
        for (int n = 0; n < rows.length && hcfCount < MAX_HCF_ENTRIES; n++) {
            String row = rows[n];
            if (row == null) {
                continue;
            }
            String[] f = row.split("\\|", -1);
            String player = cleanHcfText(field(f, 0), MAX_HCF_PLAYER_CHARS);
            if (player == null) {
                continue;
            }
            String key = player.toLowerCase(Locale.ROOT);
            String faction = cleanHcfText(field(f, 1), MAX_HCF_FACTION_CHARS);
            float dtr = parseFloat(field(f, 2), Float.NaN);
            if (!isFinite(dtr)) {
                dtr = Float.NaN;
            }
            int lives = parseInt(cleanHcfText(field(f, 3), 16), -1);
            if (lives < 0 || lives > 9999) {
                lives = -1;
            }
            int state = parseHcfState(field(f, 4), dtr, field(f, 2));
            if (faction == null && Float.isNaN(dtr)
                    && state != HCF_STATE_FROZEN && state != HCF_STATE_MAX) {
                continue;
            }
            int slot = indexOfKey(hcfPlayer, hcfCount, key);
            if (slot < 0) {
                if (hcfCount >= MAX_HCF_ENTRIES) {
                    continue;
                }
                slot = hcfCount++;
            }
            hcfPlayer[slot] = key;
            hcfFaction[slot] = faction;
            hcfDtr[slot] = dtr;
            hcfLives[slot] = lives;
            hcfState[slot] = state;
        }
    }

    /**
     * Own-faction sidebar/HUD data: faction name, DTR (NaN when unknown/MAX/FREEZE) and
     * lives (-1 when unknown). Null-safe; values bounded. Used by the HUD and as the
     * third-person nametag fallback for the local player. Never throws.
     */
    public static void setHcfSelf(String ownFaction, float dtr, int lives) {
        hcfSelfFaction = cleanHcfText(ownFaction, MAX_HCF_FACTION_CHARS);
        hcfSelfDtr = isFinite(dtr) ? dtr : Float.NaN;
        hcfSelfLives = lives < 0 ? -1 : Math.min(lives, 9999);
    }

    /** Trims, strips section-sign colour codes and controls, collapses spaces, caps. */
    private static String cleanHcfText(String value, int max) {
        if (value == null) {
            return null;
        }
        StringBuilder raw = new StringBuilder(value.length());
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            if (c == '\u00a7') {
                i++;
                continue;
            }
            raw.append(Character.isISOControl(c) ? ' ' : c);
        }
        StringBuilder out = new StringBuilder(Math.min(raw.length(), max));
        boolean pendingSpace = false;
        for (int i = 0; i < raw.length(); i++) {
            char c = raw.charAt(i);
            if (c == ' ' || c == '\t') {
                pendingSpace = out.length() > 0;
                continue;
            }
            if (pendingSpace) {
                if (out.length() >= max) {
                    break;
                }
                out.append(' ');
                pendingSpace = false;
            }
            if (out.length() >= max) {
                break;
            }
            out.append(c);
        }
        return out.length() == 0 ? null : out.toString();
    }

    private static int hcfStateOfDtr(float dtr) {
        if (!isFinite(dtr)) {
            return HCF_STATE_UNKNOWN;
        }
        if (dtr <= 0.0f) {
            return HCF_STATE_RAIDABLE;
        }
        if (dtr <= 1.0f) {
            return HCF_STATE_CAUTION;
        }
        return HCF_STATE_SAFE;
    }

    private static int parseHcfState(String wire, float dtr, String dtrText) {
        String v = wire == null ? "" : wire.trim().toLowerCase(Locale.ROOT);
        if ("safe".equals(v) || "green".equals(v)) {
            return HCF_STATE_SAFE;
        }
        if ("caution".equals(v) || "yellow".equals(v)) {
            return HCF_STATE_CAUTION;
        }
        if ("raidable".equals(v) || "red".equals(v)) {
            return HCF_STATE_RAIDABLE;
        }
        if ("frozen".equals(v) || "freeze".equals(v)) {
            return HCF_STATE_FROZEN;
        }
        if ("max".equals(v) || "maximum".equals(v)) {
            return HCF_STATE_MAX;
        }
        if ("unknown".equals(v)) {
            return HCF_STATE_UNKNOWN;
        }
        if (isFinite(dtr)) {
            return hcfStateOfDtr(dtr);
        }
        String token = cleanHcfText(dtrText, 16);
        if (token != null) {
            String upper = token.toUpperCase(Locale.ROOT);
            if ("MAX".equals(upper) || "MAXED".equals(upper) || "MAXDTR".equals(upper)) {
                return HCF_STATE_MAX;
            }
            if ("FREEZE".equals(upper) || "FROZEN".equals(upper)) {
                return HCF_STATE_FROZEN;
            }
        }
        return HCF_STATE_UNKNOWN;
    }

    /**
     * Builds the compact HCF nametag line ({@code §bFaction §7| §a1.5}, DTR coloured by
     * state, MAX/FREEZE for special states). Returns null when there is no faction and no
     * renderable DTR. Uses the shared scratch builder; callers copy via toString().
     */
    private static String buildHcfNametagLine(String faction, float dtr, int state) {
        boolean hasFaction = faction != null && !faction.isEmpty();
        boolean special = state == HCF_STATE_MAX || state == HCF_STATE_FROZEN;
        boolean hasDtr = special || isFinite(dtr);
        if (!hasFaction && !hasDtr) {
            return null;
        }
        StringBuilder sb = hcfScratch;
        sb.setLength(0);
        if (hasFaction) {
            sb.append(HCF_FACTION_COLOR).append(faction);
        }
        if (hasDtr) {
            if (hasFaction) {
                sb.append(' ').append(HCF_SEPARATOR_COLOR).append('|').append(' ');
            }
            if (state == HCF_STATE_MAX) {
                sb.append(HCF_COLOR_SAFE).append("MAX");
            } else if (state == HCF_STATE_FROZEN) {
                sb.append(HCF_COLOR_FROZEN).append("FREEZE");
            } else {
                String color;
                if (state == HCF_STATE_RAIDABLE) {
                    color = HCF_COLOR_RAIDABLE;
                } else if (state == HCF_STATE_CAUTION) {
                    color = HCF_COLOR_CAUTION;
                } else if (state == HCF_STATE_SAFE) {
                    color = HCF_COLOR_SAFE;
                } else {
                    color = HCF_COLOR_UNKNOWN;
                }
                sb.append(color);
                appendHcfDtr(sb, dtr);
            }
        }
        return sb.toString();
    }

    /** Appends one-decimal DTR text without allocations (0.0 for negative zero/NaN). */
    private static void appendHcfDtr(StringBuilder sb, float dtr) {
        if (!isFinite(dtr)) {
            sb.append("0.0");
            return;
        }
        double value = dtr == 0.0f ? 0.0f : dtr;
        double scaledDouble = Math.round(value * 10.0);
        if (scaledDouble > 1.0e9 || scaledDouble < -1.0e9) {
            scaledDouble = 0.0;
        }
        long scaled = (long) scaledDouble;
        if (scaled < 0) {
            sb.append('-');
            scaled = -scaled;
        }
        sb.append(scaled / 10).append('.').append(scaled % 10);
    }

    /** Faction/DTR line for the local player when not in the roster, or null. */
    private static String hcfLineForEntity(pk entity, ave mc, String nameKey) {
        if (nameKey != null) {
            int slot = indexOfKey(hcfPlayer, hcfCount, nameKey);
            if (slot >= 0) {
                return buildHcfNametagLine(hcfFaction[slot], hcfDtr[slot], hcfState[slot]);
            }
        }
        if (mc != null && mc.h != null && mc.h == entity && hcfSelfFaction != null) {
            return buildHcfNametagLine(hcfSelfFaction, hcfSelfDtr, hcfStateOfDtr(hcfSelfDtr));
        }
        return null;
    }

    private static int nametagDrawLineCount(String[] lines, String fallbackName, String hcfLine) {
        int count = lines == null ? (fallbackName != null ? 1 : 0) : lines.length;
        if (hcfLine != null) {
            count++;
        }
        return count;
    }

    private static String nametagDrawLineAt(int index, String[] lines, String fallbackName,
            String hcfLine) {
        if (lines != null) {
            if (index < lines.length) {
                return lines[index];
            }
            return index == lines.length ? hcfLine : null;
        }
        int base = fallbackName != null ? 1 : 0;
        if (index < base) {
            return fallbackName;
        }
        return index == base ? hcfLine : null;
    }

    /**
     * Replaces the glow colour map. Wire shape: {@code uuid|color} per element; color is
     * decimal ARGB and {@link Integer#MIN_VALUE} means "glow on, default colour" (the
     * artifact's no-colour sentinel). A null array clears. Capped at
     * {@link #MAX_GLOW_ENTRIES}. The entity hook draws an expanded-box outline for matching
     * entities; queries: {@link #hasGlow(String)}, {@link #getGlowColor(String)}.
     * Never throws.
     */
    public static void setGlowColors(String[] entries) {
        glowCount = 0;
        for (int i = 0; i < MAX_GLOW_ENTRIES; i++) {
            glowUuid[i] = null;
        }
        if (entries == null) {
            return;
        }
        for (int n = 0; n < entries.length && glowCount < MAX_GLOW_ENTRIES; n++) {
            String entry = entries[n];
            if (entry == null) {
                continue;
            }
            String[] f = entry.split("\\|", -1);
            String uuid = keyOf(field(f, 0));
            if (uuid == null || f.length < 2) {
                continue;
            }
            int slot = indexOfKey(glowUuid, glowCount, uuid);
            if (slot < 0) {
                slot = glowCount++;
            }
            glowUuid[slot] = uuid;
            glowColor[slot] = parseInt(f[1], Integer.MIN_VALUE);
        }
    }

    /**
     * Replaces the body-part / armor hide masks. Wire shape: {@code uuid|mask} per element;
     * mask is decimal, bits 0-5 = Apollo BodyPart 1-6 (HEAD, TORSO, LEFT_ARM, RIGHT_ARM,
     * LEFT_LEG, RIGHT_LEG), bits 8-11 = Apollo ArmorPiece 1-4 (HELMET, CHESTPLATE, LEGGINGS,
     * BOOTS). A null array clears. Capped at {@link #MAX_LIMB_ENTRIES}. The agent's model
     * pass queries {@link #isBodyPartHidden(String, int)} and
     * {@link #isArmorPieceHidden(String, int)} per part. Never throws.
     */
    public static void setLimbMasks(String[] entries) {
        limbCount = 0;
        for (int i = 0; i < MAX_LIMB_ENTRIES; i++) {
            limbUuid[i] = null;
        }
        if (entries == null) {
            return;
        }
        for (int n = 0; n < entries.length && limbCount < MAX_LIMB_ENTRIES; n++) {
            String entry = entries[n];
            if (entry == null) {
                continue;
            }
            String[] f = entry.split("\\|", -1);
            String uuid = keyOf(field(f, 0));
            if (uuid == null || f.length < 2) {
                continue;
            }
            int slot = indexOfKey(limbUuid, limbCount, uuid);
            if (slot < 0) {
                slot = limbCount++;
            }
            limbUuid[slot] = uuid;
            limbMask[slot] = parseInt(f[1], 0);
        }
    }

    /**
     * Replaces the entity appearance overrides. Wire shape, one element per override:
     * <pre>
     *   fire|uuid|argb
     *   sheep|uuid|
     *   flip|uuid|
     * </pre>
     * fire stores the coloured-fire tint (0 becomes orange), sheep marks a rainbow sheep,
     * flip marks the 180-degree pitch flip. A null array clears. Capped at
     * {@link #MAX_OVERRIDE_ENTRIES}. Queries: {@link #getColoredFire(String)},
     * {@link #isRainbowSheep(String)}, {@link #isFlipped(String)}. Never throws.
     */
    public static void setEntityOverrides(String[] entries) {
        overrideCount = 0;
        for (int i = 0; i < MAX_OVERRIDE_ENTRIES; i++) {
            overrideUuid[i] = null;
        }
        if (entries == null) {
            return;
        }
        for (int n = 0; n < entries.length && overrideCount < MAX_OVERRIDE_ENTRIES; n++) {
            String entry = entries[n];
            if (entry == null) {
                continue;
            }
            String[] f = entry.split("\\|", -1);
            String kindName = field(f, 0).trim().toLowerCase(Locale.ROOT);
            String uuid = keyOf(field(f, 1));
            if (uuid == null) {
                continue;
            }
            int kind;
            if ("fire".equals(kindName)) {
                kind = ENTITY_OVERRIDE_FIRE;
            } else if ("sheep".equals(kindName)) {
                kind = ENTITY_OVERRIDE_RAINBOW_SHEEP;
            } else if ("flip".equals(kindName)) {
                kind = ENTITY_OVERRIDE_FLIP;
            } else {
                continue;
            }
            int value = 0;
            if (kind == ENTITY_OVERRIDE_FIRE) {
                value = parseInt(field(f, 2), 0);
                if (value == 0) {
                    value = 0xFFFF8800;
                }
            }
            int slot = indexOfOverride(uuid, kind);
            if (slot < 0) {
                slot = overrideCount++;
            }
            overrideUuid[slot] = uuid;
            overrideKind[slot] = kind;
            overrideValue[slot] = value;
        }
    }

    /**
     * Sets the active height limit: a translucent world plane at {@code y = limit} plus a
     * HUD box. {@code Integer.MIN_VALUE} clears; other values are clamped to [-1024, 1024].
     * {@code displayName} is capped at 64 chars and may be null.
     */
    public static void setHeightLimit(int limit) {
        setHeightLimit(limit, null);
    }

    /** {@link #setHeightLimit(int)} with a display name shown in the HUD box. */
    public static void setHeightLimit(int limit, String displayName) {
        if (limit == Integer.MIN_VALUE) {
            heightLimit = Integer.MIN_VALUE;
            heightLimitName = null;
            return;
        }
        int clamped = limit;
        if (clamped < -1024) {
            clamped = -1024;
        } else if (clamped > 1024) {
            clamped = 1024;
        }
        heightLimit = clamped;
        heightLimitName = cleanApolloText(displayName, MAX_APOLLO_KEY_CHARS);
    }

    /** Removes the height-limit plane and HUD box. */
    public static void clearHeightLimit() {
        heightLimit = Integer.MIN_VALUE;
        heightLimitName = null;
    }

    /**
     * Replaces the TNT fuse countdowns. Wire shape: {@code uuid|ticks} per element; ticks
     * are clamped to 0..{@link #TNT_MAX_TICKS}. A null array clears. Capped at
     * {@link #MAX_TNT_ENTRIES}. The entity hook draws the integer above the entity, colour
     * lerped green to red as the fuse burns down; {@link #getTntCountdown(String)} returns
     * -1 when absent. Never throws.
     */
    public static void setTntCountdown(String[] entries) {
        tntCount = 0;
        for (int i = 0; i < MAX_TNT_ENTRIES; i++) {
            tntUuid[i] = null;
        }
        if (entries == null) {
            return;
        }
        for (int n = 0; n < entries.length && tntCount < MAX_TNT_ENTRIES; n++) {
            String entry = entries[n];
            if (entry == null) {
                continue;
            }
            String[] f = entry.split("\\|", -1);
            String uuid = keyOf(field(f, 0));
            if (uuid == null || f.length < 2) {
                continue;
            }
            int ticks = parseInt(f[1], 0);
            if (ticks < 0) {
                ticks = 0;
            } else if (ticks > TNT_MAX_TICKS) {
                ticks = TNT_MAX_TICKS;
            }
            int slot = indexOfKey(tntUuid, tntCount, uuid);
            if (slot < 0) {
                slot = tntCount++;
            }
            tntUuid[slot] = uuid;
            tntTicks[slot] = ticks;
        }
    }

    /**
     * Sets the fullscreen vignette overlay. {@code opacity} is clamped to 0..1 (NaN, 0 or
     * negative clears); {@code color} is decimal ARGB. The Apollo message's
     * resource_location is not carried: the 1.8.9 overlay is a solid tinted edge gradient
     * (four strips), drawn after the world in the 2D sub-pass.
     */
    public static void setVignette(float opacity, int color) {
        if (!(opacity > 0.0f)) {
            vignetteOpacity = 0.0f;
            return;
        }
        vignetteOpacity = opacity > 1.0f ? 1.0f : opacity;
        vignetteColor = color;
    }

    // ---- Team markers (HCF/team world markers + HUD list) -----------------------------------

    /**
     * Replaces the HCF/team teammate marker set. Wire shape, one element per teammate:
     * <pre>
     *   uuid|name|x|y|z|health|maxHealth|colorArgb|dimension
     * </pre>
     * {@code uuid} is the teammate UUID (blank rows are dropped, duplicate UUIDs replace in
     * place); {@code name} is the label text (colour codes/controls stripped, capped at
     * {@link #MAX_TEAM_NAME_CHARS}); {@code x}/{@code y}/{@code z} are world coordinates
     * (non-finite or out-of-world rows are dropped); {@code health}/{@code maxHealth} are
     * decimal numbers ({@code maxHealth} <= 0 or non-finite defaults to 20, {@code health}
     * is clamped to 0..maxHealth); {@code colorArgb} is decimal or {@code 0x}/{@code #}
     * hex ARGB (missing, unparsable or zero = {@link #TEAM_DEFAULT_COLOR}, alpha 0 is forced
     * to 0xFF); {@code dimension} is the dimension id (0 overworld, -1 nether, 1 end;
     * missing/unparsable = {@link #DIM_ANY}, matching the current world). A null array
     * clears. Capped at {@link #MAX_TEAM_MARKERS} (64). The draw pass renders a beam column
     * in the marker colour, a billboarded name + distance label and a health bar; markers
     * farther than {@link #setTeamMarkerMaxDistance(double)} from the local player are
     * culled, and a teammate in another dimension gets an edge indicator instead of a
     * marker. Never throws.
     */
    public static void setTeamMarkers(String[] rows) {
        teamCount = 0;
        for (int i = 0; i < MAX_TEAM_MARKERS; i++) {
            teamUuid[i] = null;
            teamName[i] = null;
            teamX[i] = 0.0;
            teamY[i] = 0.0;
            teamZ[i] = 0.0;
            teamHealth[i] = 20.0f;
            teamMaxHealth[i] = 20.0f;
            teamColor[i] = TEAM_DEFAULT_COLOR;
            teamDimension[i] = DIM_ANY;
        }
        if (rows == null) {
            return;
        }
        for (int n = 0; n < rows.length && teamCount < MAX_TEAM_MARKERS; n++) {
            String row = rows[n];
            if (row == null) {
                continue;
            }
            String[] f = row.split("\\|", -1);
            if (f.length < 6) {
                continue;
            }
            String uuid = keyOf(field(f, 0));
            double x = parseCoord(field(f, 2));
            double y = parseCoord(field(f, 3));
            double z = parseCoord(field(f, 4));
            if (uuid == null || !isWorldCoord(x) || !isWorldCoord(y) || !isWorldCoord(z)) {
                continue;
            }
            String name = cleanHcfText(field(f, 1), MAX_TEAM_NAME_CHARS);
            if (name == null) {
                name = uuid.length() > MAX_TEAM_NAME_CHARS
                        ? uuid.substring(0, MAX_TEAM_NAME_CHARS) : uuid;
            }
            float maxHealth = parseFloat(field(f, 6), 20.0f);
            if (!isFinite(maxHealth) || maxHealth <= 0.0f) {
                maxHealth = 20.0f;
            }
            if (maxHealth > 100000.0f) {
                maxHealth = 100000.0f;
            }
            float health = parseFloat(field(f, 5), maxHealth);
            if (!isFinite(health) || health < 0.0f) {
                health = 0.0f;
            } else if (health > maxHealth) {
                health = maxHealth;
            }
            int color = parseArgb(field(f, 7), TEAM_DEFAULT_COLOR);
            String dimText = field(f, 8).trim();
            int dimension = DIM_ANY;
            if (!dimText.isEmpty()) {
                int parsedDim = parseInt(dimText, DIM_ANY);
                if (parsedDim != DIM_ANY && parsedDim >= -128 && parsedDim <= 128) {
                    dimension = parsedDim;
                }
            }
            int slot = indexOfKey(teamUuid, teamCount, uuid);
            if (slot < 0) {
                if (teamCount >= MAX_TEAM_MARKERS) {
                    continue;
                }
                slot = teamCount++;
            }
            teamUuid[slot] = uuid;
            teamName[slot] = name;
            teamX[slot] = x;
            teamY[slot] = y;
            teamZ[slot] = z;
            teamHealth[slot] = health;
            teamMaxHealth[slot] = maxHealth;
            teamColor[slot] = color;
            teamDimension[slot] = dimension;
        }
    }

    /** Team beam column height above the teammate's feet (blocks, clamped 1..256). */
    public static void setTeamMarkerHeight(double height) {
        if (!isFinite(height) || height <= 0.0) {
            teamMarkerHeight = TEAM_MARKER_DEFAULT_HEIGHT;
            return;
        }
        teamMarkerHeight = height < TEAM_MARKER_MIN_HEIGHT ? TEAM_MARKER_MIN_HEIGHT
                : (height > TEAM_MARKER_MAX_HEIGHT ? TEAM_MARKER_MAX_HEIGHT : height);
    }

    /** Distance cull radius from the local player for same-dimension markers (blocks, 4..512). */
    public static void setTeamMarkerMaxDistance(double distance) {
        if (!isFinite(distance) || distance <= 0.0) {
            teamMarkerMaxDistance = TEAM_MARKER_DEFAULT_MAX_DISTANCE;
            return;
        }
        teamMarkerMaxDistance = distance < TEAM_MARKER_MIN_DISTANCE ? TEAM_MARKER_MIN_DISTANCE
                : (distance > TEAM_MARKER_MAX_DISTANCE ? TEAM_MARKER_MAX_DISTANCE : distance);
    }

    /**
     * When enabled, teammates in the nether relative to an overworld local player (or
     * overworld teammates while the local player is in the nether) have their X/Z scaled
     * by 8 (nether -> overworld) or divided by 8 (overworld -> nether) for distance and
     * the cross-dimension indicator, matching portal coordinate scaling.
     */
    public static void setTeamMarkerScaleX8(boolean enabled) {
        teamMarkerScaleX8 = enabled;
    }

    /** Number of stored team markers (0..64). */
    public static int getTeamMarkerCount() {
        return teamCount;
    }

    /**
     * One stored team marker as a 9-field row mirroring the wire shape:
     * {@code {uuid, name, x, y, z, health, maxHealth, colorArgb, dimension}}. Returns null
     * when {@code index} is out of range. A fresh array is returned per call; do not mutate.
     */
    public static String[] getTeamMarker(int index) {
        if (index < 0 || index >= teamCount) {
            return null;
        }
        return new String[] {
            teamUuid[index],
            teamName[index],
            Double.toString(teamX[index]),
            Double.toString(teamY[index]),
            Double.toString(teamZ[index]),
            Float.toString(teamHealth[index]),
            Float.toString(teamMaxHealth[index]),
            Integer.toString(teamColor[index]),
            Integer.toString(teamDimension[index])
        };
    }

    /** Decimal or 0x/# hex ARGB; zero/unparsable falls back, zero alpha is forced opaque. */
    private static int parseArgb(String value, int fallback) {
        if (value == null) {
            return fallback;
        }
        String v = value.trim();
        if (v.isEmpty()) {
            return fallback;
        }
        try {
            long parsed;
            if (v.startsWith("0x") || v.startsWith("0X")) {
                parsed = Long.parseLong(v.substring(2), 16);
            } else if (v.startsWith("#")) {
                parsed = Long.parseLong(v.substring(1), 16);
            } else {
                parsed = Long.parseLong(v);
            }
            if (parsed == 0L) {
                return fallback;
            }
            int argb = (int) parsed;
            if ((argb >>> 24) == 0) {
                argb |= 0xFF000000;
            }
            return argb;
        } catch (NumberFormatException nfe) {
            return fallback;
        }
    }

    // ---- Apollo queries (consumed by the agent's model / nametag hooks) ---------------------

    public static int getHologramCount() {
        return holoCount;
    }

    public static int getMarkerCount() {
        return markerCount;
    }

    /** Replacement nametag lines for a player UUID, or null. Do not mutate the result. */
    public static String[] getNametagLines(String uuid) {
        int slot = indexOfKey(nametagUuid, nametagCount, keyOf(uuid));
        return slot < 0 ? null : nametagLines[slot];
    }

    /** Apollo nametag visibility for a player UUID (0 when absent). */
    public static int getNametagVisibility(String uuid) {
        int slot = indexOfKey(nametagUuid, nametagCount, keyOf(uuid));
        return slot < 0 ? NAMETAG_VISIBILITY_UNSPECIFIED : nametagVisibility[slot];
    }

    public static boolean hasGlow(String uuid) {
        return indexOfKey(glowUuid, glowCount, keyOf(uuid)) >= 0;
    }

    /** Stored glow ARGB, {@link Integer#MIN_VALUE} for default glow, 0 when absent. */
    public static int getGlowColor(String uuid) {
        int slot = indexOfKey(glowUuid, glowCount, keyOf(uuid));
        return slot < 0 ? 0 : glowColor[slot];
    }

    public static int getLimbMask(String uuid) {
        int slot = indexOfKey(limbUuid, limbCount, keyOf(uuid));
        return slot < 0 ? 0 : limbMask[slot];
    }

    /** True when the Apollo BodyPart (1..6) is hidden for this player. */
    public static boolean isBodyPartHidden(String uuid, int bodyPart) {
        if (bodyPart < 1 || bodyPart > 6) {
            return false;
        }
        return (getLimbMask(uuid) & (1 << (bodyPart - 1))) != 0;
    }

    /** True when the Apollo ArmorPiece (1..4) is hidden for this player. */
    public static boolean isArmorPieceHidden(String uuid, int armorPiece) {
        if (armorPiece < 1 || armorPiece > 4) {
            return false;
        }
        return (getLimbMask(uuid) & (1 << (7 + armorPiece))) != 0;
    }

    /** Coloured-fire ARGB for a UUID, 0 when not overridden. */
    public static int getColoredFire(String uuid) {
        int slot = indexOfOverride(keyOf(uuid), ENTITY_OVERRIDE_FIRE);
        return slot < 0 ? 0 : overrideValue[slot];
    }

    public static boolean hasColoredFire(String uuid) {
        return indexOfOverride(keyOf(uuid), ENTITY_OVERRIDE_FIRE) >= 0;
    }

    public static boolean isRainbowSheep(String uuid) {
        return indexOfOverride(keyOf(uuid), ENTITY_OVERRIDE_RAINBOW_SHEEP) >= 0;
    }

    public static boolean isFlipped(String uuid) {
        return indexOfOverride(keyOf(uuid), ENTITY_OVERRIDE_FLIP) >= 0;
    }

    /** Remaining TNT fuse ticks for an entity UUID, or -1 when absent. */
    public static int getTntCountdown(String uuid) {
        int slot = indexOfKey(tntUuid, tntCount, keyOf(uuid));
        return slot < 0 ? -1 : tntTicks[slot];
    }

    /** Active height limit, {@link Integer#MIN_VALUE} when none. */
    public static int getHeightLimit() {
        return heightLimit;
    }

    public static String getHeightLimitName() {
        return heightLimitName;
    }

    private static int indexOfOverride(String uuid, int kind) {
        if (uuid == null) {
            return -1;
        }
        for (int i = 0; i < overrideCount; i++) {
            if (overrideKind[i] == kind && uuid.equals(overrideUuid[i])) {
                return i;
            }
        }
        return -1;
    }

    // ---- Apollo world pass ----------------------------------------------------------------

    /**
     * Apollo world-space pass plus its 2D sub-pass. Called from drawWorld() inside the
     * camera transform; owns and restores every state it changes.
     */
    private static void renderApollo(ave mc, int dw, int dh, float fov, double eyeX,
            double eyeY, double eyeZ, float yawDeg, float pitchDeg) {
        if (mc == null || mc.k == null) {
            return;
        }
        if (!beginPass(mc, dw, dh, fov, eyeX, eyeY, eyeZ, yawDeg, pitchDeg)) {
            return;
        }
        if (holoCount > 0 || markerCount > 0 || heightLimit != Integer.MIN_VALUE
                || teamCount > 0) {
            GL11.glPushAttrib(GL11.GL_ALL_ATTRIB_BITS);
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPushMatrix();
            try {
                drawHolograms(mc);
                drawMarkers(mc);
                drawHeightLimitPlane();
                drawTeamBeams(mc);
            } finally {
                GL11.glMatrixMode(GL11.GL_MODELVIEW);
                GL11.glPopMatrix();
                GL11.glPopAttrib();
            }
        }
        drawApolloHud(mc, dw, dh);
    }

    /**
     * Camera-facing billboard, the same rotation vanilla applies to nametags:
     * {@code rotate(-playerViewY, Y)} then {@code rotate(playerViewX, X)}. Call with the pass
     * camera yaw/pitch (world pass) or the active render-info angles (entity hook), with the
     * modelview already translated to the anchor.
     */
    private static void applyBillboard(float yawDeg, float pitchDeg) {
        GL11.glRotatef(-yawDeg, 0.0f, 1.0f, 0.0f);
        GL11.glRotatef(pitchDeg, 1.0f, 0.0f, 0.0f);
    }

    private static void drawHolograms(ave mc) {
        if (holoCount == 0) {
            return;
        }
        GL11.glDisable(GL11.GL_LIGHTING);
        GL11.glDisable(GL11.GL_FOG);
        GL11.glDisable(GL11.GL_ALPHA_TEST);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glDepthMask(false);
        for (int i = 0; i < holoCount; i++) {
            String[] lines = holoLines[i];
            if (lines == null || lines.length == 0) {
                continue;
            }
            double dx = holoX[i] - passEyeX;
            double dy = holoY[i] - passEyeY;
            double dz = holoZ[i] - passEyeZ;
            if (!(dx * dx + dy * dy + dz * dz <= APOLLO_MAX_DISTANCE_SQ)) {
                continue;
            }
            if (holoThrough[i]) {
                GL11.glDisable(GL11.GL_DEPTH_TEST);
            } else {
                GL11.glEnable(GL11.GL_DEPTH_TEST);
            }
            int lineTotal = lines.length;
            for (int li = 0; li < lineTotal; li++) {
                String line = lines[li];
                if (line == null || line.isEmpty()) {
                    continue;
                }
                // Line 0 is the top line: line li sits (n-1-li) pitches above the anchor.
                double lineY = holoY[i] + 1.0 + (lineTotal - 1 - li) * HOLOGRAM_LINE_PITCH;
                GL11.glPushMatrix();
                try {
                    GL11.glTranslated(holoX[i] - passEyeX, lineY - passEyeY, holoZ[i] - passEyeZ);
                    applyBillboard(passYaw, passPitch);
                    GL11.glScalef(-HOLOGRAM_TEXT_SCALE, -HOLOGRAM_TEXT_SCALE, HOLOGRAM_TEXT_SCALE);
                    int width = mc.k.a(line);
                    if (holoBackground[i]) {
                        drawTextBackground(width / 2);
                    }
                    GL11.glEnable(GL11.GL_TEXTURE_2D);
                    GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
                    mc.k.a(line, -width / 2.0f, 0.0f, 0xFFFFFFFF, holoShadow[i]);
                } finally {
                    GL11.glPopMatrix();
                }
            }
        }
        GL11.glEnable(GL11.GL_DEPTH_TEST);
    }

    /** Black 0.25-alpha backing quad: x in [-w-1, w+1], y in [-1, 8], z = 0.05. */
    private static void drawTextBackground(int halfWidth) {
        drawTextBackground(halfWidth, 0.0f);
    }

    /** {@link #drawTextBackground(int)} shifted down by {@code yOffset} (nametag lines). */
    private static void drawTextBackground(int halfWidth, float yOffset) {
        drawTextBackground(halfWidth, yOffset, 0.25f);
    }

    /** Backing quad with an explicit alpha (nametag lines scale 0.25 by the option). */
    private static void drawTextBackground(int halfWidth, float yOffset, float alpha) {
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glColor4f(0.0f, 0.0f, 0.0f, alpha);
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glVertex3f(-halfWidth - 1, yOffset - 1.0f, 0.05f);
        GL11.glVertex3f(-halfWidth - 1, yOffset + 8.0f, 0.05f);
        GL11.glVertex3f(halfWidth + 1, yOffset + 8.0f, 0.05f);
        GL11.glVertex3f(halfWidth + 1, yOffset - 1.0f, 0.05f);
        GL11.glEnd();
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
    }

    private static void drawMarkers(ave mc) {
        if (markerCount == 0) {
            return;
        }
        int guiScale = guiScaleOf(mc);
        for (int i = 0; i < markerCount; i++) {
            float target = markerHoverTarget(i);
            markerHover[i] += (target - markerHover[i]) * 0.25f;
            if (markerHover[i] < 0.0f) {
                markerHover[i] = 0.0f;
            } else if (markerHover[i] > 1.0f) {
                markerHover[i] = 1.0f;
            }
            double dx = markerX[i] - passEyeX;
            double dy = markerY[i] - passEyeY;
            double dz = markerZ[i] - passEyeZ;
            sortKey[i] = dx * dx + dy * dy + dz * dz;
            sortId[i] = i;
        }
        sortFarFirst(markerCount);
        GL11.glDisable(GL11.GL_LIGHTING);
        GL11.glDisable(GL11.GL_FOG);
        GL11.glDisable(GL11.GL_ALPHA_TEST);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glEnable(GL11.GL_DEPTH_TEST);
        GL11.glDepthMask(false);
        for (int s = 0; s < markerCount; s++) {
            int i = sortId[s];
            if (!markerInRange(i)) {
                continue;
            }
            drawMarker(mc, i, guiScale);
        }
    }

    /** Hover 0..1 target for one marker: mouse within 10 display px of its projected point. */
    private static float markerHoverTarget(int i) {
        int mouseX;
        int mouseY;
        try {
            mouseX = Mouse.getX();
            mouseY = Mouse.getY();
        } catch (Throwable t) {
            return 0.0f;
        }
        if (!projectPoint(markerX[i], markerY[i], markerZ[i], passEyeX, passEyeY, passEyeZ,
                passYaw, passPitch, passTanHalf, passAspect, passWidth, passHeight, projectOut)) {
            return 0.0f;
        }
        double dx = projectOut[0] - mouseX;
        double dy = projectOut[1] - (passHeight - mouseY);
        return dx * dx + dy * dy <= 100.0 ? 1.0f : 0.0f;
    }

    /** Chunk-based cull from research/50 section 3: Chebyshev XZ, plain Y, render distance. */
    private static boolean markerInRange(int i) {
        int mcx = (int) Math.floor(markerX[i] / 16.0);
        int mcy = (int) Math.floor(markerY[i] / 16.0);
        int mcz = (int) Math.floor(markerZ[i] / 16.0);
        int pcx = (int) Math.floor(passEyeX / 16.0);
        int pcy = (int) Math.floor(passEyeY / 16.0);
        int pcz = (int) Math.floor(passEyeZ / 16.0);
        int dx = Math.abs(mcx - pcx);
        int dy = Math.abs(mcy - pcy);
        int dz = Math.abs(mcz - pcz);
        return Math.max(dx, dz) <= MARKER_CULL_CHUNKS && dy <= MARKER_CULL_CHUNKS;
    }

    private static void drawMarker(ave mc, int i, int guiScale) {
        double dx = markerX[i] - passEyeX;
        double dy = markerY[i] - passEyeY;
        double dz = markerZ[i] - passEyeZ;
        double distance = Math.sqrt(dx * dx + dy * dy + dz * dz);
        if (!(distance <= APOLLO_MAX_DISTANCE)) {
            return;
        }
        float hover = markerHover[i];
        float s = (markerScale[i] + 0.05f) * (1.0f + hover * 0.25f);
        s -= (float) distance / MARKER_DISTANCE_FALLOFF;
        s /= guiScale;
        s *= 2.0f;
        if (!(s > 0.01f) || s > 64.0f) {
            return;
        }
        int color = markerColor[i];
        if (color == 0) {
            color = defaultMarkerColor(markerStyle[i]);
        }
        int textAlpha = 186 + (int) (69.0f * hover);
        if (textAlpha > 255) {
            textAlpha = 255;
        }
        int textColor = (textAlpha << 24) | 0xFFFFFF;
        GL11.glPushMatrix();
        try {
            GL11.glTranslated(dx, dy, dz);
            applyBillboard(passYaw, passPitch);
            float f = HOLOGRAM_TEXT_SCALE * s;
            // Same (-x, -y, +z) scale as the holograms: the billboard leaves the plane facing
            // away, so the X flip makes the back-view glyphs readable and the Y flip turns
            // the font's y-down space upright.
            GL11.glScalef(-f, -f, f);
            drawMarkerFlag(mc, markerStyle[i], color, hover);
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            float lineY = 8.0f;
            if (markerIconKind[i] != MARKER_ICON_NONE) {
                drawMarkerIcon(mc, i, lineY, textColor);
                lineY += 10.0f;
            }
            String title = markerTitle[i];
            if (title != null) {
                int w = mc.k.a(title);
                mc.k.a(title, -w / 2.0f, lineY, textColor, true);
                lineY += 10.0f;
            }
            if (markerShowDistance[i]) {
                suffixScratch.setLength(0);
                suffixScratch.append((int) Math.floor(distance)).append('m');
                String distanceLine = suffixScratch.toString();
                int w = mc.k.a(distanceLine);
                mc.k.a(distanceLine, -w / 2.0f, lineY, textColor, true);
                lineY += 10.0f;
            }
            String owner = markerOwner[i];
            if (owner != null) {
                int w = mc.k.a(owner);
                mc.k.a(owner, -w / 2.0f, lineY, textColor, true);
            }
        } finally {
            GL11.glPopMatrix();
        }
    }

    /**
     * One marker icon centred on the local text-space origin: the pre-rendered texture from
     * the marker's icon slot when it resolves, else the kind's fallback letter. The icon
     * slot is whatever the agent pushed through
     * {@link #setTexture(int, int, int, int, int, byte[])} for this marker's icon
     * (item / block / head / entity icons are all just textures here); the letter is
     * {@code I}, {@code B}, {@code H} or {@code E}.
     */
    private static void drawMarkerIcon(ave mc, int i, float top, int textColor) {
        int slot = markerIconSlot[i];
        int[] ids = slot >= 0 ? ensureUploaded(slot) : null;
        if (ids != null && ids.length > 0) {
            int fi = frameIndex(slot);
            if (fi >= 0 && fi < ids.length && ids[fi] > 0) {
                GL11.glEnable(GL11.GL_TEXTURE_2D);
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, ids[fi]);
                float alpha = ((textColor >>> 24) & 0xFF) / 255.0f;
                GL11.glColor4f(1.0f, 1.0f, 1.0f, alpha);
                float y0 = top;
                float y1 = top + 8.0f;
                GL11.glBegin(GL11.GL_QUADS);
                GL11.glTexCoord2f(0.0f, 0.0f);
                GL11.glVertex2f(-4.0f, y0);
                GL11.glTexCoord2f(0.0f, 1.0f);
                GL11.glVertex2f(-4.0f, y1);
                GL11.glTexCoord2f(1.0f, 1.0f);
                GL11.glVertex2f(4.0f, y1);
                GL11.glTexCoord2f(1.0f, 0.0f);
                GL11.glVertex2f(4.0f, y0);
                GL11.glEnd();
                GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
                return;
            }
        }
        String glyph = markerIconKind[i] == MARKER_ICON_ITEM ? "I"
                : (markerIconKind[i] == MARKER_ICON_BLOCK ? "B"
                : (markerIconKind[i] == MARKER_ICON_HEAD ? "H" : "E"));
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        int w = mc.k.a(glyph);
        mc.k.a(glyph, -w / 2.0f, top, textColor, true);
    }

    /** Marker icon kind at {@code index} (0 outside the pushed set). */
    public static int getMarkerIconKind(int index) {
        return index >= 0 && index < markerCount ? markerIconKind[index] : MARKER_ICON_NONE;
    }

    /** Marker icon value (item/block id, player UUID, entity id) or null. */
    public static String getMarkerIconValue(int index) {
        return index >= 0 && index < markerCount ? markerIconValue[index] : null;
    }

    /** Marker icon texture slot, -1 when the marker has no icon. */
    public static int getMarkerIconSlot(int index) {
        return index >= 0 && index < markerCount ? markerIconSlot[index] : -1;
    }

    /**
     * One marker flag in local text space (x right, y down like the font): a diamond for
     * NORMAL, a sqrt(3)-geometry triangle for DANGER, a 1.25x diamond for INFO, a diamond
     * for INTEREST, with the "!" / "?" glyph inside.
     */
    private static void drawMarkerFlag(ave mc, int style, int color, float hover) {
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        float alpha = colorA(color);
        alpha += (1.0f - alpha) * hover;
        GL11.glColor4f(colorR(color), colorG(color), colorB(color), alpha);
        if (style == MARKER_STYLE_DANGER) {
            GL11.glBegin(GL11.GL_TRIANGLES);
            GL11.glVertex2f(0.0f, -MARKER_TRIANGLE_RADIUS);
            GL11.glVertex2f(MARKER_TRIANGLE_RADIUS * 0.8660254f, MARKER_TRIANGLE_RADIUS * 0.5f);
            GL11.glVertex2f(-MARKER_TRIANGLE_RADIUS * 0.8660254f, MARKER_TRIANGLE_RADIUS * 0.5f);
            GL11.glEnd();
        } else if (style == MARKER_STYLE_INFO) {
            drawDiamond(6.25f);
        } else {
            drawDiamond(5.0f);
        }
        String glyph = style == MARKER_STYLE_INTEREST ? "?"
                : (style == MARKER_STYLE_DANGER || style == MARKER_STYLE_INFO ? "!" : null);
        if (glyph != null) {
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glColor4f(0.0f, 0.0f, 0.0f, 1.0f);
            int w = mc.k.a(glyph);
            mc.k.a(glyph, -w / 2.0f, -3.0f, 0xFF000000, false);
        }
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
    }

    private static void drawDiamond(float radius) {
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glVertex2f(0.0f, -radius);
        GL11.glVertex2f(radius, 0.0f);
        GL11.glVertex2f(0.0f, radius);
        GL11.glVertex2f(-radius, 0.0f);
        GL11.glEnd();
    }

    private static int defaultMarkerColor(int style) {
        switch (style) {
            case MARKER_STYLE_DANGER:
                return 0xFFFF4D4D;
            case MARKER_STYLE_INFO:
                return 0xFF4D9EFF;
            case MARKER_STYLE_INTEREST:
                return 0xFFFFD24D;
            case MARKER_STYLE_NORMAL:
            default:
                return 0xFFFFFFFF;
        }
    }

    /** GUI scale factor from ScaledResolution (1 when unreadable), cached per display size. */
    private static int guiScaleOf(ave mc) {
        if (mc.d == cachedGuiScaleWidth && mc.e == cachedGuiScaleHeight) {
            return cachedGuiScale;
        }
        int scale = 1;
        try {
            avr scaled = new avr(mc);
            int value = scaled.e();
            if (value > 0) {
                scale = value;
            }
        } catch (Throwable ignored) {
        }
        cachedGuiScale = scale;
        cachedGuiScaleWidth = mc.d;
        cachedGuiScaleHeight = mc.e;
        return scale;
    }

    /** Flat tinted plane at the height limit, centred under the camera (bounded 64x64). */
    private static void drawHeightLimitPlane() {
        if (heightLimit == Integer.MIN_VALUE) {
            return;
        }
        double y = heightLimit;
        double radius = 32.0;
        double cx = passEyeX;
        double cz = passEyeZ;
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glDisable(GL11.GL_LIGHTING);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glEnable(GL11.GL_DEPTH_TEST);
        GL11.glDepthMask(false);
        GL11.glColor4f(1.0f, 0.25f, 0.25f, 0.10f);
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glVertex3d(cx - radius, y, cz - radius);
        GL11.glVertex3d(cx + radius, y, cz - radius);
        GL11.glVertex3d(cx + radius, y, cz + radius);
        GL11.glVertex3d(cx - radius, y, cz + radius);
        GL11.glEnd();
        GL11.glLineWidth(1.5f);
        GL11.glColor4f(1.0f, 0.25f, 0.25f, 0.6f);
        GL11.glBegin(GL11.GL_LINES);
        for (int g = -2; g <= 2; g++) {
            double gx = cx + g * 16.0;
            double gz = cz + g * 16.0;
            GL11.glVertex3d(gx, y, cz - radius);
            GL11.glVertex3d(gx, y, cz + radius);
            GL11.glVertex3d(cx - radius, y, gz);
            GL11.glVertex3d(cx + radius, y, gz);
        }
        GL11.glEnd();
        GL11.glLineWidth(1.0f);
    }

    // ---- Team marker passes ----------------------------------------------------------------

    private static void resolveLocalPosHandles() {
        if (localPosHandlesTried) {
            return;
        }
        localPosHandlesTried = true;
        localPosXField = fieldOrNull(pk.class, "s");
        localPosYField = fieldOrNull(pk.class, "t");
        localPosZField = fieldOrNull(pk.class, "u");
    }

    private static double readDouble(Field field, Object target, double fallback) {
        if (field == null || target == null) {
            return fallback;
        }
        try {
            double value = field.getDouble(target);
            return isFinite(value) ? value : fallback;
        } catch (Throwable t) {
            return fallback;
        }
    }

    /** Local player feet position into {@code out = {x,y,z}}; false when unreadable. */
    private static boolean localPlayerPos(ave mc, double[] out) {
        if (mc == null || mc.h == null || out == null || out.length < 3) {
            return false;
        }
        resolveLocalPosHandles();
        double x = readDouble(localPosXField, mc.h, Double.NaN);
        double y = readDouble(localPosYField, mc.h, Double.NaN);
        double z = readDouble(localPosZField, mc.h, Double.NaN);
        if (!isFinite(x) || !isFinite(y) || !isFinite(z)) {
            return false;
        }
        out[0] = x;
        out[1] = y;
        out[2] = z;
        return true;
    }

    /** Fills teamLocalPos from the local player, falling back to the pass eye. */
    private static void teamReferencePos(ave mc) {
        if (!localPlayerPos(mc, teamLocalPos)) {
            teamLocalPos[0] = passEyeX;
            teamLocalPos[1] = passEyeY;
            teamLocalPos[2] = passEyeZ;
        }
    }

    private static boolean teamSameDimension(int i) {
        return passDimension == DIM_UNKNOWN || teamDimension[i] == DIM_ANY
                || teamDimension[i] == passDimension;
    }

    /** Team marker X scaled x8 between nether and overworld when the flag is on. */
    private static double teamEffectiveX(int i) {
        double x = teamX[i];
        if (teamMarkerScaleX8 && !teamSameDimension(i)) {
            if (teamDimension[i] == -1) {
                x *= 8.0;
            } else if (passDimension == -1) {
                x /= 8.0;
            }
        }
        return x;
    }

    /** Team marker Z scaled x8 between nether and overworld when the flag is on. */
    private static double teamEffectiveZ(int i) {
        double z = teamZ[i];
        if (teamMarkerScaleX8 && !teamSameDimension(i)) {
            if (teamDimension[i] == -1) {
                z *= 8.0;
            } else if (passDimension == -1) {
                z /= 8.0;
            }
        }
        return z;
    }

    private static String dimensionTag(int dim) {
        if (dim == -1) {
            return "NETHER";
        }
        if (dim == 0) {
            return "OVERWORLD";
        }
        if (dim == 1) {
            return "END";
        }
        return "DIM " + dim;
    }

    /** 3D beam columns for same-dimension team markers within the cull radius. */
    private static void drawTeamBeams(ave mc) {
        if (teamCount == 0) {
            return;
        }
        teamReferencePos(mc);
        double lx = teamLocalPos[0];
        double ly = teamLocalPos[1];
        double lz = teamLocalPos[2];
        double maxSq = teamMarkerMaxDistance * teamMarkerMaxDistance;
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glDisable(GL11.GL_LIGHTING);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glDepthMask(false);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE);
        // Team beams read as markers, not world geometry: visible through terrain.
        GL11.glDisable(GL11.GL_DEPTH_TEST);
        for (int i = 0; i < teamCount; i++) {
            if (!teamSameDimension(i)) {
                continue;
            }
            double x = teamEffectiveX(i);
            double y = teamY[i];
            double z = teamEffectiveZ(i);
            if (!isFinite(x) || !isFinite(y) || !isFinite(z)) {
                continue;
            }
            double dx = x - lx;
            double dy = y - ly;
            double dz = z - lz;
            if (!(dx * dx + dy * dy + dz * dz <= maxSq)) {
                continue;
            }
            if (y < 0.0 || y >= MAX_BEAM_HEIGHT) {
                continue;
            }
            if (Math.hypot(x - passEyeX, z - passEyeZ) < TEAM_BEAM_HALF_WIDTH + MIN_DEPTH) {
                continue;
            }
            double y0 = y;
            double y1 = Math.min(MAX_BEAM_HEIGHT, y0 + teamMarkerHeight);
            int color = teamColor[i];
            drawBeamColumn(x, y0, z, y1, TEAM_BEAM_HALF_WIDTH, colorR(color), colorG(color),
                    colorB(color), colorA(color));
        }
        GL11.glEnable(GL11.GL_DEPTH_TEST);
    }

    private static double clampCoord(double value, double min, double max) {
        if (!(value == value)) {
            return (min + max) * 0.5;
        }
        if (value < min) {
            return min;
        }
        if (value > max) {
            return max;
        }
        return value;
    }

    /** Health bar under one team label: dark backing + filled fraction by health ratio. */
    private static void drawTeamHealthBar(int labelX, int barY, int labelW, float health,
            float maxHealth) {
        int barW = Math.max(TEAM_HEALTH_BAR_WIDTH, labelW);
        int bx = labelX + (labelW - barW) / 2;
        float ratio = 0.0f;
        if (isFinite(maxHealth) && maxHealth > 0.0f && isFinite(health)) {
            ratio = health / maxHealth;
        }
        if (ratio < 0.0f) {
            ratio = 0.0f;
        } else if (ratio > 1.0f) {
            ratio = 1.0f;
        }
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glColor4f(colorR(TEAM_HEALTH_BG), colorG(TEAM_HEALTH_BG), colorB(TEAM_HEALTH_BG),
                colorA(TEAM_HEALTH_BG));
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glVertex2i(bx, barY);
        GL11.glVertex2i(bx, barY + TEAM_HEALTH_BAR_HEIGHT);
        GL11.glVertex2i(bx + barW, barY + TEAM_HEALTH_BAR_HEIGHT);
        GL11.glVertex2i(bx + barW, barY);
        GL11.glEnd();
        int fillW = Math.round(barW * ratio);
        if (fillW > 0) {
            int fillColor = ratio > 0.5f ? TEAM_HEALTH_HIGH
                    : (ratio > 0.25f ? TEAM_HEALTH_MID : TEAM_HEALTH_LOW);
            GL11.glColor4f(colorR(fillColor), colorG(fillColor), colorB(fillColor),
                    colorA(fillColor));
            GL11.glBegin(GL11.GL_QUADS);
            GL11.glVertex2i(bx, barY);
            GL11.glVertex2i(bx, barY + TEAM_HEALTH_BAR_HEIGHT);
            GL11.glVertex2i(bx + fillW, barY + TEAM_HEALTH_BAR_HEIGHT);
            GL11.glVertex2i(bx + fillW, barY);
            GL11.glEnd();
        }
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
    }

    /** Edge-clamped cross-dimension indicator: diamond + "Name [DIM] 123m" label. */
    private static void drawTeamIndicator(ave mc, int i, double ex, double ey, double ez,
            double distance, int fontHeight) {
        double margin = TEAM_INDICATOR_MARGIN;
        double ix;
        double iy;
        if (projectPoint(ex, ey + TEAM_LABEL_ANCHOR_Y, ez, passEyeX, passEyeY, passEyeZ,
                passYaw, passPitch, passTanHalf, passAspect, passWidth, passHeight,
                projectOut)) {
            ix = clampCoord(projectOut[0], margin, passWidth - margin);
            iy = clampCoord(projectOut[1], margin, passHeight - margin);
        } else {
            double dx = ex - passEyeX;
            double dz = ez - passEyeZ;
            double rv = -passCosT * dx - passSinT * dz;
            double fv = passCosT * dz - passSinT * dx;
            double angle = Math.atan2(rv, fv);
            ix = passWidth * 0.5 + Math.sin(angle) * (passWidth * 0.5 - margin);
            iy = passHeight * 0.5 - Math.cos(angle) * (passHeight * 0.5 - margin);
        }
        int color = teamColor[i];
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glPushMatrix();
        try {
            GL11.glTranslatef((float) ix, (float) iy, 0.0f);
            GL11.glColor4f(colorR(color), colorG(color), colorB(color), colorA(color));
            drawDiamond(TEAM_INDICATOR_RADIUS);
        } finally {
            GL11.glPopMatrix();
        }
        textScratch.setLength(0);
        textScratch.append(teamName[i]).append(" [").append(dimensionTag(teamDimension[i]))
                .append(']');
        String base = textScratch.toString();
        String text = fitLabel(mc.k, base, true, distance);
        if (text == null || text.isEmpty()) {
            return;
        }
        int w = mc.k.a(text);
        int x = (int) Math.round(ix - w / 2.0);
        int y = (int) Math.round(iy) - fontHeight - 6;
        if (y < 2) {
            y = (int) Math.round(iy) + 6;
        }
        if (x < 2) {
            x = 2;
        } else if (x + w > passWidth - 2) {
            x = Math.max(2, passWidth - 2 - w);
        }
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        mc.k.a(text, (float) x, (float) y, color);
    }

    /** 2D sub-pass: same-dimension team labels + health bars, cross-dim indicators. */
    private static void drawTeamLabels(ave mc, int dw, int dh) {
        if (teamCount == 0 || mc == null || mc.k == null) {
            return;
        }
        teamReferencePos(mc);
        double lx = teamLocalPos[0];
        double ly = teamLocalPos[1];
        double lz = teamLocalPos[2];
        double maxSq = teamMarkerMaxDistance * teamMarkerMaxDistance;
        int fontHeight = mc.k.a;
        GL11.glDisable(GL11.GL_DEPTH_TEST);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        int placed = 0;
        for (int i = 0; i < teamCount; i++) {
            double ex = teamEffectiveX(i);
            double ey = teamY[i];
            double ez = teamEffectiveZ(i);
            if (!isFinite(ex) || !isFinite(ey) || !isFinite(ez)) {
                continue;
            }
            double dx = ex - lx;
            double dy = ey - ly;
            double dz = ez - lz;
            double distSq = dx * dx + dy * dy + dz * dz;
            double distance = Math.sqrt(distSq);
            if (teamSameDimension(i)) {
                if (!(distSq <= maxSq)) {
                    continue;
                }
                if (!projectPoint(ex, ey + TEAM_LABEL_ANCHOR_Y, ez, passEyeX, passEyeY,
                        passEyeZ, passYaw, passPitch, passTanHalf, passAspect, passWidth,
                        passHeight, projectOut)) {
                    continue;
                }
                double sx = projectOut[0];
                double sy = projectOut[1];
                if (sx < -64.0 || sx > dw + 64.0 || sy < -64.0 || sy > dh + 64.0) {
                    continue;
                }
                String text = fitLabel(mc.k, teamName[i], true, distance);
                if (text == null || text.isEmpty()) {
                    continue;
                }
                int w = mc.k.a(text);
                int x = (int) Math.round(sx - w / 2.0);
                int y = (int) Math.round(sy) - fontHeight - 3;
                if (placed >= MAX_LABELS
                        || overlapsPlaced(x, y, x + w, y + fontHeight, placed)) {
                    continue;
                }
                placedX0[placed] = x;
                placedY0[placed] = y;
                placedX1[placed] = x + w;
                placedY1[placed] = y + fontHeight;
                placed++;
                drawTeamHealthBar(x, y + fontHeight + 2, w, teamHealth[i], teamMaxHealth[i]);
                GL11.glEnable(GL11.GL_TEXTURE_2D);
                GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
                mc.k.a(text, (float) x, (float) y, teamColor[i]);
            } else {
                drawTeamIndicator(mc, i, ex, ey, ez, distance, fontHeight);
            }
        }
    }

    // ---- Apollo 2D sub-pass ---------------------------------------------------------------

    /** Vignette overlay, height-limit HUD box and team marker 2D pass in an isolated ortho pass. */
    private static void drawApolloHud(ave mc, int dw, int dh) {
        boolean vignette = vignetteOpacity > 0.0f;
        boolean limit = heightLimit != Integer.MIN_VALUE;
        boolean team = teamCount > 0;
        if (!vignette && !limit && !team) {
            return;
        }
        GL11.glPushAttrib(GL11.GL_ALL_ATTRIB_BITS);
        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glOrtho(0.0, dw, dh, 0.0, 1000.0, 3000.0);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glTranslatef(0.0f, 0.0f, -2000.0f);
        try {
            if (vignette) {
                drawVignette(dw, dh);
            }
            if (limit) {
                drawHeightLimitHud(mc);
            }
            if (team) {
                drawTeamLabels(mc, dw, dh);
            }
        } finally {
            GL11.glMatrixMode(GL11.GL_PROJECTION);
            GL11.glPopMatrix();
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPopMatrix();
            GL11.glPopAttrib();
        }
    }

    /** Four edge gradient strips at the vignette opacity (no texture on this path). */
    private static void drawVignette(int dw, int dh) {
        float a = vignetteOpacity;
        float r = colorR(vignetteColor);
        float g = colorG(vignetteColor);
        float b = colorB(vignetteColor);
        int inset = Math.max(1, Math.min(dw, dh) / 6);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glDisable(GL11.GL_DEPTH_TEST);
        GL11.glShadeModel(GL11.GL_SMOOTH);
        GL11.glBegin(GL11.GL_QUADS);
        // Top and bottom.
        GL11.glColor4f(r, g, b, a);
        GL11.glVertex2i(0, 0);
        GL11.glVertex2i(dw, 0);
        GL11.glColor4f(r, g, b, 0.0f);
        GL11.glVertex2i(dw, inset);
        GL11.glVertex2i(0, inset);
        GL11.glColor4f(r, g, b, 0.0f);
        GL11.glVertex2i(0, dh - inset);
        GL11.glVertex2i(dw, dh - inset);
        GL11.glColor4f(r, g, b, a);
        GL11.glVertex2i(dw, dh);
        GL11.glVertex2i(0, dh);
        // Left and right.
        GL11.glColor4f(r, g, b, a);
        GL11.glVertex2i(0, 0);
        GL11.glVertex2i(0, dh);
        GL11.glColor4f(r, g, b, 0.0f);
        GL11.glVertex2i(inset, dh);
        GL11.glVertex2i(inset, 0);
        GL11.glColor4f(r, g, b, 0.0f);
        GL11.glVertex2i(dw - inset, 0);
        GL11.glVertex2i(dw - inset, dh);
        GL11.glColor4f(r, g, b, a);
        GL11.glVertex2i(dw, dh);
        GL11.glVertex2i(dw, 0);
        GL11.glEnd();
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        GL11.glShadeModel(GL11.GL_FLAT);
    }

    private static void drawHeightLimitHud(ave mc) {
        textScratch.setLength(0);
        textScratch.append("Height Limit: ").append(heightLimit);
        if (heightLimitName != null && !heightLimitName.isEmpty()) {
            textScratch.append(" - ").append(heightLimitName);
        }
        String label = textScratch.toString();
        int w = mc.k.a(label);
        int h = mc.k.a + 4;
        int x = 4;
        int y = 4;
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glDisable(GL11.GL_DEPTH_TEST);
        GL11.glColor4f(0.0f, 0.0f, 0.0f, 0.55f);
        GL11.glBegin(GL11.GL_QUADS);
        GL11.glVertex2i(x, y);
        GL11.glVertex2i(x, y + h);
        GL11.glVertex2i(x + w + 6, y + h);
        GL11.glVertex2i(x + w + 6, y);
        GL11.glEnd();
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        mc.k.a(label, x + 3.0f, y + 2.0f, 0xFFFF6666, true);
    }

    // ---- Apollo per-entity overlays (entity hook) -------------------------------------------

    /** True when any Apollo entity-keyed store has an entry for this UUID (or it is TNT). */
    private static boolean hasApolloEntityData(String uuid, pk entity) {
        return (glowCount > 0 && hasGlow(uuid))
                || (tntCount > 0 && getTntCountdown(uuid) >= 0)
                || entity instanceof vj
                || (overrideCount > 0 && (hasColoredFire(uuid) || isRainbowSheep(uuid)
                        || isFlipped(uuid)));
    }

    /**
     * One entity's Apollo overlays, called from {@link #onEntityRender} with the game's world
     * matrix active and the entity's camera-relative position.
     */
    private static void drawApolloEntityOverlay(String uuid, pk entity, double x, double y,
            double z) {
        GL11.glDisable(GL11.GL_LIGHTING);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glDepthMask(false);
        if (hasGlow(uuid) && !modelHookRecent()) {
            drawGlowBox(x, y, z, glowColorOrWhite(uuid));
        }
        if (hasColoredFire(uuid)) {
            drawColoredFire(getColoredFire(uuid), x, y, z);
        }
        if (isRainbowSheep(uuid) && !(entity instanceof tv)) {
            drawRainbowBox(uuid, x, y, z);
        }
        drawTntCountdown(uuid, entity, x, y, z);
        GL11.glDepthMask(true);
    }

    /** Glow ARGB, white for the artifact's "no colour" sentinel. */
    private static int glowColorOrWhite(String uuid) {
        int color = getGlowColor(uuid);
        return color == Integer.MIN_VALUE ? 0xFFFFFFFF : color;
    }

    /**
     * Expanded-box glow outline fallback. Used only when the framebuffer has no stencil
     * bits or the model hook ({@link #applyModelRender}) is not armed: the stencil path in
     * that hook draws the real silhouette outline.
     */
    private static void drawGlowBox(double x, double y, double z, int color) {
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_DEPTH_TEST);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE);
        GL11.glLineWidth(2.0f);
        drawBoxEdges(x - 0.38, y - 0.05, z - 0.38, x + 0.38, y + 1.85, z + 0.38, color);
        GL11.glLineWidth(1.0f);
    }

    /** Additive tinted flame billboard (two crossed tapered quads) at the entity's feet. */
    private static void drawColoredFire(int color, double x, double y, double z) {
        float r = colorR(color);
        float g = colorG(color);
        float b = colorB(color);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE);
        GL11.glBegin(GL11.GL_QUADS);
        for (int plane = 0; plane < 2; plane++) {
            double ax = plane == 0 ? 0.35 : 0.0;
            double az = plane == 0 ? 0.0 : 0.35;
            GL11.glColor4f(r, g, b, 0.55f);
            GL11.glVertex3d(x - ax, y, z - az);
            GL11.glVertex3d(x + ax, y, z + az);
            GL11.glColor4f(r, g, b, 0.0f);
            GL11.glVertex3d(x + ax * 0.25, y + 1.1, z + az * 0.25);
            GL11.glVertex3d(x - ax * 0.25, y + 1.1, z - az * 0.25);
        }
        GL11.glEnd();
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
    }

    /** Hue-cycling box around a rainbow sheep (the wool tint itself is a model-hook job). */
    private static void drawRainbowBox(String uuid, double x, double y, double z) {
        int hue = (int) (((System.currentTimeMillis() / 8L) + (uuid.hashCode() & 0xFF)) % 360L);
        int color = 0xFF000000 | hsvToRgb(hue, 1.0f, 1.0f);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glLineWidth(2.0f);
        drawBoxEdges(x - 0.5, y, z - 0.5, x + 0.5, y + 1.4, z + 0.5, color);
        GL11.glLineWidth(1.0f);
    }

    /**
     * Integer fuse count above the entity, billboarded, colour green -> red as it burns.
     * Prefers the pushed {@link #setTntCountdown} value and falls back to the vanilla
     * {@code EntityTNTPrimed.fuse} int ({@code vj.a}) so TNT counts down with no push at all.
     */
    private static void drawTntCountdown(String uuid, pk entity, double x, double y, double z) {
        int ticks = getTntCountdown(uuid);
        if (ticks < 0 && entity instanceof vj) {
            ticks = ((vj) entity).a;
        }
        if (ticks < 0) {
            return;
        }
        if (ticks > TNT_MAX_TICKS) {
            ticks = TNT_MAX_TICKS;
        }
        ave mc = ave.A();
        if (mc == null || mc.k == null) {
            return;
        }
        String text = Integer.toString(ticks);
        float t = ticks / (float) TNT_MAX_TICKS;
        int red = (int) ((1.0f - t) * 255.0f);
        int green = (int) (t * 255.0f);
        int color = 0xFF000000 | (red << 16) | (green << 8);
        float yaw = activeRenderYaw(0.0f);
        float pitch = activeRenderPitch(0.0f);
        GL11.glPushMatrix();
        try {
            GL11.glTranslated(x, y + 1.5, z);
            applyBillboard(yaw, pitch);
            float f = HOLOGRAM_TEXT_SCALE * 2.0f * TNT_TEXT_SCALE;
            GL11.glScalef(-f, -f, f);
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            int w = mc.k.a(text);
            mc.k.a(text, -w / 2.0f, 0.0f, color, true);
        } finally {
            GL11.glPopMatrix();
        }
    }

    /** HSV (hue degrees, saturation/value 0..1) to 0x00RRGGBB; no allocation. */
    private static int hsvToRgb(float hue, float saturation, float value) {
        float h = (((hue % 360.0f) + 360.0f) % 360.0f) / 60.0f;
        int sector = ((int) Math.floor(h)) % 6;
        float frac = h - (float) Math.floor(h);
        float p = value * (1.0f - saturation);
        float q = value * (1.0f - saturation * frac);
        float t = value * (1.0f - saturation * (1.0f - frac));
        float r;
        float g;
        float b;
        switch (sector) {
            case 0:
                r = value;
                g = t;
                b = p;
                break;
            case 1:
                r = q;
                g = value;
                b = p;
                break;
            case 2:
                r = p;
                g = value;
                b = t;
                break;
            case 3:
                r = p;
                g = q;
                b = value;
                break;
            case 4:
                r = t;
                g = p;
                b = value;
                break;
            default:
                r = value;
                g = p;
                b = q;
                break;
        }
        int ri = (int) (r * 255.0f);
        int gi = (int) (g * 255.0f);
        int bi = (int) (b * 255.0f);
        return (ri << 16) | (gi << 8) | bi;
    }

    // ---- Model / nametag hook helpers (called from the agent's Hooks) ----------------------
    //
    // These are the render-side halves of the Apollo passes that cannot run inside the
    // entity dispatcher hook. Bind them as public static callbacks exactly like
    // Hooks.onRenderLiving:
    //
    //   bbj#a(Lpk;FFFFFF)V (ModelBase.render) head:
    //       OjbsWorld.applyModelRender(model, entity, f0, f1, f2, f3, f4, f5);
    //   bbj#a(Lpk;FFFFFF)V return:
    //       OjbsWorld.restoreModelRender(model, entity, f0, f1, f2, f3, f4, f5);
    //   bjl#b(Lpr;DDD)V (RendererLivingEntity.renderName) head, cancellable=true:
    //       return OjbsWorld.renderNametagOverride(entity, x, y, z);
    //
    // bbr (ModelPlayer) overrides the same render method: arm the identical rule on
    // bbr#a(Lpk;FFFFFF)V when the model hook must also cover the player model. Any other
    // ModelBase.render method (ModelQuadruped, ModelCreeper, ModelSheep1/2, ...) can take
    // the same two rules for glow and flip; limb masks only apply to ModelBiped. The
    // two-argument forms (applyLimbMasks(model), restoreLimbMasks(model)) are the
    // limb-only subset if the full pair is not wanted.

    /**
     * Resolves the 1.8.9 pose reflection handles once: {@code pr.aK/aL} (head yaw
     * current/previous), {@code pr.aI/aJ} (render yaw offset current/previous),
     * {@code pk.z/B} (head pitch current/previous), {@code bet.l()} (player skin type) and
     * {@code bmz.b(UUID)} (default skin type). Every handle fails independently; a missing
     * one leaves its getter on the fail-closed default.
     */
    private static void resolvePoseHandles() {
        if (poseHandlesTried) {
            return;
        }
        poseHandlesTried = true;
        headYawField = fieldOrNull(pr.class, "aK");
        prevHeadYawField = fieldOrNull(pr.class, "aL");
        renderYawOffsetField = fieldOrNull(pr.class, "aI");
        prevRenderYawOffsetField = fieldOrNull(pr.class, "aJ");
        headPitchField = fieldOrNull(pk.class, "z");
        prevHeadPitchField = fieldOrNull(pk.class, "B");
        skinTypeMethod = methodOrNull(bet.class, "l");
        defaultSkinTypeMethod = methodOrNull(bmz.class, "b", UUID.class);
    }

    private static Field fieldOrNull(Class<?> owner, String name) {
        try {
            Field field = owner.getDeclaredField(name);
            field.setAccessible(true);
            return field;
        } catch (Throwable t) {
            return null;
        }
    }

    private static Method methodOrNull(Class<?> owner, String name, Class<?>... params) {
        try {
            Method method = owner.getDeclaredMethod(name, params);
            method.setAccessible(true);
            return method;
        } catch (Throwable t) {
            return null;
        }
    }

    /** One float field read; the fallback when the handle is missing or the read fails. */
    private static float readFloat(Field field, Object target, float fallback) {
        if (field == null || target == null) {
            return fallback;
        }
        try {
            float value = field.getFloat(target);
            return isFinite(value) ? value : fallback;
        } catch (Throwable t) {
            return fallback;
        }
    }

    /** Vanilla RendererLivingEntity.interpolateRotation: shortest-arc lerp in degrees. */
    private static float interpolateRotation(float prev, float current, float partialTicks) {
        float delta = current - prev;
        while (delta < -180.0f) {
            delta += 360.0f;
        }
        while (delta >= 180.0f) {
            delta -= 360.0f;
        }
        return prev + partialTicks * delta;
    }

    /**
     * Net head yaw in degrees for the head model: interpolated
     * {@code rotationYawHead - renderYawOffset}, wrapped to -180..180. This is vanilla's
     * {@code netHeadYaw} (ModelBiped's head {@code rotateAngleY}) and the {@code head_yaw}
     * of the agent's {@code render_scene::ModelPoseInputs}. Returns 0 for non-living
     * entities or when the reflected fields are unreadable.
     */
    public static float getHeadYaw(Object entity) {
        return getHeadYaw(entity, 1.0f);
    }

    /** {@link #getHeadYaw(Object)} interpolated by partial ticks, like the model render. */
    public static float getHeadYaw(Object entity, float partialTicks) {
        if (!(entity instanceof pr)) {
            return 0.0f;
        }
        resolvePoseHandles();
        float pt = isFinite(partialTicks) ? clamp(partialTicks, 0.0f, 1.0f) : 1.0f;
        float head = interpolateRotation(readFloat(prevHeadYawField, entity, 0.0f),
                readFloat(headYawField, entity, 0.0f), pt);
        float body = interpolateRotation(readFloat(prevRenderYawOffsetField, entity, 0.0f),
                readFloat(renderYawOffsetField, entity, 0.0f), pt);
        float net = head - body;
        net = net % 360.0f;
        if (net >= 180.0f) {
            net -= 360.0f;
        } else if (net < -180.0f) {
            net += 360.0f;
        }
        return isFinite(net) ? net : 0.0f;
    }

    /**
     * Head pitch in degrees (positive looks down), clamped to -90..90: the interpolated
     * {@code rotationPitch}, vanilla's {@code headPitch} and the {@code head_pitch} of the
     * agent's {@code ModelPoseInputs}. Returns 0 when unreadable.
     */
    public static float getHeadPitch(Object entity) {
        return getHeadPitch(entity, 1.0f);
    }

    /** {@link #getHeadPitch(Object)} interpolated by partial ticks. */
    public static float getHeadPitch(Object entity, float partialTicks) {
        if (!(entity instanceof pk)) {
            return 0.0f;
        }
        resolvePoseHandles();
        float pt = isFinite(partialTicks) ? clamp(partialTicks, 0.0f, 1.0f) : 1.0f;
        float prev = readFloat(prevHeadPitchField, entity, 0.0f);
        float current = readFloat(headPitchField, entity, 0.0f);
        float pitch = prev + (current - prev) * pt;
        if (!isFinite(pitch)) {
            return 0.0f;
        }
        return pitch < -90.0f ? -90.0f : (pitch > 90.0f ? 90.0f : pitch);
    }

    /**
     * True when the player entity carries a slim (Alex, 3-pixel arm) skin: the live
     * {@code AbstractClientPlayer} skin type, falling back to the UUID default skin.
     * The agent surfaces this as {@code ModelPoseInputs::slim} / {@code query.is_slim_model}.
     */
    public static boolean isSlimModel(Object entity) {
        resolvePoseHandles();
        if (skinTypeMethod != null && entity instanceof bet) {
            try {
                Object value = skinTypeMethod.invoke(entity);
                if (value instanceof String) {
                    return "slim".equalsIgnoreCase(((String) value).trim());
                }
            } catch (Throwable ignored) {
            }
        }
        if (defaultSkinTypeMethod != null && entity instanceof pk) {
            String uuid = uuidOf((pk) entity);
            if (uuid != null) {
                try {
                    Object value = defaultSkinTypeMethod.invoke(null, UUID.fromString(uuid));
                    if (value instanceof String) {
                        return "slim".equalsIgnoreCase(((String) value).trim());
                    }
                } catch (Throwable ignored) {
                }
            }
        }
        return false;
    }

    /**
     * Entity pose inputs in one call, the Java side of the agent's
     * {@code render_scene::ModelPoseInputs}: index 0 = head yaw degrees (-180..180),
     * index 1 = head pitch degrees (-90..90, positive down), index 2 = 1 when slim.
     * One 3-element array per call; the caller owns it. Never throws.
     */
    public static float[] getModelPoseInputs(Object entity) {
        return getModelPoseInputs(entity, 1.0f);
    }

    /** {@link #getModelPoseInputs(Object)} with partial-tick interpolation. */
    public static float[] getModelPoseInputs(Object entity, float partialTicks) {
        return new float[] {
            getHeadYaw(entity, partialTicks),
            getHeadPitch(entity, partialTicks),
            isSlimModel(entity) ? 1.0f : 0.0f
        };
    }

    /** Entity whose model is being rendered; refreshed by the entity hook and applyModelRender. */
    private static Object modelEntity;

    /** Set while the outline pass re-renders the model so the hook cannot recurse. */
    private static boolean modelOutlinePass;

    /** LIFO of model-hook saves (bounded; a balanced head/return pair never exceeds 2). */
    private static final int MODEL_STACK = 8;
    private static final Object[] modelStackModel = new Object[MODEL_STACK];
    private static final int[] modelStackMask = new int[MODEL_STACK];
    private static final boolean[] modelStackFlip = new boolean[MODEL_STACK];
    /**
     * Which callback pushed each entry: the limb pair ({@code applyLimbMasks}) or the full
     * model-render pair ({@code applyModelRender}). When both pairs are armed on the same
     * {@code bbj#a} method the model-render entry owns the push and the limb callbacks
     * no-op against it, so one model render costs one stack slot instead of two
     * ({@link #modelStackDepth} is the counter that decides this).
     */
    private static final int[] modelStackOwner = new int[MODEL_STACK];
    private static final int OWNER_LIMB_MASKS = 0;
    private static final int OWNER_MODEL_RENDER = 1;
    private static int modelStackDepth;

    // ModelBiped parts in bbj field order e..k (e head, f headwear, g body, h right arm,
    // i left arm, j right leg, k left leg).
    private static final int MODEL_PART_HEAD = 1;
    private static final int MODEL_PART_HEADWEAR = 1 << 1;
    private static final int MODEL_PART_BODY = 1 << 2;
    private static final int MODEL_PART_RIGHT_ARM = 1 << 3;
    private static final int MODEL_PART_LEFT_ARM = 1 << 4;
    private static final int MODEL_PART_RIGHT_LEG = 1 << 5;
    private static final int MODEL_PART_LEFT_LEG = 1 << 6;

    /**
     * Armour-layer identity: {@code bkx.a()} builds the two armour models as
     * {@code new bbj(0.5f)} (leggings) and {@code new bbj(1.0f)} (helmet/chestplate/boots);
     * the player body model is {@code bbj(0.0f)} / {@code ModelPlayer(0.0f)}. The
     * constructor inflation is the only per-instance identity the render callback carries,
     * so the layer is classified from the head box size (base 8 + 2 * inflation).
     */
    private static final float MODEL_HEAD_BOX_SIZE = 8.0f;
    private static final float MODEL_INFLATE_LEGGINGS_MIN = 0.2f;
    private static final float MODEL_INFLATE_ARMOR_MIN = 0.75f;

    /** Last time the model hook ran; the glow box fallback returns when this goes stale. */
    private static long lastModelHookNanos;
    private static final long MODEL_HOOK_FRESH_NANOS = 250000000L;

    /** Stencil availability (queried once on the render thread) and the outline save. */
    private static boolean stencilChecked;
    private static boolean stencilAvailable;
    private static boolean outlineActive;
    private static Object outlineEntity;
    private static final float[] outlineArgs = new float[6];
    private static int outlineColor;

    /** Rainbow sheep: fleece colour saved before the first tint, restored when it clears. */
    private static final String[] sheepSavedUuid = new String[MAX_OVERRIDE_ENTRIES];
    private static final Object[] sheepSavedColor = new Object[MAX_OVERRIDE_ENTRIES];
    private static int sheepSavedCount;

    /**
     * One model render's Apollo model pass: limb masks, the 180-degree flip and the stencil
     * glow silhouette setup. Call at the head of {@code ModelBase.render}; pair it with
     * {@link #restoreModelRender(Object)} at the method's return. Never throws.
     *
     * <p>Glow: this pair is the stencil owner. The limb pair
     * ({@link #applyLimbMasks(Object, Object)} / {@link #restoreLimbMasks(Object)}) receives
     * no pose floats, so it cannot re-render the model for the outline and never starts the
     * stencil; when both pairs are armed on the same method the limb callbacks no-op
     * against this entry (coordinated through {@link #modelStackDepth} and the entry
     * owner). Until a rule arms this pair the entity overlay keeps the expanded-box
     * silhouette fallback.
     */
    public static void applyModelRender(Object model, Object entity, float f0, float f1,
            float f2, float f3, float f4, float f5) {
        if (modelOutlinePass || modelStackDepth >= MODEL_STACK) {
            return;
        }
        if (entity != null) {
            modelEntity = entity;
        }
        int saved = model instanceof bbj ? visibleBits((bbj) model) : 0;
        boolean flip = entity instanceof pk && isFlipped(uuidOf((pk) entity));
        pushModelEntry(model, saved, flip, OWNER_MODEL_RENDER);
        if (model instanceof bbj) {
            int hide = limbHideBits(model, entity);
            if (hide != 0) {
                setVisibleBits((bbj) model, saved & ~hide);
            }
        }
        if (flip) {
            float height = ((pk) entity).K;
            if (!(height > 0.1f) || height > 8.0f) {
                height = 1.8f;
            }
            GL11.glPushMatrix();
            // y' = height - y: translate up by the height, then rotate 180 about X.
            GL11.glTranslatef(0.0f, height, 0.0f);
            GL11.glRotatef(180.0f, 1.0f, 0.0f, 0.0f);
        }
        if (entity instanceof pk && hasGlow(uuidOf((pk) entity))) {
            lastModelHookNanos = System.nanoTime();
            if (stencilAvailable()) {
                beginStencil();
                outlineActive = true;
                outlineEntity = entity;
                outlineColor = glowColorOrWhite(uuidOf((pk) entity));
                outlineArgs[0] = f0;
                outlineArgs[1] = f1;
                outlineArgs[2] = f2;
                outlineArgs[3] = f3;
                outlineArgs[4] = f4;
                outlineArgs[5] = f5;
            } else {
                // No stencil attachment on this framebuffer: draw the scaled silhouette
                // before the real model; the real model overdraws its interior.
                drawPrepassOutline(model, entity, f0, f1, f2, f3, f4, f5);
            }
        }
    }

    /**
     * Pairs with {@link #applyModelRender}: draws the stencil silhouette outline (when one was
     * set up), undoes the flip and restores the limb visibility. Never throws.
     */
    public static void restoreModelRender(Object model) {
        if (modelOutlinePass) {
            return;
        }
        if (outlineActive) {
            outlineActive = false;
            drawStencilOutline(model);
        }
        popModelEntry(model);
    }

    /**
     * Full-argument return shape (the transformer's return callback receives every target
     * argument); entity and the six model floats are ignored.
     */
    public static void restoreModelRender(Object model, Object entity, float f0, float f1,
            float f2, float f3, float f4, float f5) {
        restoreModelRender(model);
    }

    /** One model-hook save: the model identity, its saved part bits and whether it flipped. */
    private static void pushModelEntry(Object model, int savedMask, boolean flip, int owner) {
        int top = modelStackDepth;
        modelStackModel[top] = model;
        modelStackMask[top] = savedMask;
        modelStackFlip[top] = flip;
        modelStackOwner[top] = owner;
        modelStackDepth++;
    }

    /** Undoes the top model-hook save: flip matrix first, then the saved part bits. */
    private static void popModelEntry(Object model) {
        if (modelStackDepth == 0) {
            return;
        }
        int top = modelStackDepth - 1;
        if (modelStackFlip[top]) {
            GL11.glPopMatrix();
            modelStackFlip[top] = false;
        }
        if (modelStackModel[top] == model && model instanceof bbj) {
            setVisibleBits((bbj) model, modelStackMask[top]);
        }
        modelStackModel[top] = null;
        modelStackOwner[top] = OWNER_LIMB_MASKS;
        modelStackDepth--;
    }

    /**
     * Constructor inflation of one {@code ModelBiped} instance, read from the head part's
     * first box ({@code bct.l -> bcr.d - bcr.a}, base 8). 0 for the body model, 0.5 for the
     * leggings layer, 1.0 for the helmet/chestplate/boots layer; any unreadable value is 0
     * (treated as the body model).
     */
    private static float modelInflate(Object model) {
        if (!(model instanceof bbj)) {
            return 0.0f;
        }
        try {
            bct head = ((bbj) model).e;
            if (head == null || head.l == null || head.l.isEmpty()) {
                return 0.0f;
            }
            bcr box = head.l.get(0);
            if (box == null) {
                return 0.0f;
            }
            float size = box.d - box.a;
            if (!isFinite(size) || size <= MODEL_HEAD_BOX_SIZE) {
                return 0.0f;
            }
            float inflate = (size - MODEL_HEAD_BOX_SIZE) * 0.5f;
            return inflate > 4.0f ? 4.0f : inflate;
        } catch (Throwable t) {
            return 0.0f;
        }
    }

    /**
     * Hidden-part bits for one model render, in {@link #MODEL_PART_HEAD} order. The body
     * model follows the six Apollo body parts; the armour layers follow the four armour
     * pieces on the parts each layer actually draws (bkx slot mapping: helmet 4 = head and
     * headwear, chestplate 3 = body + arms, leggings 2 = body + legs on the 0.5 model,
     * boots 1 = legs). A hidden body part also hides the armour covering it, so the two
     * masks cannot leave a floating helmet on a hidden head.
     */
    private static int limbHideBits(Object model, Object entity) {
        if (!(entity instanceof pk)) {
            return 0;
        }
        int mask = getLimbMask(uuidOf((pk) entity));
        if (mask == 0) {
            return 0;
        }
        int hide = 0;
        float inflate = modelInflate(model);
        if (inflate >= MODEL_INFLATE_ARMOR_MIN) {
            if ((mask & (ARMOR_PIECE_HELMET | BODY_PART_HEAD)) != 0) {
                hide |= MODEL_PART_HEAD | MODEL_PART_HEADWEAR;
            }
            if ((mask & (ARMOR_PIECE_CHESTPLATE | BODY_PART_TORSO)) != 0) {
                hide |= MODEL_PART_BODY;
            }
            if ((mask & (ARMOR_PIECE_CHESTPLATE | BODY_PART_RIGHT_ARM)) != 0) {
                hide |= MODEL_PART_RIGHT_ARM;
            }
            if ((mask & (ARMOR_PIECE_CHESTPLATE | BODY_PART_LEFT_ARM)) != 0) {
                hide |= MODEL_PART_LEFT_ARM;
            }
            if ((mask & (ARMOR_PIECE_BOOTS | BODY_PART_RIGHT_LEG)) != 0) {
                hide |= MODEL_PART_RIGHT_LEG;
            }
            if ((mask & (ARMOR_PIECE_BOOTS | BODY_PART_LEFT_LEG)) != 0) {
                hide |= MODEL_PART_LEFT_LEG;
            }
        } else if (inflate >= MODEL_INFLATE_LEGGINGS_MIN) {
            if ((mask & (ARMOR_PIECE_LEGGINGS | BODY_PART_TORSO)) != 0) {
                hide |= MODEL_PART_BODY;
            }
            if ((mask & (ARMOR_PIECE_LEGGINGS | BODY_PART_RIGHT_LEG)) != 0) {
                hide |= MODEL_PART_RIGHT_LEG;
            }
            if ((mask & (ARMOR_PIECE_LEGGINGS | BODY_PART_LEFT_LEG)) != 0) {
                hide |= MODEL_PART_LEFT_LEG;
            }
        } else {
            if ((mask & BODY_PART_HEAD) != 0) {
                hide |= MODEL_PART_HEAD | MODEL_PART_HEADWEAR;
            }
            if ((mask & BODY_PART_TORSO) != 0) {
                hide |= MODEL_PART_BODY;
            }
            if ((mask & BODY_PART_RIGHT_ARM) != 0) {
                hide |= MODEL_PART_RIGHT_ARM;
            }
            if ((mask & BODY_PART_LEFT_ARM) != 0) {
                hide |= MODEL_PART_LEFT_ARM;
            }
            if ((mask & BODY_PART_RIGHT_LEG) != 0) {
                hide |= MODEL_PART_RIGHT_LEG;
            }
            if ((mask & BODY_PART_LEFT_LEG) != 0) {
                hide |= MODEL_PART_LEFT_LEG;
            }
        }
        return hide;
    }

    /**
     * Hides the {@code ModelRenderer} parts masked for the entity and saves their previous
     * visibility. Body parts map onto the body model, armour pieces onto the armour layers
     * (see {@link #limbHideBits(Object, Object)}). Returns false when the model is not a
     * {@code ModelBiped} or the bounded save stack is full (nothing is hidden then). Pair
     * with {@link #restoreLimbMasks(Object)}.
     *
     * <p>When the full model-render pair already owns the top save for this model (both
     * pairs armed on the same method), this is a no-op: the masks were applied by
     * {@link #applyModelRender} and are restored by {@link #restoreModelRender}.
     */
    public static boolean applyLimbMasks(Object model) {
        return applyLimbMasks(model, modelEntity);
    }

    /** {@link #applyLimbMasks(Object)} with the entity supplied by the callback. */
    public static boolean applyLimbMasks(Object model, Object entity) {
        if (!(model instanceof bbj) || modelStackDepth >= MODEL_STACK) {
            return false;
        }
        if (modelStackDepth > 0 && modelStackModel[modelStackDepth - 1] == model
                && modelStackOwner[modelStackDepth - 1] == OWNER_MODEL_RENDER) {
            return true;
        }
        bbj biped = (bbj) model;
        int saved = visibleBits(biped);
        pushModelEntry(model, saved, false, OWNER_LIMB_MASKS);
        int hide = limbHideBits(model, entity);
        if (hide != 0) {
            setVisibleBits(biped, saved & ~hide);
        }
        return true;
    }

    /** Restores the part visibility saved by the matching {@link #applyLimbMasks(Object)}. */
    public static void restoreLimbMasks(Object model) {
        if (modelStackDepth > 0 && modelStackModel[modelStackDepth - 1] == model
                && modelStackOwner[modelStackDepth - 1] == OWNER_MODEL_RENDER) {
            return;
        }
        popModelEntry(model);
    }

    /** Seven ModelRenderer parts as a bit mask in {@link #MODEL_PART_HEAD}-style order. */
    private static int visibleBits(bbj model) {
        int bits = 0;
        if (model.e != null && model.e.j) {
            bits |= MODEL_PART_HEAD;
        }
        if (model.f != null && model.f.j) {
            bits |= MODEL_PART_HEADWEAR;
        }
        if (model.g != null && model.g.j) {
            bits |= MODEL_PART_BODY;
        }
        if (model.h != null && model.h.j) {
            bits |= MODEL_PART_RIGHT_ARM;
        }
        if (model.i != null && model.i.j) {
            bits |= MODEL_PART_LEFT_ARM;
        }
        if (model.j != null && model.j.j) {
            bits |= MODEL_PART_RIGHT_LEG;
        }
        if (model.k != null && model.k.j) {
            bits |= MODEL_PART_LEFT_LEG;
        }
        return bits;
    }

    private static void setVisibleBits(bbj model, int bits) {
        if (model.e != null) {
            model.e.j = (bits & MODEL_PART_HEAD) != 0;
        }
        if (model.f != null) {
            model.f.j = (bits & MODEL_PART_HEADWEAR) != 0;
        }
        if (model.g != null) {
            model.g.j = (bits & MODEL_PART_BODY) != 0;
        }
        if (model.h != null) {
            model.h.j = (bits & MODEL_PART_RIGHT_ARM) != 0;
        }
        if (model.i != null) {
            model.i.j = (bits & MODEL_PART_LEFT_ARM) != 0;
        }
        if (model.j != null) {
            model.j.j = (bits & MODEL_PART_RIGHT_LEG) != 0;
        }
        if (model.k != null) {
            model.k.j = (bits & MODEL_PART_LEFT_LEG) != 0;
        }
    }

    // ---- Stencil glow silhouette -----------------------------------------------------------

    /** True when the current framebuffer has stencil bits (queried once, never throws). */
    private static boolean stencilAvailable() {
        if (!stencilChecked) {
            stencilChecked = true;
            try {
                ensureBuffers();
                intBuf.clear();
                GL11.glGetInteger(GL11.GL_STENCIL_BITS, intBuf);
                stencilAvailable = intBuf.get(0) > 0;
            } catch (Throwable t) {
                stencilAvailable = false;
            }
        }
        return stencilAvailable;
    }

    /** True when the model hook ran recently enough that its stencil outline is live. */
    private static boolean modelHookRecent() {
        long last = lastModelHookNanos;
        return last != 0L && System.nanoTime() - last < MODEL_HOOK_FRESH_NANOS;
    }

    /** Enables stencil writes: the entity model drawn after the head hook fills ref=1. */
    private static void beginStencil() {
        GL11.glEnable(GL11.GL_STENCIL_TEST);
        GL11.glStencilMask(0xFF);
        GL11.glClearStencil(0);
        GL11.glClear(GL11.GL_STENCIL_BUFFER_BIT);
        GL11.glStencilFunc(GL11.GL_ALWAYS, 1, 0xFF);
        GL11.glStencilOp(GL11.GL_KEEP, GL11.GL_KEEP, GL11.GL_REPLACE);
    }

    /** Disables stencil test and clears the buffer for the next entity. */
    private static void endStencil() {
        try {
            GL11.glStencilMask(0xFF);
            GL11.glDisable(GL11.GL_STENCIL_TEST);
            GL11.glClearStencil(0);
            GL11.glClear(GL11.GL_STENCIL_BUFFER_BIT);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        } catch (Throwable ignored) {
        }
    }

    /**
     * The outline half of the stencil pass: re-renders the model scaled up with
     * {@code GL_NOTEQUAL} against ref 1, so only the halo outside the silhouette lands.
     * The re-render runs with {@link #modelOutlinePass} set, so the hook does not recurse.
     */
    private static void drawStencilOutline(Object model) {
        if (!(model instanceof bbo) || !(outlineEntity instanceof pk)) {
            endStencil();
            return;
        }
        modelOutlinePass = true;
        try {
            GL11.glStencilFunc(GL11.GL_NOTEQUAL, 1, 0xFF);
            GL11.glStencilOp(GL11.GL_KEEP, GL11.GL_KEEP, GL11.GL_KEEP);
            GL11.glStencilMask(0x00);
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glDisable(GL11.GL_LIGHTING);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glColor4f(colorR(outlineColor), colorG(outlineColor), colorB(outlineColor),
                    colorA(outlineColor) * 0.85f);
            GL11.glPushMatrix();
            try {
                GL11.glScalef(1.045f, 1.045f, 1.045f);
                ((bbo) model).a((pk) outlineEntity, outlineArgs[0], outlineArgs[1],
                        outlineArgs[2], outlineArgs[3], outlineArgs[4], outlineArgs[5]);
            } finally {
                GL11.glPopMatrix();
            }
        } finally {
            modelOutlinePass = false;
            endStencil();
        }
    }

    /**
     * Stencil-less silhouette outline: re-renders the model scaled up in the glow colour
     * before the real model draws. The real model then overdraws the interior, so only the
     * halo around the silhouette survives. Depth writes stay off so the following real
     * model is not depth-rejected by its own prepass.
     */
    private static void drawPrepassOutline(Object model, Object entity, float f0, float f1,
            float f2, float f3, float f4, float f5) {
        if (!(model instanceof bbo) || !(entity instanceof pk)) {
            return;
        }
        modelOutlinePass = true;
        GL11.glPushAttrib(GL11.GL_ALL_ATTRIB_BITS);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        try {
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glDisable(GL11.GL_LIGHTING);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glDepthMask(false);
            int color = glowColorOrWhite(uuidOf((pk) entity));
            GL11.glColor4f(colorR(color), colorG(color), colorB(color), colorA(color) * 0.85f);
            GL11.glScalef(1.045f, 1.045f, 1.045f);
            ((bbo) model).a((pk) entity, f0, f1, f2, f3, f4, f5);
        } finally {
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPopMatrix();
            GL11.glPopAttrib();
            modelOutlinePass = false;
        }
    }

    // ---- Rainbow sheep fleece --------------------------------------------------------------

    /**
     * Rotates a sheep's fleece colour while its UUID carries the rainbow-sheep override.
     * 1.8.9 keeps the fleece colour in the entity data watcher (there is no dedicated
     * field), so the tint goes through {@code EntitySheep#setFleeceColor}; the original
     * colour is saved on the first tint and restored by
     * {@link #restoreRainbowSheep(tv, String)} once the override clears. The setter only
     * runs when the rotating index actually changes, so the data watcher is not marked
     * dirty every frame.
     */
    private static void applyRainbowSheep(tv sheep, String uuid) {
        if (sheep == null || uuid == null) {
            return;
        }
        int slot = indexOfKey(sheepSavedUuid, sheepSavedCount, uuid);
        if (slot < 0) {
            if (sheepSavedCount >= MAX_OVERRIDE_ENTRIES) {
                return;
            }
            slot = sheepSavedCount++;
            sheepSavedUuid[slot] = uuid;
            sheepSavedColor[slot] = sheep.cl();
        }
        zd[] colors = zd.values();
        int hue = (int) Math.floorMod(System.currentTimeMillis() / 60L + (uuid.hashCode() & 0xFF),
                (long) colors.length);
        try {
            if (sheep.cl() != colors[hue]) {
                sheep.b(colors[hue]);
            }
        } catch (Throwable ignored) {
        }
    }

    /** Restores the fleece colour saved for this UUID and drops the save. */
    private static void restoreRainbowSheep(tv sheep, String uuid) {
        if (sheep == null || uuid == null) {
            return;
        }
        int slot = indexOfKey(sheepSavedUuid, sheepSavedCount, uuid);
        if (slot < 0) {
            return;
        }
        Object saved = sheepSavedColor[slot];
        int last = sheepSavedCount - 1;
        sheepSavedUuid[slot] = sheepSavedUuid[last];
        sheepSavedColor[slot] = sheepSavedColor[last];
        sheepSavedUuid[last] = null;
        sheepSavedColor[last] = null;
        sheepSavedCount = last;
        if (saved instanceof zd) {
            try {
                sheep.b((zd) saved);
            } catch (Throwable ignored) {
            }
        }
    }

    // ---- Nametag override ------------------------------------------------------------------

    // Lunar Nametags world-space options (Nametags.java). Lunar applies them through its
    // nametag render event; the armed bjl#b(Lpr;DDD)V head hook is the same surface:
    //   cbhjesvgirkvpq(entity)  hide when the mod/global toggle is off, when F1 hiding is
    //                           on and the GUI is hidden, or when player tags are off
    //   qqoctxtbctwmpn(entity)  hide the local player's tag in F5 while riding/carrying
    //   aqwlqvdqarwlas()        background alpha = option * 0.25 on 1.8.9
    //   udtuywpahlyoys()        nametagShadow on the drawn text
    // The hide paths cancel vanilla outright (exact); opacity/shadow apply to the lines
    // this class draws (Apollo/HCF replacement tags), because vanilla's own tag body is
    // not reimplemented here. Values default to Lunar's and are settable at runtime.
    private static volatile boolean nametagEnabled = readBooleanProperty("ojbs.nametag.enabled", true);
    private static volatile boolean nametagPlayers = readBooleanProperty("ojbs.nametag.players", true);
    private static volatile boolean nametagHideInF1 = readBooleanProperty("ojbs.nametag.hideInF1", false);
    private static volatile boolean nametagHideF5Passengers =
            readBooleanProperty("ojbs.nametag.hideF5Passengers", false);
    private static volatile boolean nametagShadow = readBooleanProperty("ojbs.nametag.shadow", false);
    private static volatile float nametagBackgroundOpacity =
            clamp(readFloatProperty("ojbs.nametag.backgroundOpacity", 1.0f, 0.0f, 1.0f), 0.0f, 1.0f);

    /** Lunar "nametag" main toggle (default true): false cancels every nametag. */
    public static void setNametagEnabled(boolean enabled) {
        nametagEnabled = enabled;
    }

    /** Lunar player-nametag toggle (default true): false cancels player nametags only. */
    public static void setNametagPlayers(boolean show) {
        nametagPlayers = show;
    }

    /** Lunar hideNametagsInF1 (default false): hide nametags while the HUD is hidden. */
    public static void setNametagHideInF1(boolean hide) {
        nametagHideInF1 = hide;
    }

    /** Lunar hideNametagF5Passengers (default false): hide the local tag while riding. */
    public static void setNametagHideF5Passengers(boolean hide) {
        nametagHideF5Passengers = hide;
    }

    /** Lunar nametagShadow (default false): draw replacement nametag lines with shadow. */
    public static void setNametagShadow(boolean shadow) {
        nametagShadow = shadow;
    }

    /** Lunar nametagBackgroundOpacity (0..1, default 1): 0.25 alpha quad times this. */
    public static void setNametagBackgroundOpacity(float opacity) {
        nametagBackgroundOpacity = clamp(opacity, 0.0f, 1.0f);
    }

    /**
     * Nametag override for the agent's nametag hook. Call at the head of
     * {@code bjl#b(Lpr;DDD)V} (RendererLivingEntity.renderName) with {@code cancellable=true}
     * and return its value: true cancels the vanilla nametag. The UUID is resolved from the
     * player's GameProfile first (Apollo addresses player_uuid), then the entity's unique
     * id, and only canonical UUIDs are accepted. When the UUID has replacement lines this
     * draws them itself exactly like vanilla: same anchor (child and sneak offsets
     * included), camera billboard, 0.02666667 scale, one 0.25-alpha background quad per
     * line, the through-walls 0x20FFFFFF pass with depth off and the white pass with depth
     * on. NONE/HIDDEN cancels without drawing; an unknown UUID returns false and vanilla
     * keeps its line. Lunar's global/player/F1/F5 hides cancel every tag. The renderer
     * overload matches the {@code this=true} callback shape. Never throws.
     */
    public static boolean renderNametagOverride(Object entity, double x, double y, double z) {
        try {
            if (!(entity instanceof pk) || !isFinite(x) || !isFinite(y) || !isFinite(z)) {
                return false;
            }
            pk e = (pk) entity;
            ave mc = ave.A();
            // Minecraft.isGuiEnabled() plus the checks canRenderName already made: let
            // vanilla own the decision (and draw nothing) when any of them fails.
            if (mc == null || mc.k == null || mc.m != null) {
                return false;
            }
            if (mc.t != null && mc.t.aA) {
                // F1: vanilla draws no tag anyway; hideNametagsInF1 answers true if asked.
                return nametagHideInF1;
            }
            if (!nametagEnabled) {
                return true;
            }
            if (!nametagPlayers && e instanceof wn) {
                return true;
            }
            // pk.l / pk.m are riddenByEntity / ridingEntity (declaration order in pk).
            if (nametagHideF5Passengers && e == mc.h && (e.l != null || e.m != null)) {
                return true;
            }
            if (e.ax()) {
                return false;
            }
            if (mc.h != null && e == mc.h) {
                return false;
            }
            return drawNametagOverride(e, x, y, z);
        } catch (Throwable t) {
            return false;
        }
    }

    /** {@code this=true} shape: the renderer is unused, the entity drives the override. */
    public static boolean renderNametagOverride(Object renderer, Object entity, double x,
            double y, double z) {
        return renderNametagOverride(entity, x, y, z);
    }

    /**
     * Player identity key for a nametag entry, resolved in order: the GameProfile id
     * (what Apollo's player_uuid addresses), the entity's unique id, then a UUID or UUID
     * string passed directly. The value is validated and lowercased; unreadable input
     * returns null, which leaves the vanilla nametag in place.
     */
    private static String nametagUuidOf(Object entity) {
        if (entity == null) {
            return null;
        }
        if (entity instanceof UUID) {
            return normalizeUuid(((UUID) entity).toString());
        }
        if (entity instanceof pk) {
            pk e = (pk) entity;
            String key = uuidFromProfile(profileOf(e));
            if (key != null) {
                return key;
            }
            try {
                UUID id = e.aK();
                if (id != null) {
                    return normalizeUuid(id.toString());
                }
            } catch (Throwable ignored) {
            }
            return null;
        }
        if (entity instanceof String) {
            return normalizeUuid((String) entity);
        }
        return uuidFromProfile(entity);
    }

    private static String uuidFromProfile(Object profile) {
        if (profile == null) {
            return null;
        }
        resolveProfileHandles();
        if (profileGetId == null || !profileGetId.getDeclaringClass().isInstance(profile)) {
            return null;
        }
        try {
            Object id = profileGetId.invoke(profile);
            return id instanceof UUID ? normalizeUuid(((UUID) id).toString()) : null;
        } catch (Throwable t) {
            return null;
        }
    }

    /** Canonical lowercase UUID string, or null when the value is not one (bounded). */
    private static String normalizeUuid(String value) {
        if (value == null) {
            return null;
        }
        String trimmed = value.trim();
        if (trimmed.length() < 32 || trimmed.length() > 36) {
            return null;
        }
        try {
            UUID id = UUID.fromString(trimmed);
            if (!id.toString().equalsIgnoreCase(trimmed)) {
                return null;
            }
            return id.toString().toLowerCase(Locale.ROOT);
        } catch (IllegalArgumentException iae) {
            return null;
        }
    }

    private static boolean drawNametagOverride(pk entity, double x, double y, double z) {
        String uuid = nametagUuidOf(entity);
        if (uuid == null) {
            return false;
        }
        int visibility = getNametagVisibility(uuid);
        String[] lines = getNametagLines(uuid);
        boolean hide = visibility == NAMETAG_VISIBILITY_NONE
                || visibility == NAMETAG_VISIBILITY_HIDDEN;
        if (hide) {
            // A known UUID with NONE/HIDDEN always cancels vanilla, data or not.
            return true;
        }
        String name = nameOf(entity);
        String nameKey = name == null ? null : keyOf(cleanHcfText(name, MAX_HCF_PLAYER_CHARS));
        String hcfLine = hcfLineForEntity(entity, ave.A(), nameKey);
        String fallbackName = lines == null ? name : null;
        int lineCount = nametagDrawLineCount(lines, fallbackName, hcfLine);
        if (lineCount > MAX_NAMETAG_LINES + 1) {
            lineCount = MAX_NAMETAG_LINES + 1;
        }
        if (lineCount == 0) {
            // Unknown UUID (or a known one with no lines and no HCF line): let vanilla draw.
            return lines != null && indexOfKey(nametagUuid, nametagCount, keyOf(uuid)) >= 0;
        }
        // A known UUID with replacement lines or an HCF line always cancels vanilla, even
        // outside the distance range or without GL context.
        double range = entity.av() ? 32.0 : 64.0;
        if (!(x * x + y * y + z * z < range * range)) {
            return true;
        }
        ave mc = ave.A();
        if (mc == null || mc.k == null) {
            return true;
        }
        float yaw = activeRenderYaw(0.0f);
        float pitch = activeRenderPitch(0.0f);
        boolean sneaking = entity.av();
        float height = entity.K;
        if (!(height > 0.0f) || height > 8.0f) {
            height = 1.8f;
        }
        // Vanilla anchor: y + height + 0.5, minus half the height for child entities.
        boolean child = entity instanceof pr && ((pr) entity).j_();
        double anchorY = y + height + 0.5 - (child ? height / 2.0 : 0.0);
        GL11.glPushAttrib(GL11.GL_ALL_ATTRIB_BITS);
        ensureBuffers();
        intBuf.clear();
        GL11.glGetInteger(GL11.GL_MATRIX_MODE, intBuf);
        int prevMode = intBuf.get(0);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        try {
            GL11.glTranslated(x, anchorY, z);
            applyBillboard(yaw, pitch);
            GL11.glScalef(-NAMETAG_TEXT_SCALE, -NAMETAG_TEXT_SCALE, NAMETAG_TEXT_SCALE);
            if (sneaking) {
                // The sneak branch of renderName shifts the tag down a quarter block.
                GL11.glTranslatef(0.0f, NAMETAG_SNEAK_OFFSET, 0.0f);
            }
            GL11.glDisable(GL11.GL_LIGHTING);
            GL11.glDisable(GL11.GL_DEPTH_TEST);
            GL11.glDepthMask(false);
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glAlphaFunc(GL11.GL_GREATER, 0.1f);
            // Background quads, one per line, exactly the vanilla extents.
            float backgroundAlpha = 0.25f * nametagBackgroundOpacity;
            for (int i = 0; i < lineCount; i++) {
                String line = nametagDrawLineAt(i, lines, fallbackName, hcfLine);
                if (line == null || line.isEmpty()) {
                    continue;
                }
                drawTextBackground(mc.k.a(line) / 2, i * NAMETAG_LINE_PITCH, backgroundAlpha);
            }
            // Through-walls pass: vanilla draws the text at 0x20FFFFFF with the depth
            // test off, then enables depth and draws it again in white.
            GL11.glEnable(GL11.GL_TEXTURE_2D);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            for (int i = 0; i < lineCount; i++) {
                String line = nametagDrawLineAt(i, lines, fallbackName, hcfLine);
                if (line == null || line.isEmpty()) {
                    continue;
                }
                int w = mc.k.a(line);
                mc.k.a(line, -w / 2.0f, i * NAMETAG_LINE_PITCH, 0x20FFFFFF, nametagShadow);
            }
            GL11.glEnable(GL11.GL_DEPTH_TEST);
            GL11.glDepthMask(true);
            for (int i = 0; i < lineCount; i++) {
                String line = nametagDrawLineAt(i, lines, fallbackName, hcfLine);
                if (line == null || line.isEmpty()) {
                    continue;
                }
                int w = mc.k.a(line);
                mc.k.a(line, -w / 2.0f, i * NAMETAG_LINE_PITCH, 0xFFFFFFFF, nametagShadow);
            }
        } finally {
            GL11.glMatrixMode(GL11.GL_MODELVIEW);
            GL11.glPopMatrix();
            GL11.glMatrixMode(prevMode);
            GL11.glPopAttrib();
        }
        return true;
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
