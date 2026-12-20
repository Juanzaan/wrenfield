import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

import io.netty.channel.ChannelHandlerContext;
import org.lwjgl.BufferUtils;
import org.lwjgl.input.Keyboard;
import org.lwjgl.opengl.GL11;
import org.lwjgl.opengl.GL12;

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
    /** Last {@code ave} instance seen; the platform-service proxies read its settings. */
    private static volatile Object lastMinecraft;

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

    // ---- temporary ESC-close probes (removed after the investigation) --------------------

    private static void probe(String label) {
        try {
            StringBuilder out = new StringBuilder(label).append('\n');
            StackTraceElement[] trace = Thread.currentThread().getStackTrace();
            for (int i = 0; i < trace.length && i < 30; i++) {
                out.append("  at ").append(trace[i]).append('\n');
            }
            java.io.FileOutputStream stream = new java.io.FileOutputStream(
                    System.getProperty("java.io.tmpdir") + java.io.File.separator + "swarm"
                            + java.io.File.separator + "esc-probe.txt", true);
            try {
                stream.write(out.toString().getBytes("UTF-8"));
            } finally {
                stream.close();
            }
        } catch (Throwable ignored) {
        }
    }

    /** {@code axu#a(CI)V} head: records the ESC key entry. */
    public static void onKeyProbe(axu screen, char typedChar, int keyCode) {
        if (keyCode == 1) {
            probe("axu.keyTyped ESC screen=" + (screen == null ? "null" : screen.getClass().getName()));
        }
    }

    /** {@code ave#a(Laxu;)V} head: records every displayGuiScreen argument. */
    public static void onDisplayProbe(ave minecraft, axu screen) {
        probe("ave.displayGuiScreen " + (screen == null ? "null" : screen.getClass().getName())
                + " running=" + namedField(minecraft, "B"));
    }

    /** {@code ave#m()V} head: the method that clears the run flag. */
    public static void onLoopStopProbe(ave minecraft) {
        probe("ave.m() " + stateProbe(minecraft));
    }

    /** {@code ave#g()} head: shutdownMinecraftApplet. */
    public static void onAppletStopProbe(ave minecraft) {
        probe("ave.g() " + stateProbe(minecraft));
    }

    /** {@code ave#a()V} return: why run() left (hasCrashed true = crash branch). */
    public static void onRunReturnProbe(ave minecraft) {
        probe("ave.a() returned " + stateProbe(minecraft));
    }

    /** Run-loop flags by name: B=running, V=hasCrashed, W=crashReporter. */
    private static String stateProbe(ave minecraft) {
        return "running=" + namedField(minecraft, "B")
                + " hasCrashed=" + namedField(minecraft, "V")
                + " reporter=" + namedField(minecraft, "W");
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

    // ---- Hurt cam (Lunar HurtCam) --------------------------------------------------------
    // Source: com/moonsworth/lunar/client/mod/render/hurtcam/HurtCam.java and the two event
    // payloads it handles, expebbmjyahque (one float "angle") and smsxisaiwruyxv (one float).
    // Lunar's mixin is a @ModifyArg on hurtCameraEffect (research/59 sec 6.2): the shake angle
    // is multiplied by hurtShakingIntensity (0 when disableHurtCam) and the attacked-at-yaw
    // rotation is zeroed when oldCameraTilt is on. The 1.8.9 method (bfk.d(F)V, verified by
    // javap) is: f = hurtTime - partialTicks; death rotate(40 - 8000/(deathTime + pt + 200));
    // if f < 0 return; f /= maxHurtTime; f = MathHelper.sin(f^4 * PI); yaw = attackedAtYaw;
    // rotate(-yaw, Y); rotate(-f*14, Z); rotate(f*14, Y). We re-run that exact body (the hook
    // is head-cancellable) with Lunar's two modifiers; at Lunar's defaults (intensity 1, no
    // disable, no old tilt) the callback returns false and vanilla runs untouched.
    private static volatile float hurtCamIntensity =
            readFloatProperty("ojbs.hurtCam.intensity", 1.0f, 0.0f, 2.0f);
    private static volatile boolean hurtCamDisabled =
            readBooleanProperty("ojbs.hurtCam.disable", false);
    private static volatile boolean hurtCamOldTilt =
            readBooleanProperty("ojbs.hurtCam.oldCameraTilt", false);

    /** Sets hurtShakingIntensity (Lunar range 0..2, default 1). */
    public static void setHurtCamIntensity(float value) {
        hurtCamIntensity = value < 0.0f ? 0.0f : (value > 2.0f ? 2.0f : value);
    }

    /** Sets disableHurtCam (default false): intensity becomes 0. */
    public static void setHurtCamDisabled(boolean disabled) {
        hurtCamDisabled = disabled;
    }

    /** Sets oldCameraTilt (default false): drops the attacked-at-yaw rotation. */
    public static void setHurtCamOldTilt(boolean oldTilt) {
        hurtCamOldTilt = oldTilt;
    }

    /**
     * {@code bfk#d(F)V} head, cancellable: applies the Lunar-modified hurt camera transform
     * and returns true when it took over, false (vanilla runs) at Lunar's defaults. The
     * rotation values and order are bytecode-exact against 1.8.9; the event-to-rotation
     * mapping (angle = shake, second value = attackedAtYaw) is inferred from the two event
     * shapes and the option names.
     */
    public static boolean onHurtCamera(bfk renderer, float partialTicks) {
        try {
            Hooks.partialTicks = partialTicks;
            float intensity = hurtCamDisabled ? 0.0f : hurtCamIntensity;
            boolean oldTilt = hurtCamOldTilt;
            if (intensity == 1.0f && !oldTilt) {
                return false;
            }
            ave minecraft = (ave) readField(renderer, "ave");
            pk view = minecraft == null ? null : minecraft.ac();
            if (!(view instanceof pr)) {
                return false;
            }
            pr player = (pr) view;
            float f = (float) player.au - partialTicks;
            float deathAngle = 0.0f;
            boolean dead = player.bn() <= 0.0f;
            if (dead) {
                float deathTime = (float) player.ax + partialTicks;
                deathAngle = 40.0f - 8000.0f / (deathTime + 200.0f);
            }
            // Everything that can fail is computed before the first GL call, so a late
            // failure can never leave half a rotation applied for vanilla to repeat.
            float shake = 0.0f;
            float yaw = 0.0f;
            // Vanilla tests fcmpg + ifge: NaN falls through to the shake, like !(f < 0).
            boolean shaking = !(f < 0.0f);
            if (shaking) {
                f /= (float) player.av;
                f = ns.a(f * f * f * f * (float) Math.PI);
                shake = f * 14.0f * intensity;
                yaw = oldTilt ? 0.0f : player.aw;
            }
            if (dead) {
                GL11.glRotatef(deathAngle, 0.0f, 0.0f, 1.0f);
            }
            if (shaking) {
                GL11.glRotatef(-yaw, 0.0f, 1.0f, 0.0f);
                GL11.glRotatef(-shake, 0.0f, 0.0f, 1.0f);
                GL11.glRotatef(shake, 0.0f, 1.0f, 0.0f);
            }
            return true;
        } catch (Throwable ignored) {
            return false;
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
    // bdb / adm - net/minecraft/client/multiplayer/WorldClient + World
    // ------------------------------------------------------------------
    // Weather changer (Lunar WeatherChanger): client-side rain/thunder override.
    // Source: com/moonsworth/lunar/client/mod/render/weatherchanger/WeatherChanger.java.
    // Its two accessors are pbykekwtpefnaq() - rain strength, 0 when weatherMode is CLEAR,
    // else the rainStrength option (0..1) - and jxtyorxmgdccto(vanillaStrength) - whether
    // to render precipitation for NATURAL/RAIN/SNOW/CLEAR. The vanilla call sites live in
    // Lunar's mixins, which the named corpus does not contain, so the semantic equivalent
    // is used here: the two World getters every consumer (renderRainSnow, fog, sky,
    // thunder sound, isRaining) reads are overridden. World.isRaining() is defined as
    // getRainStrength(1) > 0.2 (verified in bdb/adm bytecode), so forcing the getter is
    // exactly forcing the weather. Lunar's rain colour and lightning spawner are not
    // expressible from these hooks (documented in the rules file).

    /** Lunar weatherMode values (gtibxcywbftqyr.jwmcosmcshjsja order: natural, clear, rain, snow). */
    public static final int WEATHER_NATURAL = 0;
    public static final int WEATHER_CLEAR = 1;
    public static final int WEATHER_RAIN = 2;
    public static final int WEATHER_SNOW = 3;

    private static volatile int weatherMode = readWeatherModeProperty();
    private static volatile float weatherRainStrength =
            readFloatProperty("ojbs.weather.rainStrength", 1.0f, 0.0f, 1.0f);
    private static volatile boolean weatherThunderStorm =
            readBooleanProperty("ojbs.weather.thunderStorm", false);

    /** Sets weatherMode: {@link #WEATHER_NATURAL}, CLEAR, RAIN or SNOW. */
    public static void setWeatherMode(int mode) {
        weatherMode = mode < WEATHER_NATURAL || mode > WEATHER_SNOW ? WEATHER_NATURAL : mode;
    }

    /** Sets the rain strength used by RAIN/SNOW (Lunar range 0..1, default 1). */
    public static void setWeatherRainStrength(float strength) {
        weatherRainStrength = strength < 0.0f ? 0.0f : (strength > 1.0f ? 1.0f : strength);
    }

    /** Forces a thunderstorm (Lunar thunderStorm toggle, default false). */
    public static void setWeatherThunderStorm(boolean thunder) {
        weatherThunderStorm = thunder;
    }

    /**
     * {@code adm#j(F)F} return-mode (World.getRainStrength): the Lunar rain override.
     * NATURAL keeps the world value; CLEAR is 0; RAIN/SNOW is the configured strength.
     */
    public static float overrideRainStrength(float partialTicks, float value) {
        try {
            switch (weatherMode) {
                case WEATHER_CLEAR:
                    return 0.0f;
                case WEATHER_RAIN:
                case WEATHER_SNOW:
                    return weatherRainStrength;
                default:
                    return value;
            }
        } catch (Throwable ignored) {
            return value;
        }
    }

    /**
     * {@code adm#h(F)F} return-mode (World.getThunderStrength): CLEAR is 0, the
     * thunderStorm toggle forces full thunder, NATURAL keeps the world value. The
     * vanilla expression already multiplies by the (overridden) rain strength.
     */
    public static float overrideThunderStrength(float partialTicks, float value) {
        try {
            if (weatherMode == WEATHER_CLEAR) {
                return 0.0f;
            }
            if (weatherThunderStorm) {
                return value < 1.0f ? 1.0f : value;
            }
            return value;
        } catch (Throwable ignored) {
            return value;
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
        lastMinecraft = minecraft;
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
        try {
            String name = method.getName();
            Class<?> returnType = method.getReturnType();
            Object value = bridgeValue(minecraft, name, args);
            // Interface-valued accessors (texture manager, resource manager, settings, ...)
            // get the shared service proxy instead of null; world/player/screen getters keep
            // null as meaningful.
            if (value == null && returnType.isInterface()
                    && !returnType.getName().startsWith("java.")
                    && !name.startsWith("bridge$getCurrentScreen")
                    && !"bridge$getWorld".equals(name) && !"bridge$getPlayer".equals(name)) {
                value = service(returnType);
            }
            logBridgeCall(name, value);
            return bridgeCoerce(returnType, value);
        } catch (Throwable t) {
            return dispatchFailure("bridge", method, t);
        }
    }

    /**
     * Answer for a dispatch that threw: one bounded log line, then the method's typed zero so
     * the Lunar caller never sees an exception (or an unboxing null) from our proxy.
     */
    private static Object dispatchFailure(String kind, Method method, Throwable t) {
        try {
            String name = method == null ? "?" : method.getName();
            System.err.println("[ojbs-hooks] " + kind + " dispatch " + name + " failed: "
                    + t.getClass().getName()
                    + (t.getMessage() == null ? "" : ": " + t.getMessage()));
        } catch (Throwable ignored) {
        }
        try {
            return bridgeCoerce(method == null ? Object.class : method.getReturnType(), null);
        } catch (Throwable ignored) {
            return null;
        }
    }

    /**
     * The value behind one bridge method name. Only the methods with a cheap, verifiable
     * vanilla source are answered; everything else falls through to null and the coercion's
     * typed zero.
     */
    private static Object bridgeValue(Object minecraft, String name, Object[] args) {
        try {
            if ("bridge$getWorld".equals(name)) {
                Object world = readField(minecraft, "bdb");
                return world != null ? world : lastWorld;
            }
            if ("bridge$getPlayer".equals(name)) {
                Object player = readField(minecraft, "bew");
                return player != null ? player : lastPlayer;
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
        Class<?> returnType;
        try {
            returnType = method.getReturnType();
        } catch (Throwable t) {
            return dispatchFailure("handle", method, t);
        }
        try {
            String name = method.getName();
            Object value = null;
            try {
                if ("frkilymuphofvf".equals(name)) {
                    value = readField(minecraft, screenField(minecraft));
                } else if ("nkudldddcacxfm".equals(name)) {
                    value = location(String.valueOf(args == null || args.length < 1 ? "minecraft" : args[0]),
                            String.valueOf(args == null || args.length < 2 ? "" : args[1]));
                } else if ("getMinecraftVersion".equals(name)) {
                    value = lunarMinecraftVersion(returnType);
                }
            } catch (Throwable ignored) {
            }
            // Interface-valued accessors (renderer, pose stack, colour manager, ...) get the
            // shared service proxy instead of null; screen getters keep null as meaningful.
            if (value == null && returnType.isInterface()
                    && !returnType.getName().startsWith("java.")
                    && !"frkilymuphofvf".equals(name)
                    && !"afasfiixlowaxu".equals(name)) {
                value = service(returnType);
            }
            logHandleCall(name, value);
            return bridgeCoerce(returnType, value);
        } catch (Throwable t) {
            return dispatchFailure("handle", method, t);
        }
    }

    /**
     * The 1.8.x version descriptor from Lunar's version registry. The registry reads
     * {@code versions.conf} from the client files on first use; a null root means "use the
     * default install layout", which is how the offscreen spike seeded it (research/96).
     */
    private static Object lunarMinecraftVersion(Class<?> versionType) {
        if (versionType == null) {
            return null;
        }
        try {
            versionType.getMethod("fwhuthfvcmyekr", java.nio.file.Path.class)
                    .invoke(null, new Object[]{null});
            Object optional = versionType.getMethod("get", String.class).invoke(null, "1.8.9");
            return optional instanceof Optional ? ((Optional<?>) optional).orElse(null) : null;
        } catch (Throwable t) {
            return null;
        }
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
        // Collections and Optionals are never handed back null: Lunar chains on them.
        if (type == java.util.Optional.class) {
            return value instanceof java.util.Optional ? value : java.util.Optional.empty();
        }
        if (type == java.util.List.class) {
            return value instanceof java.util.List ? value : new ArrayList<Object>();
        }
        if (type == java.util.Set.class) {
            return value instanceof java.util.Set ? value : new LinkedHashSet<Object>();
        }
        if (type == java.util.Map.class) {
            return value instanceof java.util.Map ? value : new LinkedHashMap<Object, Object>();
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
    // Lunar platform services - Boot seeds the platform with these
    // ------------------------------------------------------------------
    // The real platform handle (legacy weaqwstgosdgnx) installs legacy wrapper objects
    // for every Lunar interface. Those wrappers name MCP-mapped game classes, which the
    // unremapped 1.8.9 runtime in this rig does not provide, so the helper answers the
    // same interfaces with dynamic proxies: real data where a live Minecraft object has
    // it (screen, world, player, settings, textures, resources), a typed zero otherwise.
    // One class file only: every handler is a lambda, never an anonymous class.

    /** Reused proxy per Lunar interface, so identity checks (==) in Lunar keep working. */
    private static final Map<Class<?>, Object> serviceProxies = new HashMap<Class<?>, Object>();
    /** LWJGL window handle for WebOSR's SystemConfig, cached after the first read. */
    private static long gameWindowHandle;
    /** Texture object per resource location (the font atlas keeps one per font page). */
    private static final Map<Object, Object> textureByLocation = new HashMap<Object, Object>();
    /** Resource location per texture object, for the atlas upload callback. */
    private static final Map<Object, Object> locationByTexture = new HashMap<Object, Object>();
    private static final Map<Object, Integer> textureGlIds = new HashMap<Object, Integer>();
    private static final Map<Object, int[]> textureDimensions = new HashMap<Object, int[]>();
    private static final Map<Object, Object> textureProviders = new HashMap<Object, Object>();
    /** Resource location proxies by "domain/path". */
    private static final Map<String, Object> locations = new HashMap<String, Object>();
    /** Domain/path behind a location proxy. */
    private static final Map<Object, String[]> locationTexts = new HashMap<Object, String[]>();
    /** Location per resource proxy, so bridge$getInputStream can reopen the asset. */
    private static final Map<Object, Object> resourceLocations = new HashMap<Object, Object>();
    /** Implemented/default method names already logged, bounded. */
    private static final Set<String> serviceLogged = new LinkedHashSet<String>();
    private static final int MAX_SERVICE_LOGGED = 128;
    private static int textureAllocations;
    private static int textureUploads;

    /** Marker for "this name is not handled" (null is a valid handled answer). */
    private static final Object NO_VALUE = new Object();

    /**
     * Returns a dynamic proxy implementing one Lunar platform interface. Boot uses it to
     * seed {@code fahpcbegjwhcpj} statics (pose stack, atlas uploader) and the handle/bridge
     * dispatchers use it for interface-valued returns. Cached per interface so repeated
     * lookups return the same object. Never throws.
     */
    public static Object service(Class<?> type) {
        if (type == null || !type.isInterface()) {
            return null;
        }
        synchronized (serviceProxies) {
            Object cached = serviceProxies.get(type);
            if (cached != null) {
                return cached;
            }
            Object proxy = newService(type);
            if (proxy != null) {
                serviceProxies.put(type, proxy);
            }
            return proxy;
        }
    }

    /** Uncached proxy of one interface; per-object services (resources) need their own. */
    private static Object newService(Class<?> type) {
        try {
            return Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[]{type},
                    (p, m, a) -> serviceCall(type, p, m, a));
        } catch (Throwable ignored) {
            return null;
        }
    }

    /** One call on a service proxy: known Lunar method names get real data, rest get zero. */
    private static Object serviceCall(Class<?> iface, Object proxy, Method method, Object[] args) {
        String name = method.getName();
        Class<?> ret = method.getReturnType();
        try {
            if ("toString".equals(name)) {
                String[] location = locationTexts.get(proxy);
                return location != null ? location[0] + ":" + location[1]
                        : "ojbs:" + iface.getSimpleName();
            }
            if ("hashCode".equals(name)) {
                return Integer.valueOf(System.identityHashCode(proxy));
            }
            if ("equals".equals(name)) {
                return Boolean.valueOf(args != null && args.length == 1 && proxy == args[0]);
            }
            Object known = serviceKnown(iface, proxy, name, ret, args);
            if (known != NO_VALUE) {
                logService(iface, name, "impl");
                return known;
            }
        } catch (Throwable t) {
            logService(iface, name, "failed: " + t);
        }
        Object fallback = serviceDefault(ret);
        logService(iface, name, fallback == null ? "default null" : "default zero");
        return fallback;
    }

    /** Known method names across the Lunar platform interfaces the menu path touches. */
    private static Object serviceKnown(Class<?> iface, Object proxy, String name, Class<?> ret,
            Object[] args) throws Exception {
        // ---- resource location (fqdfmzespimhyp) ----
        if ("bridge$getDomain".equals(name)) {
            String[] location = locationTexts.get(proxy);
            return location == null ? "minecraft" : location[0];
        }
        if ("bridge$getPath".equals(name)) {
            String[] location = locationTexts.get(proxy);
            return location == null ? "" : location[1];
        }
        // ---- texture object (dmrfjjjcbskmfx / grsqoxrvzjcdla) ----
        if ("bridge$getGlTextureId".equals(name)) {
            return Integer.valueOf(textureGlId(proxy));
        }
        if ("bridge$allocate".equals(name)) {
            allocateTexture(proxy, args);
            return null;
        }
        if ("bridge$upload".equals(name)) {
            uploadTexture(proxy, args);
            return null;
        }
        if ("bridge$uploadBgra".equals(name)) {
            uploadTextureBgra(proxy, args);
            return null;
        }
        if ("bridge$setFilter".equals(name)) {
            setTextureFilter(proxy, args);
            return null;
        }
        if ("bridge$release".equals(name)) {
            releaseTextureObject(proxy);
            return null;
        }
        if ("bridge$isAllocated".equals(name)) {
            return Boolean.valueOf(textureGlId(proxy) != 0);
        }
        if ("getCustomTexture".equals(name) || "bridge$getCustomTexture".equals(name)) {
            return textureProviders.get(proxy);
        }
        if ("bridge$setCustomTexture".equals(name)) {
            if (args != null && args.length == 1) {
                textureProviders.put(proxy, args[0]);
            }
            return null;
        }
        // ---- texture manager (cwhvusmysrterc) ----
        if ("bridge$getTexture".equals(name)) {
            return textureObject(args == null ? null : args[0], ret);
        }
        if ("bridge$readTexture".equals(name)) {
            return textureByLocation.get(args == null ? null : args[0]);
        }
        if ("bridge$loadTexture".equals(name)) {
            return Boolean.valueOf(loadTextureFromAssets(args == null ? null : args[0]));
        }
        if ("bridge$bindTexture".equals(name)) {
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, textureGlIdFor(args == null ? null : args[0]));
            return null;
        }
        if ("bridge$deleteTexture".equals(name)) {
            releaseTextureLocation(args == null ? null : args[0]);
            return null;
        }
        if ("bridge$loadCustomTexture".equals(name)) {
            return loadCustomTexture(args == null ? null : args[0],
                    args == null || args.length < 2 ? null : args[1]);
        }
        if ("bridge$getDynamicTextureLocation".equals(name)) {
            Object location = location("lunar",
                    "dynamic/" + String.valueOf(args == null ? "texture" : args[0]) + ".png");
            if (location != null && args != null && args.length > 1 && args[1] != null) {
                textureByLocation.put(location, args[1]);
                locationByTexture.put(args[1], location);
            }
            return location;
        }
        if ("bridge$getTextureMap".equals(name)) {
            return new LinkedHashMap<Object, Object>(textureByLocation);
        }
        // ---- atlas uploader (yhfjgerbrmdhts) ----
        if ("iredsmeezutynl".equals(name)) {
            uploadDecodedAtlas(args == null || args.length < 2 ? null : args[0],
                    args == null || args.length < 2 ? null : args[1]);
            return null;
        }
        // ---- resource manager (jjjnqorkurijzq) and resource (qshhdyadcpwnmf) ----
        if ("bridge$getResourceDomains".equals(name)) {
            Set<String> domains = new LinkedHashSet<String>();
            domains.add("lunar");
            domains.add("minecraft");
            return domains;
        }
        if ("bridge$getAllResources".equals(name)) {
            return new ArrayList<Object>();
        }
        if ("bridge$getResource".equals(name)) {
            return openResource(args == null || args.length == 0 ? null : args[0], ret);
        }
        if ("bridge$getInputStream".equals(name)) {
            Object location = resourceLocations.get(proxy);
            return openAsset(location != null ? location : args == null ? null : args[0]);
        }
        if ("bridge$hasMetadata".equals(name)) {
            return Boolean.FALSE;
        }
        if ("bridge$getResourcePackName".equals(name)) {
            return "lunar";
        }
        // ---- game settings (iizkhcotniljfe) and key bindings (oocxjjxnmtmxjq) ----
        if ("bridge$getKeyBindings".equals(name)) {
            return keyBindings(ret);
        }
        if ("bridge$getGuiScale".equals(name)) {
            int scale = namedInt(namedField(lastMinecraft, "t"), "aL", 1);
            return Integer.valueOf(scale <= 0 ? 1 : scale);
        }
        if ("bridge$isHideGui".equals(name)) {
            return Boolean.valueOf(namedBoolean(namedField(lastMinecraft, "t"), "aA"));
        }
        if ("bridge$getKey".equals(name)) {
            return keyEnum(namedInt(keyBindingOwners.get(proxy), "e", 0));
        }
        if ("bridge$getKeyName".equals(name) || "bridge$getKeyDescription".equals(name)
                || "bridge$getUntranslatedKeyDescription".equals(name)) {
            Object text = callNoArg(keyBindingOwners.get(proxy), "e");
            return text == null ? "" : text;
        }
        if ("bridge$getCategory".equals(name)) {
            Object text = callNoArg(keyBindingOwners.get(proxy), "g");
            return text == null ? "" : text;
        }
        if ("bridge$isKeyDown".equals(name)) {
            return Boolean.valueOf(Boolean.TRUE.equals(callNoArg(keyBindingOwners.get(proxy), "d")));
        }
        if ("bridge$getClashesWith".equals(name)) {
            return new LinkedHashSet<Object>();
        }
        if ("bridge$setKey".equals(name) || "bridge$setKeyBindState".equals(name)
                || "bridge$setKeyBindPressed".equals(name)
                || "bridge$setSiblingName".equals(name)
                || "bridge$setClashesWith".equals(name)) {
            return null;
        }
        // ---- item model registry (kurrljpoyrplqr lists): every getter is indexed ----
        if (ret == java.util.List.class && iface != null
                && "com.moonsworth.lunar.dqzijtbjmcqnnv.vqydovpdbkovoo.esxcbgfaixexlc.btbqkctrirbxpz"
                        .equals(iface.getName())) {
            return itemModels(iface);
        }
        // ---- pose stack (iruxwvimuputce / dsyiemeufrjqiy) ----
        if ("nwymqlznvumceu".equals(name) || "qhpbbyzjniyjme".equals(name)
                || "jxplrjxciicnfo".equals(name) || "bridge$isIdentity".equals(name)) {
            return Boolean.FALSE;
        }
        if ("qzluseggtjayvx".equals(name)) {
            return gpuInfo(ret);
        }
        // ---- 2D renderer (jaulzgjknckmal): the HUD's actual draw surface ----
        if ("bridge$guiWidth".equals(name)) {
            return Integer.valueOf(guiWidth());
        }
        if ("bridge$guiHeight".equals(name)) {
            return Integer.valueOf(guiHeight());
        }
        if ("bridge$getPoseStack".equals(name) || "bridge$getBufferSource".equals(name)) {
            return service(ret);
        }
        if ("bridge$fill$v1_20_0".equals(name)) {
            rendererFill(args);
            return null;
        }
        if ("bridge$fillGradient$v1_20_0".equals(name)) {
            rendererGradient(args);
            return null;
        }
        if ("bridge$scissor$1_20_0".equals(name)
                || "bridge$scissorAbsolute$v1_21_6".equals(name)) {
            rendererScissor(args);
            return null;
        }
        if ("bridge$stopScissor$1_20_0".equals(name)) {
            rendererStopScissor();
            return null;
        }
        if ("bridge$peekScissor$v1_21_6".equals(name)) {
            return rendererPeekScissor();
        }
        if ("bridge$drawStringNoBidi$v1_20_0".equals(name)) {
            if (args != null && args.length >= 6) {
                rendererText(String.valueOf(args[1]), ((Number) args[2]).intValue(),
                        ((Number) args[3]).intValue(), ((Number) args[4]).intValue(),
                        Boolean.TRUE.equals(args[5]));
            }
            return null;
        }
        if ("bridge$drawString$v1_20_0".equals(name) || "cqpilmunqpdhjt".equals(name)) {
            if (args != null && args.length >= 6) {
                rendererText(textOf(args[1]), ((Number) args[2]).intValue(),
                        ((Number) args[3]).intValue(), ((Number) args[4]).intValue(),
                        Boolean.TRUE.equals(args[5]));
            }
            return null;
        }
        // ---- game window (uohwjjaugtumyr): WebOSR needs the real HWND ----
        if ("bridge$getWindowHandle".equals(name)) {
            return Long.valueOf(gameWindowHandle());
        }
        if ("bridge$getDisplayHandle".equals(name)) {
            return Long.valueOf(0L);
        }
        return NO_VALUE;
    }

    // ---- 2D renderer backing (jaulzgjknckmal) -------------------------------------------
    // Lunar's HUD draws through this interface; no implementation ships in the jars, so the
    // proxy answers with immediate-mode GL in the GUI space Boot's overlay ortho sets up.

    private static final java.util.Deque<int[]> rendererScissors =
            new java.util.ArrayDeque<int[]>();
    private static final java.util.Set<String> rendererFailures =
            new java.util.HashSet<String>();
    private static int rendererFillCalls;
    private static int rendererTextCalls;

    /** GUI-space width: display width over the game's GUI scale, else the last screen size. */
    private static int guiWidth() {
        int display = namedInt(lastMinecraft, "d", 0);
        int scale = namedInt(namedField(lastMinecraft, "t"), "aL", 1);
        if (scale <= 0) {
            scale = 1;
        }
        if (display > 0) {
            return display / scale;
        }
        return screenWidth > 0 ? screenWidth : 854;
    }

    /** GUI-space height, same sources as {@link #guiWidth()}. */
    private static int guiHeight() {
        int display = namedInt(lastMinecraft, "e", 0);
        int scale = namedInt(namedField(lastMinecraft, "t"), "aL", 1);
        if (scale <= 0) {
            scale = 1;
        }
        if (display > 0) {
            return display / scale;
        }
        return screenHeight > 0 ? screenHeight : 480;
    }

    /** {@code bridge$fill$v1_20_0}: solid quad, ARGB, GUI space (origin top-left). */
    private static void rendererFill(Object[] args) {
        if (args == null || args.length < 5) {
            return;
        }
        try {
            int x1 = ((Number) args[0]).intValue();
            int y1 = ((Number) args[1]).intValue();
            int x2 = ((Number) args[2]).intValue();
            int y2 = ((Number) args[3]).intValue();
            int argb = ((Number) args[4]).intValue();
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            rendererColor(argb);
            GL11.glBegin(GL11.GL_QUADS);
            GL11.glVertex2i(x1, y1);
            GL11.glVertex2i(x1, y2);
            GL11.glVertex2i(x2, y2);
            GL11.glVertex2i(x2, y1);
            GL11.glEnd();
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            rendererFillCalls++;
        } catch (Throwable t) {
            logRendererFailure("fill", t);
        }
    }

    /** {@code bridge$fillGradient$v1_20_0}: vertical gradient between two ARGB colours. */
    private static void rendererGradient(Object[] args) {
        if (args == null || args.length < 6) {
            return;
        }
        try {
            int x1 = ((Number) args[0]).intValue();
            int y1 = ((Number) args[1]).intValue();
            int x2 = ((Number) args[2]).intValue();
            int y2 = ((Number) args[3]).intValue();
            int top = ((Number) args[4]).intValue();
            int bottom = ((Number) args[5]).intValue();
            GL11.glEnable(GL11.GL_BLEND);
            GL11.glDisable(GL11.GL_TEXTURE_2D);
            GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
            GL11.glShadeModel(GL11.GL_SMOOTH);
            GL11.glBegin(GL11.GL_QUADS);
            rendererColor(top);
            GL11.glVertex2i(x1, y1);
            GL11.glVertex2i(x2, y1);
            rendererColor(bottom);
            GL11.glVertex2i(x2, y2);
            GL11.glVertex2i(x1, y2);
            GL11.glEnd();
            GL11.glShadeModel(GL11.GL_FLAT);
            GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
            rendererFillCalls++;
        } catch (Throwable t) {
            logRendererFailure("gradient", t);
        }
    }

    private static void rendererColor(int argb) {
        GL11.glColor4f(((argb >> 16) & 0xFF) / 255.0f, ((argb >> 8) & 0xFF) / 255.0f,
                (argb & 0xFF) / 255.0f, ((argb >> 24) & 0xFF) / 255.0f);
    }

    /** {@code bridge$scissor$1_20_0}: pushes a GUI-space box and applies it in display pixels. */
    private static void rendererScissor(Object[] args) {
        if (args == null || args.length < 4) {
            return;
        }
        try {
            int[] box = new int[]{((Number) args[0]).intValue(),
                    ((Number) args[1]).intValue(), ((Number) args[2]).intValue(),
                    ((Number) args[3]).intValue()};
            rendererScissors.push(box);
            applyRendererScissor();
        } catch (Throwable t) {
            logRendererFailure("scissor", t);
        }
    }

    /** Pops the innermost scissor; disables the test when the stack is empty. */
    private static void rendererStopScissor() {
        try {
            if (!rendererScissors.isEmpty()) {
                rendererScissors.pop();
            }
            applyRendererScissor();
        } catch (Throwable t) {
            logRendererFailure("stopScissor", t);
        }
    }

    private static void applyRendererScissor() {
        if (rendererScissors.isEmpty()) {
            GL11.glDisable(GL11.GL_SCISSOR_TEST);
            return;
        }
        int[] box = rendererScissors.peek();
        int guiW = Math.max(1, guiWidth());
        int guiH = Math.max(1, guiHeight());
        int displayW = namedInt(lastMinecraft, "d", 0);
        int displayH = namedInt(lastMinecraft, "e", 0);
        if (displayW <= 0 || displayH <= 0) {
            displayW = guiW;
            displayH = guiH;
        }
        int x = box[0] * displayW / guiW;
        int w = box[2] * displayW / guiW;
        int h = box[3] * displayH / guiH;
        int y = displayH - (box[1] + box[3]) * displayH / guiH;
        GL11.glEnable(GL11.GL_SCISSOR_TEST);
        GL11.glScissor(x, y, Math.max(0, w), Math.max(0, h));
    }

    /** {@code bridge$peekScissor$v1_21_6}: current box, or the full GUI when none is set. */
    private static int[] rendererPeekScissor() {
        try {
            if (!rendererScissors.isEmpty()) {
                int[] box = rendererScissors.peek();
                return new int[]{box[0], box[1], box[2], box[3]};
            }
        } catch (Throwable t) {
            logRendererFailure("peekScissor", t);
        }
        return new int[]{0, 0, guiWidth(), guiHeight()};
    }

    /** Draws Lunar's string with Minecraft's own font renderer, shadow flag included. */
    private static void rendererText(String text, int x, int y, int color, boolean shadow) {
        if (text == null || text.length() == 0) {
            return;
        }
        try {
            avn font = rendererFont();
            if (font == null) {
                return;
            }
            font.a(text, (float) x, (float) y, color, shadow);
            rendererTextCalls++;
        } catch (Throwable t) {
            logRendererFailure("text", t);
        }
    }

    /** The game's primary font renderer ({@code ave.k}), null before the client exists. */
    private static avn rendererFont() {
        Object font = namedField(lastMinecraft, "k");
        return font instanceof avn ? (avn) font : null;
    }

    /** Plain text of a Lunar/Adventure component without depending on its type. */
    private static String textOf(Object component) {
        if (component == null) {
            return "";
        }
        if (component instanceof CharSequence) {
            return component.toString();
        }
        String[] getters = {"content", "getTextContent", "getString"};
        for (int i = 0; i < getters.length; i++) {
            try {
                Object value = component.getClass().getMethod(getters[i]).invoke(component);
                if (value instanceof String) {
                    return (String) value;
                }
            } catch (Throwable ignored) {
            }
        }
        try {
            return String.valueOf(component);
        } catch (Throwable t) {
            return "";
        }
    }

    /** One bounded line per distinct renderer failure; the HUD failure counter sees the rest. */
    private static void logRendererFailure(String op, Throwable t) {
        try {
            String key = op + ": " + t.getClass().getName();
            synchronized (rendererFailures) {
                if (rendererFailures.size() >= 16 || !rendererFailures.add(key)) {
                    return;
                }
            }
            System.err.println("[ojbs-hooks] renderer " + op + " failed: "
                    + t.getClass().getName()
                    + (t.getMessage() == null ? "" : ": " + t.getMessage()));
        } catch (Throwable ignored) {
        }
    }

    /**
     * A non-empty stand-in for Lunar's item model list: callers index it at 0 or 14, so an
     * empty proxy answer is an IndexOutOfBounds. The entries are proxies of the model
     * interface; a missing one only disables per-item rendering detail.
     */
    private static java.util.List<Object> itemModels(Class<?> iface) {
        java.util.List<Object> entries = new java.util.ArrayList<Object>();
        try {
            Class<?> entryType = Class.forName(
                    "com.moonsworth.lunar.dqzijtbjmcqnnv.ipdxrqqfrjdoyq.kurrljpoyrplqr",
                    false, iface.getClassLoader());
            Object entry = service(entryType);
            for (int i = 0; i < 16 && entry != null; i++) {
                entries.add(entry);
            }
        } catch (Throwable ignored) {
        }
        return entries;
    }

    /**
     * The GPU info record behind {@code iruxwvimuputce.qzluseggtjayvx()}: the real GL
     * strings so Lunar's renderer probe has something coherent to read instead of null.
     */
    private static Object gpuInfo(Class<?> type) {
        if (type == null) {
            return null;
        }
        try {
            int maxTexture = 4096;
            try {
                maxTexture = GL11.glGetInteger(GL11.GL_MAX_TEXTURE_SIZE);
            } catch (Throwable ignored) {
            }
            return type.getConstructor(String.class, String.class, String.class, String.class,
                            int.class)
                    .newInstance(glString(GL11.GL_RENDERER), glString(GL11.GL_VERSION),
                            glString(GL11.GL_VERSION), glString(GL11.GL_VENDOR),
                            Integer.valueOf(maxTexture));
        } catch (Throwable t) {
            return null;
        }
    }

    /** One GL string, "unknown" when the context does not answer. */
    private static String glString(int name) {
        try {
            String value = GL11.glGetString(name);
            return value == null ? "unknown" : value;
        } catch (Throwable t) {
            return "unknown";
        }
    }

    /**
     * The LWJGL window handle, read once from the display's peer info (the same HWND
     * Minecraft created); 0 when the internals cannot be reached.
     */
    private static long gameWindowHandle() {
        if (gameWindowHandle != 0L) {
            return gameWindowHandle;
        }
        try {
            Object drawable = org.lwjgl.opengl.Display.getDrawable();
            Class<?> type = drawable.getClass();
            while (type != null) {
                try {
                    Field field = type.getDeclaredField("peer_info");
                    field.setAccessible(true);
                    Object peer = field.get(drawable);
                    if (peer == null) {
                        return 0L;
                    }
                    Method hwnd = peer.getClass().getMethod("getHwnd");
                    hwnd.setAccessible(true);
                    gameWindowHandle = ((Number) hwnd.invoke(peer)).longValue();
                    return gameWindowHandle;
                } catch (NoSuchFieldException next) {
                    type = type.getSuperclass();
                }
            }
        } catch (Throwable ignored) {
        }
        return 0L;
    }

    /** Return-type zero for a service method that has no real source. */
    private static Object serviceDefault(Class<?> type) {
        if (type == null || type == void.class) {
            return null;
        }
        if (type == boolean.class) {
            return Boolean.FALSE;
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
        if (type == char.class) {
            return Character.valueOf('\0');
        }
        if (type == String.class) {
            return "";
        }
        if (type == Optional.class) {
            return Optional.empty();
        }
        if (type == List.class) {
            return new ArrayList<Object>();
        }
        if (type == Set.class) {
            return new LinkedHashSet<Object>();
        }
        if (type == Map.class) {
            return new LinkedHashMap<Object, Object>();
        }
        if (type.isInterface() && !type.getName().startsWith("java.")) {
            return service(type);
        }
        return null;
    }

    /** One bounded log line per interface+method: what was implemented and what is zero. */
    private static void logService(Class<?> iface, String name, String how) {
        if (name == null || serviceLogged.size() >= MAX_SERVICE_LOGGED) {
            return;
        }
        String key = iface.getSimpleName() + "#" + name;
        if (serviceLogged.add(key)) {
            System.err.println("[ojbs-hooks] service " + key + " -> " + how);
        }
    }

    // ---- resource locations -------------------------------------------------------------

    /**
     * One stable proxy per domain/path implementing Lunar's resource-location interface
     * ({@code fqdfmzespimhyp}). The real platform returns a remapped
     * {@code ResourceLocation} made to implement the interface by a mixin; without the
     * remapper a vanilla {@code jy} does not satisfy the interface, so the proxy is the
     * only shape that works.
     */
    private static Object location(String domain, String path) {
        String key = domain + "/" + path;
        synchronized (locations) {
            Object cached = locations.get(key);
            if (cached != null) {
                return cached;
            }
            Class<?> type = interfaceNamed(
                    "com.moonsworth.lunar.dqzijtbjmcqnnv.ghqtkprcdbowtf.fqdfmzespimhyp");
            Object proxy = type == null ? null : newService(type);
            if (proxy == null) {
                return null;
            }
            locationTexts.put(proxy, new String[]{domain, path});
            locations.put(key, proxy);
            return proxy;
        }
    }

    /** Domain of a location object through its Lunar methods, or "minecraft". */
    private static String locationDomain(Object location) {
        if (location == null) {
            return "minecraft";
        }
        String[] known = locationTexts.get(location);
        if (known != null) {
            return known[0];
        }
        try {
            return String.valueOf(location.getClass().getMethod("bridge$getDomain")
                    .invoke(location));
        } catch (Throwable t) {
            return "minecraft";
        }
    }

    /** Path of a location object through its Lunar methods, or "". */
    private static String locationPath(Object location) {
        if (location == null) {
            return "";
        }
        String[] known = locationTexts.get(location);
        if (known != null) {
            return known[1];
        }
        try {
            return String.valueOf(location.getClass().getMethod("bridge$getPath")
                    .invoke(location));
        } catch (Throwable t) {
            return "";
        }
    }

    /** First class of that name reachable from the helper's loader, or null. */
    private static Class<?> interfaceNamed(String name) {
        try {
            return Class.forName(name, false, Hooks.class.getClassLoader());
        } catch (Throwable t) {
            return null;
        }
    }

    // ---- resource manager ---------------------------------------------------------------

    /** Opens {@code assets/<domain>/<path>} from the classpath (Lunar jars are on it). */
    private static java.io.InputStream openAsset(Object location) {
        String domain = locationDomain(location);
        String path = locationPath(location);
        ClassLoader loader = Hooks.class.getClassLoader();
        java.io.InputStream stream = loader == null ? null
                : loader.getResourceAsStream("assets/" + domain + "/" + path);
        if (stream == null) {
            stream = ClassLoader.getSystemResourceAsStream("assets/" + domain + "/" + path);
        }
        return stream;
    }

    /** One resource proxy for a location: the classpath stream, no metadata. */
    private static Object openResource(Object location, Class<?> resourceType) {
        if (location == null || resourceType == null || !resourceType.isInterface()) {
            return null;
        }
        java.io.InputStream probe = openAsset(location);
        if (probe == null) {
            return null;
        }
        try {
            probe.close();
        } catch (Throwable ignored) {
        }
        Object resource = newService(resourceType);
        if (resource != null) {
            resourceLocations.put(resource, location);
        }
        return resource;
    }

    // ---- textures -----------------------------------------------------------------------

    /** Texture object for a location, created on first use and cached. */
    private static Object textureObject(Object location, Class<?> type) {
        if (location == null || type == null || !type.isInterface()) {
            return null;
        }
        Object existing = textureByLocation.get(location);
        if (existing != null && type.isInstance(existing)) {
            return existing;
        }
        Object proxy = service(type);
        if (proxy == null) {
            return null;
        }
        textureByLocation.put(location, proxy);
        locationByTexture.put(proxy, location);
        return proxy;
    }

    /** GL texture id of a texture object, 0 when never allocated. */
    private static int textureGlId(Object texture) {
        Integer id = textureGlIds.get(texture);
        return id == null ? 0 : id.intValue();
    }

    /** GL texture id of a location, 0 when never assigned. */
    private static int textureGlIdFor(Object location) {
        Integer id = textureGlIds.get(location);
        return id == null ? 0 : id.intValue();
    }

    /** Allocates the backing GL texture named by {@code bridge$allocate}. */
    private static void allocateTexture(Object texture, Object[] args) {
        Object location = locationByTexture.get(texture);
        int width = args != null && args.length > 2 && args[2] instanceof Number
                ? ((Number) args[2]).intValue() : 1;
        int height = args != null && args.length > 3 && args[3] instanceof Number
                ? ((Number) args[3]).intValue() : 1;
        int id = GL11.glGenTextures();
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
        GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, Math.max(1, width),
                Math.max(1, height), 0, GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE,
                (ByteBuffer) null);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, GL11.GL_LINEAR);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, GL11.GL_LINEAR);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL11.GL_CLAMP);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL11.GL_CLAMP);
        textureGlIds.put(texture, Integer.valueOf(id));
        if (location != null) {
            textureGlIds.put(location, Integer.valueOf(id));
            textureDimensions.put(location, new int[]{width, height});
        }
        textureAllocations++;
    }

    /** {@code bridge$upload(int level, int x, int y, int ?, int[] argb)}. */
    private static void uploadTexture(Object texture, Object[] args) {
        if (args == null || args.length < 5 || !(args[args.length - 1] instanceof int[])) {
            return;
        }
        int level = number(args[0]);
        int x = number(args[1]);
        int y = number(args[2]);
        int[] pixels = (int[]) args[args.length - 1];
        Object location = locationByTexture.get(texture);
        int[] dim = location == null ? null : textureDimensions.get(location);
        int width = dim != null ? dim[0] : Math.max(1, pixels.length);
        int height = pixels.length % width == 0 ? pixels.length / width
                : (dim != null ? dim[1] : 1);
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, textureGlId(texture));
        GL11.glTexSubImage2D(GL11.GL_TEXTURE_2D, level, x, y, width, height,
                GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, toRgba(pixels, width, height));
        textureUploads++;
    }

    /** {@code bridge$uploadBgra(int x, int y, int w, int h, ByteBuffer, skipPx, skipRows, stride)}. */
    private static void uploadTextureBgra(Object texture, Object[] args) {
        if (args == null || args.length < 5 || !(args[4] instanceof ByteBuffer)) {
            return;
        }
        int x = number(args[0]);
        int y = number(args[1]);
        int width = number(args[2]);
        int height = number(args[3]);
        ByteBuffer data = (ByteBuffer) args[4];
        int skipPixels = args.length > 5 ? number(args[5]) : 0;
        int skipRows = args.length > 6 ? number(args[6]) : 0;
        int strideBytes = args.length > 7 ? number(args[7]) : 0;
        int id = textureGlId(texture);
        if (id == 0 || width <= 0 || height <= 0) {
            return;
        }
        int previousRow = GL11.glGetInteger(3314);
        int previousSkipRows = GL11.glGetInteger(3315);
        int previousSkipPixels = GL11.glGetInteger(3316);
        int previousAlign = GL11.glGetInteger(3317);
        try {
            GL11.glPixelStorei(3315, skipRows);
            GL11.glPixelStorei(3316, skipPixels);
            GL11.glPixelStorei(3314, strideBytes > 0 ? Math.max(1, strideBytes / 4) : width);
            GL11.glPixelStorei(3317, 4);
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
            GL11.glTexSubImage2D(GL11.GL_TEXTURE_2D, 0, x, y, width, height,
                    GL12.GL_BGRA, GL11.GL_UNSIGNED_BYTE, data.duplicate());
            textureUploads++;
        } finally {
            GL11.glPixelStorei(3315, previousSkipRows);
            GL11.glPixelStorei(3316, previousSkipPixels);
            GL11.glPixelStorei(3314, previousRow);
            GL11.glPixelStorei(3317, previousAlign);
        }
    }

    /** Nearest vs linear from the first blur boolean. */
    private static void setTextureFilter(Object texture, Object[] args) {
        boolean blur = args != null && args.length > 0 && Boolean.TRUE.equals(args[0]);
        int id = textureGlId(texture);
        if (id == 0) {
            return;
        }
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
        int filter = blur ? GL11.GL_LINEAR : GL11.GL_NEAREST;
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, filter);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, filter);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL11.GL_CLAMP);
        GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL11.GL_CLAMP);
    }

    /** Deletes the GL texture behind one texture object. */
    private static void releaseTextureObject(Object texture) {
        Object location = locationByTexture.remove(texture);
        if (location != null) {
            releaseTextureLocation(location);
        }
        Integer id = textureGlIds.remove(texture);
        if (id != null && id.intValue() > 0) {
            GL11.glDeleteTextures(id.intValue());
        }
    }

    /** Deletes the GL texture behind one location and forgets its object. */
    private static void releaseTextureLocation(Object location) {
        Integer id = textureGlIds.remove(location);
        if (id != null && id.intValue() > 0) {
            GL11.glDeleteTextures(id.intValue());
        }
        Object texture = textureByLocation.remove(location);
        if (texture != null) {
            locationByTexture.remove(texture);
            textureGlIds.remove(texture);
            textureProviders.remove(texture);
        }
        textureDimensions.remove(location);
    }

    /**
     * {@code bridge$loadCustomTexture(location, provider)}: create the texture object,
     * store the provider and run its {@code jhuypmzfluuryg(resourceManager, texture)}
     * callback, which is where Lunar registers the font page and schedules its raster.
     */
    private static Object loadCustomTexture(Object location, Object provider) {
        if (location == null || provider == null) {
            return null;
        }
        Method factory = null;
        Class<?>[] parameterTypes = null;
        Method[] methods = provider.getClass().getMethods();
        for (int i = 0; i < methods.length; i++) {
            if ("jhuypmzfluuryg".equals(methods[i].getName())
                    && methods[i].getParameterCount() == 2) {
                factory = methods[i];
                parameterTypes = methods[i].getParameterTypes();
                break;
            }
        }
        if (factory == null) {
            return null;
        }
        Object texture = textureObject(location, parameterTypes[1]);
        if (texture == null) {
            return null;
        }
        textureProviders.put(texture, provider);
        try {
            factory.invoke(provider, service(parameterTypes[0]), texture);
        } catch (Throwable t) {
            logService(parameterTypes[1], "jhuypmzfluuryg", "failed: " + t);
        }
        return texture;
    }

    /** Loads {@code assets/<domain>/<path>} as a GL texture (icons, backgrounds). */
    private static boolean loadTextureFromAssets(Object location) {
        if (location == null) {
            return false;
        }
        if (textureGlIdFor(location) != 0) {
            return true;
        }
        try {
            java.io.InputStream stream = openAsset(location);
            if (stream == null) {
                return false;
            }
            java.awt.image.BufferedImage image;
            try {
                image = javax.imageio.ImageIO.read(stream);
            } finally {
                stream.close();
            }
            if (image == null) {
                return false;
            }
            int width = image.getWidth();
            int height = image.getHeight();
            int id = GL11.glGenTextures();
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
            GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, width, height, 0,
                    GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, (ByteBuffer) null);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, GL11.GL_LINEAR);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, GL11.GL_LINEAR);
            int[] pixels = new int[width * height];
            image.getRGB(0, 0, width, height, pixels, 0, width);
            // Rows are top-down in the image and bottom-up in GL.
            ByteBuffer buffer = BufferUtils.createByteBuffer(width * height * 4);
            for (int row = height - 1; row >= 0; row--) {
                for (int column = 0; column < width; column++) {
                    int argb = pixels[row * width + column];
                    buffer.put((byte) ((argb >> 16) & 0xFF));
                    buffer.put((byte) ((argb >> 8) & 0xFF));
                    buffer.put((byte) (argb & 0xFF));
                    buffer.put((byte) ((argb >> 24) & 0xFF));
                }
            }
            buffer.flip();
            GL11.glTexSubImage2D(GL11.GL_TEXTURE_2D, 0, 0, 0, width, height,
                    GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, buffer);
            textureGlIds.put(location, Integer.valueOf(id));
            textureDimensions.put(location, new int[]{width, height});
            textureUploads++;
            return true;
        } catch (Throwable t) {
            logService(Hooks.class, "loadTexture", "failed: " + t);
            return false;
        }
    }

    /** Copies a decoded ARGB atlas page into the font page's GL texture. */
    private static void uploadDecodedAtlas(Object decoded, Object texture) {
        try {
            if (decoded == null || texture == null) {
                return;
            }
            Class<?> type = decoded.getClass();
            int width = ((Number) type.getMethod("getWidth").invoke(decoded)).intValue();
            int height = ((Number) type.getMethod("getHeight").invoke(decoded)).intValue();
            int[] pixels = (int[]) type.getMethod("yvagdyzxneskyx").invoke(decoded);
            if (pixels == null || width <= 0 || height <= 0) {
                return;
            }
            Object location = locationByTexture.get(texture);
            int id = textureGlId(texture);
            if (id == 0) {
                id = GL11.glGenTextures();
                GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, GL11.GL_LINEAR);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, GL11.GL_LINEAR);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL11.GL_CLAMP);
                GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL11.GL_CLAMP);
                textureGlIds.put(texture, Integer.valueOf(id));
                if (location != null) {
                    textureGlIds.put(location, Integer.valueOf(id));
                    textureDimensions.put(location, new int[]{width, height});
                }
                textureAllocations++;
            }
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
            GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, width, height, 0,
                    GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, toRgba(pixels, width, height));
            textureUploads++;
            logService(Hooks.class, "uploadDecoded", width + "x" + height + " into " + location);
        } catch (Throwable t) {
            logService(Hooks.class, "uploadDecoded", "failed: " + t);
        }
    }

    /** ARGB int[] to a ready-to-upload RGBA ByteBuffer. */
    private static ByteBuffer toRgba(int[] pixels, int width, int height) {
        ByteBuffer buffer = BufferUtils.createByteBuffer(width * height * 4);
        for (int i = 0; i < width * height; i++) {
            int argb = pixels[i];
            buffer.put((byte) ((argb >> 16) & 0xFF));
            buffer.put((byte) ((argb >> 8) & 0xFF));
            buffer.put((byte) (argb & 0xFF));
            buffer.put((byte) ((argb >> 24) & 0xFF));
        }
        buffer.flip();
        return buffer;
    }

    /** int argument, 0 when absent. */
    private static int number(Object value) {
        return value instanceof Number ? ((Number) value).intValue() : 0;
    }

    // ---- Lunar Ref bootstrap ------------------------------------------------------------
    // Ref.<clinit> asks IchorAPI for the Ichor pipeline and throws when the Lunar agent
    // never installed one (this rig launches the game on a plain classpath). The class
    // takes a documented test path - IchorAPI is skipped when an org.junit frame is on
    // the stack (research/119) - so the helper defines one tiny org.junit.Frame class in
    // its own loader and touches Ref from inside it. Ref then initialises with
    // IS_TEST=true, which is exactly the state Lunar's own unit tests run in.

    private static final String REF_CLASS = "com.moonsworth.lunar.client.util.Ref";
    private static boolean junitFrameTried;

    /** Forces {@code Ref} to initialise in its JUnit/test mode once per session. */
    public static void prepareLunarRef() {
        if (junitFrameTried) {
            return;
        }
        junitFrameTried = true;
        try {
            // Hooks may be defined by the game loader (parent-first) while the helper loader
            // that owns a public define() lives on Boot; resolve it through Boot's field.
            ClassLoader loader = helperLoader();
            if (loader == null) {
                logService(Hooks.class, "prepareLunarRef", "no helper loader");
                return;
            }
            Class<?> frame = ensureJUnitFrame(loader);
            if (frame == null) {
                logService(Hooks.class, "prepareLunarRef", "org.junit.Frame not defined");
                return;
            }
            Method run = frame.getMethod("run", Runnable.class);
            run.invoke(null, (Runnable) () -> {
                try {
                    Class.forName(REF_CLASS, true, loader);
                } catch (Throwable ignored) {
                }
            });
            logService(Hooks.class, "prepareLunarRef", "Ref initialised in test mode");
        } catch (Throwable t) {
            logService(Hooks.class, "prepareLunarRef", "failed: " + t);
        }
    }

    /** The Boot$ByteLoader instance (public define), read from Boot's static field. */
    private static ClassLoader helperLoader() {
        try {
            Class<?> boot = Class.forName("ojbs.ingame.Boot", true, Hooks.class.getClassLoader());
            Field field = boot.getDeclaredField("helperLoader");
            field.setAccessible(true);
            Object value = field.get(null);
            return value instanceof ClassLoader ? (ClassLoader) value : null;
        } catch (Throwable t) {
            return null;
        }
    }

    /** The org.junit.Frame class, defined into the helper loader on first use. */
    private static Class<?> ensureJUnitFrame(ClassLoader loader) {
        try {
            return Class.forName("org.junit.Frame", true, loader);
        } catch (Throwable missing) {
            // not defined yet
        }
        try {
            byte[] bytes = junitFrameBytes();
            if (bytes == null) {
                return null;
            }
            Method define = loader.getClass().getMethod("define", String.class, byte[].class);
            define.invoke(loader, "org.junit.Frame", bytes);
            return Class.forName("org.junit.Frame", true, loader);
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * Class file for {@code public class org.junit.Frame { public static void run(Runnable r)
     * { r.run(); } }} - the one frame {@code Ref.isJUnitTest} looks for. Hand-emitted because
     * the helper ships exactly one class file and cannot add a compiled org.junit source.
     */
    private static byte[] junitFrameBytes() {
        try {
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            java.io.DataOutputStream data = new java.io.DataOutputStream(out);
            data.writeInt(0xCAFEBABE);
            data.writeShort(0);                 // minor
            data.writeShort(52);                // major: Java 8
            data.writeShort(14);                // constant pool count (13 entries + 1)
            utf8(data, "org/junit/Frame");       // #1
            data.writeByte(7);
            data.writeShort(1);                 // #2 Class #1
            utf8(data, "java/lang/Object");      // #3
            data.writeByte(7);
            data.writeShort(3);                 // #4 Class #3
            utf8(data, "run");                  // #5
            utf8(data, "(Ljava/lang/Runnable;)V"); // #6
            utf8(data, "java/lang/Runnable");    // #7
            data.writeByte(7);
            data.writeShort(7);                 // #8 Class #7
            utf8(data, "Code");                 // #9
            data.writeByte(12);
            data.writeShort(5);
            data.writeShort(6);                 // #10 NameAndType run:(Runnable)V
            utf8(data, "()V");                  // #11
            data.writeByte(12);
            data.writeShort(5);
            data.writeShort(11);                // #12 NameAndType run:()V
            data.writeByte(11);                 // InterfaceMethodref
            data.writeShort(8);
            data.writeShort(12);                // #13 InterfaceMethodref Runnable.run:()V
            data.writeShort(0x0021);             // public super
            data.writeShort(2);                 // this
            data.writeShort(4);                 // super
            data.writeShort(0);                 // interfaces
            data.writeShort(0);                 // fields
            data.writeShort(1);                 // methods
            data.writeShort(0x0009);             // public static
            data.writeShort(5);                 // run
            data.writeShort(6);                 // descriptor
            data.writeShort(1);                 // one method attribute: Code
            data.writeShort(9);                 // "Code"
            data.writeInt(19);                  // attribute length
            data.writeShort(1);                 // max_stack
            data.writeShort(1);                 // max_locals
            data.writeInt(7);                   // code length
            data.writeByte(0x2A);                // aload_0
            data.writeByte(0xB9);                // invokeinterface
            data.writeShort(13);                // #13
            data.writeByte(1);                  // argument count
            data.writeByte(0);                  // reserved: must be zero
            data.writeByte(0xB1);                // return
            data.writeShort(0);                 // exception table
            data.writeShort(0);                 // code attributes
            data.writeShort(0);                 // class attributes
            data.flush();
            return out.toByteArray();
        } catch (Throwable t) {
            return null;
        }
    }

    /** One CONSTANT_Utf8 entry. */
    private static void utf8(java.io.DataOutputStream data, String text) throws java.io.IOException {
        data.writeByte(1);
        data.writeUTF(text);
    }

    // ---- key bindings -------------------------------------------------------------------

    /** Vanilla key binding behind each key binding proxy. */
    private static final Map<Object, Object> keyBindingOwners = new HashMap<Object, Object>();

    /** The live {@code avb[]} as an array of Lunar key binding proxies. */
    private static Object keyBindings(Class<?> type) {
        if (type == null || !type.isArray()) {
            return null;
        }
        Class<?> element = type.getComponentType();
        Object bindings = namedField(namedField(lastMinecraft, "t"), "aw");
        if (!(bindings instanceof Object[])) {
            return java.lang.reflect.Array.newInstance(element, 0);
        }
        Object[] source = (Object[]) bindings;
        Object array = java.lang.reflect.Array.newInstance(element, source.length);
        for (int i = 0; i < source.length; i++) {
            Object proxy = newService(element);
            if (proxy != null && source[i] != null) {
                keyBindingOwners.put(proxy, source[i]);
            }
            java.lang.reflect.Array.set(array, i, proxy);
        }
        return array;
    }

    /** Lunar key enum constant for a LWJGL key code, matched on its {@code vk} field. */
    private static Object keyEnum(int keyCode) {
        try {
            Class<?> type = Class.forName(
                    "com.moonsworth.lunar.dqzijtbjmcqnnv.sjijmguhcnryvq.qpfgpgrqdtskzu",
                    false, Hooks.class.getClassLoader());
            Object[] values = (Object[]) type.getMethod("values").invoke(null);
            Method getVk = type.getMethod("getVk");
            for (int i = 0; i < values.length; i++) {
                if (((Number) getVk.invoke(values[i])).intValue() == keyCode) {
                    return values[i];
                }
            }
            return type.getField("KEY_NONE").get(null);
        } catch (Throwable t) {
            return null;
        }
    }

    /** No-arg method by exact name on an object, or null. */
    private static Object callNoArg(Object owner, String name) {
        if (owner == null) {
            return null;
        }
        try {
            Method method = owner.getClass().getMethod(name);
            return method.invoke(owner);
        } catch (Throwable t) {
            return null;
        }
    }

    /** Boolean field by name, false when absent. */
    private static boolean namedBoolean(Object owner, String name) {
        Object value = namedField(owner, name);
        return value instanceof Boolean && ((Boolean) value).booleanValue();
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

    /** Boolean system property, or {@code fallback} when absent/unreadable. Never throws. */
    private static boolean readBooleanProperty(String key, boolean fallback) {
        try {
            String value = System.getProperty(key);
            return value == null ? fallback : Boolean.parseBoolean(value.trim());
        } catch (Throwable t) {
            return fallback;
        }
    }

    /**
     * Float system property clamped to {@code min..max}; {@code fallback} when absent,
     * unparsable or not finite. Never throws.
     */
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

    /** {@code ojbs.weather.mode}: natural (default), clear, rain or snow. Never throws. */
    private static int readWeatherModeProperty() {
        try {
            String value = System.getProperty("ojbs.weather.mode", "natural");
            if (value == null) {
                return WEATHER_NATURAL;
            }
            String mode = value.trim();
            if ("clear".equalsIgnoreCase(mode)) {
                return WEATHER_CLEAR;
            }
            if ("rain".equalsIgnoreCase(mode)) {
                return WEATHER_RAIN;
            }
            if ("snow".equalsIgnoreCase(mode)) {
                return WEATHER_SNOW;
            }
            return WEATHER_NATURAL;
        } catch (Throwable t) {
            return WEATHER_NATURAL;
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
