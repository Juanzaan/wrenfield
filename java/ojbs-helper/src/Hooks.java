import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

import io.netty.channel.ChannelHandlerContext;
import org.lwjgl.input.Keyboard;

/**
 * Callback host for the declarative Lunar 1.8.9 patch rules
 * ({@code crates/ojbs-agent/patches/lunar-v1_8.rules}), defined at runtime as
 * {@code ojbs/Hooks}.
 *
 * <p>Every method here is a {@code public static} hook whose descriptor is derived by the
 * agent transformer from the target method and the rule mode (docs in
 * {@code crates/ojbs-agent/src/transformer.rs}):
 *
 * <ul>
 *   <li>{@code inject} (default): {@code (<target args>)V}</li>
 *   <li>{@code inject} + {@code cancellable=true} at {@code head}: {@code (<target args>)Z}</li>
 *   <li>{@code return}: {@code (<target args><ret>)<ret>}</li>
 * </ul>
 *
 * <p>{@code this=true} prepends the receiver, so every callback below takes the patched object
 * first. Nothing here may throw into the game: every game call and every reflection step sits
 * inside a {@code Throwable} guard, and a failure leaves the previous cached value (or the
 * value the callback was handed) in place.
 *
 * <p>What the hooks do: they copy state the client already has into bounded static fields so
 * other helper classes can query it without touching the game themselves - current screen,
 * world, entity, camera, partial ticks, HUD frame counter and the last packet/channel on each
 * side of the network. Each slot holds one reference or one capped string; nothing grows
 * without a cap. The getters live at the bottom under "Cached state getters".
 *
 * <p>Input hooks also feed the keybind capture path: {@link #armKeybindCapture(boolean)} arms
 * it, the next key or mouse click seen by {@code axu#a (CI)V} / {@code axu#a (III)V} fills the
 * captured fields, and {@link #consumeCapturedKeyCode()} drains them.
 *
 * <p>Threads: the network hooks ({@code bcy}, {@code ek}) run on Netty threads, everything else
 * on the client thread. Cached fields are volatile; the counters are telemetry and can lose an
 * increment under a race, never corrupt memory.
 *
 * <p>The source lives in the unnamed package because Java forbids a named package from
 * referencing the unnamed package, and 1.8.9's classes ({@code ave}, {@code avo}, ...) are
 * all unnamed. {@code build.ps1} relocates the compiled class file to
 * {@code out/ojbs/Hooks.class} (this_class renamed to {@code ojbs/Hooks}); the descriptors
 * are unchanged because {@code Lave;} means the same type from any package.
 *
 * <p>No nested classes: the helper loader embeds class files by name, so this file has to
 * compile to exactly one class file.
 */
public final class Hooks {

    /** Characters kept from a cached string (chat line, payload channel, packet name). */
    public static final int MAX_CACHED_TEXT = 256;
    /** Modifier bit for Shift in {@link #getCapturedModifiers()}. */
    public static final int MODIFIER_SHIFT = 1;
    /** Modifier bit for Ctrl in {@link #getCapturedModifiers()}. */
    public static final int MODIFIER_CTRL = 2;
    /** Modifier bit for Alt in {@link #getCapturedModifiers()}. */
    public static final int MODIFIER_ALT = 4;
    /** "No key" in LWJGL's key numbering. */
    public static final int KEY_NONE = 0;
    /** Escape's LWJGL key code; clears an armed capture to {@link #KEY_NONE}. */
    private static final int KEY_ESCAPE = 1;
    /** LWJGL's first mouse key ({@code KEY_MOUSE1}); button n is this minus n. */
    private static final int MOUSE_KEY_BASE = -100;
    /** (owner class, field type, ordinal) triples kept by the reflection cache. */
    private static final int FIELD_CACHE_CAPACITY = 48;

    // ---- core client state -------------------------------------------------------------
    /** Frames seen at {@code ave.av()} head since class load. */
    private static volatile long frameCount;
    /** Last non-null screen seen at displayGuiScreen / setWorldAndResolution / any GUI hook. */
    private static volatile Object lastScreen;
    /** Set once {@code ave.g()} (shutdown) runs. */
    private static volatile boolean shuttingDown;
    /** Last {@code setWorldAndResolution} width/height. */
    private static volatile int screenWidth;
    private static volatile int screenHeight;
    /** Partial ticks passed to the most recent render hook. */
    private static volatile float partialTicks;
    /** World and player last read off {@code ave} (fields {@code f}/{@code h}). */
    private static volatile Object lastWorld;
    private static volatile Object lastPlayer;

    // ---- input + keybind capture -------------------------------------------------------
    private static volatile int lastKeyCode = -1;
    private static volatile char lastChar;
    private static volatile int lastMouseButton = -1;
    private static volatile int lastMouseX;
    private static volatile int lastMouseY;
    private static volatile long lastInputNanos;
    private static volatile long inputCount;
    private static volatile boolean keybindCaptureArmed;
    private static volatile boolean keybindCaptured;
    private static volatile int capturedKeyCode = -1;
    private static volatile char capturedChar;
    private static volatile int capturedModifiers;
    private static volatile int capturedMouseButton = -1;
    /** {@code ave#b(Z)V} argument: whether the click-block controller is held. */
    private static volatile boolean clickBlockHeld;

    // ---- HUD / overlay -----------------------------------------------------------------
    private static volatile long hudFrameCount;
    private static volatile long hudFrameReturnCount;
    private static volatile long hudTickCount;
    private static volatile long hudFrameNanos;
    private static volatile Object guiIngame;
    private static volatile float hudPartialTicks;
    private static volatile Object lastStats;
    private static volatile Object lastScoreboard;
    private static volatile float lastTooltipPartialTicks;
    private static volatile float screenPartialTicks;

    // ---- entity / world render ---------------------------------------------------------
    private static volatile Object lastEntity;
    private static volatile Object lastLivingEntity;
    private static volatile Object lastLivingRenderer;
    private static volatile Object lastPlayerRenderer;
    private static volatile Object lastItemEntity;
    private static volatile Object lastItemRenderer;
    private static volatile Object lastCamera;
    private static volatile Object lastRenderManager;
    private static volatile int renderPass = -1;
    private static volatile int lastFogMode = -1;
    private static volatile long lastRenderNanos;
    private static volatile double lastEntityX;
    private static volatile double lastEntityY;
    private static volatile double lastEntityZ;

    // ---- font --------------------------------------------------------------------------
    private static volatile Object lastFont;
    private static volatile String lastRenderedText = "";
    private static volatile boolean lastTextShadow;

    // ---- network -----------------------------------------------------------------------
    private static volatile Object lastInboundPacket;
    private static volatile String lastInboundPacketName = "";
    private static volatile Object lastOutboundPacket;
    private static volatile String lastOutboundPacketName = "";
    private static volatile Object lastChannel;
    private static volatile Object lastNetworkManager;
    private static volatile boolean channelConnected;
    private static volatile long packetsReceived;
    private static volatile long packetsSent;
    private static volatile long timeUpdateCount;
    private static volatile long chatCount;
    private static volatile long customPayloadCount;
    private static volatile long setSlotCount;
    private static volatile long lastPacketNanos;
    private static volatile String lastChatText = "";
    private static volatile String lastPayloadChannel = "";
    private static volatile int lastSlotWindow = -1;
    private static volatile int lastSlotIndex = -1;
    private static volatile Object lastSlotItem;

    /** {@code ave#e()V} (refreshResources) runs since class load. */
    private static volatile long resourceRefreshCount;

    // ---- reflection caches -------------------------------------------------------------
    private static Class<?> cachedScreenOwner;
    private static Field cachedScreenField;
    private static Class<?> cachedFramebufferOwner;
    private static Field cachedFramebufferField;

    private static final Class<?>[] fieldCacheOwners = new Class<?>[FIELD_CACHE_CAPACITY];
    private static final String[] fieldCacheTypes = new String[FIELD_CACHE_CAPACITY];
    private static final int[] fieldCacheOrdinals = new int[FIELD_CACHE_CAPACITY];
    private static final Field[] fieldCacheFields = new Field[FIELD_CACHE_CAPACITY];
    private static int fieldCacheSize;

    private Hooks() {}

    // ------------------------------------------------------------------
    // ave - net/minecraft/client/Minecraft
    // ------------------------------------------------------------------

    /** {@code ave#av()V} head: one frame tick, refreshes the cached world/player/screen. */
    public static void onFrame(ave minecraft) {
        try {
            frameCount++;
            Object screen = readField(minecraft, screenField(minecraft));
            if (screen != null) {
                lastScreen = screen;
            }
            cacheMinecraft(minecraft);
        } catch (Throwable ignored) {
        }
    }

    /**
     * {@code ave#b()Lbfw;} head, cancellable: true means "return the default value" (null). The
     * current framebuffer is read from the game; when it is already null the early return is
     * the same answer, otherwise the normal path keeps the real one.
     */
    public static boolean onGetFramebuffer(ave minecraft) {
        try {
            return readField(minecraft, framebufferField(minecraft)) == null;
        } catch (Throwable ignored) {
            return false;
        }
    }

    /** {@code ave#a(Laxu;)V} at {@code ave#o()V}: keeps the current-screen field coherent. */
    public static void onDisplayGuiScreen(ave minecraft, axu screen) {
        try {
            Field field = screenField(minecraft);
            Object current = readField(minecraft, field);
            if (current == null && screen != null) {
                writeField(minecraft, field, screen);
            }
            if (screen != null) {
                lastScreen = screen;
            }
            cacheMinecraft(minecraft);
        } catch (Throwable ignored) {
        }
    }

    /** {@code ave#ax()V} head (right click): records the click and the cached client state. */
    public static void onClickMouse(ave minecraft) {
        try {
            inputCount++;
            lastMouseButton = 1;
            lastInputNanos = System.nanoTime();
            cacheMinecraft(minecraft);
        } catch (Throwable ignored) {
        }
    }

    /** {@code ave#b(Z)V} head (sendClickBlockToController): remembers the held flag. */
    public static void onSendClickBlock(ave minecraft, boolean held) {
        try {
            clickBlockHeld = held;
            cacheMinecraft(minecraft);
        } catch (Throwable ignored) {
        }
    }

    /** {@code ave#Z()V} head (dispatchKeypresses): counts dispatched key events. */
    public static void onDispatchKeypresses(ave minecraft) {
        try {
            inputCount++;
            lastInputNanos = System.nanoTime();
            cacheMinecraft(minecraft);
        } catch (Throwable ignored) {
        }
    }

    /** {@code ave#e()V} head (refreshResources): counts resource reloads. */
    public static void onRefreshResources(ave minecraft) {
        try {
            resourceRefreshCount++;
        } catch (Throwable ignored) {
        }
    }

    /** {@code ave#a(Lbmj;)V} head, cancellable: never cancels the splash screen. */
    public static boolean onDrawSplash(ave minecraft, bmj splash) {
        return false;
    }

    /** {@code ave#g()} head (shutdownMinecraftApplet). */
    public static void onShutdown(ave minecraft) {
        shuttingDown = true;
    }

    /**
     * {@code ave#J()J} return-mode. {@code J()} is static in 1.8.9, so the rule's
     * {@code this=true} is refused by the transformer; both shapes exist so either the
     * receiver form or the corrected static form binds.
     */
    public static long onGetSystemTime(ave minecraft, long value) {
        return onGetSystemTime(value);
    }

    /** Static shape of {@link #onGetSystemTime(ave, long)}: value unchanged. */
    public static long onGetSystemTime(long value) {
        return value;
    }

    // ------------------------------------------------------------------
    // avo - net/minecraft/client/gui/GuiIngame
    // ------------------------------------------------------------------

    /** {@code avo#a(F)V} head (renderGameOverlay): marks a HUD frame and caches the HUD. */
    public static void onRenderOverlay(avo hud, float partialTicks) {
        try {
            hudFrameCount++;
            guiIngame = hud;
            hudPartialTicks = partialTicks;
            Hooks.partialTicks = partialTicks;
            cacheMinecraft(readField(hud, "ave"));
        } catch (Throwable ignored) {
        }
    }

    /** {@code avo#a(F)V} return (renderGameOverlay): closes the HUD frame. */
    public static void onRenderOverlayReturn(avo hud, float partialTicks) {
        try {
            hudFrameReturnCount++;
            hudFrameNanos = System.nanoTime();
            guiIngame = hud;
        } catch (Throwable ignored) {
        }
    }

    /** {@code avo#c()V} head (updateTick): counts HUD ticks. */
    public static void onHudTick(avo hud) {
        try {
            hudTickCount++;
            guiIngame = hud;
        } catch (Throwable ignored) {
        }
    }

    /** {@code avo#d(Lavr;)V} head (renderPlayerStats): caches the stats snapshot. */
    public static void onRenderPlayerStats(avo hud, avr stats) {
        try {
            lastStats = stats;
        } catch (Throwable ignored) {
        }
    }

    /** {@code avo#a(Lavr;F)V} head (renderTooltip): caches stats and partial ticks. */
    public static void onRenderTooltip(avo hud, avr stats, float partialTicks) {
        try {
            lastStats = stats;
            lastTooltipPartialTicks = partialTicks;
        } catch (Throwable ignored) {
        }
    }

    /** {@code avo#a(Lauk;Lavr;)V} head (renderScoreboard): caches the shown objective. */
    public static void onRenderScoreboard(avo hud, auk scoreboard, avr stats) {
        try {
            lastScoreboard = scoreboard;
            lastStats = stats;
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // axu - net/minecraft/client/gui/GuiScreen
    // ------------------------------------------------------------------

    /** {@code axu#k()V} head (handleMouseInput): records screen input. */
    public static void onMouseInput(axu screen) {
        try {
            inputCount++;
            lastInputNanos = System.nanoTime();
            cacheScreen(screen);
        } catch (Throwable ignored) {
        }
    }

    /** {@code axu#a(CI)V} head (keyTyped): records the key and feeds keybind capture. */
    public static void onKeyTyped(axu screen, char typed, int keyCode) {
        try {
            inputCount++;
            lastInputNanos = System.nanoTime();
            lastKeyCode = keyCode;
            lastChar = typed;
            cacheScreen(screen);
            captureKey(keyCode, typed);
        } catch (Throwable ignored) {
        }
    }

    /** {@code axu#a(III)V} head (mouseClicked): records the click and feeds keybind capture. */
    public static void onMouseClicked(axu screen, int mouseX, int mouseY, int button) {
        try {
            inputCount++;
            lastInputNanos = System.nanoTime();
            lastMouseX = mouseX;
            lastMouseY = mouseY;
            lastMouseButton = button;
            cacheScreen(screen);
            captureMouse(button);
        } catch (Throwable ignored) {
        }
    }

    /** {@code axu#l()V} head (handleKeyboardInput): records screen input. */
    public static void onKeyboardInput(axu screen) {
        try {
            inputCount++;
            lastInputNanos = System.nanoTime();
            cacheScreen(screen);
        } catch (Throwable ignored) {
        }
    }

    /** {@code axu#p()V} head (handleInput): records screen input. */
    public static void onHandleInput(axu screen) {
        try {
            inputCount++;
            lastInputNanos = System.nanoTime();
            cacheScreen(screen);
        } catch (Throwable ignored) {
        }
    }

    /** {@code axu#a(IIF)V} head (drawScreen): caches the screen frame and mouse position. */
    public static void onDrawScreen(axu screen, int mouseX, int mouseY, float partialTicks) {
        try {
            lastMouseX = mouseX;
            lastMouseY = mouseY;
            screenPartialTicks = partialTicks;
            cacheScreen(screen);
        } catch (Throwable ignored) {
        }
    }

    /** {@code axu#a(Lave;II)V} head: remembers the layout size set on the screen. */
    public static void onSetWorldAndResolution(axu screen, ave minecraft, int width, int height) {
        try {
            screenWidth = width;
            screenHeight = height;
            lastScreen = screen;
            cacheMinecraft(minecraft);
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // bcy - net/minecraft/client/network/NetHandlerPlayClient
    // ------------------------------------------------------------------

    /** {@code bcy#a(Lhu;)V} head (handleTimeUpdate): caches the inbound packet. */
    public static void onTimeUpdate(bcy handler, hu packet) {
        try {
            timeUpdateCount++;
            cacheNetwork(handler, packet);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bcy#a(Lfy;)V} head (handleChat): caches the packet and the chat line text. */
    public static void onChat(bcy handler, fy packet) {
        try {
            chatCount++;
            cacheNetwork(handler, packet);
            Object component = readField(packet, "eu");
            lastChatText = bounded(component == null ? "" : component.toString());
        } catch (Throwable ignored) {
        }
    }

    /** {@code bcy#a(Lgg;)V} head (handleCustomPayload): caches the channel name. */
    public static void onCustomPayload(bcy handler, gg packet) {
        try {
            customPayloadCount++;
            cacheNetwork(handler, packet);
            Object channel = readField(packet, "java.lang.String");
            lastPayloadChannel = bounded(channel == null ? "" : channel.toString());
        } catch (Throwable ignored) {
        }
    }

    /** {@code bcy#a(Lgf;)V} head (handleSetSlot): caches the window, slot and stack. */
    public static void onSetSlot(bcy handler, gf packet) {
        try {
            setSlotCount++;
            cacheNetwork(handler, packet);
            lastSlotWindow = readInt(packet, "int", 0, -1);
            lastSlotIndex = readInt(packet, "int", 1, -1);
            lastSlotItem = readField(packet, "zx");
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // bfk - net/minecraft/client/renderer/EntityRenderer
    // ------------------------------------------------------------------

    /** {@code bfk#a(FJ)V} head (updateCameraAndRender): caches partial ticks and client state. */
    public static void onUpdateCameraAndRender(bfk renderer, float partialTicks, long nanoTime) {
        try {
            Hooks.partialTicks = partialTicks;
            lastRenderNanos = nanoTime;
            cacheMinecraft(readField(renderer, "ave"));
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfk#b(FJ)V} head (renderWorld): caches partial ticks and the world. */
    public static void onRenderWorld(bfk renderer, float partialTicks, long nanoTime) {
        try {
            Hooks.partialTicks = partialTicks;
            lastRenderNanos = nanoTime;
            cacheMinecraft(readField(renderer, "ave"));
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfk#a(IF)V} head (setupFog): caches the fog mode and partial ticks. */
    public static void onSetupFog(bfk renderer, int fogMode, float partialTicks) {
        try {
            lastFogMode = fogMode;
            Hooks.partialTicks = partialTicks;
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfk#f(F)V} head (orientCamera): caches partial ticks. */
    public static void onOrientCamera(bfk renderer, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfk#i(F)V} head (updateFogColor): caches partial ticks. */
    public static void onUpdateFogColor(bfk renderer, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfk#a(FZ)F} return-mode (getFOVModifier): value unchanged. */
    public static float onGetFOV(bfk renderer, float partialTicks, boolean hand, float value) {
        return value;
    }

    /** {@code bfk#c(F)V} head (renderRainSnow): caches partial ticks. */
    public static void onRenderRainSnow(bfk renderer, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfk#d(F)V} head (hurtCameraEffect): caches partial ticks. */
    public static void onHurtCamera(bfk renderer, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfk#a(IFJ)V} head (renderWorldPass): caches the pass index and partial ticks. */
    public static void onRenderWorldPass(bfk renderer, int pass, float partialTicks, long nanoTime) {
        try {
            renderPass = pass;
            Hooks.partialTicks = partialTicks;
            lastRenderNanos = nanoTime;
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // ek - net/minecraft/network/NetworkManager
    // ------------------------------------------------------------------

    /** {@code ek#channelActive(Lio/netty/channel/ChannelHandlerContext;)V} head. */
    public static void onChannelActive(ek manager, ChannelHandlerContext context) {
        try {
            channelConnected = true;
            lastNetworkManager = manager;
            lastChannel = channelOf(context, manager);
        } catch (Throwable ignored) {
        }
    }

    /** {@code ek#channelInactive(Lio/netty/channel/ChannelHandlerContext;)V} head. */
    public static void onChannelInactive(ek manager, ChannelHandlerContext context) {
        try {
            channelConnected = false;
            lastNetworkManager = manager;
        } catch (Throwable ignored) {
        }
    }

    /** {@code ek#a(Lff;)V} head (sendPacket): caches the outbound packet. */
    public static void onSendPacket(ek manager, ff packet) {
        try {
            packetsSent++;
            lastPacketNanos = System.nanoTime();
            lastOutboundPacket = packet;
            lastOutboundPacketName = packet == null ? "" : bounded(packet.getClass().getName());
            lastNetworkManager = manager;
            Object channel = readField(manager, "io.netty.channel.Channel");
            if (channel != null) {
                lastChannel = channel;
            }
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // bfr - net/minecraft/client/renderer/RenderGlobal
    // ------------------------------------------------------------------

    /** {@code bfr#a(J)V} head (updateChunks): caches the world and render manager. */
    public static void onUpdateChunks(bfr renderGlobal, long nanoTime) {
        try {
            lastRenderNanos = nanoTime;
            cacheRenderGlobal(renderGlobal);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfr#a(Lpk;Lbia;F)V} head (renderEntities): caches entity, camera, ticks. */
    public static void onRenderEntities(bfr renderGlobal, pk entity, bia camera, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
            lastCamera = camera;
            cacheRenderGlobal(renderGlobal);
            cacheEntityWorld(entity);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfr#a(FI)V} head (renderSky): caches partial ticks and the pass index. */
    public static void onRenderSky(bfr renderGlobal, float partialTicks, int pass) {
        try {
            Hooks.partialTicks = partialTicks;
            renderPass = pass;
            cacheRenderGlobal(renderGlobal);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bfr#a(Lpk;DLbia;IZ)V} head (setupTerrain): caches entity, camera, pass. */
    public static void onSetupTerrain(bfr renderGlobal, pk entity, double partialTicks,
            bia camera, int pass, boolean debug) {
        try {
            Hooks.partialTicks = (float) partialTicks;
            renderPass = pass;
            lastCamera = camera;
            cacheRenderGlobal(renderGlobal);
            cacheEntityWorld(entity);
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // bjl - net/minecraft/client/renderer/entity/RendererLivingEntity
    // ------------------------------------------------------------------

    /** {@code bjl#a(Lpr;DDDFF)V} head (doRender): caches the living entity and position. */
    public static void onRenderLiving(bjl renderer, pr entity, double x, double y, double z,
            float yaw, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
            lastLivingEntity = entity;
            lastLivingRenderer = renderer;
            lastEntityX = x;
            lastEntityY = y;
            lastEntityZ = z;
            cacheEntityWorld(entity);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bjl#a(Lpr;)Z} return-mode (canRenderName): value unchanged. */
    public static boolean onCanRenderName(bjl renderer, pr entity, boolean value) {
        return value;
    }

    /** {@code bjl#a(Lpr;FFFFFFF)V} head (renderLayers): caches the living entity. */
    public static void onRenderLayers(bjl renderer, pr entity, float f0, float f1, float f2,
            float f3, float f4, float f5, float f6) {
        try {
            lastLivingEntity = entity;
            lastLivingRenderer = renderer;
            cacheEntityWorld(entity);
        } catch (Throwable ignored) {
        }
    }

    /**
     * {@code bjl#a(Lpr;FZ)Z} return-mode (setBrightness): the target's {@code combineTextures}
     * flag comes first, the original return value is the trailing argument, and it is handed
     * back unchanged.
     */
    public static boolean onSetBrightness(bjl renderer, pr entity, float brightness,
            boolean combineTextures, boolean value) {
        return value;
    }

    // ------------------------------------------------------------------
    // bln - net/minecraft/client/renderer/entity/RenderPlayer
    // ------------------------------------------------------------------

    /** {@code bln#a(Lbet;DDDFF)V} head (doRender): caches the player and position. */
    public static void onRenderPlayer(bln renderer, bet player, double x, double y, double z,
            float yaw, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
            lastPlayer = player;
            lastPlayerRenderer = renderer;
            lastEntityX = x;
            lastEntityY = y;
            lastEntityZ = z;
            cacheEntityWorld(player);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bln#b(Lbet;)V} head (renderRightArm): caches the player being drawn. */
    public static void onRenderRightArm(bln renderer, bet player) {
        try {
            lastPlayer = player;
            lastPlayerRenderer = renderer;
            cacheEntityWorld(player);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bln#c(Lbet;)V} head (renderLeftArm): caches the player being drawn. */
    public static void onRenderLeftArm(bln renderer, bet player) {
        try {
            lastPlayer = player;
            lastPlayerRenderer = renderer;
            cacheEntityWorld(player);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bln#d(Lbet;)V} head (setModelVisibilities): caches the player being drawn. */
    public static void onSetModelVisibilities(bln renderer, bet player) {
        try {
            lastPlayer = player;
            lastPlayerRenderer = renderer;
            cacheEntityWorld(player);
        } catch (Throwable ignored) {
        }
    }

    /** {@code bln#a(Lbet;F)V} head (preRenderCallback): caches the player and ticks. */
    public static void onPreRenderPlayer(bln renderer, bet player, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
            lastPlayer = player;
            lastPlayerRenderer = renderer;
            cacheEntityWorld(player);
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // avn - net/minecraft/client/gui/FontRenderer
    // ------------------------------------------------------------------

    /** {@code avn#a(CZ)F} return-mode (renderChar): value unchanged. */
    public static float onRenderChar(avn font, char character, boolean bold, float value) {
        return value;
    }

    /** {@code avn#a(Ljava/lang/String;Z)V} head (renderStringAtPos): caches the last text. */
    public static void onRenderStringAtPos(avn font, String text, boolean shadow) {
        try {
            lastFont = font;
            lastRenderedText = bounded(text);
            lastTextShadow = shadow;
        } catch (Throwable ignored) {
        }
    }

    /** {@code avn#b(CZ)F} return-mode (renderUnicodeChar): value unchanged. */
    public static float onRenderUnicodeChar(avn font, char character, boolean bold, float value) {
        return value;
    }

    // ------------------------------------------------------------------
    // bjh - net/minecraft/client/renderer/entity/RenderItem
    // ------------------------------------------------------------------

    /** {@code bjh#a(Lpk;DDDFF)V} head (doRender): caches the item entity and position. */
    public static void onRenderItem(bjh renderer, pk entity, double x, double y, double z,
            float yaw, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
            lastItemEntity = entity;
            lastItemRenderer = renderer;
            lastEntityX = x;
            lastEntityY = y;
            lastEntityZ = z;
            cacheEntityWorld(entity);
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // Render-rule callbacks: bjl#b(Lpr;DDD)V (renderName) and
    // bbj#a(Lpk;FFFFFF)V (ModelBase.render)
    // ------------------------------------------------------------------
    // The drawing half of these hooks lives in the child-loader renderer, which this
    // class cannot name (it is defined in a child of this class's loader). The renderer
    // registers its own Class once and the callbacks reach it through cached Methods:
    // the constant pool here only ever mentions Object, Class and Method.

    /** Renderer methods cached by {@link #registerRenderer(Class)}; null when absent. */
    private static volatile Method rendererNametag;
    private static volatile Method rendererApplyLimbMasks;
    private static volatile Method rendererRestoreLimbMasks;

    /**
     * Registers the in-world renderer class so the render-rule callbacks can reach it.
     * Called once by the renderer's static initializer with its own {@code Class}; a
     * method the embedded build does not declare leaves that callback inert. Never throws.
     */
    public static void registerRenderer(Class<?> renderer) {
        if (renderer == null) {
            return;
        }
        rendererNametag = findStatic(renderer, "renderNametagOverride", Object.class,
                double.class, double.class, double.class);
        rendererApplyLimbMasks = findStatic(renderer, "applyLimbMasks", Object.class,
                Object.class);
        rendererRestoreLimbMasks = findStatic(renderer, "restoreLimbMasks", Object.class);
    }

    /** One public static method of {@code owner}, or null (missing or not static). */
    private static Method findStatic(Class<?> owner, String name, Class<?>... params) {
        try {
            Method method = owner.getMethod(name, params);
            return Modifier.isStatic(method.getModifiers()) ? method : null;
        } catch (Throwable ignored) {
            return null;
        }
    }

    /**
     * {@code bjl#b(Lpr;DDD)V} (renderName) head, cancellable: true cancels the vanilla
     * nametag. The renderer draws its own replacement (or hides the tag) when the entity
     * has Apollo nametag data; without a registered renderer, or without data, false lets
     * vanilla draw.
     */
    public static boolean onRenderName(pr entity, double x, double y, double z) {
        try {
            Method method = rendererNametag;
            if (method == null) {
                return false;
            }
            Object result = method.invoke(null, entity, Double.valueOf(x), Double.valueOf(y),
                    Double.valueOf(z));
            return Boolean.TRUE.equals(result);
        } catch (Throwable ignored) {
            return false;
        }
    }

    /**
     * {@code bbj#a(Lpk;FFFFFF)V} (ModelBase.render) head: hides the body parts masked for
     * the entity and saves their visibility.
     */
    public static void applyLimbMasks(bbj model, pk entity, float f0, float f1, float f2,
            float f3, float f4, float f5) {
        try {
            Method method = rendererApplyLimbMasks;
            if (method != null) {
                method.invoke(null, model, entity);
            }
        } catch (Throwable ignored) {
        }
    }

    /** {@code bbj#a(Lpk;FFFFFF)V} return: restores the visibility saved at the head. */
    public static void restoreLimbMasks(bbj model, pk entity, float f0, float f1, float f2,
            float f3, float f4, float f5) {
        try {
            Method method = rendererRestoreLimbMasks;
            if (method != null) {
                method.invoke(null, model);
            }
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // Shared cache helpers - each one is guarded by the caller's Throwable block
    // ------------------------------------------------------------------

    /** Copies world/player/screen out of an {@code ave} instance. */
    private static void cacheMinecraft(Object minecraft) {
        if (minecraft == null) {
            return;
        }
        Object world = readField(minecraft, "bdb");
        if (world != null) {
            lastWorld = world;
        }
        Object player = readField(minecraft, "bew");
        if (player != null) {
            lastPlayer = player;
        }
        Object screen = readField(minecraft, "axu");
        if (screen != null) {
            lastScreen = screen;
        }
    }

    /** Copies the screen and its owner client out of an {@code axu} instance. */
    private static void cacheScreen(Object screen) {
        if (screen == null) {
            return;
        }
        lastScreen = screen;
        cacheMinecraft(readField(screen, "ave"));
    }

    /** Copies the entity and its world ({@code pk#o}) out of an entity instance. */
    private static void cacheEntityWorld(Object entity) {
        if (entity == null) {
            return;
        }
        lastEntity = entity;
        Object world = readField(entity, "adm");
        if (world != null) {
            lastWorld = world;
        }
    }

    /** Copies the world ({@code bfr#k}) and render manager ({@code bfr#j}). */
    private static void cacheRenderGlobal(Object renderGlobal) {
        if (renderGlobal == null) {
            return;
        }
        Object world = readField(renderGlobal, "bdb");
        if (world != null) {
            lastWorld = world;
        }
        Object renderManager = readField(renderGlobal, "biu");
        if (renderManager != null) {
            lastRenderManager = renderManager;
        }
    }

    /** Copies the inbound packet and the handler's world/client/network manager. */
    private static void cacheNetwork(Object handler, Object packet) {
        lastInboundPacket = packet;
        lastInboundPacketName = packet == null ? "" : bounded(packet.getClass().getName());
        lastPacketNanos = System.nanoTime();
        packetsReceived++;
        if (handler == null) {
            return;
        }
        Object manager = readField(handler, "ek");
        if (manager != null) {
            lastNetworkManager = manager;
        }
        Object world = readField(handler, "bdb");
        if (world != null) {
            lastWorld = world;
        }
        cacheMinecraft(readField(handler, "ave"));
    }

    /** The Netty channel behind a context, falling back to {@code ek#k}. */
    private static Object channelOf(ChannelHandlerContext context, Object manager) {
        try {
            if (context != null) {
                return context.channel();
            }
        } catch (Throwable ignored) {
        }
        return manager == null ? null : readField(manager, "io.netty.channel.Channel");
    }

    // ------------------------------------------------------------------
    // Input capture helpers
    // ------------------------------------------------------------------

    /** Current Shift/Ctrl/Alt state as a {@link #MODIFIER_SHIFT}-style bitmask. */
    private static int readModifiers() {
        int modifiers = 0;
        try {
            if (Keyboard.isKeyDown(Keyboard.KEY_LSHIFT) || Keyboard.isKeyDown(Keyboard.KEY_RSHIFT)) {
                modifiers |= MODIFIER_SHIFT;
            }
            if (Keyboard.isKeyDown(Keyboard.KEY_LCONTROL) || Keyboard.isKeyDown(Keyboard.KEY_RCONTROL)) {
                modifiers |= MODIFIER_CTRL;
            }
            if (Keyboard.isKeyDown(Keyboard.KEY_LMENU) || Keyboard.isKeyDown(Keyboard.KEY_RMENU)) {
                modifiers |= MODIFIER_ALT;
            }
        } catch (Throwable ignored) {
        }
        return modifiers;
    }

    /** Feeds one key press into an armed keybind capture (Escape clears to KEY_NONE). */
    private static void captureKey(int keyCode, char typed) {
        if (!keybindCaptureArmed) {
            return;
        }
        try {
            if (keyCode == KEY_ESCAPE) {
                capturedKeyCode = KEY_NONE;
                capturedChar = 0;
                capturedMouseButton = -1;
                capturedModifiers = 0;
            } else {
                capturedKeyCode = keyCode;
                capturedChar = typed;
                capturedMouseButton = -1;
                capturedModifiers = readModifiers();
            }
            keybindCaptured = true;
            keybindCaptureArmed = false;
        } catch (Throwable ignored) {
        }
    }

    /** Feeds one mouse click into an armed keybind capture (left click clears). */
    private static void captureMouse(int button) {
        if (!keybindCaptureArmed) {
            return;
        }
        try {
            if (button == 0) {
                capturedKeyCode = KEY_NONE;
                capturedMouseButton = -1;
            } else {
                capturedKeyCode = MOUSE_KEY_BASE - button;
                capturedMouseButton = button;
            }
            capturedChar = 0;
            capturedModifiers = readModifiers();
            keybindCaptured = true;
            keybindCaptureArmed = false;
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // Cached state getters - what other helper classes query
    // ------------------------------------------------------------------

    public static long getFrameCount() {
        return frameCount;
    }

    public static Object getLastScreen() {
        return lastScreen;
    }

    public static int getScreenWidth() {
        return screenWidth;
    }

    public static int getScreenHeight() {
        return screenHeight;
    }

    public static boolean isShuttingDown() {
        return shuttingDown;
    }

    public static float getPartialTicks() {
        return partialTicks;
    }

    public static Object getLastWorld() {
        return lastWorld;
    }

    public static Object getLastPlayer() {
        return lastPlayer;
    }

    public static Object getLastEntity() {
        return lastEntity;
    }

    public static Object getLastLivingEntity() {
        return lastLivingEntity;
    }

    public static Object getLastLivingRenderer() {
        return lastLivingRenderer;
    }

    public static Object getLastPlayerRenderer() {
        return lastPlayerRenderer;
    }

    public static Object getLastItemEntity() {
        return lastItemEntity;
    }

    public static Object getLastItemRenderer() {
        return lastItemRenderer;
    }

    public static Object getLastCamera() {
        return lastCamera;
    }

    public static Object getLastRenderManager() {
        return lastRenderManager;
    }

    public static int getRenderPass() {
        return renderPass;
    }

    public static int getLastFogMode() {
        return lastFogMode;
    }

    public static long getLastRenderNanos() {
        return lastRenderNanos;
    }

    public static double getLastEntityX() {
        return lastEntityX;
    }

    public static double getLastEntityY() {
        return lastEntityY;
    }

    public static double getLastEntityZ() {
        return lastEntityZ;
    }

    public static long getHudFrameCount() {
        return hudFrameCount;
    }

    public static long getHudFrameReturnCount() {
        return hudFrameReturnCount;
    }

    public static long getHudTickCount() {
        return hudTickCount;
    }

    public static long getHudFrameNanos() {
        return hudFrameNanos;
    }

    public static Object getGuiIngame() {
        return guiIngame;
    }

    public static float getHudPartialTicks() {
        return hudPartialTicks;
    }

    public static Object getLastStats() {
        return lastStats;
    }

    public static Object getLastScoreboard() {
        return lastScoreboard;
    }

    public static float getLastTooltipPartialTicks() {
        return lastTooltipPartialTicks;
    }

    public static float getScreenPartialTicks() {
        return screenPartialTicks;
    }

    public static Object getLastFont() {
        return lastFont;
    }

    public static String getLastRenderedText() {
        return lastRenderedText;
    }

    public static boolean isLastTextShadow() {
        return lastTextShadow;
    }

    public static int getLastKeyCode() {
        return lastKeyCode;
    }

    public static char getLastChar() {
        return lastChar;
    }

    public static int getLastMouseButton() {
        return lastMouseButton;
    }

    public static int getLastMouseX() {
        return lastMouseX;
    }

    public static int getLastMouseY() {
        return lastMouseY;
    }

    public static long getLastInputNanos() {
        return lastInputNanos;
    }

    public static long getInputCount() {
        return inputCount;
    }

    public static boolean isClickBlockHeld() {
        return clickBlockHeld;
    }

    public static long getResourceRefreshCount() {
        return resourceRefreshCount;
    }

    // ---- keybind capture path ----------------------------------------------------------

    /** Arms or disarms keybind capture fed by keyTyped / mouseClicked. */
    public static void armKeybindCapture(boolean armed) {
        keybindCaptureArmed = armed;
    }

    public static boolean isKeybindCaptureArmed() {
        return keybindCaptureArmed;
    }

    public static boolean hasCapturedKeybind() {
        return keybindCaptured;
    }

    public static int getCapturedKeyCode() {
        return capturedKeyCode;
    }

    public static char getCapturedChar() {
        return capturedChar;
    }

    public static int getCapturedModifiers() {
        return capturedModifiers;
    }

    public static int getCapturedMouseButton() {
        return capturedMouseButton;
    }

    /** Returns the captured key code and clears the capture. */
    public static int consumeCapturedKeyCode() {
        int value = capturedKeyCode;
        clearCapturedKeybind();
        return value;
    }

    public static void clearCapturedKeybind() {
        capturedKeyCode = -1;
        capturedChar = 0;
        capturedModifiers = 0;
        capturedMouseButton = -1;
        keybindCaptured = false;
    }

    // ---- network -----------------------------------------------------------------------

    public static Object getLastInboundPacket() {
        return lastInboundPacket;
    }

    public static String getLastInboundPacketName() {
        return lastInboundPacketName;
    }

    public static Object getLastOutboundPacket() {
        return lastOutboundPacket;
    }

    public static String getLastOutboundPacketName() {
        return lastOutboundPacketName;
    }

    public static Object getLastChannel() {
        return lastChannel;
    }

    public static Object getLastNetworkManager() {
        return lastNetworkManager;
    }

    public static boolean isChannelConnected() {
        return channelConnected;
    }

    public static long getLastPacketNanos() {
        return lastPacketNanos;
    }

    public static long getPacketsReceived() {
        return packetsReceived;
    }

    public static long getPacketsSent() {
        return packetsSent;
    }

    public static long getTimeUpdateCount() {
        return timeUpdateCount;
    }

    public static long getChatCount() {
        return chatCount;
    }

    public static long getCustomPayloadCount() {
        return customPayloadCount;
    }

    public static long getSetSlotCount() {
        return setSlotCount;
    }

    public static String getLastChatText() {
        return lastChatText;
    }

    public static String getLastPayloadChannel() {
        return lastPayloadChannel;
    }

    public static int getLastSlotWindow() {
        return lastSlotWindow;
    }

    public static int getLastSlotIndex() {
        return lastSlotIndex;
    }

    public static Object getLastSlotItem() {
        return lastSlotItem;
    }

    // ------------------------------------------------------------------
    // Lunar Minecraft bridge - Boot's proxy handler calls bridgeDispatch
    // ------------------------------------------------------------------

    /** Cap on distinct bridge method names logged (per-release names are open-ended). */
    private static final int MAX_BRIDGE_LOGGED = 64;
    /** Distinct bridge method names already logged; bounded by {@link #MAX_BRIDGE_LOGGED}. */
    private static final java.util.Set<String> bridgeLogged = new java.util.HashSet<String>();
    /** Distinct platform-handle method names already logged (same bound). */
    private static final java.util.Set<String> handleLogged = new java.util.HashSet<String>();

    /**
     * Answers one method of Lunar's {@code kewlwgzrxblseh} Minecraft bridge. Boot installs a
     * {@link java.lang.reflect.Proxy} of that interface through
     * {@code fahpcbegjwhcpj.kejlmnkgfsfhbq} and routes every call here
     * ({@code Boot.newLunarBridgeProxy}).
     *
     * <p>This exists because the bridge's real implementation in Lunar is a set of mixins
     * merged into {@code net.minecraft.client.Minecraft} itself (mixin
     * {@code reimsblmtiwyxu.vjvnnsijimzsze} implements the 140 methods by casting vanilla
     * fields to Lunar interfaces). Our agent can merge interfaces but only add
     * {@code ACC_STATIC} methods, which never satisfy an interface method, so the proxy is
     * the only shape that keeps the Lunar call sites working.
     *
     * <p>Each method is answered from the vanilla object where cheap and from a typed zero
     * otherwise; every distinct name is logged once so the next live run names exactly what
     * Lunar asks for. Never throws: a proxy method that throws breaks the Lunar caller.
     */
    public static Object bridgeDispatch(Object minecraft, Method method, Object[] args) {
        if (method == null) {
            return null;
        }
        String name = method.getName();
        Object value = bridgeValue(minecraft, name, args);
        logBridgeCall(name, value);
        return bridgeCoerce(method.getReturnType(), value);
    }

    /**
     * The value behind one bridge method name. Only the methods with a cheap, verifiable
     * vanilla source are answered; everything else falls through to null and the coercion's
     * typed zero.
     */
    private static Object bridgeValue(Object minecraft, String name, Object[] args) {
        try {
            if ("bridge$getWorld".equals(name)) {
                return namedField(minecraft, "f");
            }
            if ("bridge$getPlayer".equals(name)) {
                return namedField(minecraft, "h");
            }
            if ("bridge$displayWidth".equals(name)) {
                return Integer.valueOf(namedInt(minecraft, "d", 0));
            }
            if ("bridge$displayHeight".equals(name)) {
                return Integer.valueOf(namedInt(minecraft, "e", 0));
            }
            if ("bridge$getGuiScale".equals(name)) {
                // avh.aL is GameSettings.guiScale (0 = auto); the interface never returns 0.
                int scale = namedInt(namedField(minecraft, "t"), "aL", 1);
                return Integer.valueOf(scale <= 0 ? 1 : scale);
            }
            if ("bridge$getGamePartialTick".equals(name)) {
                return Float.valueOf(partialTicks);
            }
            if ("bridge$getSystemTime".equals(name) || "bridge$getRealSystemTime".equals(name)) {
                return Long.valueOf(System.nanoTime() / 1000000L);
            }
            if ("bridge$getCurrentScreen".equals(name)
                    || "bridge$getCurrentScreenOrRewind".equals(name)) {
                return readField(minecraft, screenField(minecraft));
            }
            if ("bridge$getCurrentScreenClass".equals(name)) {
                Object screen = readField(minecraft, screenField(minecraft));
                return screen == null ? null : screen.getClass();
            }
            if ("bridge$submit".equals(name) || "bridge$schedule".equals(name)) {
                if (args != null && args.length == 1 && args[0] instanceof Runnable) {
                    runTask(minecraft, (Runnable) args[0]);
                }
                return null;
            }
            if ("bridge$displayScreen".equals(name)) {
                if (args != null && args.length == 1) {
                    displayScreen(minecraft, args[0]);
                }
                return null;
            }
            if ("bridge$isGamePaused".equals(name)) {
                return Boolean.FALSE;
            }
        } catch (Throwable ignored) {
        }
        return null;
    }

    /**
     * Answers one method of Lunar's {@code hgdaycbdwtbxyh} platform handle. Boot installs a
     * proxy of that interface through {@code fahpcbegjwhcpj.ymgswctanvtsev}: the real 1.8.9
     * handle ({@code weaqwstgosdgnx}) cannot be constructed before Lunar's remapper has run
     * (its interface signatures name MCP-mapped game types such as
     * {@code net/minecraft/network/INetHandler}).
     *
     * <p>The only handle method answered with real data is
     * {@code frkilymuphofvf()} (the current Lunar screen), which maps to the vanilla current
     * screen field. Every other call is logged once and gets the return type's zero. Never
     * throws.
     */
    public static Object handleDispatch(Object minecraft, Method method, Object[] args) {
        if (method == null) {
            return null;
        }
        String name = method.getName();
        Object value = null;
        try {
            if ("frkilymuphofvf".equals(name)) {
                value = readField(minecraft, screenField(minecraft));
            }
        } catch (Throwable ignored) {
        }
        logHandleCall(name, value);
        return bridgeCoerce(method.getReturnType(), value);
    }

    /** One line per distinct handle method (bounded); repeats stay silent. */
    private static void logHandleCall(String name, Object value) {
        if (name == null || handleLogged.contains(name)
                || handleLogged.size() >= MAX_BRIDGE_LOGGED) {
            return;
        }
        handleLogged.add(name);
        System.err.println("[ojbs-hooks] handle " + name + " -> "
                + (value == null ? "null" : value.getClass().getName()));
    }

    /** One line per distinct bridge method (bounded); repeats stay silent. */
    private static void logBridgeCall(String name, Object value) {
        if (name == null || bridgeLogged.contains(name)
                || bridgeLogged.size() >= MAX_BRIDGE_LOGGED) {
            return;
        }
        bridgeLogged.add(name);
        System.err.println("[ojbs-hooks] bridge " + name + " -> "
                + (value == null ? "null" : value.getClass().getName()));
    }

    /**
     * Fits {@code value} to the interface method's return type: proxies throw
     * {@code IllegalArgumentException} when the handler returns a value the caller cannot
     * cast, so a mismatched reference becomes null and a missing primitive its zero.
     */
    private static Object bridgeCoerce(Class<?> type, Object value) {
        if (type == null || type == void.class) {
            return null;
        }
        if (type.isPrimitive()) {
            if (type == boolean.class) {
                return value instanceof Boolean ? value : Boolean.FALSE;
            }
            if (type == char.class) {
                return value instanceof Character ? value : Character.valueOf('\0');
            }
            if (value instanceof Number) {
                Number number = (Number) value;
                if (type == int.class) {
                    return Integer.valueOf(number.intValue());
                }
                if (type == long.class) {
                    return Long.valueOf(number.longValue());
                }
                if (type == float.class) {
                    return Float.valueOf(number.floatValue());
                }
                if (type == double.class) {
                    return Double.valueOf(number.doubleValue());
                }
                if (type == short.class) {
                    return Short.valueOf(number.shortValue());
                }
                if (type == byte.class) {
                    return Byte.valueOf(number.byteValue());
                }
            }
            if (type == int.class) {
                return Integer.valueOf(0);
            }
            if (type == long.class) {
                return Long.valueOf(0L);
            }
            if (type == float.class) {
                return Float.valueOf(0.0f);
            }
            if (type == double.class) {
                return Double.valueOf(0.0d);
            }
            if (type == short.class) {
                return Short.valueOf((short) 0);
            }
            if (type == byte.class) {
                return Byte.valueOf((byte) 0);
            }
            return null;
        }
        return value != null && type.isInstance(value) ? value : null;
    }

    /** Field by exact name, walking the superclass chain; null when absent or unreadable. */
    private static Object namedField(Object owner, String name) {
        if (owner == null || name == null) {
            return null;
        }
        try {
            Class<?> type = owner.getClass();
            while (type != null && type != Object.class) {
                try {
                    Field field = type.getDeclaredField(name);
                    field.setAccessible(true);
                    return field.get(owner);
                } catch (NoSuchFieldException missing) {
                    type = type.getSuperclass();
                }
            }
        } catch (Throwable ignored) {
        }
        return null;
    }

    /** Int field by name, or {@code fallback} when absent or not a number. */
    private static int namedInt(Object owner, String name, int fallback) {
        Object value = namedField(owner, name);
        return value instanceof Number ? ((Number) value).intValue() : fallback;
    }

    /** Runs a bridge-scheduled task through Minecraft's own {@code addScheduledTask}. */
    private static void runTask(Object minecraft, Runnable task) {
        try {
            Method[] methods = minecraft.getClass().getMethods();
            for (int i = 0; i < methods.length; i++) {
                Class<?>[] params = methods[i].getParameterTypes();
                if (params.length == 1 && params[0] == Runnable.class) {
                    methods[i].invoke(minecraft, task);
                    return;
                }
            }
        } catch (Throwable ignored) {
        }
    }

    /** bridge$displayScreen: the adapter is a GuiScreen, so vanilla displayGuiScreen takes it. */
    private static void displayScreen(Object minecraft, Object screen) {
        if (!(screen instanceof axu)) {
            return;
        }
        try {
            Method[] methods = minecraft.getClass().getMethods();
            for (int i = 0; i < methods.length; i++) {
                Class<?>[] params = methods[i].getParameterTypes();
                if (params.length == 1 && params[0] == axu.class) {
                    methods[i].invoke(minecraft, screen);
                    return;
                }
            }
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // Reflection helpers - guarded, never throw
    // ------------------------------------------------------------------

    /** First declared field of {@code typeName} in {@code owner} or its superclasses. */
    private static Field findField(Class<?> owner, String typeName) {
        return findField(owner, typeName, 0);
    }

    /**
     * {@code ordinal}-th declared field of {@code typeName}, walking superclasses in order.
     * Ordinal is class-file declaration order; the bcy packet reads use it for the two ints /
     * two longs in {@code gf} / {@code hu}, which is stable for the shipped 1.8.9 jar.
     */
    private static Field findField(Class<?> owner, String typeName, int ordinal) {
        try {
            int seen = 0;
            Class<?> type = owner;
            while (type != null && type != Object.class) {
                Field[] fields = type.getDeclaredFields();
                for (int i = 0; i < fields.length; i++) {
                    Field field = fields[i];
                    if (field.getType().getName().equals(typeName)) {
                        if (seen == ordinal) {
                            field.setAccessible(true);
                            return field;
                        }
                        seen++;
                    }
                }
                type = type.getSuperclass();
            }
        } catch (Throwable ignored) {
        }
        return null;
    }

    /** Cached {@code axu currentScreen} field of {@code ave}. */
    private static Field screenField(Object minecraft) {
        if (minecraft == null) {
            return cachedScreenField;
        }
        Class<?> owner = minecraft.getClass();
        if (cachedScreenOwner != owner) {
            cachedScreenOwner = owner;
            cachedScreenField = findField(owner, "axu");
        }
        return cachedScreenField;
    }

    /** Cached {@code bfw framebuffer} field of {@code ave}. */
    private static Field framebufferField(Object minecraft) {
        if (minecraft == null) {
            return cachedFramebufferField;
        }
        Class<?> owner = minecraft.getClass();
        if (cachedFramebufferOwner != owner) {
            cachedFramebufferOwner = owner;
            cachedFramebufferField = findField(owner, "bfw");
        }
        return cachedFramebufferField;
    }

    /**
     * Bounded (owner, type, ordinal) -&gt; field cache. Synchronised because the network hooks
     * run on Netty threads while the render hooks run on the client thread.
     */
    private static synchronized Field cachedField(Class<?> owner, String typeName, int ordinal) {
        for (int i = 0; i < fieldCacheSize; i++) {
            if (fieldCacheOwners[i] == owner && fieldCacheOrdinals[i] == ordinal
                    && fieldCacheTypes[i].equals(typeName)) {
                return fieldCacheFields[i];
            }
        }
        Field found = findField(owner, typeName, ordinal);
        if (fieldCacheSize < FIELD_CACHE_CAPACITY) {
            fieldCacheOwners[fieldCacheSize] = owner;
            fieldCacheTypes[fieldCacheSize] = typeName;
            fieldCacheOrdinals[fieldCacheSize] = ordinal;
            fieldCacheFields[fieldCacheSize] = found;
            fieldCacheSize++;
        }
        return found;
    }

    /** Reads the first field of {@code typeName} from {@code owner}, or null. */
    private static Object readField(Object owner, String typeName) {
        return readField(owner, typeName, 0);
    }

    /** Reads the {@code ordinal}-th field of {@code typeName} from {@code owner}, or null. */
    private static Object readField(Object owner, String typeName, int ordinal) {
        if (owner == null) {
            return null;
        }
        try {
            Field field = cachedField(owner.getClass(), typeName, ordinal);
            return field == null ? null : field.get(owner);
        } catch (Throwable ignored) {
            return null;
        }
    }

    /** Reads an int field, or {@code fallback} when it is missing or not an int. */
    private static int readInt(Object owner, String typeName, int ordinal, int fallback) {
        Object value = readField(owner, typeName, ordinal);
        return value instanceof Integer ? ((Integer) value).intValue() : fallback;
    }

    private static Object readField(Object owner, Field field) {
        if (owner == null || field == null) {
            return null;
        }
        try {
            return field.get(owner);
        } catch (Throwable ignored) {
            return null;
        }
    }

    private static boolean writeField(Object owner, Field field, Object value) {
        if (owner == null || field == null) {
            return false;
        }
        try {
            field.set(owner, value);
            return true;
        } catch (Throwable ignored) {
            return false;
        }
    }

    /** Caps a cached string at {@link #MAX_CACHED_TEXT} characters; null becomes "". */
    private static String bounded(String value) {
        if (value == null) {
            return "";
        }
        return value.length() <= MAX_CACHED_TEXT ? value : value.substring(0, MAX_CACHED_TEXT);
    }
}
