import java.lang.reflect.Field;

import io.netty.channel.ChannelHandlerContext;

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
 * first. Nothing here may throw into the game: reflection is guarded and a failure answers with
 * the value the callback was handed (or void). Only the hooks that can observe real state do
 * (frame counter, current screen, framebuffer, resolution, shutdown flag); the rest are rule
 * anchors that hold the exact descriptor.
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

    /** Frames seen at {@code ave.av()} head since class load. */
    private static long frameCount;
    /** Last non-null screen seen at displayGuiScreen / setWorldAndResolution. */
    private static Object lastScreen;
    /** Set once {@code ave.g()} (shutdown) runs. */
    private static boolean shuttingDown;
    /** Last {@code setWorldAndResolution} width/height. */
    private static int screenWidth;
    private static int screenHeight;

    private static Class<?> cachedScreenOwner;
    private static Field cachedScreenField;
    private static Class<?> cachedFramebufferOwner;
    private static Field cachedFramebufferField;

    private Hooks() {}

    // ------------------------------------------------------------------
    // ave - net/minecraft/client/Minecraft
    // ------------------------------------------------------------------

    /** {@code ave#av()V} head: one frame tick. */
    public static void onFrame(ave minecraft) {
        try {
            frameCount++;
            Object screen = readField(minecraft, screenField(minecraft));
            if (screen != null) {
                lastScreen = screen;
            }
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
        } catch (Throwable ignored) {
        }
    }

    /** {@code ave#ax()V} head (right click). */
    public static void onClickMouse(ave minecraft) {
    }

    /** {@code ave#b(Z)V} head (sendClickBlockToController). */
    public static void onSendClickBlock(ave minecraft, boolean held) {
    }

    /** {@code ave#Z()V} head (dispatchKeypresses). */
    public static void onDispatchKeypresses(ave minecraft) {
    }

    /** {@code ave#e()V} head (refreshResources). */
    public static void onRefreshResources(ave minecraft) {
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

    /** {@code avo#a(F)V} head (renderGameOverlay). */
    public static void onRenderOverlay(avo hud, float partialTicks) {
    }

    /** {@code avo#a(F)V} return (renderGameOverlay). */
    public static void onRenderOverlayReturn(avo hud, float partialTicks) {
    }

    /** {@code avo#c()V} head (updateTick). */
    public static void onHudTick(avo hud) {
    }

    /** {@code avo#d(Lavr;)V} head (renderPlayerStats). */
    public static void onRenderPlayerStats(avo hud, avr stats) {
    }

    /** {@code avo#a(Lavr;F)V} head (renderTooltip). */
    public static void onRenderTooltip(avo hud, avr stats, float partialTicks) {
    }

    /** {@code avo#a(Lauk;Lavr;)V} head (renderScoreboard). */
    public static void onRenderScoreboard(avo hud, auk scoreboard, avr stats) {
    }

    // ------------------------------------------------------------------
    // axu - net/minecraft/client/gui/GuiScreen
    // ------------------------------------------------------------------

    /** {@code axu#k()V} head (handleMouseInput). */
    public static void onMouseInput(axu screen) {
    }

    /** {@code axu#a(CI)V} head (keyTyped). */
    public static void onKeyTyped(axu screen, char typed, int keyCode) {
    }

    /** {@code axu#a(III)V} head (mouseClicked). */
    public static void onMouseClicked(axu screen, int mouseX, int mouseY, int button) {
    }

    /** {@code axu#l()V} head (handleKeyboardInput). */
    public static void onKeyboardInput(axu screen) {
    }

    /** {@code axu#p()V} head (handleInput). */
    public static void onHandleInput(axu screen) {
    }

    /** {@code axu#a(IIF)V} head (drawScreen). */
    public static void onDrawScreen(axu screen, int mouseX, int mouseY, float partialTicks) {
    }

    /** {@code axu#a(Lave;II)V} head: remembers the layout size set on the screen. */
    public static void onSetWorldAndResolution(axu screen, ave minecraft, int width, int height) {
        try {
            screenWidth = width;
            screenHeight = height;
            lastScreen = screen;
        } catch (Throwable ignored) {
        }
    }

    // ------------------------------------------------------------------
    // bcy - net/minecraft/client/network/NetHandlerPlayClient
    // ------------------------------------------------------------------

    /** {@code bcy#a(Lhu;)V} head (handleTimeUpdate). */
    public static void onTimeUpdate(bcy handler, hu packet) {
    }

    /** {@code bcy#a(Lfy;)V} head (handleChat). */
    public static void onChat(bcy handler, fy packet) {
    }

    /** {@code bcy#a(Lgg;)V} head (handleCustomPayload). */
    public static void onCustomPayload(bcy handler, gg packet) {
    }

    /** {@code bcy#a(Lgf;)V} head (handleSetSlot). */
    public static void onSetSlot(bcy handler, gf packet) {
    }

    // ------------------------------------------------------------------
    // bfk - net/minecraft/client/renderer/EntityRenderer
    // ------------------------------------------------------------------

    /** {@code bfk#a(FJ)V} head (updateCameraAndRender). */
    public static void onUpdateCameraAndRender(bfk renderer, float partialTicks, long nanoTime) {
    }

    /** {@code bfk#b(FJ)V} head (renderWorld). */
    public static void onRenderWorld(bfk renderer, float partialTicks, long nanoTime) {
    }

    /** {@code bfk#a(IF)V} head (setupFog). */
    public static void onSetupFog(bfk renderer, int fogMode, float partialTicks) {
    }

    /** {@code bfk#f(F)V} head (orientCamera). */
    public static void onOrientCamera(bfk renderer, float partialTicks) {
    }

    /** {@code bfk#i(F)V} head (updateFogColor). */
    public static void onUpdateFogColor(bfk renderer, float partialTicks) {
    }

    /** {@code bfk#a(FZ)F} return-mode (getFOVModifier): value unchanged. */
    public static float onGetFOV(bfk renderer, float partialTicks, boolean hand, float value) {
        return value;
    }

    /** {@code bfk#c(F)V} head (renderRainSnow). */
    public static void onRenderRainSnow(bfk renderer, float partialTicks) {
    }

    /** {@code bfk#d(F)V} head (hurtCameraEffect). */
    public static void onHurtCamera(bfk renderer, float partialTicks) {
    }

    /** {@code bfk#a(IFJ)V} head (renderWorldPass). */
    public static void onRenderWorldPass(bfk renderer, int pass, float partialTicks, long nanoTime) {
    }

    // ------------------------------------------------------------------
    // ek - net/minecraft/network/NetworkManager
    // ------------------------------------------------------------------

    /** {@code ek#channelActive(Lio/netty/channel/ChannelHandlerContext;)V} head. */
    public static void onChannelActive(ek manager, ChannelHandlerContext context) {
    }

    /** {@code ek#channelInactive(Lio/netty/channel/ChannelHandlerContext;)V} head. */
    public static void onChannelInactive(ek manager, ChannelHandlerContext context) {
    }

    /** {@code ek#a(Lff;)V} head (sendPacket). */
    public static void onSendPacket(ek manager, ff packet) {
    }

    // ------------------------------------------------------------------
    // bfr - net/minecraft/client/renderer/RenderGlobal
    // ------------------------------------------------------------------

    /** {@code bfr#a(J)V} head (updateChunks). */
    public static void onUpdateChunks(bfr renderGlobal, long nanoTime) {
    }

    /** {@code bfr#a(Lpk;Lbia;F)V} head (renderEntities). */
    public static void onRenderEntities(bfr renderGlobal, pk entity, bia camera, float partialTicks) {
    }

    /** {@code bfr#a(FI)V} head (renderSky). */
    public static void onRenderSky(bfr renderGlobal, float partialTicks, int pass) {
    }

    /** {@code bfr#a(Lpk;DLbia;IZ)V} head (setupTerrain). */
    public static void onSetupTerrain(bfr renderGlobal, pk entity, double partialTicks,
            bia camera, int pass, boolean debug) {
    }

    // ------------------------------------------------------------------
    // bjl - net/minecraft/client/renderer/entity/RendererLivingEntity
    // ------------------------------------------------------------------

    /** {@code bjl#a(Lpr;DDDFF)V} head (doRender). */
    public static void onRenderLiving(bjl renderer, pr entity, double x, double y, double z,
            float yaw, float partialTicks) {
    }

    /** {@code bjl#a(Lpr;)Z} return-mode (canRenderName): value unchanged. */
    public static boolean onCanRenderName(bjl renderer, pr entity, boolean value) {
        return value;
    }

    /** {@code bjl#a(Lpr;FFFFFFF)V} head (renderLayers). */
    public static void onRenderLayers(bjl renderer, pr entity, float f0, float f1, float f2,
            float f3, float f4, float f5, float f6) {
    }

    /** {@code bjl#a(Lpr;FZ)Z} return-mode (setBrightness): value unchanged. */
    public static boolean onSetBrightness(bjl renderer, pr entity, float brightness, boolean value) {
        return value;
    }

    // ------------------------------------------------------------------
    // bln - net/minecraft/client/renderer/entity/RenderPlayer
    // ------------------------------------------------------------------

    /** {@code bln#a(Lbet;DDDFF)V} head (doRender). */
    public static void onRenderPlayer(bln renderer, bet player, double x, double y, double z,
            float yaw, float partialTicks) {
    }

    /** {@code bln#b(Lbet;)V} head (renderRightArm). */
    public static void onRenderRightArm(bln renderer, bet player) {
    }

    /** {@code bln#c(Lbet;)V} head (renderLeftArm). */
    public static void onRenderLeftArm(bln renderer, bet player) {
    }

    /** {@code bln#d(Lbet;)V} head (setModelVisibilities). */
    public static void onSetModelVisibilities(bln renderer, bet player) {
    }

    /** {@code bln#a(Lbet;F)V} head (preRenderCallback). */
    public static void onPreRenderPlayer(bln renderer, bet player, float partialTicks) {
    }

    // ------------------------------------------------------------------
    // avn - net/minecraft/client/gui/FontRenderer
    // ------------------------------------------------------------------

    /** {@code avn#a(CZ)F} return-mode (renderChar): value unchanged. */
    public static float onRenderChar(avn font, char character, boolean bold, float value) {
        return value;
    }

    /** {@code avn#a(Ljava/lang/String;Z)V} head (renderStringAtPos). */
    public static void onRenderStringAtPos(avn font, String text, boolean shadow) {
    }

    /** {@code avn#b(CZ)F} return-mode (renderUnicodeChar): value unchanged. */
    public static float onRenderUnicodeChar(avn font, char character, boolean bold, float value) {
        return value;
    }

    // ------------------------------------------------------------------
    // bjh - net/minecraft/client/renderer/entity/RenderItem
    // ------------------------------------------------------------------

    /** {@code bjh#a(Lpk;DDDFF)V} head (doRender). */
    public static void onRenderItem(bjh renderer, pk entity, double x, double y, double z,
            float yaw, float partialTicks) {
    }

    // ------------------------------------------------------------------
    // Reflection helpers - guarded, never throw
    // ------------------------------------------------------------------

    /** First declared field of {@code typeName} in {@code owner} or its superclasses. */
    private static Field findField(Class<?> owner, String typeName) {
        try {
            Class<?> type = owner;
            while (type != null && type != Object.class) {
                Field[] fields = type.getDeclaredFields();
                for (int i = 0; i < fields.length; i++) {
                    Field field = fields[i];
                    if (field.getType().getName().equals(typeName)) {
                        field.setAccessible(true);
                        return field;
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
}
