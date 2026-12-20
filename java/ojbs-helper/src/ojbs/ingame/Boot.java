package ojbs.ingame;

import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.net.URL;
import java.net.URLClassLoader;

import org.lwjgl.input.Keyboard;
import org.lwjgl.input.Mouse;
import org.lwjgl.opengl.GL11;

/**
 * Agent boot shim: defines the default-package helper classes in one dedicated child
 * ClassLoader (avoids the signed 1.8.9 jar signer mismatch) and exposes their static entry
 * points to JNI without a compile-time reference to the default package.
 *
 * <p>The Lunar mod menu is resolved reflectively through a parent-delegating loader (see
 * {@link #openLunarMenu(Object)}): Lunar classes come from the game's own loader when they are
 * already loaded, or from the Lunar jars listed on {@code java.class.path}. Every Lunar name is
 * per-release and every failure falls back to the ojbs screen.
 */
public final class Boot {
    public static final class ByteLoader extends ClassLoader {
        /**
         * Embedded helper class files this loader defines: the default-package helper trio and
         * {@code ojbs/Hooks}, the callback host for the Lunar patch rules. The boot shim pair
         * ({@code ojbs/ingame/Boot}, {@code Boot$ByteLoader}) is defined by the agent in the
         * parent loader instead.
         */
        public static final String[] EMBEDDED_CLASSES = {
            "OjbsHelper", "OjbsScreen", "OjbsWorld", "ojbs/Hooks"
        };

        public ByteLoader(ClassLoader parent) {
            super(parent);
        }

        /** True when {@code name} (binary or internal form) is one of the embedded classes. */
        public static boolean isEmbedded(String name) {
            if (name == null) {
                return false;
            }
            String normalized = name.replace('.', '/');
            for (int i = 0; i < EMBEDDED_CLASSES.length; i++) {
                if (EMBEDDED_CLASSES[i].equals(normalized)) {
                    return true;
                }
            }
            return false;
        }

        public Class<?> define(String name, byte[] bytes) {
            return defineClass(name, bytes, 0, bytes.length);
        }

        /**
         * Parent-first like the JVM default, except for classes this loader has already
         * defined: {@link #define} registers them here, and the parent may carry an older
         * copy of the same name (the Lunar adapter shadowed for the unremapped game).
         */
        @Override
        protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            synchronized (getClassLoadingLock(name)) {
                Class<?> loaded = findLoadedClass(name);
                if (loaded == null) {
                    loaded = super.loadClass(name, false);
                }
                if (resolve) {
                    resolveClass(loaded);
                }
                return loaded;
            }
        }
    }



    private static Method onFrameMethod;
    private static Method openMenuMethod;
    private static Method setHudCosmeticsMethod;
    private static Method setCosmeticsPanelMethod;
    private static Method setWorldTextureMethod;
    private static Method clearWorldAttachmentsMethod;
    private static Method addWorldAttachmentMethod;
    private static Method setWorldModelMethod;
    private static Method clearWaypointsMethod;
    private static Method setBeamMethod;
    private static Method setBorderMethod;
    private static Method setHighlightMethod;
    private static Method setLabelMethod;
    // Locker preview wrappers: the agent pushes the projected quad rows and drains the
    // preview requests out of the edit ring. Optional like the rest.
    private static Method setPreviewQuadsMethod;
    private static Method drainPreviewEditsMethod;
    private static Method getPreviewQuadsMethod;
    private static Method getPreviewRevisionMethod;
    // Apollo module wrappers: optional like the rest, an older helper leaves them null.
    private static Method setHologramsMethod;
    private static Method setMarkersMethod;
    private static Method setNametagsMethod;
    private static Method setGlowColorsMethod;
    private static Method setLimbMasksMethod;
    private static Method setEntityOverridesMethod;
    private static Method setHeightLimitMethod;
    private static Method setTntCountdownMethod;
    private static Method setVignetteMethod;
    private static Method setCooldownMethod;
    private static Method setNotificationMethod;
    private static Method setTitleMethod;
    private static Method setTeamMembersMethod;
    private static Method onEntityRenderMethod;
    private static ClassLoader helperLoader;
    private static ClassLoader lunarLoader;
    private static boolean ready;
    private static boolean worldCallFailureLogged;
    private static int lunarMenuFailures;
    /** Distinct openLunarMenu skip reasons already logged (bounded by their count). */
    private static final java.util.Set<String> lunarMenuSkipReasons =
            new java.util.HashSet<String>();
    private static boolean lunarWrapFailureLogged;
    /** Per-feature circuit breakers: one throw disables that feature, not the frame loop. */
    private static boolean lunarHotkeyDisabled;
    private static boolean lunarInputDisabled;
    private static boolean lunarMenuStateDisabled;

    // ---- Lunar menu input state (research/97) -------------------------------------------
    // The adapter is a real GuiScreen, so vanilla feeds it whenever it is the current screen.
    // These fields exist for the other case: the menu is displayed but the adapter is not
    // mc.m, so nothing in the vanilla input path reaches it.
    private static Object lunarScreen;
    private static Object lunarWrapper;
    private static Object lunarReturnBridge;
    private static Object lunarOpenedFrom;
    private static Method lunarDisplayMethod;
    private static Method lunarWheelMethod;
    private static Constructor<?> lunarPositionCtor;
    private static Method lunarAdapterKey;
    private static Method lunarAdapterClick;
    private static Method lunarAdapterRelease;
    private static Method lunarAdapterClose;
    private static Method lunarHasTextFocus;
    private static Method lunarScreenEditing;
    private static Field lunarWrapperWidth;
    private static Field lunarWrapperHeight;
    private static Field mcCurrentScreen;
    private static Field mcWorld;
    private static Field mcDisplayWidth;
    private static Field mcDisplayHeight;
    // Platform bootstrap (fahpcbegjwhcpj): the handle first, then the Minecraft bridge.
    // Both installs are one-shot in Lunar itself (IllegalStateException on a second call),
    // so each is guarded by the corresponding getter returning null.
    private static Object lunarBridge;
    private static boolean lunarBootstrapTried;
    private static boolean lunarBootstrapFailureLogged;
    private static boolean lunarInputReady;
    private static boolean lunarWrapperCurrent;
    private static boolean lunarRawSuspended;
    private static boolean lunarRawUnavailable;
    private static boolean lunarInputFailureLogged;
    /** Polled mouse buttons 0..4 (left, right, middle, back, forward). */
    private static final int LUNAR_MOUSE_BUTTONS = 5;
    /** LWJGL key indices polled for press edges; 255 is the end of its table. */
    private static final int LUNAR_KEY_LIMIT = 255;
    private static final boolean[] lunarButtonsDown = new boolean[LUNAR_MOUSE_BUTTONS];
    private static final boolean[] lunarKeysDown = new boolean[LUNAR_KEY_LIMIT + 1];
    private static int lunarHeldKey = -1;
    private static long lunarHeldSince;
    private static long lunarLastRepeat;
    /** Last screen seen by logMenuState, for the opened/closed markers the rig reads. */
    private static Object menuScreen;
    /** RSHIFT state and the previous frame's screen, for the Lunar menu swap. */
    private static boolean menuHotkeyHeld;
    private static Object menuPreviousScreen;

    // Lunar names are per-release (research/52 section 1.2); a miss is caught and falls back.
    private static final String LUNAR_SCREEN =
            "com.moonsworth.lunar.client.bhpewoijxhvutg.qzccivjzzflgzg.sexwudjluyhhpl";
    private static final String LUNAR_MC_BRIDGE =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.kewlwgzrxblseh";
    private static final String LUNAR_SCREEN_BRIDGE =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.unvfyvqjemomyl";
    private static final String LUNAR_OPEN_REASON =
            "com.moonsworth.lunar.client.fezrnkshcocqyz.sxfhddqftyswiu.jfkrvxvhvxfjnp$cjjxjbcfxowpyd";
    private static final String LUNAR_PLATFORM_HOLDER =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj";
    private static final String LUNAR_HANDLE =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.hgdaycbdwtbxyh";
    /**
     * 1.8.9 platform handle Lunar's own bootstrap installs:
     * {@code vbnshjtpctuvun.lunar$main -> fahpcbegjwhcpj.ymgswctanvtsev(new weaqwstgosdgnx())}
     * (javap, legacy-0.1.0-SNAPSHOT-all-nomappings.jar).
     *
     * <p>Not constructed in this process: {@code weaqwstgosdgnx} implements
     * {@code hgdaycbdwtbxyh}, whose method signatures name MCP-mapped game types
     * ({@code net/minecraft/network/INetHandler}); those names only exist after Lunar's
     * runtime remapper runs (the live run fails with
     * {@code NoClassDefFoundError: net/minecraft/network/INetHandler}). A dynamic proxy of
     * the interface answers the same calls without resolving those descriptors.
     */
    private static final String LUNAR_LEGACY_PLATFORM =
            "com.moonsworth.lunar.legacy.weaqwstgosdgnx";
    /**
     * GuiScreen adapter around a Lunar screen (research/96):
     * {@code yymypbqnkqzdbp(viyeftxhtqjajc)} extends GuiScreen and implements
     * {@code dzjznukuyxfrkr}. It is what the platform handle's {@code afasfiixlowaxu}
     * returns, and it can be constructed directly when the handle is a proxy.
     */
    private static final String LUNAR_SCREEN_ADAPTER =
            "com.moonsworth.lunar.legacy.wrapper.ylnphcspucmvrc.fupypbydmmcbic.yymypbqnkqzdbp";
    /**
     * Class root of the remapped adapter: the same adapter class with its MCP game names
     * rewritten to the unremapped 1.8.9 runtime names. Overridable with
     * {@code -Dojbs.lunar.adapter.dir=...}; a missing directory is simply not listed.
     */
    private static final String LUNAR_ADAPTER_DIR_PROPERTY = "ojbs.lunar.adapter.dir";
    private static final String LUNAR_ADAPTER_DIR_DEFAULT =
            "swarm" + File.separator + "adapter";
    private static final String LUNAR_VIEW =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.viyeftxhtqjajc";
    private static final int MAX_LUNAR_MENU_FAILURES = 3;

    // ---- Lunar manager + platform seeding ------------------------------------------------
    // The manager registry is `rcbefujmxdxvps`: its constructor-time provider load builds
    // every Lunar manager and installs the platform statics most menu widgets read
    // (`dcfaadmmtheqoa` throws "Managers map is null" until that has run once). The real
    // client runs it from `yzupzsqzjhhecr.init()` at startGame, a mixin path this rig does
    // not apply, so the helper drives the same two calls itself.
    private static final String LUNAR_MANAGER_REGISTRY =
            "com.moonsworth.lunar.client.fezrnkshcocqyz.rcbefujmxdxvps";
    private static final String LUNAR_OSR_MANAGER =
            "com.moonsworth.lunar.client.ui.osr.zdthopanofqskc";
    private static final String LUNAR_OSR_DEFAULTS =
            "com.moonsworth.lunar.client.ui.osr.cssgtaryujgmwm";
    private static final String LUNAR_VERSION_REGISTRY =
            "com.moonsworth.lunar.dfnxgqdagtcvby.inbrlcbzrsvdpb";
    private static final String LUNAR_FONT_MANAGER =
            "com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.ouhvuxxouywikl";
    private static boolean lunarManagersTried;
    private static boolean lunarManagersLoaded;
    private static boolean lunarManagersFailureLogged;
    private static boolean lunarPlatformSeeded;
    private static boolean lunarPoseStackSet;
    private static boolean lunarUploaderSet;
    private static boolean lunarPackRegistrySet;
    private static boolean lunarClientSet;
    private static boolean lunarItemRegistrySet;
    private static int lunarItemPredicatesSeeded;
    private static boolean lunarWebOsrSeeded;
    private static boolean lunarRefPrepared;

    /**
     * Runs {@code ojbs.Hooks.prepareLunarRef()} once, on the first frame: Lunar's {@code Ref}
     * utility throws during its static init unless it runs inside an org.junit frame, and
     * the menu path touches it long before the manager registry is loaded. Preparing it
     * early keeps the failure from happening somewhere the helper cannot see it.
     */
    private static void prepareLunarRefOnce() {
        if (lunarRefPrepared) {
            return;
        }
        lunarRefPrepared = true;
        try {
            Class<?> hooks = Class.forName("ojbs.Hooks", true, helperLoader);
            hooks.getMethod("prepareLunarRef").invoke(null);
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.prepareLunarRef failed: " + t);
        }
    }

    // Lunar menu input surface (research/97). Names are per-release like the class names above;
    // each one is resolved once at open and a miss only disables that channel.
    /** Lunar screen wheel event {@code njsmnwasucjiom(int, pos)} (research/97 section 3.7). */
    private static final String LUNAR_M_WHEEL = "njsmnwasucjiom";
    /** Lunar screen "a child widget is editing" test {@code dwggilfigqynlw()} (section 3.6). */
    private static final String LUNAR_M_EDITING = "dwggilfigqynlw";
    /** Vanilla {@code axu} keyTyped / mouseClicked / mouseReleased, overridden by the adapter. */
    private static final String ADAPTER_KEY_TYPED = "a";
    private static final String ADAPTER_MOUSE_CLICKED = "a";
    private static final String ADAPTER_MOUSE_RELEASED = "b";
    /** {@code axu} itself; an override declared here is the vanilla no-op, not the Lunar one. */
    private static final String VANILLA_GUI_SCREEN = "axu";
    /** Wheel is delivered raw; Lunar accumulates delta/3 and quantises to 5 px steps. */
    private static final int LUNAR_WHEEL_LIMIT = 1200;
    /** Held-key repeat, matching the OS shape Lunar expects (500 ms / ~30 Hz). */
    private static final long LUNAR_REPEAT_DELAY_NANOS = 500000000L;
    private static final long LUNAR_REPEAT_PERIOD_NANOS = 33000000L;

    private Boot() {}

    /**
     * Define OjbsScreen + OjbsHelper + OjbsWorld in one child loader and cache the static
     * entry points. {@code worldBytes} may be empty for an older helper build (world pass
     * stays disabled; HUD still boots).
     */
    public static synchronized boolean init(byte[] helperBytes, byte[] screenBytes, byte[] worldBytes) {
        if (ready) {
            return true;
        }
        try {
            ByteLoader loader = new ByteLoader(ClassLoader.getSystemClassLoader());
            Class<?> screen = loader.define("OjbsScreen", screenBytes);
            Class<?> helper = loader.define("OjbsHelper", helperBytes);
            onFrameMethod = helper.getMethod("onFrame", Object.class);
            openMenuMethod = helper.getMethod("openMenu", Object.class);
            // Optional cosmetics setters: an older helper without them still boots.
            try {
                setHudCosmeticsMethod = helper.getMethod("setHudCosmetics", String.class);
            } catch (Throwable missing) {
                setHudCosmeticsMethod = null;
            }
            try {
                setCosmeticsPanelMethod = helper.getMethod("setCosmeticsPanel", String.class);
            } catch (Throwable missing) {
                setCosmeticsPanelMethod = null;
            }
            // Apollo HUD wrappers: resolved one by one so an older OjbsHelper still boots.
            try {
                setCooldownMethod = helper.getMethod("setCooldown", String.class, long.class,
                        int.class);
            } catch (Throwable missing) {
                setCooldownMethod = null;
            }
            try {
                setNotificationMethod = helper.getMethod("setNotification", String.class,
                        String.class, long.class);
            } catch (Throwable missing) {
                setNotificationMethod = null;
            }
            try {
                setTitleMethod = helper.getMethod("setTitle", String.class, long.class,
                        float.class);
            } catch (Throwable missing) {
                setTitleMethod = null;
            }
            try {
                setTeamMembersMethod = helper.getMethod("setTeamMembers", String[].class);
            } catch (Throwable missing) {
                setTeamMembersMethod = null;
            }
            // Optional in-world renderer: define only when bytes were provided and resolvable.
            if (worldBytes != null && worldBytes.length > 0) {
                Class<?> world = null;
                try {
                    world = loader.define("OjbsWorld", worldBytes);
                    setWorldTextureMethod = world.getMethod("setTexture", int.class, int.class,
                            int.class, int.class, int.class, byte[].class);
                    clearWorldAttachmentsMethod = world.getMethod("clearAttachments");
                    addWorldAttachmentMethod = world.getMethod("addAttachment", String.class,
                            String.class, int.class, long.class);
                } catch (Throwable missing) {
                    setWorldTextureMethod = null;
                    clearWorldAttachmentsMethod = null;
                    addWorldAttachmentMethod = null;
                }
                // Phase-2 entry points: optional one by one so an older OjbsWorld still boots.
                if (world != null) {
                    try {
                        setWorldModelMethod = world.getMethod("setModel", int.class, int.class,
                                int.class, float.class, float[].class, float[].class);
                    } catch (Throwable missing) {
                        setWorldModelMethod = null;
                    }
                    try {
                        clearWaypointsMethod = world.getMethod("clearWaypoints");
                    } catch (Throwable missing) {
                        clearWaypointsMethod = null;
                    }
                    try {
                        setBeamMethod = world.getMethod("setBeam", int.class, int.class, int.class,
                                int.class, boolean.class);
                    } catch (Throwable missing) {
                        setBeamMethod = null;
                    }
                    try {
                        setBorderMethod = world.getMethod("setBorder", int.class, int.class,
                                int.class, int.class, int.class);
                    } catch (Throwable missing) {
                        setBorderMethod = null;
                    }
                    try {
                        setHighlightMethod = world.getMethod("setHighlight", int.class, int.class,
                                int.class, int.class, float.class);
                    } catch (Throwable missing) {
                        setHighlightMethod = null;
                    }
                    try {
                        setLabelMethod = world.getMethod("setLabel", String.class, double.class,
                                double.class, double.class, int.class);
                    } catch (Throwable missing) {
                        setLabelMethod = null;
                    }
                    try {
                        setPreviewQuadsMethod = world.getMethod("setPreviewQuads", String[].class);
                    } catch (Throwable missing) {
                        setPreviewQuadsMethod = null;
                    }
                    try {
                        drainPreviewEditsMethod = world.getMethod("drainPreviewEdits");
                    } catch (Throwable missing) {
                        drainPreviewEditsMethod = null;
                    }
                    try {
                        getPreviewQuadsMethod = world.getMethod("getPreviewQuads");
                    } catch (Throwable missing) {
                        getPreviewQuadsMethod = null;
                    }
                    try {
                        getPreviewRevisionMethod = world.getMethod("getPreviewRevision");
                    } catch (Throwable missing) {
                        getPreviewRevisionMethod = null;
                    }
                    try {
                        onEntityRenderMethod = world.getMethod("onEntityRender", Object.class,
                                double.class, double.class, double.class, float.class);
                    } catch (Throwable missing) {
                        onEntityRenderMethod = null;
                    }
                    // Apollo world wrappers: optional one by one (see the family table).
                    try {
                        setHologramsMethod = world.getMethod("setHolograms", String[].class);
                    } catch (Throwable missing) {
                        setHologramsMethod = null;
                    }
                    try {
                        setMarkersMethod = world.getMethod("setMarkers", String[].class);
                    } catch (Throwable missing) {
                        setMarkersMethod = null;
                    }
                    try {
                        setNametagsMethod = world.getMethod("setNametags", String[].class);
                    } catch (Throwable missing) {
                        setNametagsMethod = null;
                    }
                    try {
                        setGlowColorsMethod = world.getMethod("setGlowColors", String[].class);
                    } catch (Throwable missing) {
                        setGlowColorsMethod = null;
                    }
                    try {
                        setLimbMasksMethod = world.getMethod("setLimbMasks", String[].class);
                    } catch (Throwable missing) {
                        setLimbMasksMethod = null;
                    }
                    try {
                        setEntityOverridesMethod =
                                world.getMethod("setEntityOverrides", String[].class);
                    } catch (Throwable missing) {
                        setEntityOverridesMethod = null;
                    }
                    try {
                        setHeightLimitMethod =
                                world.getMethod("setHeightLimit", int.class, String.class);
                    } catch (Throwable missing) {
                        setHeightLimitMethod = null;
                    }
                    try {
                        setTntCountdownMethod =
                                world.getMethod("setTntCountdown", String[].class);
                    } catch (Throwable missing) {
                        setTntCountdownMethod = null;
                    }
                    try {
                        setVignetteMethod = world.getMethod("setVignette", float.class, int.class);
                    } catch (Throwable missing) {
                        setVignetteMethod = null;
                    }
                }
            }
            helperLoader = loader;
            ready = true;
            System.err.println("[ojbs-helper] Boot ready (helper=" + helper.getName()
                    + ", screen=" + screen.getName()
                    + ", world=" + (setWorldTextureMethod != null) + ")");
            return true;
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.init failed: " + t);
            return false;
        }
    }

    /** Backwards-compatible 2-arg init (no in-world renderer). */
    public static boolean init(byte[] helperBytes, byte[] screenBytes) {
        return init(helperBytes, screenBytes, null);
    }

    /**
     * Define one extra embedded helper class (for example {@code ojbs.Hooks}) in the dedicated
     * loader after {@link #init(byte[], byte[])}. The name must be listed in
     * {@link ByteLoader#EMBEDDED_CLASSES}. Returns the defined class, or null when the loader
     * is not ready or the bytes are empty. Never throws.
     */
    public static synchronized Class<?> defineEmbedded(String name, byte[] bytes) {
        if (!ready || helperLoader == null
                || !ByteLoader.isEmbedded(name) || bytes == null || bytes.length == 0) {
            return null;
        }
        try {
            return ((ByteLoader) helperLoader).define(name, bytes);
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.defineEmbedded failed: " + t);
            return null;
        }
    }

    /** Push the single-line HUD cosmetics summary into OjbsHelper; never throws into the game. */
    public static void setHudCosmetics(String line) {
        if (!ready) {
            return;
        }
        try {
            Method method = setHudCosmeticsMethod;
            if (method != null) {
                method.invoke(null, line);
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.setHudCosmetics failed: " + t);
        }
    }

    /** Push the multi-line Cosmetics panel text into OjbsHelper; never throws into the game. */
    public static void setCosmeticsPanel(String text) {
        if (!ready) {
            return;
        }
        try {
            Method method = setCosmeticsPanelMethod;
            if (method != null) {
                method.invoke(null, text);
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.setCosmeticsPanel failed: " + t);
        }
    }

    /** Register/replace one decoded world texture; true when OjbsWorld accepted the call. */
    public static boolean setWorldTexture(int slot, int width, int height, int frames,
            int frametime, byte[] rgba) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setWorldTextureMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, Integer.valueOf(slot), Integer.valueOf(width),
                    Integer.valueOf(height), Integer.valueOf(frames),
                    Integer.valueOf(frametime), rgba);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setWorldTexture", t);
            return false;
        }
    }

    /** Clear the queued world attachments before pushing a fresh scene. */
    public static boolean clearWorldAttachments() {
        if (!ready) {
            return false;
        }
        try {
            Method method = clearWorldAttachmentsMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("clearWorldAttachments", t);
            return false;
        }
    }

    /** Queue one player -> texture attachment ({@code kind} is "cloak" or "wings"). */
    public static boolean addWorldAttachment(String uuid, String kind, int slot, long cosmeticId) {
        if (!ready) {
            return false;
        }
        try {
            Method method = addWorldAttachmentMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, uuid, kind, Integer.valueOf(slot), Long.valueOf(cosmeticId));
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("addWorldAttachment", t);
            return false;
        }
    }

    /** Upload one posed model (parallel float arrays); true when OjbsWorld accepted it. */
    public static boolean setWorldModel(int slot, int textureSlot, int quadCount, float anchorY,
            float[] positions, float[] uvs) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setWorldModelMethod;
            if (method == null) {
                return false;
            }
            Object result = method.invoke(null, Integer.valueOf(slot), Integer.valueOf(textureSlot),
                    Integer.valueOf(quadCount), Float.valueOf(anchorY), positions, uvs);
            return Boolean.TRUE.equals(result);
        } catch (Throwable t) {
            logWorldCallFailure("setWorldModel", t);
            return false;
        }
    }

    /** Drop the queued 3D waypoint primitives before a fresh push. */
    public static boolean clearWaypoints() {
        if (!ready) {
            return false;
        }
        try {
            Method method = clearWaypointsMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("clearWaypoints", t);
            return false;
        }
    }

    public static boolean setBeam(int x, int y, int z, int color, boolean throughBlocks) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setBeamMethod;
            if (method == null) {
                return false;
            }
            Object result = method.invoke(null, Integer.valueOf(x), Integer.valueOf(y),
                    Integer.valueOf(z), Integer.valueOf(color), Boolean.valueOf(throughBlocks));
            return Boolean.TRUE.equals(result);
        } catch (Throwable t) {
            logWorldCallFailure("setBeam", t);
            return false;
        }
    }

    public static boolean setBorder(int minX, int minZ, int maxX, int maxZ, int color) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setBorderMethod;
            if (method == null) {
                return false;
            }
            Object result = method.invoke(null, Integer.valueOf(minX), Integer.valueOf(minZ),
                    Integer.valueOf(maxX), Integer.valueOf(maxZ), Integer.valueOf(color));
            return Boolean.TRUE.equals(result);
        } catch (Throwable t) {
            logWorldCallFailure("setBorder", t);
            return false;
        }
    }

    public static boolean setHighlight(int x, int y, int z, int color, float lineWidth) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setHighlightMethod;
            if (method == null) {
                return false;
            }
            Object result = method.invoke(null, Integer.valueOf(x), Integer.valueOf(y),
                    Integer.valueOf(z), Integer.valueOf(color), Float.valueOf(lineWidth));
            return Boolean.TRUE.equals(result);
        } catch (Throwable t) {
            logWorldCallFailure("setHighlight", t);
            return false;
        }
    }

    public static boolean setLabel(String text, double x, double y, double z, int color) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setLabelMethod;
            if (method == null) {
                return false;
            }
            Object result = method.invoke(null, text, Double.valueOf(x), Double.valueOf(y),
                    Double.valueOf(z), Integer.valueOf(color));
            return Boolean.TRUE.equals(result);
        } catch (Throwable t) {
            logWorldCallFailure("setLabel", t);
            return false;
        }
    }

    // ---- Locker preview wrappers ---------------------------------------------------------
    // The rows are ojbs_render::preview quads in camera space, one pipe-separated row each
    // (see OjbsWorld). setPreviewQuads is the agent -> helper push; drainPreviewEdits is the
    // helper -> agent request path through the shared edit ring.

    /** Replaces the Locker's 3D preview rows; true when OjbsWorld accepted the push. */
    public static boolean setPreviewQuads(String[] rows) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setPreviewQuadsMethod;
            if (method == null) {
                return false;
            }
            Object result = method.invoke(null, (Object) rows);
            return Boolean.TRUE.equals(result);
        } catch (Throwable t) {
            logWorldCallFailure("setPreviewQuads", t);
            return false;
        }
    }

    /** Drains queued {@code preview|request|...} entries from the edit ring (oldest first). */
    public static String[] drainPreviewEdits() {
        if (!ready) {
            return new String[0];
        }
        try {
            Method method = drainPreviewEditsMethod;
            if (method == null) {
                return new String[0];
            }
            Object result = method.invoke(null);
            return result instanceof String[] ? (String[]) result : new String[0];
        } catch (Throwable t) {
            logWorldCallFailure("drainPreviewEdits", t);
            return new String[0];
        }
    }

    /** Copy of the current Locker preview rows (never null). */
    public static String[] getPreviewQuads() {
        if (!ready) {
            return new String[0];
        }
        try {
            Method method = getPreviewQuadsMethod;
            if (method == null) {
                return new String[0];
            }
            Object result = method.invoke(null);
            return result instanceof String[] ? (String[]) result : new String[0];
        } catch (Throwable t) {
            logWorldCallFailure("getPreviewQuads", t);
            return new String[0];
        }
    }

    /** Revision of the current preview rows; bumped on every accepted push. */
    public static int getPreviewRevision() {
        if (!ready) {
            return 0;
        }
        try {
            Method method = getPreviewRevisionMethod;
            if (method == null) {
                return 0;
            }
            Object result = method.invoke(null);
            return result instanceof Integer ? ((Integer) result).intValue() : 0;
        } catch (Throwable t) {
            logWorldCallFailure("getPreviewRevision", t);
            return 0;
        }
    }

    // ---- Apollo module wrappers ----------------------------------------------------------
    // The agent caches these by name+descriptor (family table in ojbs-agent render.rs).
    // Each is optional: an older embedded helper leaves the Method null and the wrapper
    // answers false (or does nothing), so the family is skipped once and never retried.

    /** Replaces the hologram set; forwards to {@code OjbsWorld.setHolograms}. */
    public static boolean setHolograms(String[] entries) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setHologramsMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, (Object) entries);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setHolograms", t);
            return false;
        }
    }

    /** Replaces the marker billboards; forwards to {@code OjbsWorld.setMarkers}. */
    public static boolean setMarkers(String[] entries) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setMarkersMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, (Object) entries);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setMarkers", t);
            return false;
        }
    }

    /** Replaces the nametags; forwards to {@code OjbsWorld.setNametags}. */
    public static boolean setNametags(String[] entries) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setNametagsMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, (Object) entries);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setNametags", t);
            return false;
        }
    }

    /** Replaces the glow colours; forwards to {@code OjbsWorld.setGlowColors}. */
    public static boolean setGlowColors(String[] entries) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setGlowColorsMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, (Object) entries);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setGlowColors", t);
            return false;
        }
    }

    /** Replaces the limb masks; forwards to {@code OjbsWorld.setLimbMasks}. */
    public static boolean setLimbMasks(String[] entries) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setLimbMasksMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, (Object) entries);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setLimbMasks", t);
            return false;
        }
    }

    /** Replaces the per-entity overrides; forwards to {@code OjbsWorld.setEntityOverrides}. */
    public static boolean setEntityOverrides(String[] entries) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setEntityOverridesMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, (Object) entries);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setEntityOverrides", t);
            return false;
        }
    }

    /** Sets (or clears, {@code Integer.MIN_VALUE}) the height limit plane and HUD box. */
    public static boolean setHeightLimit(int limit, String displayName) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setHeightLimitMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, Integer.valueOf(limit), displayName);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setHeightLimit", t);
            return false;
        }
    }

    /** Replaces the TNT fuse countdowns; forwards to {@code OjbsWorld.setTntCountdown}. */
    public static boolean setTntCountdown(String[] entries) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setTntCountdownMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, (Object) entries);
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setTntCountdown", t);
            return false;
        }
    }

    /** Sets (or clears, opacity 0) the screen vignette; forwards to {@code OjbsWorld.setVignette}. */
    public static boolean setVignette(float opacity, int color) {
        if (!ready) {
            return false;
        }
        try {
            Method method = setVignetteMethod;
            if (method == null) {
                return false;
            }
            method.invoke(null, Float.valueOf(opacity), Integer.valueOf(color));
            return true;
        } catch (Throwable t) {
            logWorldCallFailure("setVignette", t);
            return false;
        }
    }

    /** Adds/refreshes one cooldown bar (or removes it when the deadline passed). */
    public static void setCooldown(String name, long endMillis, int color) {
        if (!ready) {
            return;
        }
        try {
            Method method = setCooldownMethod;
            if (method != null) {
                method.invoke(null, name, Long.valueOf(endMillis), Integer.valueOf(color));
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.setCooldown failed: " + t);
        }
    }

    /** Pushes one notification card; forwards to {@code OjbsHelper.setNotification}. */
    public static void setNotification(String title, String description, long endMillis) {
        if (!ready) {
            return;
        }
        try {
            Method method = setNotificationMethod;
            if (method != null) {
                method.invoke(null, title, description, Long.valueOf(endMillis));
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.setNotification failed: " + t);
        }
    }

    /** Sets the centered title/subtitle; forwards to {@code OjbsHelper.setTitle}. */
    public static void setTitle(String text, long endMillis, float scale) {
        if (!ready) {
            return;
        }
        try {
            Method method = setTitleMethod;
            if (method != null) {
                method.invoke(null, text, Long.valueOf(endMillis), Float.valueOf(scale));
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.setTitle failed: " + t);
        }
    }

    /** Replaces the team roster; forwards to {@code OjbsHelper.setTeamMembers}. */
    public static void setTeamMembers(String[] names) {
        if (!ready) {
            return;
        }
        try {
            Method method = setTeamMembersMethod;
            if (method != null) {
                method.invoke(null, (Object) names);
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.setTeamMembers failed: " + t);
        }
    }

    private static void logWorldCallFailure(String call, Throwable t) {
        if (!worldCallFailureLogged) {
            worldCallFailureLogged = true;
            System.err.println("[ojbs-helper] Boot." + call + " failed: " + t);
        }
    }

    /**
     * Per-entity render callback from the agent's {@code biu.a(Lpk;DDDFFZ)Z} breakpoint: draw
     * one entity's attached cosmetics at its interpolated camera-relative position. Never
     * throws into the game.
     */
    public static void onEntityRender(Object entity, double x, double y, double z,
            float partialTicks) {
        if (!ready) {
            return;
        }
        try {
            Method method = onEntityRenderMethod;
            if (method != null) {
                method.invoke(null, entity, Double.valueOf(x), Double.valueOf(y),
                        Double.valueOf(z), Float.valueOf(partialTicks));
            }
        } catch (Throwable t) {
            logWorldCallFailure("onEntityRender", t);
        }
    }

    public static void onFrame(Object minecraft) {
        if (!ready) {
            return;
        }
        prepareLunarRefOnce();
        try {
            Method method = onFrameMethod;
            if (method != null) {
                method.invoke(null, minecraft);
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.onFrame failed: " + t);
        }
        // Runs after the helper: the RSHIFT edge that opens the Lunar menu is handled inside it,
        // so the first poll of a session already sees the new screen. Every Lunar entry point is
        // isolated: one throwing feature is disabled, the game loop and the other features stay.
        try {
            if (!lunarHotkeyDisabled) {
                lunarMenuHotkey(minecraft);
            }
        } catch (Throwable t) {
            lunarHotkeyDisabled = true;
            logCrashSignature("lunarMenuHotkey", t);
        }
        try {
            if (!lunarInputDisabled) {
                lunarInputTick(minecraft);
            }
        } catch (Throwable t) {
            lunarInputDisabled = true;
            logCrashSignature("lunarInputTick", t);
        }
        try {
            if (!lunarMenuStateDisabled) {
                logMenuState(minecraft);
            }
        } catch (Throwable t) {
            lunarMenuStateDisabled = true;
            logCrashSignature("logMenuState", t);
        }
        // Lunar's real HUD draws on top of our 2D pass (research/116).
        try {
            lunarHudFrame(minecraft);
        } catch (Throwable t) {
            logCrashSignature("lunarHudFrame", t);
        }
    }

    /**
     * RSHIFT entry point: try Lunar's real mod menu first, then the ojbs screen. Never throws
     * into the game.
     */
    public static void openMenu(Object minecraft) {
        if (!ready) {
            return;
        }
        if (openLunarMenu(minecraft)) {
            return;
        }
        try {
            Method method = openMenuMethod;
            if (method != null) {
                method.invoke(null, minecraft);
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.openMenu failed: " + t);
        }
    }

    /**
     * RSHIFT: OjbsHelper opens its own menu on the key edge and runs first in the frame, so
     * the edge is read here after the fact. When the helper's screen was opened on this very
     * edge, Lunar's real mod menu is tried and the standard display path replaces the ojbs
     * screen; on failure the ojbs screen stays as the fallback. Never throws.
     */
    private static void lunarMenuHotkey(Object minecraft) {
        Object screen = readObject(currentScreenField(minecraft), minecraft);
        Object previous = menuPreviousScreen;
        menuPreviousScreen = screen;
        boolean down;
        try {
            down = Keyboard.isKeyDown(Keyboard.KEY_RSHIFT);
        } catch (Throwable unsupported) {
            return;
        }
        boolean edge = down && !menuHotkeyHeld;
        menuHotkeyHeld = down;
        if (!edge || previous != null || screen == null) {
            return;
        }
        if (!screen.getClass().getName().startsWith("Ojbs")) {
            return;
        }
        openLunarMenu(minecraft);
    }

    /** True for the ojbs menu screen and Lunar's mod-menu wrapper. */
    private static boolean isMenuScreen(Object screen) {
        if (screen == null) {
            return false;
        }
        if (screen == lunarWrapper || screen == lunarScreen) {
            return true;
        }
        String name = screen.getClass().getName();
        return name.startsWith("Ojbs") || name.indexOf("moonsworth") >= 0
                || name.toLowerCase().indexOf("lunar") >= 0;
    }

    /**
     * One deterministic marker per menu display and per return, read by the rig from the game
     * log: "[ojbs] menu opened <screen>" / "[ojbs] menu closed". Polled from onFrame, so it
     * covers every path that shows the menu, not just openMenu.
     */
    private static void logMenuState(Object minecraft) {
        try {
            Object screen = readObject(currentScreenField(minecraft), minecraft);
            boolean isMenu = isMenuScreen(screen);
            boolean wasMenu = isMenuScreen(menuScreen);
            if (isMenu && screen != menuScreen) {
                System.out.println("[ojbs] menu opened " + screen.getClass().getName());
            } else if (!isMenu && wasMenu) {
                System.out.println("[ojbs] menu closed");
            }
            menuScreen = screen;
        } catch (Throwable ignored) {
        }
    }

    // ---- Lunar platform bootstrap -------------------------------------------------------
    // Evidence (javap of the installed jars):
    //   vbnshjtpctuvun.lunar$main (mixins.legacy_lunar_v1_8):
    //     System.setProperty(...) then
    //     fahpcbegjwhcpj.ymgswctanvtsev(new com.moonsworth.lunar.legacy.weaqwstgosdgnx());
    //   dwrslqcdyzcpxy (@Mixin Minecraft, priority -10000), injected at run() HEAD:
    //     fahpcbegjwhcpj.kejlmnkgfsfhbq((kewlwgzrxblseh) this);
    // Both holder methods throw IllegalStateException when called twice, so each install is
    // guarded by the getter (dcimwkxwvahmke / lymfpobcqipuaz) returning null.
    //
    // Both installed objects are dynamic proxies here: the real handle cannot load without
    // Lunar's remapper (see LUNAR_LEGACY_PLATFORM), and the real bridge is the mixin-patched
    // ave, which our agent cannot produce (member=#method emits ACC_STATIC, which never
    // satisfies an interface method). Hooks.handleDispatch / Hooks.bridgeDispatch answer the
    // methods Lunar actually calls and log every distinct name once.

    /**
     * Installs the Lunar platform handle and Minecraft bridge once per session.
     * Every step is guarded: a missing class (Java 8 game without the Lunar jars) or an
     * already-installed component only logs the first failure and leaves the menu path on
     * its existing fallback.
     */
    private static void lunarBootstrap(Object minecraft) {
        if (lunarBootstrapTried || minecraft == null) {
            return;
        }
        lunarBootstrapTried = true;
        try {
            ClassLoader loader = lunarLoader();
            Class<?> holder = Class.forName(LUNAR_PLATFORM_HOLDER, true, loader);
            Class<?> handleType = Class.forName(LUNAR_HANDLE, false, loader);
            Object handle = null;
            try {
                handle = holder.getMethod("dcimwkxwvahmke").invoke(null);
            } catch (Throwable ignored) {
                // older holder without the getter: the install below reports the real error
            }
            if (handle == null) {
                Object created = newLunarHandleProxy(minecraft, handleType);
                holder.getMethod("ymgswctanvtsev", handleType).invoke(null, created);
                System.out.println("[ojbs-helper] Lunar platform handle installed: proxy of "
                        + handleType.getName());
            }
            Object bridge = null;
            try {
                bridge = holder.getMethod("lymfpobcqipuaz").invoke(null);
            } catch (Throwable ignored) {
                // same: the install below reports the real error
            }
            if (bridge == null) {
                Class<?> bridgeType = Class.forName(LUNAR_MC_BRIDGE, false, loader);
                Object proxy = newLunarBridgeProxy(minecraft, bridgeType);
                holder.getMethod("kejlmnkgfsfhbq", bridgeType).invoke(null, proxy);
                bridge = proxy;
                System.out.println("[ojbs-helper] Lunar Minecraft bridge installed: proxy of "
                        + bridgeType.getName());
            }
            lunarBridge = bridge;
        } catch (Throwable t) {
            if (!lunarBootstrapFailureLogged) {
                lunarBootstrapFailureLogged = true;
                System.err.println("[ojbs-helper] Boot.lunarBootstrap failed: "
                        + describeThrowable(t));
            }
        }
    }

    /**
     * Loads Lunar's manager registry once per session before the mod menu is built.
     *
     * <p>{@code rcbefujmxdxvps.bzsncmafntdwmv(loader)} is the exact call the real client makes
     * from {@code yzupzsqzjhhecr.init()} at startGame: it discovers every
     * {@code cmbhqgabmlqper} provider, constructs the managers they declare in priority order
     * and installs the platform statics the menu reads afterwards. In this rig Lunar's own
     * startup mixin never runs, so the registry stays null and the first font accessor throws
     * "Managers map is null, cannot get: ...ouhvuxxouywikl". Each manager construction is
     * already exception-guarded inside Lunar, so a manager with a missing platform service is
     * skipped and the rest still load.
     *
     * <p>Returns false when the registry did not load or the WebOSR manager is missing: the
     * Lunar menu cannot render then, and the caller keeps the ojbs screen instead. Never
     * throws.
     */
    private static boolean ensureLunarManagers(ClassLoader loader) {
        if (lunarManagersTried || loader == null) {
            return lunarManagersLoaded;
        }
        lunarManagersTried = true;
        try {
            seedLunarPlatform(loader);
            Class<?> registry = Class.forName(LUNAR_MANAGER_REGISTRY, true, loader);
            Method isLoaded = registry.getMethod("isLoaded");
            boolean loaded = Boolean.TRUE.equals(isLoaded.invoke(null));
            if (!loaded) {
                registry.getMethod("bzsncmafntdwmv", ClassLoader.class).invoke(null, loader);
                loaded = Boolean.TRUE.equals(isLoaded.invoke(null));
            }
            if (!loaded) {
                logLunarMenuSkip("Lunar manager registry did not load");
                return false;
            }
            lunarManagersLoaded = true;
            boolean fonts = Boolean.TRUE.equals(registry
                    .getMethod("vovcrqtynmaows", Class.class)
                    .invoke(null, Class.forName(LUNAR_FONT_MANAGER, false, loader)));
            System.out.println("[ojbs-helper] Lunar managers loaded: " + managerCount(registry)
                    + " entries, font manager=" + fonts);
            try {
                Class<?> osr = Class.forName(LUNAR_OSR_MANAGER, false, loader);
                if (!Boolean.TRUE.equals(registry.getMethod("vovcrqtynmaows", Class.class)
                        .invoke(null, osr))) {
                    logLunarMenuSkip("Lunar WebOSR manager did not load");
                    return false;
                }
            } catch (Throwable noOsrClass) {
                // older Lunar without the OSR manager: the legacy menu path still works
            }
            return true;
        } catch (Throwable t) {
            if (!lunarManagersFailureLogged) {
                lunarManagersFailureLogged = true;
                System.err.println("[ojbs-helper] Boot.ensureLunarManagers failed: "
                        + describeThrowable(t));
            }
            logCrashSignature("ensureLunarManagers", t);
            return false;
        }
    }

    /** Size of the manager map ({@code rcbefujmxdxvps.qxwdgtchwwkcdx}), 0 when unreadable. */
    private static int managerCount(Class<?> registry) {
        try {
            Field field = registry.getDeclaredField("qxwdgtchwwkcdx");
            field.setAccessible(true);
            Object map = field.get(null);
            return map instanceof java.util.Map ? ((java.util.Map<?, ?>) map).size() : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    /**
     * Seeds the two platform statics the font atlas path reads directly from
     * {@code fahpcbegjwhcpj}: the pose stack ({@code fqmoembdbvkmrk}, queried by
     * {@code pyxwpjcioadmub} before it takes the atlas semaphore) and the atlas uploader
     * ({@code srvuwbkgrdqkzd}, which copies decoded glyph pages into the GL texture).
     *
     * <p>The real {@code weaqwstgosdgnx} constructor installs the legacy implementations;
     * this rig uses proxies instead (the legacy wrappers name MCP-mapped game classes the
     * unremapped 1.8.9 runtime does not provide), so the helper seeds the same fields with
     * {@code ojbs.Hooks.service(type)} proxies. Never throws.
     */
    private static void seedLunarPlatform(ClassLoader loader) {
        if (lunarPlatformSeeded) {
            return;
        }
        lunarPlatformSeeded = true;
        try {
            Class<?> holder = Class.forName(LUNAR_PLATFORM_HOLDER, true, loader);
            Class<?> hooks = Class.forName("ojbs.Hooks", true, helperLoader);
            Method service = hooks.getMethod("service", Class.class);
            // Ref.<clinit> needs the Ichor pipeline unless it runs inside an org.junit
            // frame; the helper defines one and touches Ref from inside it (Hooks).
            hooks.getMethod("prepareLunarRef").invoke(null);

            // The version registry's statics are filled by its classpath init; a manager
            // constructed before the first bridge version call reads a null entry
            // (ymcojylhbgyccw NPE on inbrlcbzrsvdpb.getOrdinal).
            try {
                Class<?> versions = Class.forName(LUNAR_VERSION_REGISTRY, true, loader);
                versions.getMethod("fwhuthfvcmyekr", java.nio.file.Path.class)
                        .invoke(null, new Object[]{null});
            } catch (Throwable versionFailure) {
                logCrashSignature("lunarVersionRegistry", versionFailure);
            }

            Class<?> poseType = Class.forName(
                    "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.iruxwvimuputce",
                    false, loader);
            if (holder.getMethod("fqmoembdbvkmrk").invoke(null) == null) {
                Object pose = service.invoke(null, poseType);
                if (pose != null) {
                    holder.getMethod("lwarwlzhlhtpfc", poseType).invoke(null, pose);
                    lunarPoseStackSet = true;
                }
            }

            Class<?> uploaderType = Class.forName(
                    "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.usxbcbtqlefeok.yhfjgerbrmdhts",
                    false, loader);
            if (holder.getMethod("srvuwbkgrdqkzd").invoke(null) == null) {
                Object uploader = service.invoke(null, uploaderType);
                if (uploader != null) {
                    holder.getMethod("fzjbceecjlzmbq", uploaderType).invoke(null, uploader);
                    lunarUploaderSet = true;
                }
            }

            // The resource-pack registry: qintandzcxfdxy's constructor iterates the list
            // krenkvgklldbhw() returns, so a null there is an NPE during manager load.
            Class<?> registryType = Class.forName(
                    "com.moonsworth.lunar.dqzijtbjmcqnnv.vqydovpdbkovoo.qpiryevfhkdobn.fwrsebydziifgf",
                    false, loader);
            if (holder.getMethod("krenkvgklldbhw").invoke(null) == null) {
                Object registry = service.invoke(null, registryType);
                if (registry != null) {
                    holder.getMethod("helxoxcnwrsyyu", registryType).invoke(null, registry);
                    lunarPackRegistrySet = true;
                }
            }
            // The client singleton: Ref.client() reads it and several manager and nametag
            // initializers require it. The factory is the same one the real client runs; a
            // failure is isolated and only that path stays null.
            try {
                Class<?> clientType = Class.forName(
                        "com.moonsworth.lunar.client.nmdiuynbtceezw", true, loader);
                if (clientType.getMethod("dqgwmtgnuyenvh").invoke(null) == null) {
                    clientType.getMethod("xpytmpjiunyhom").invoke(null);
                }
                lunarClientSet = clientType.getMethod("dqgwmtgnuyenvh").invoke(null) != null;
            } catch (Throwable clientFailure) {
                logCrashSignature("lunarClientSingleton", clientFailure);
            }

            // The item registry behind WebOSR/nametag drawing: a concrete class, so the
            // generic interface pass above cannot fill it (jzipldmpaublsk stays null).
            try {
                Class<?> itemsType = Class.forName(
                        "com.moonsworth.lunar.dqzijtbjmcqnnv.wlglfpwnovgxok.raiypaxeyuubdr.mmczsclmtrdnig",
                        false, loader);
                if (holder.getMethod("jzipldmpaublsk").invoke(null) == null) {
                    Class<?> providerType = Class.forName(
                            "com.moonsworth.lunar.dqzijtbjmcqnnv.wlglfpwnovgxok.raiypaxeyuubdr.cflaurqdmdzbpn",
                            false, loader);
                    Object provider = service.invoke(null, providerType);
                    Object items = itemsType.getConstructor(int.class, providerType)
                            .newInstance(Integer.valueOf(2), provider);
                    holder.getMethod("mzyzkdudrafvyy", itemsType).invoke(null, items);
                    lunarItemRegistrySet = true;
                }
            } catch (Throwable itemFailure) {
                logCrashSignature("lunarItemRegistry", itemFailure);
            }

            // Item predicate statics read by the mod manager: null entries NPE on the first
            // bftepqppgrroiv.or(...). A proxy answers false, which only disables a filter.
            try {
                Class<?> predicates = Class.forName(
                        "com.moonsworth.lunar.dqzijtbjmcqnnv.wlglfpwnovgxok.yopedvqnehxaom.ykxsxouhqttyfy",
                        true, loader);
                lunarItemPredicatesSeeded = seedStaticInterfaceFields(predicates, service);
            } catch (Throwable predicateFailure) {
                logCrashSignature("lunarItemPredicates", predicateFailure);
            }

            System.out.println("[ojbs-helper] Lunar platform seeded (pose=" + lunarPoseStackSet
                    + ", uploader=" + lunarUploaderSet + ", packs=" + lunarPackRegistrySet
                    + ", client=" + lunarClientSet + ", items=" + lunarItemRegistrySet
                    + ", predicates=" + lunarItemPredicatesSeeded
                    + ", services=" + seedPlatformInterfaces(holder, service) + ")");
            seedWebOsr(loader);
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.seedLunarPlatform failed: "
                    + describeThrowable(t));
            logCrashSignature("seedLunarPlatform", t);
        }
    }

    /**
     * Fills every still-null interface static on the platform holder with a service proxy,
     * mirroring what the real legacy handle constructor installs. Setters are matched by the
     * exact parameter type. One failing pair stays null and the manager ladder continues.
     */
    private static int seedPlatformInterfaces(Class<?> holder, Method service) {
        int seeded = 0;
        Method[] methods;
        try {
            methods = holder.getMethods();
        } catch (Throwable t) {
            return 0;
        }
        for (int i = 0; i < methods.length; i++) {
            Method getter = methods[i];
            try {
                if (!java.lang.reflect.Modifier.isStatic(getter.getModifiers())
                        || getter.getParameterCount() != 0) {
                    continue;
                }
                Class<?> type = getter.getReturnType();
                if (!type.isInterface() || !type.getName().startsWith("com.moonsworth.lunar")) {
                    continue;
                }
                if (getter.invoke(null) != null) {
                    continue;
                }
                Method setter = null;
                for (int j = 0; j < methods.length; j++) {
                    Method candidate = methods[j];
                    if (java.lang.reflect.Modifier.isStatic(candidate.getModifiers())
                            && candidate.getParameterCount() == 1
                            && candidate.getParameterTypes()[0] == type) {
                        setter = candidate;
                        break;
                    }
                }
                if (setter == null) {
                    continue;
                }
                Object proxy = service.invoke(null, type);
                if (proxy != null) {
                    setter.invoke(null, proxy);
                    seeded++;
                }
            } catch (Throwable ignored) {
            }
        }
        return seeded;
    }

    /** Fills every null interface static field of one Lunar class with a service proxy. */
    private static int seedStaticInterfaceFields(Class<?> holder, Method service) {
        int seeded = 0;
        try {
            Field[] fields = holder.getFields();
            for (int i = 0; i < fields.length; i++) {
                Field field = fields[i];
                if (!java.lang.reflect.Modifier.isStatic(field.getModifiers())) {
                    continue;
                }
                Class<?> type = field.getType();
                if (!type.isInterface() || !type.getName().startsWith("com.moonsworth.lunar")) {
                    continue;
                }
                if (field.get(null) != null) {
                    continue;
                }
                Object proxy = service.invoke(null, type);
                if (proxy != null) {
                    field.set(null, proxy);
                    seeded++;
                }
            }
        } catch (Throwable ignored) {
        }
        return seeded;
    }

    /**
     * Seeds the WebOSR directories Lunar's HTML mod menu reads ({@code cssgtaryujgmwm}).
     * Lunar's own defaults registrar only runs on NeoForge/Fabric, so on the 1.8.9 legacy
     * platform nothing sets them and the OSR manager dies with "Did not find Ultralight
     * Resource Directory". The native DLLs are also staged into the game's existing
     * {@code java.library.path} entry, because that path is cached by the JVM at startup and
     * cannot be extended at runtime. Never throws.
     */
    private static void seedWebOsr(ClassLoader loader) {
        if (lunarWebOsrSeeded) {
            return;
        }
        lunarWebOsrSeeded = true;
        try {
            File home = new File(System.getProperty("user.home", "."), ".lunarclient");
            File natives = findLunarNativesDir(new File(home,
                    "offline" + File.separator + "multiver" + File.separator + "natives"));
            File ui = newestChild(new File(home, "ui"));
            File textures = new File(home, "textures");
            File jit = new File(home, "jit");
            Class<?> defaults = Class.forName(LUNAR_OSR_DEFAULTS, true, loader);
            if (natives != null) {
                defaults.getMethod("ocnwaaadvygsec", File.class).invoke(null, natives);
                System.setProperty("lunar.webosr.nativeDir", natives.getAbsolutePath());
                stageWebOsrNatives(natives);
            }
            if (ui != null) {
                defaults.getMethod("kvrbqyztnjyucv", File.class).invoke(null, ui);
                System.setProperty("lunar.webosr.uiDir", ui.getAbsolutePath());
                System.setProperty("lunar.webosr.bundlePath", ui.getAbsolutePath());
            }
            defaults.getMethod("fgsxpaykivmglq", File.class).invoke(null, textures);
            defaults.getMethod("mrjvqorpmefanb", File.class).invoke(null, jit);
            System.setProperty("lunar.webosr.texturesDir", textures.getAbsolutePath());
            System.setProperty("lunar.webosr.jitDir", jit.getAbsolutePath());
            // The OpenGL renderer probe reads GPU strings off the pose-stack service, which a
            // proxy cannot answer; CUSTOM is WebOSR's own path and Lunar supplies the driver.
            if (System.getProperty("lunar.webosr.renderer") == null) {
                System.setProperty("lunar.webosr.renderer", "CUSTOM");
            }
            System.out.println("[ojbs-helper] WebOSR seeded (natives=" + natives + ", ui=" + ui + ")");
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.seedWebOsr failed: " + describeThrowable(t));
            logCrashSignature("seedWebOsr", t);
        }
    }

    /** The multiver natives dir carrying the WebOSR binding and Ultralight resources. */
    private static File findLunarNativesDir(File root) {
        File[] children = root.listFiles();
        File best = null;
        for (int i = 0; children != null && i < children.length; i++) {
            File child = children[i];
            if (!child.isDirectory() || !new File(child, "WebOSR-Binding.dll").isFile()
                    || !new File(new File(child, "resources"), "icudt67l.dat").isFile()) {
                continue;
            }
            if (best == null || child.lastModified() > best.lastModified()) {
                best = child;
            }
        }
        return best;
    }

    /** Newest subdirectory of {@code root} (the current Lunar UI bundle), or null. */
    private static File newestChild(File root) {
        File[] children = root.listFiles();
        File best = null;
        for (int i = 0; children != null && i < children.length; i++) {
            File child = children[i];
            if (!child.isDirectory()) {
                continue;
            }
            if (best == null || child.lastModified() > best.lastModified()) {
                best = child;
            }
        }
        return best;
    }

    /** Copies the WebOSR DLLs next to the game natives already on {@code java.library.path}. */
    private static void stageWebOsrNatives(File source) {
        String[] path = System.getProperty("java.library.path", "")
                .split(java.util.regex.Pattern.quote(File.pathSeparator));
        File target = null;
        for (int i = 0; i < path.length; i++) {
            File dir = new File(path[i]);
            if (dir.isDirectory() && dir.canWrite()) {
                target = dir;
                break;
            }
        }
        if (target == null) {
            return;
        }
        File[] files = source.listFiles();
        int copied = 0;
        for (int i = 0; files != null && i < files.length; i++) {
            File file = files[i];
            if (!file.isFile() || !isWebOsrNative(file.getName())) {
                continue;
            }
            File dest = new File(target, file.getName());
            if (dest.isFile() && dest.length() == file.length()) {
                continue;
            }
            try {
                java.nio.file.Files.copy(file.toPath(), dest.toPath(),
                        java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                copied++;
            } catch (Throwable t) {
                System.err.println("[ojbs-helper] native copy failed: " + file.getName()
                        + ": " + t);
            }
        }
        System.out.println("[ojbs-helper] WebOSR natives staged: " + copied + " file(s) in "
                + target);
    }

    /** True for the Ultralight binding and the MSVC runtime it links, nothing else. */
    private static boolean isWebOsrNative(String name) {
        String lower = name.toLowerCase(java.util.Locale.ROOT);
        return lower.equals("webosr-binding.dll")
                || lower.equals("ultralight.dll")
                || lower.equals("ultralightcore.dll")
                || lower.equals("webcore.dll")
                || lower.startsWith("msvcp140")
                || lower.startsWith("vcruntime140");
    }

    /**
     * Builds the bridge proxy: the interface is implemented by a dynamic proxy whose
     * handler forwards to {@code ojbs.Hooks.bridgeDispatch(Object, Method, Object[])}.
     * The handler is a lambda on purpose - Boot is embedded as exactly two class files
     * ({@code Boot}, {@code Boot$ByteLoader}), so a named handler class would never be
     * defined by the agent.
     */
    private static Object newLunarBridgeProxy(Object minecraft, Class<?> bridgeType)
            throws Exception {
        return newLunarProxy(minecraft, bridgeType, "bridgeDispatch");
    }

    /** Builds the platform-handle proxy through {@code ojbs.Hooks.handleDispatch}. */
    private static Object newLunarHandleProxy(Object minecraft, Class<?> handleType)
            throws Exception {
        return newLunarProxy(minecraft, handleType, "handleDispatch");
    }

    /** One dynamic proxy whose handler forwards to a Hooks dispatcher by name. */
    private static Object newLunarProxy(Object minecraft, Class<?> type, String dispatcher)
            throws Exception {
        Class<?> hooks = Class.forName("ojbs.Hooks", true, helperLoader);
        final Method dispatch = hooks.getMethod(dispatcher, Object.class, Method.class,
                Object[].class);
        final Object client = minecraft;
        InvocationHandler handler = (proxy, method, args) -> {
            try {
                return dispatch.invoke(null, client, method, args);
            } catch (Throwable ignored) {
                return proxyDefault(method == null ? Object.class : method.getReturnType());
            }
        };
        return Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[]{type}, handler);
    }

    /** Typed zero for a proxy method that could not be dispatched (never an unboxing null). */
    private static Object proxyDefault(Class<?> type) {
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
        return null;
    }

    /**
     * Opens Lunar's mod menu in the running game and returns true when it was displayed.
     *
     * <p>Resolution is parent-first: the game's own loader already holds the Lunar classes, so
     * the dedicated {@link URLClassLoader} only ever defines them when they were not loaded
     * (jars listed on {@code java.class.path}). The screen is constructed with the current
     * screen bridge and {@code MOD_MENU_KEYBIND}, then shown through
     * {@code bridge$displayScreen} (the Lunar screen is not a vanilla {@code axu}, so
     * {@code mc.a((axu) screen)} would throw a ClassCastException; research/52 section 1.2).
     * The display runs {@code setWorldAndResolution -> initGui -> init} itself, so the screen is
     * laid out once; a second {@code init()} is only issued when the adapter never got a size
     * (research/97 section 8.1).
     *
     * <p>Any Throwable is logged with its class, message and failing class, counted, and
     * answered with false so the caller falls back to the ojbs screen. A false without an
     * exception logs its reason once.
     */
    public static boolean openLunarMenu(Object minecraft) {
        if (!ready || minecraft == null || lunarMenuFailures >= MAX_LUNAR_MENU_FAILURES) {
            return false;
        }
        try {
            ClassLoader loader = lunarLoader();
            lunarBootstrap(minecraft);
            if (!ensureLunarManagers(loader)) {
                return false;
            }
            Class<?> screenClass = Class.forName(LUNAR_SCREEN, true, loader);
            Class<?> mcBridgeClass = Class.forName(LUNAR_MC_BRIDGE, false, loader);
            if (lunarBridge == null || !mcBridgeClass.isInstance(lunarBridge)) {
                logLunarMenuSkip("no Lunar Minecraft bridge (bootstrap "
                        + (lunarBridge == null ? "not installed" : "installed another type")
                        + ")");
                return false;
            }
            Class<?> screenBridgeClass = Class.forName(LUNAR_SCREEN_BRIDGE, false, loader);
            Object bridge = mcBridgeClass.getMethod("bridge$getCurrentScreen").invoke(lunarBridge);
            if (bridge == null || !screenBridgeClass.isInstance(bridge)) {
                // In-world the current screen is null; the rewind bridge is the screen the menu
                // returns to, and is a valid unvfyvqjemomyl when the platform exposes it.
                try {
                    Object rewind = mcBridgeClass.getMethod("bridge$getCurrentScreenOrRewind").invoke(lunarBridge);
                    if (rewind != null && screenBridgeClass.isInstance(rewind)) {
                        bridge = rewind;
                    }
                } catch (Throwable missingRewind) {
                    // older platform bridge: stay with the null answer
                }
            }
            if (bridge != null && !screenBridgeClass.isInstance(bridge)) {
                logLunarMenuSkip("current screen is not a Lunar screen bridge ("
                        + bridge.getClass().getName() + ")");
                return false;
            }
            Class<?> reasonClass = Class.forName(LUNAR_OPEN_REASON, false, loader);
            Object reason = reasonClass.getField("MOD_MENU_KEYBIND").get(null);
            Constructor<?> constructor =
                    screenClass.getConstructor(screenBridgeClass, reasonClass);
            // The ctor stores the bridge without a null check (CFR of sexwudjluyhhpl); in-world
            // there is no current screen, so a null bridge is handed over and init decides.
            Object screen = constructor.newInstance(bridge, reason);

            // The 1.8.9 Minecraft bridge casts displayScreen's argument to a GuiScreen, which the
            // Lunar screen is not; the platform handle wraps it into the GuiScreen adapter first
            // (research/96 section 4). Fall back to the raw screen when the handle is absent.
            Object previous = readObject(currentScreenField(minecraft), minecraft);
            Object shown = wrapLunarScreen(loader, screen);
            Method display = mcBridgeClass.getMethod("bridge$displayScreen", screenBridgeClass);
            display.invoke(lunarBridge, shown);
            logLunarHudElements(loader);
            // displayScreen already ran setWorldAndResolution -> initGui -> init (research/97
            // section 3.3), so the screen is laid out; lunarAttach only re-runs init when the
            // adapter never got a size (older platform bridge).
            lunarAttach(loader, screen, shown, bridge, previous, display);
            lunarMenuFailures = 0;
            return true;
        } catch (Throwable t) {
            logLunarMenuFailure("open", t);
            logCrashSignature("openLunarMenu", t);
            return false;
        }
    }

    /**
     * Wrap a Lunar {@code viyeftxhtqjajc} screen into the platform's GuiScreen adapter through
     * {@code fahpcbegjwhcpj.dcimwkxwvahmke().afasfiixlowaxu(screen)}. The 1.8.9 Minecraft bridge
     * casts its displayScreen argument to GuiScreen; the raw Lunar screen is not one. Returns
     * the raw screen when the platform handle or wrapper is missing, so the caller still tries
     * the direct path. Never throws.
     */
    private static Object wrapLunarScreen(ClassLoader loader, Object screen) {
        try {
            Class<?> viewType = Class.forName(LUNAR_VIEW, false, loader);
            if (!viewType.isInstance(screen)) {
                return screen;
            }
            try {
                Class<?> holder = Class.forName(LUNAR_PLATFORM_HOLDER, false, loader);
                Object handle = holder.getMethod("dcimwkxwvahmke").invoke(null);
                if (handle != null) {
                    Class<?> handleType = Class.forName(LUNAR_HANDLE, false, loader);
                    Object wrapped =
                            handleType.getMethod("afasfiixlowaxu", viewType).invoke(handle, screen);
                    if (wrapped != null) {
                        return wrapped;
                    }
                }
            } catch (Throwable handleFailure) {
                // the handle is a proxy (or absent): the adapter is constructed directly
            }
            // Same adapter the handle builds: yymypbqnkqzdbp(GuiScreen) around the Lunar
            // screen. Constructing it directly keeps the wrap working while the platform
            // handle answers only the calls Lunar's menu actually makes.
            Class<?> adapterType = Class.forName(LUNAR_SCREEN_ADAPTER, false, loader);
            Object adapter = adapterType.getConstructor(viewType).newInstance(screen);
            return adapter != null ? adapter : screen;
        } catch (Throwable t) {
            if (!lunarWrapFailureLogged) {
                lunarWrapFailureLogged = true;
                System.err.println("[ojbs-helper] Boot.wrapLunarScreen failed, using the raw"
                        + " screen: " + describeThrowable(t));
            }
            logCrashSignature("wrapLunarScreen", t);
            return screen;
        }
    }

    // ---- Lunar menu input (research/97) --------------------------------------------------
    // Two input paths, never both at once:
    //   1. vanilla feeds the GuiScreen adapter whenever it is the current screen (mc.m);
    //   2. otherwise this section polls LWJGL and drives the adapter / Lunar screen directly.
    // Press and release only: Lunar has no drag event, every drag is a render-loop poll of
    // Mouse.isButtonDown(0) inside the widget itself (research/97 section 4), so a forwarded
    // mouseClickMove would double-apply every slider, picker and scrollbar drag.

    /** Records the displayed Lunar menu and resolves its input surface. Never throws. */
    private static void lunarAttach(ClassLoader loader, Object screen, Object wrapper,
            Object returnBridge, Object previous, Method display) {
        try {
            lunarScreen = screen;
            lunarWrapper = wrapper;
            lunarReturnBridge = returnBridge;
            lunarOpenedFrom = previous;
            lunarDisplayMethod = display;
            lunarWrapperCurrent = false;
            lunarInputReady = false;
            lunarHeldKey = -1;
            seedDownState();
            Class<?> screenClass = screen.getClass();
            Class<?> wrapperClass = wrapper.getClass();
            // GuiScreen 1.8.9 width/height (research/97 section 8.2), public on axu.
            lunarWrapperWidth = publicField(wrapperClass, "l");
            lunarWrapperHeight = publicField(wrapperClass, "m");
            lunarAdapterKey = adapterMethod(wrapperClass, ADAPTER_KEY_TYPED, char.class, int.class);
            lunarAdapterClick = adapterMethod(wrapperClass, ADAPTER_MOUSE_CLICKED,
                    int.class, int.class, int.class);
            lunarAdapterRelease = adapterMethod(wrapperClass, ADAPTER_MOUSE_RELEASED,
                    int.class, int.class, int.class);
            lunarAdapterClose = findMethodLoose(wrapperClass, "bridge$close");
            lunarHasTextFocus = findMethodLoose(wrapperClass, "bridge$hasTextFieldFocused");
            lunarScreenEditing = findMethodLoose(screenClass, LUNAR_M_EDITING);
            lunarWheelMethod = wheelMethod(screenClass);
            lunarPositionCtor = lunarWheelMethod == null ? null
                    : positionCtor(lunarWheelMethod.getParameterTypes()[1], screenClass, loader);
            lunarInputReady = lunarAdapterKey != null
                    && (lunarAdapterClick != null || lunarWheelMethod != null);
            // research/97 section 8.1: display already ran setWorldAndResolution -> initGui ->
            // init; a second init only when the wrapper never received a size (older bridge).
            if (readInt(lunarWrapperWidth, wrapper) <= 0) {
                Method init = findMethodLoose(screenClass, "init");
                if (init != null) {
                    try {
                        init.invoke(screen);
                    } catch (Throwable initFailure) {
                        logLunarMenuFailure("init", initFailure);
                    }
                }
            }
        } catch (Throwable t) {
            logLunarInputFailure(t);
            lunarForgetScreen();
        }
    }

    /**
     * One frame of Lunar menu input. Returns immediately while vanilla is feeding the adapter,
     * so the two paths never both deliver an event. Fail-safe: any Throwable drops the menu
     * state (and hands raw mouse input back) instead of touching the game's input.
     */
    private static void lunarInputTick(Object minecraft) {
        if (!ready || lunarScreen == null || minecraft == null) {
            return;
        }
        try {
            Object current = readObject(currentScreenField(minecraft), minecraft);
            if (current == lunarWrapper) {
                lunarWrapperCurrent = true;
                lunarSuspendRawInput();
                return;
            }
            if (current != null && current != lunarOpenedFrom) {
                lunarForgetScreen();          // another screen took over
                return;
            }
            if (lunarWrapperCurrent) {
                lunarForgetScreen();          // the adapter was current and is gone
                return;
            }
            lunarSuspendRawInput();
            if (!lunarInputReady) {
                return;
            }
            int width = readInt(lunarWrapperWidth, lunarWrapper);
            int height = readInt(lunarWrapperHeight, lunarWrapper);
            int displayWidth = displayWidthOf(minecraft);
            int displayHeight = displayHeightOf(minecraft);
            if (width <= 0 || height <= 0 || displayWidth <= 0 || displayHeight <= 0) {
                return;
            }
            // The adapter's own handleMouseInput wrap (research/97 section 2): vanilla GUI
            // pixels, never pre-multiplied; the position class divides by its own scale.
            int mouseX = Mouse.getX() * width / displayWidth;
            int mouseY = height - Mouse.getY() * height / displayHeight - 1;
            lunarPollButtons(mouseX, mouseY);
            lunarPollWheel(mouseX, mouseY);
            lunarPollKeys(minecraft);
        } catch (Throwable t) {
            logLunarInputFailure(t);
            lunarForgetScreen();
        }
    }

    /** Polled button edges: mouseClicked on the press edge, mouseReleased on the release. */
    private static void lunarPollButtons(int mouseX, int mouseY) {
        for (int button = 0; button < lunarButtonsDown.length; button++) {
            boolean down;
            try {
                down = Mouse.isButtonDown(button);
            } catch (Throwable unsupported) {
                return;
            }
            if (down == lunarButtonsDown[button]) {
                continue;
            }
            lunarButtonsDown[button] = down;
            invokeMouse(down ? lunarAdapterClick : lunarAdapterRelease, mouseX, mouseY, button);
        }
    }

    private static void invokeMouse(Method method, int mouseX, int mouseY, int button) {
        if (method == null) {
            return;
        }
        try {
            method.invoke(lunarWrapper, Integer.valueOf(mouseX), Integer.valueOf(mouseY),
                    Integer.valueOf(button));
        } catch (Throwable t) {
            logLunarInputFailure(t);
        }
    }

    /**
     * Wheel: the raw delta goes to the Lunar screen's own wheel event; the widget accumulates
     * delta / 3 and quantises to 5 px steps itself (research/97 section 3.7), so nothing here
     * pre-splits or scales it.
     */
    private static void lunarPollWheel(int mouseX, int mouseY) {
        if (lunarWheelMethod == null || lunarPositionCtor == null) {
            return;
        }
        int wheel = Mouse.getDWheel();
        if (wheel == 0) {
            return;
        }
        if (wheel > LUNAR_WHEEL_LIMIT) {
            wheel = LUNAR_WHEEL_LIMIT;
        } else if (wheel < -LUNAR_WHEEL_LIMIT) {
            wheel = -LUNAR_WHEEL_LIMIT;
        }
        Object position = newPosition(mouseX, mouseY);
        if (position == null) {
            return;
        }
        try {
            lunarWheelMethod.invoke(lunarScreen, Integer.valueOf(wheel), position);
        } catch (Throwable t) {
            logLunarInputFailure(t);
        }
    }

    /** Polled key edges; ESC is gated on the edit state, held keys repeat on the repeat toggle. */
    private static void lunarPollKeys(Object minecraft) {
        if (lunarAdapterKey == null) {
            return;
        }
        boolean shift = Keyboard.isKeyDown(Keyboard.KEY_LSHIFT)
                || Keyboard.isKeyDown(Keyboard.KEY_RSHIFT);
        boolean caps = Keyboard.isKeyDown(Keyboard.KEY_CAPITAL);
        for (int code = 1; code < lunarKeysDown.length; code++) {
            boolean down;
            try {
                down = Keyboard.isKeyDown(code);
            } catch (Throwable unsupported) {
                break;
            }
            if (down == lunarKeysDown[code]) {
                continue;
            }
            lunarKeysDown[code] = down;
            if (!down) {
                continue;
            }
            if (code == Keyboard.KEY_ESCAPE) {
                lunarEscape(minecraft);
                continue;
            }
            forwardKey(code, shift, caps);
            lunarHeldKey = code;
            lunarHeldSince = System.nanoTime();
            lunarLastRepeat = lunarHeldSince;
        }
        // Lunar's mods page toggles Keyboard.enableRepeatEvents (research/97 section 3.6) and
        // relies on repeats arriving as more keyTyped calls; poll mode has no event stream, so
        // synthesise the same shape only while that toggle is on.
        if (lunarHeldKey <= 0 || !isRepeatable(lunarHeldKey)
                || !Keyboard.areRepeatEventsEnabled() || !Keyboard.isKeyDown(lunarHeldKey)) {
            return;
        }
        long now = System.nanoTime();
        if (now - lunarHeldSince < LUNAR_REPEAT_DELAY_NANOS
                || now - lunarLastRepeat < LUNAR_REPEAT_PERIOD_NANOS) {
            return;
        }
        lunarLastRepeat = now;
        forwardKey(lunarHeldKey, shift, caps);
    }

    /** Forwards one key to the adapter's own keyTyped (KeyCode mapping + widget broadcast). */
    private static void forwardKey(int keyCode, boolean shift, boolean caps) {
        try {
            lunarAdapterKey.invoke(lunarWrapper, Character.valueOf(lunarChar(keyCode, shift, caps)),
                    Integer.valueOf(keyCode));
        } catch (Throwable t) {
            logLunarInputFailure(t);
        }
    }

    /** ESC: a focused text widget consumes it; otherwise the screen closes (section 3.6). */
    private static void lunarEscape(Object minecraft) {
        if (lunarEditing()) {
            forwardKey(Keyboard.KEY_ESCAPE, false, false);
            return;
        }
        lunarClose(minecraft);
    }

    /** True while a widget reports it is editing; unknown answers as "not editing". */
    private static boolean lunarEditing() {
        try {
            if (lunarHasTextFocus != null) {
                return Boolean.TRUE.equals(lunarHasTextFocus.invoke(lunarWrapper));
            }
            if (lunarScreenEditing != null) {
                return Boolean.TRUE.equals(lunarScreenEditing.invoke(lunarScreen));
            }
        } catch (Throwable ignored) {
        }
        return false;
    }

    /** Runs Lunar's own screen close once, then restores the screen the menu came from. */
    private static void lunarClose(Object minecraft) {
        Object wrapper = lunarWrapper;
        boolean wrapperIsCurrent = false;
        try {
            wrapperIsCurrent = readObject(currentScreenField(minecraft), minecraft) == wrapper;
        } catch (Throwable ignored) {
        }
        if (!wrapperIsCurrent && lunarAdapterClose != null) {
            try {
                lunarAdapterClose.invoke(wrapper);
            } catch (Throwable t) {
                logLunarMenuFailure("close", t);
            }
        }
        try {
            if (lunarDisplayMethod != null) {
                lunarDisplayMethod.invoke(minecraft, lunarReturnBridge);
            }
        } catch (Throwable t) {
            logLunarMenuFailure("restore", t);
        }
        lunarForgetScreen();
    }

    private static void lunarForgetScreen() {
        lunarScreen = null;
        lunarWrapper = null;
        lunarReturnBridge = null;
        lunarOpenedFrom = null;
        lunarDisplayMethod = null;
        lunarInputReady = false;
        lunarWrapperCurrent = false;
        lunarHeldKey = -1;
        lunarRestoreRawInput();
    }

    /**
     * Seed the polled state from the live devices so a button or key already held when the menu
     * opens does not fire a phantom edge into it.
     */
    private static void seedDownState() {
        for (int i = 0; i < lunarButtonsDown.length; i++) {
            boolean down = false;
            try {
                down = Mouse.isButtonDown(i);
            } catch (Throwable ignored) {
            }
            lunarButtonsDown[i] = down;
        }
        for (int code = 0; code < lunarKeysDown.length; code++) {
            boolean down = false;
            try {
                down = Keyboard.isKeyDown(code);
            } catch (Throwable unsupported) {
                down = false;
            }
            lunarKeysDown[code] = down;
        }
    }

    /**
     * Raw input only feeds camera deltas; Lunar reads LWJGL Mouse for every hover, click, wheel
     * and drag, so leaving raw registered while the menu is up desyncs the cursor
     * (research/97 section 8.1). Disables only what was actually on; restore puts it back.
     */
    private static void lunarSuspendRawInput() {
        if (lunarRawSuspended || lunarRawUnavailable) {
            return;
        }
        try {
            if (rawDX() == Integer.MIN_VALUE) {
                return;                      // raw input already off
            }
            long hwnd = gameWindowHandle();
            if (hwnd == 0L) {
                return;
            }
            if (registerRawInput(hwnd, false)) {
                lunarRawSuspended = true;
            }
        } catch (Throwable t) {
            lunarRawUnavailable = true;      // agent without the raw-input natives
        }
    }

    private static void lunarRestoreRawInput() {
        if (!lunarRawSuspended) {
            return;
        }
        lunarRawSuspended = false;
        try {
            long hwnd = gameWindowHandle();
            if (hwnd != 0L) {
                registerRawInput(hwnd, true);
            }
        } catch (Throwable ignored) {
        }
    }

    /** HWND of the LWJGL window via WindowsDisplay.hwnd (the same field OjbsHelper reads). */
    private static long gameWindowHandle() {
        try {
            Class<?> windowsDisplay = Class.forName("org.lwjgl.opengl.WindowsDisplay", false,
                    Boot.class.getClassLoader());
            Field current = windowsDisplay.getDeclaredField("current_display");
            current.setAccessible(true);
            Object display = current.get(null);
            if (display == null) {
                return 0L;
            }
            Field hwnd = windowsDisplay.getDeclaredField("hwnd");
            hwnd.setAccessible(true);
            return hwnd.getLong(display);
        } catch (Throwable ignored) {
            return 0L;
        }
    }

    /** Builds the Lunar position wrapper from vanilla GUI pixels; the class applies its scale. */
    private static Object newPosition(double x, double y) {
        Constructor<?> ctor = lunarPositionCtor;
        if (ctor == null) {
            return null;
        }
        try {
            Class<?>[] types = ctor.getParameterTypes();
            return ctor.newInstance(boxNumber(types[0], x), boxNumber(types[1], y));
        } catch (Throwable t) {
            logLunarInputFailure(t);
            return null;
        }
    }

    private static Object boxNumber(Class<?> type, double value) {
        if (type == int.class) {
            return Integer.valueOf((int) Math.round(value));
        }
        if (type == long.class) {
            return Long.valueOf(Math.round(value));
        }
        if (type == float.class) {
            return Float.valueOf((float) value);
        }
        if (type == short.class) {
            return Short.valueOf((short) Math.round(value));
        }
        if (type == byte.class) {
            return Byte.valueOf((byte) Math.round(value));
        }
        return Double.valueOf(value);
    }

    /**
     * Resolves the position wrapper constructor. The event method may declare the mouse-position
     * interface (mzrgplpociobhm); the concrete space class (seyehkvefyjkep and its siblings) is
     * then looked up by name next to it in the same package, and its divisor
     * (scaleFactor / DPI, or scaleFactor * LunarScale / DPI) does the wrapping.
     */
    private static Constructor<?> positionCtor(Class<?> posType, Class<?> screenClass,
            ClassLoader loader) {
        Constructor<?> direct = numericCtor(posType);
        if (direct != null) {
            return direct;
        }
        String[] names = {
            "seyehkvefyjkep", "hwlvbzukbwyzzc", "jwrfjzbrxnwvrj", "xwaedvoezzaokd",
            "ahaawxrxgnocgw", "ywejlsakcyvtoo"
        };
        String[] packages = {packageOf(posType), packageOf(screenClass)};
        for (int p = 0; p < packages.length; p++) {
            if (packages[p] == null) {
                continue;
            }
            for (int n = 0; n < names.length; n++) {
                try {
                    Class<?> candidate = Class.forName(packages[p] + names[n], false, loader);
                    if (!posType.isAssignableFrom(candidate)) {
                        continue;
                    }
                    Constructor<?> ctor = numericCtor(candidate);
                    if (ctor != null) {
                        return ctor;
                    }
                } catch (Throwable ignored) {
                }
            }
        }
        return null;
    }

    private static String packageOf(Class<?> type) {
        String name = type == null ? "" : type.getName();
        int dot = name.lastIndexOf('.');
        return dot < 0 ? null : name.substring(0, dot + 1);
    }

    private static Constructor<?> numericCtor(Class<?> type) {
        if (type == null || type.isInterface()) {
            return null;
        }
        Constructor<?>[] ctors = type.getDeclaredConstructors();
        for (int i = 0; i < ctors.length; i++) {
            Class<?>[] params = ctors[i].getParameterTypes();
            if (params.length == 2 && isNumeric(params[0]) && isNumeric(params[1])) {
                ctors[i].setAccessible(true);
                return ctors[i];
            }
        }
        return null;
    }

    private static boolean isNumeric(Class<?> type) {
        return type == double.class || type == float.class || type == int.class
                || type == long.class || type == short.class || type == byte.class;
    }

    /** Lunar screen wheel event: (int delta, position). Found by name, then by shape. */
    private static Method wheelMethod(Class<?> screenClass) {
        Method fallback = null;
        Method[] methods = screenClass.getMethods();
        for (int i = 0; i < methods.length; i++) {
            Method method = methods[i];
            if (method.getParameterCount() != 2) {
                continue;
            }
            Class<?>[] params = method.getParameterTypes();
            if (params[0] != int.class || params[1].isPrimitive()) {
                continue;
            }
            if (LUNAR_M_WHEEL.equals(method.getName())) {
                return method;
            }
            if (fallback == null) {
                fallback = method;
            }
        }
        return fallback;
    }

    /** Printable character for a LWJGL key code (US layout), or '\0' for action keys. */
    private static char lunarChar(int keyCode, boolean shift, boolean caps) {
        boolean upper = shift ^ caps;
        if (keyCode >= Keyboard.KEY_1 && keyCode <= Keyboard.KEY_0) {
            int index = keyCode - Keyboard.KEY_1;          // 0..9, KEY_0 is the last
            return shift ? "!@#$%^&*()".charAt(index) : "1234567890".charAt(index);
        }
        if (keyCode >= Keyboard.KEY_Q && keyCode <= Keyboard.KEY_P) {
            return letter("qwertyuiop", keyCode - Keyboard.KEY_Q, upper);
        }
        if (keyCode >= Keyboard.KEY_A && keyCode <= Keyboard.KEY_L) {
            return letter("asdfghjkl", keyCode - Keyboard.KEY_A, upper);
        }
        if (keyCode >= Keyboard.KEY_Z && keyCode <= Keyboard.KEY_M) {
            return letter("zxcvbnm", keyCode - Keyboard.KEY_Z, upper);
        }
        switch (keyCode) {
            case Keyboard.KEY_SPACE: return ' ';
            case Keyboard.KEY_MINUS: return shift ? '_' : '-';
            case Keyboard.KEY_EQUALS: return shift ? '+' : '=';
            case Keyboard.KEY_LBRACKET: return shift ? '{' : '[';
            case Keyboard.KEY_RBRACKET: return shift ? '}' : ']';
            case Keyboard.KEY_BACKSLASH: return shift ? '|' : '\\';
            case Keyboard.KEY_SEMICOLON: return shift ? ':' : ';';
            case Keyboard.KEY_APOSTROPHE: return shift ? '"' : '\'';
            case Keyboard.KEY_GRAVE: return shift ? '~' : '`';
            case Keyboard.KEY_COMMA: return shift ? '<' : ',';
            case Keyboard.KEY_PERIOD: return shift ? '>' : '.';
            case Keyboard.KEY_SLASH: return shift ? '?' : '/';
            case Keyboard.KEY_MULTIPLY: return '*';
            case Keyboard.KEY_DIVIDE: return '/';
            case Keyboard.KEY_SUBTRACT: return '-';
            case Keyboard.KEY_ADD: return '+';
            case Keyboard.KEY_DECIMAL: return '.';
            case Keyboard.KEY_NUMPAD0: return '0';
            case Keyboard.KEY_NUMPAD1: return '1';
            case Keyboard.KEY_NUMPAD2: return '2';
            case Keyboard.KEY_NUMPAD3: return '3';
            case Keyboard.KEY_NUMPAD4: return '4';
            case Keyboard.KEY_NUMPAD5: return '5';
            case Keyboard.KEY_NUMPAD6: return '6';
            case Keyboard.KEY_NUMPAD7: return '7';
            case Keyboard.KEY_NUMPAD8: return '8';
            case Keyboard.KEY_NUMPAD9: return '9';
            default: return '\0';
        }
    }

    private static char letter(String row, int index, boolean upper) {
        if (index < 0 || index >= row.length()) {
            return '\0';
        }
        char c = row.charAt(index);
        return upper ? Character.toUpperCase(c) : c;
    }

    /** Keys Lunar's text fields act on while held (text, backspace, delete, arrows, home/end). */
    private static boolean isRepeatable(int keyCode) {
        switch (keyCode) {
            case Keyboard.KEY_BACK:
            case Keyboard.KEY_DELETE:
            case Keyboard.KEY_LEFT:
            case Keyboard.KEY_RIGHT:
            case Keyboard.KEY_HOME:
            case Keyboard.KEY_END:
            case Keyboard.KEY_UP:
            case Keyboard.KEY_DOWN:
                return true;
            default:
                return lunarChar(keyCode, false, false) != '\0';
        }
    }

    private static Field currentScreenField(Object minecraft) {
        Field field = mcCurrentScreen;
        if (field == null && minecraft != null) {
            field = publicField(minecraft.getClass(), "m");
            mcCurrentScreen = field;
        }
        return field;
    }

    private static int displayWidthOf(Object minecraft) {
        Field field = mcDisplayWidth;
        if (field == null) {
            field = publicField(minecraft.getClass(), "d");
            mcDisplayWidth = field;
        }
        return readInt(field, minecraft);
    }

    private static int displayHeightOf(Object minecraft) {
        Field field = mcDisplayHeight;
        if (field == null) {
            field = publicField(minecraft.getClass(), "e");
            mcDisplayHeight = field;
        }
        return readInt(field, minecraft);
    }

    private static Field publicField(Class<?> type, String name) {
        try {
            return type.getField(name);
        } catch (Throwable t) {
            return null;
        }
    }

    private static Object readObject(Field field, Object target) {
        if (field == null || target == null) {
            return null;
        }
        try {
            return field.get(target);
        } catch (Throwable t) {
            return null;
        }
    }

    private static int readInt(Field field, Object target) {
        if (field == null || target == null) {
            return 0;
        }
        try {
            return field.getInt(target);
        } catch (Throwable t) {
            return 0;
        }
    }

    private static Method findMethodLoose(Class<?> type, String name, Class<?>... params) {
        for (Class<?> current = type; current != null; current = current.getSuperclass()) {
            try {
                Method method = current.getDeclaredMethod(name, params);
                method.setAccessible(true);
                return method;
            } catch (Throwable ignored) {
            }
        }
        return null;
    }

    /**
     * GuiScreen method overridden by the adapter. A method still declared by {@code axu} itself
     * is the vanilla empty body, not Lunar's forwarder, so it is refused.
     */
    private static Method adapterMethod(Class<?> wrapperClass, String name, Class<?>... params) {
        Method method = findMethodLoose(wrapperClass, name, params);
        if (method == null || VANILLA_GUI_SCREEN.equals(method.getDeclaringClass().getName())) {
            return null;
        }
        return method;
    }

    private static void logLunarInputFailure(Throwable t) {
        if (!lunarInputFailureLogged) {
            lunarInputFailureLogged = true;
            System.err.println("[ojbs-helper] Boot lunar menu input disabled: " + t);
        }
    }

    /**
     * Parent-delegating loader for the Lunar menu classes. Its parent is Boot's own loader
     * (the game's loader chain), so already-loaded Lunar classes always win; jars listed on
     * {@code java.class.path} are only a second source for the same names.
     */
    private static synchronized ClassLoader lunarLoader() throws Exception {
        if (lunarLoader != null) {
            return lunarLoader;
        }
        URL[] urls = lunarJarUrls();
        ClassLoader parent = Boot.class.getClassLoader();
        lunarLoader = new URLClassLoader(urls, adapterParent(parent));
        return lunarLoader;
    }

    /**
     * Parent for the Lunar URL loader. The remapped adapter is defined (not linked) here
     * first when it is on disk, so this chain answers that one name before the original
     * MCP-named adapter on the game classpath; every other name still delegates normally.
     */
    private static ClassLoader adapterParent(ClassLoader parent) {
        File file = new File(lunarAdapterDir(),
                LUNAR_SCREEN_ADAPTER.replace('.', File.separatorChar) + ".class");
        if (!file.isFile()) {
            return parent;
        }
        try {
            byte[] bytes = java.nio.file.Files.readAllBytes(file.toPath());
            ByteLoader loader = new ByteLoader(parent);
            loader.define(LUNAR_SCREEN_ADAPTER, bytes);
            return loader;
        } catch (Throwable t) {
            if (!lunarWrapFailureLogged) {
                lunarWrapFailureLogged = true;
                System.err.println("[ojbs-helper] Boot remapped adapter not loaded, using the"
                        + " original one: " + t);
            }
            logCrashSignature("adapterParent", t);
            return parent;
        }
    }

    /** Directory holding the remapped adapter tree, first on the Lunar loader's URL list. */
    private static File lunarAdapterDir() {
        String configured = System.getProperty(LUNAR_ADAPTER_DIR_PROPERTY);
        if (configured != null && configured.length() > 0) {
            return new File(configured);
        }
        return new File(System.getProperty("java.io.tmpdir", "."), LUNAR_ADAPTER_DIR_DEFAULT);
    }

    /** File URLs for the Lunar jars on {@code java.class.path} (empty when none are listed). */
    private static URL[] lunarJarUrls() throws Exception {
        java.util.List<URL> urls = new java.util.ArrayList<URL>();
        File adapterRoot = lunarAdapterDir();
        if (adapterRoot.isDirectory()) {
            urls.add(adapterRoot.toURI().toURL());
        }
        String classpath = System.getProperty("java.class.path", "");
        String[] entries = classpath.split(java.util.regex.Pattern.quote(File.pathSeparator));
        for (int i = 0; i < entries.length; i++) {
            String entry = entries[i];
            if (entry.length() == 0 || !isLunarJar(entry)) {
                continue;
            }
            File file = new File(entry);
            if (file.isFile()) {
                urls.add(file.toURI().toURL());
            }
        }
        return urls.toArray(new URL[urls.size()]);
    }

    /** True for the Lunar multiver jars the launcher appends (lunar, genesis, common, legacy...). */
    private static boolean isLunarJar(String path) {
        String name = new File(path).getName().toLowerCase(java.util.Locale.ROOT);
        return name.equals("lunar.jar")
                || name.equals("lunar-lang.jar")
                || name.startsWith("genesis-")
                || name.startsWith("common-")
                || name.startsWith("legacy-")
                || name.startsWith("lunar-platform-mappings-");
    }

    private static void logLunarMenuFailure(String call, Throwable t) {
        lunarMenuFailures++;
        System.err.println("[ojbs-helper] Boot.openLunarMenu " + call + " failed ("
                + lunarMenuFailures + "/" + MAX_LUNAR_MENU_FAILURES
                + "), falling back to the ojbs screen: " + describeThrowable(t));
    }

    /** One-shot reason for an openLunarMenu that returned false without an exception. */
    private static void logLunarMenuSkip(String reason) {
        if (lunarMenuSkipReasons.add(reason)) {
            System.err.println("[ojbs-helper] Boot.openLunarMenu skipped: " + reason);
        }
    }

    /**
     * One-line failure detail: exception class and message, the class that failed to resolve
     * (with a probe of whether it is on the classpath at all), the top stack frame and the
     * first causes. Bounded to four links and never throws.
     */
    private static String describeThrowable(Throwable t) {
        if (t == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder();
        Throwable current = t;
        boolean probed = false;
        for (int depth = 0; current != null && depth < 4; depth++) {
            if (depth > 0) {
                out.append(" <- caused by ");
            }
            out.append(current.getClass().getName());
            String message = current.getMessage();
            if (message != null && message.length() > 0) {
                out.append(": ").append(message);
            }
            if (depth == 0) {
                StackTraceElement[] frames = current.getStackTrace();
                if (frames.length > 0) {
                    out.append(" at ").append(frames[0]);
                }
            }
            String failing = failingClassName(current);
            if (failing != null) {
                out.append(" [failing class ").append(failing).append(']');
                if (!probed) {
                    probed = true;
                    appendClassProbe(out, failing);
                }
            }
            current = current.getCause();
        }
        return out.toString();
    }

    /** The class a linkage error names, dotted; null for anything else. */
    private static String failingClassName(Throwable t) {
        String message = t.getMessage();
        if (message == null || message.length() == 0) {
            return null;
        }
        if (t instanceof NoClassDefFoundError) {
            return message.replace('/', '.');
        }
        if (t instanceof ClassNotFoundException) {
            return message;
        }
        return null;
    }

    /** Whether a named class resolves from Boot's loader, appended to a failure line. */
    private static void appendClassProbe(StringBuilder out, String className) {
        try {
            Class.forName(className, false, Boot.class.getClassLoader());
            out.append(" [class resolves from Boot's loader]");
        } catch (Throwable probe) {
            out.append(" [class does not resolve: ").append(probe.getClass().getName());
            if (probe.getMessage() != null) {
                out.append(": ").append(probe.getMessage());
            }
            out.append(']');
        }
    }

    // ---- crash classifier (research/111) -------------------------------------------------
    // Log-only: one line per distinct signature, no behaviour change. The families are the
    // crash book's: linkage-shape (OptiFine/Forge method mismatch), missing-class (jar not
    // present), static-init (platform service null during <clinit>), native-link (DLL),
    // memory, gl, cast and plain npe.

    private static final java.util.Set<String> crashSignatures =
            new java.util.HashSet<String>();
    private static final int MAX_CRASH_SIGNATURES = 32;

    /** Logs class, message, top frame and the crash-book family once per distinct signature. */
    private static void logCrashSignature(String site, Throwable t) {
        if (t == null) {
            return;
        }
        String signature = site + ": " + crashSignature(t);
        synchronized (crashSignatures) {
            if (crashSignatures.size() >= MAX_CRASH_SIGNATURES
                    || !crashSignatures.add(signature)) {
                return;
            }
        }
        System.err.println("[ojbs-helper] crash " + signature);
    }

    /** One-line signature of the deepest cause: class, bounded message, top frame, family. */
    private static String crashSignature(Throwable t) {
        Throwable root = t;
        for (int depth = 0; depth < 4 && root.getCause() != null
                && root.getCause() != root; depth++) {
            root = root.getCause();
        }
        String message = root.getMessage();
        if (message == null) {
            message = "";
        }
        message = message.replace('\n', ' ').replace('\r', ' ');
        if (message.length() > 160) {
            message = message.substring(0, 160);
        }
        StackTraceElement[] frames = root.getStackTrace();
        String top = frames.length > 0 ? frames[0].toString() : "no frames";
        return root.getClass().getName() + ": " + message + " at " + top
                + " [" + crashFamily(root) + "]";
    }

    /** Crash-book family for a Throwable (research/111 section 3). */
    private static String crashFamily(Throwable t) {
        String message = t.getMessage() == null
                ? "" : t.getMessage().toLowerCase(java.util.Locale.ROOT);
        if (t instanceof OutOfMemoryError) {
            return "memory";
        }
        if (t instanceof UnsatisfiedLinkError) {
            return "native-link";
        }
        if (t instanceof ExceptionInInitializerError) {
            return "static-init";
        }
        if (t instanceof NoClassDefFoundError || t instanceof ClassNotFoundException) {
            return "missing-class";
        }
        if (t instanceof NoSuchMethodError || t instanceof AbstractMethodError) {
            return "linkage-shape";
        }
        if (t instanceof LinkageError) {
            return "linkage";
        }
        if (t instanceof ClassCastException) {
            return "cast";
        }
        if (message.contains("opengl") || message.contains("gl_invalid")
                || message.contains("1281") || message.contains("1282")
                || message.contains("1285")) {
            return "gl";
        }
        if (t instanceof NullPointerException) {
            return "npe";
        }
        return "other";
    }

    // ---- Lunar HUD (research/116) --------------------------------------------------------
    // Lunar's own HUD elements, rendered by Lunar's own registry handler. The spike in
    // research/116 proved the element render path offscreen; here the same objects are built
    // over the live platform (legacy poviz, bridge context, mouse) and the handler is invoked
    // after our 2D HUD pass in onFrame. Every Lunar name is per-release and every failure
    // falls back to the ojbs HUD. All of it is reflective and Java 8, so this class still
    // loads on a Java 8 game where the Lunar jars are absent.

    private static final String LUNAR_HUD_ELEMENTS =
            "com.moonsworth.lunar.client.szqtukmelnhzeu.bxnpicdzzudabz.fffhzjqphggrtu";
    private static final String LUNAR_HUD_EVENT =
            "com.moonsworth.lunar.client.bxsnzbdupcdlde.ivkaurthiagujx.nmqvdnitcdvjmw.getssrglmerver";
    private static final String LUNAR_HUD_POVIZ =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.povizmdrmipxwd";
    private static final String LUNAR_HUD_LEGACY_POVIZ =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.mmsgztdcwgslzo";
    private static final String LUNAR_HUD_CTX =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.autmcgsxualkju.ozjbauwgdiyvzb";
    private static final String LUNAR_HUD_LEGACY_CTX =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.autmcgsxualkju.xtdubqtyfagkfe";
    private static final String LUNAR_HUD_MOUSE =
            "com.moonsworth.lunar.client.ui.hwlvbzukbwyzzc$jwrfjzbrxnwvrj";
    private static final String LUNAR_HUD_RENDERER =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.jaulzgjknckmal";
    private static final String LUNAR_HUD_WINDOWS =
            "com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.hbwveazvwwaphd.zhftjzvlzdoeyj";
    private static final String LUNAR_HUD_ELEMENT =
            "com.moonsworth.lunar.client.szqtukmelnhzeu.wlqmpowqqreyyo";
    private static final String LUNAR_HUD_SCALED =
            "com.moonsworth.lunar.client.util.qpasbndpcabich";
    private static final String LUNAR_HUD_SCALED_OWNER =
            "com.moonsworth.lunar.client.ui.dvrqlycmoiurbq";
    private static final String LUNAR_KEYSTROKES =
            "com.moonsworth.lunar.client.szqtukmelnhzeu.nfqkzzifmvsonp.mcbprrhorsyjvs.qbktdjeawytlvh";
    private static final String LUNAR_MOD_MANAGER =
            "com.moonsworth.lunar.client.fezrnkshcocqyz.ptqluowbnpxkso.ymcojylhbgyccw";
    private static final String LUNAR_MOD_REGISTRY =
            "com.moonsworth.lunar.client.fezrnkshcocqyz.rcbefujmxdxvps";
    private static final String LUNAR_OPTION_KEYS =
            "com.moonsworth.lunar.client.szqtukmelnhzeu.vcpaphjctnfutn";
    private static final int MAX_LUNAR_HUD_FAILURES = 3;
    /** Iteration cap over Lunar's mod registry (hundreds of features, never unbounded). */
    private static final int LUNAR_MOD_LIMIT = 5000;
    /** Default key box in GUI units when the keystrokes element stays uninitialised. */
    private static final float LUNAR_KEYSTROKE_BOX = 18.0f;

    private static Boolean lunarHudEnabled;
    private static boolean lunarHudSkipLogged;
    private static boolean lunarHudReady;
    private static int lunarHudFailures;
    private static boolean lunarHudFailureLogged;
    private static boolean lunarHudDisabledLogged;
    private static boolean lunarHudWorldLogged;
    private static Method lunarHudHandler;
    private static Class<?> lunarHudHandlerType;
    private static Class<?> lunarHudEventType;
    private static Constructor<?> lunarHudEventCtor;
    private static Constructor<?> lunarHudCtxCtor;
    private static Constructor<?> lunarHudLegacyCtxCtor;
    private static Constructor<?> lunarHudMouseCtor;
    private static Method lunarPovizFactory;
    private static Constructor<?> lunarPovizLegacyCtor;
    private static Class<?> lunarPovizType;
    private static Class<?> lunarMcType;
    private static Method lunarPartialTickMethod;
    private static Method lunarTimerMethod;
    private static Method lunarTimerPartialTickMethod;
    private static Method lunarDisplayWidthMethod;
    private static Method lunarDisplayHeightMethod;
    private static Method lunarGuiScaleMethod;
    private static Method lunarScaledGetMethod;
    private static Method lunarScaledWidthMethod;
    private static Method lunarScaledHeightMethod;
    private static Object lunarRenderer;
    private static Class<?> lunarRendererType;
    private static boolean lunarKeystrokesResolved;
    private static int lunarKeystrokesAttempts;
    private static Object lunarKeystrokesElement;
    private static Object lunarKeystrokesManager;
    private static Method lunarKeystrokesInit;
    private static Method lunarKeystrokesKeys;
    private static Method lunarKeystrokesSetSize;
    private static Method lunarKeystrokesWidth;
    private static Method lunarKeystrokesHeight;
    private static boolean lunarKeystrokesForcedLogged;
    private static final java.util.Set<String> lunarHudElementsLogged =
            new java.util.HashSet<String>();
    private static final java.util.Set<String> lunarHudSkipReasons =
            new java.util.HashSet<String>();
    private static Field mcGameSettings;
    private static Field gameSettingsHideGui;

    /**
     * Reads the toggle once: {@code -Dojbs.lunarHud=on|off} wins, otherwise the real HUD is on
     * only on Java 17+ with Lunar jars on the classpath (the configuration research/116 proved).
     */
    private static boolean lunarHudEnabled() {
        if (lunarHudEnabled != null) {
            return lunarHudEnabled.booleanValue();
        }
        String value = null;
        try {
            value = System.getProperty("ojbs.lunarHud");
        } catch (Throwable ignored) {
        }
        boolean enabled = false;
        if (value != null) {
            String normalized = value.trim().toLowerCase(java.util.Locale.ROOT);
            if (normalized.equals("off") || normalized.equals("false")
                    || normalized.equals("0") || normalized.equals("no")) {
                enabled = false;
                lunarHudEnabled = Boolean.FALSE;
            } else if (normalized.equals("on") || normalized.equals("true")
                    || normalized.equals("1") || normalized.equals("yes")) {
                enabled = true;
                lunarHudEnabled = Boolean.TRUE;
            }
        }
        if (lunarHudEnabled == null) {
            enabled = javaAtLeast17() && lunarJarsPresent();
            lunarHudEnabled = Boolean.valueOf(enabled);
        }
        if (!enabled && !lunarHudSkipLogged) {
            lunarHudSkipLogged = true;
            System.out.println("[ojbs-helper] Lunar HUD off (ojbs.lunarHud=" + value
                    + ", java=" + System.getProperty("java.specification.version") + ")");
        }
        return enabled;
    }

    private static boolean javaAtLeast17() {
        try {
            String version = System.getProperty("java.specification.version", "8");
            if (version.startsWith("1.")) {
                version = version.substring(2);
            }
            int dot = version.indexOf('.');
            if (dot >= 0) {
                version = version.substring(0, dot);
            }
            return Integer.parseInt(version) >= 17;
        } catch (Throwable t) {
            return false;
        }
    }

    private static boolean lunarJarsPresent() {
        try {
            return lunarJarUrls().length > 0;
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * One frame of Lunar's real HUD, called right after {@code OjbsHelper.onFrame} so Lunar
     * draws on top of ours. Skipped under any open screen (the vanilla GUI pass owns that
     * frame) and while the world is not loaded (menu HUD is not the ticket). The handler is
     * invoked directly rather than through the event bus so a throwing element reaches the
     * failure counter; {@code fffhzjqphggrtu#kgbmejgwxxfzyq} is the same handler the bus
     * would dispatch to. Never throws into the game.
     */
    private static void lunarHudFrame(Object minecraft) {
        if (minecraft == null || lunarHudFailures >= MAX_LUNAR_HUD_FAILURES) {
            return;
        }
        try {
            if (!lunarHudEnabled()) {
                return;
            }
            if (readObject(currentScreenField(minecraft), minecraft) != null) {
                logLunarHudSkip("a screen is open");
                return;
            }
            if (lunarHideGui(minecraft)) {
                logLunarHudSkip("F1 hide-gui");
                return;
            }
            lunarBootstrap(minecraft);
            if (!lunarHudReady && !initLunarHud()) {
                logLunarHudSkip("init failed");
                return;
            }
            if (!lunarWorldLoaded(minecraft)) {
                logLunarHudSkip("world not loaded");
                return;
            }
            int[] size = lunarGuiSize(minecraft);
            if (size[0] <= 0 || size[1] <= 0) {
                logLunarHudSkip("gui size " + size[0] + "x" + size[1]);
                return;
            }
            Object event = buildLunarHudEvent(minecraft, size);
            if (event == null) {
                throw new IllegalStateException("Lunar HUD event could not be built");
            }
            lunarHudPushGuiOrtho(size[0], size[1]);
            try {
                drawLunarHudElements(event);
            } finally {
                lunarHudPopGuiOrtho();
            }
            lunarHudFailures = 0;
            lunarKeystrokesGuard();
        } catch (Throwable t) {
            lunarHudFailures++;
            if (!lunarHudFailureLogged) {
                lunarHudFailureLogged = true;
                System.err.println("[ojbs-helper] Boot lunar HUD failed, falling back to the"
                        + " ojbs HUD after " + MAX_LUNAR_HUD_FAILURES + " errors: "
                        + describeThrowable(t));
            }
            logCrashSignature("lunarHudFrame", t);
            if (lunarHudFailures >= MAX_LUNAR_HUD_FAILURES && !lunarHudDisabledLogged) {
                lunarHudDisabledLogged = true;
                System.err.println("[ojbs-helper] Lunar HUD disabled after "
                        + lunarHudFailures + " consecutive failures; the ojbs HUD stays");
            }
        }
    }

    private static boolean lunarWorldLoaded(Object minecraft) {
        try {
            // Bridge methods are invoked on the bridge object, never on ave: ave does not
            // implement kewlwgzrxblseh, and Method.invoke on a non-instance is exactly the
            // IllegalArgumentException the last Java 17 run reported.
            if (lunarBridge != null) {
                Object world = lunarMcType.getMethod("bridge$getWorld").invoke(lunarBridge);
                if (world != null) {
                    return true;
                }
            }
        } catch (Throwable t) {
            if (!lunarHudWorldLogged) {
                lunarHudWorldLogged = true;
                System.err.println("[ojbs-helper] Lunar HUD waits for the Lunar Minecraft bridge: "
                        + describeThrowable(t));
            }
        }
        // The bridge answered null (or threw): the vanilla world field is the same object.
        Object direct = readObject(worldField(minecraft), minecraft);
        if (direct == null && !lunarHudWorldLogged) {
            lunarHudWorldLogged = true;
            System.err.println("[ojbs-helper] Lunar HUD world is null on both the bridge and ave");
        }
        return direct != null;
    }

    private static Field worldField(Object minecraft) {
        Field field = mcWorld;
        if (field == null && minecraft != null) {
            // ave.f is the public World field in 1.8.9 (javap: public bdb f).
            field = publicField(minecraft.getClass(), "f");
            mcWorld = field;
        }
        return field;
    }

    /** F1 hide-GUI, read the same way {@code OjbsHelper.drawHud} does ({@code mc.t.aA}). */
    private static boolean lunarHideGui(Object minecraft) {
        try {
            if (mcGameSettings == null) {
                mcGameSettings = minecraft.getClass().getField("t");
            }
            Object settings = mcGameSettings.get(minecraft);
            if (settings == null) {
                return false;
            }
            if (gameSettingsHideGui == null) {
                gameSettingsHideGui = settings.getClass().getField("aA");
            }
            return gameSettingsHideGui.getBoolean(settings);
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * Resolves the one-time surface: handler, event ctor, poviz, ctx, mouse and platform
     * accessors. Called again after a failure until the counter disables the path, so a
     * platform that is not ready on the first frame still gets its chance.
     */
    private static boolean initLunarHud() throws Exception {
        ClassLoader loader = lunarLoader();
        lunarMcType = Class.forName(LUNAR_MC_BRIDGE, false, loader);
        Class<?> handlerType = Class.forName(LUNAR_HUD_ELEMENTS, true, loader);
        Method handler = methodByCount(handlerType, "kgbmejgwxxfzyq", 1);
        if (handler == null) {
            throw new NoSuchMethodException(LUNAR_HUD_ELEMENTS + "#kgbmejgwxxfzyq");
        }
        handler.setAccessible(true);
        lunarHudHandler = handler;
        logLunarHudGates(handlerType);
        logLunarHudElements(loader);

        Class<?> eventType = Class.forName(LUNAR_HUD_EVENT, false, loader);
        lunarHudHandlerType = handlerType;
        lunarHudEventType = eventType;
        lunarPovizType = Class.forName(LUNAR_HUD_POVIZ, false, loader);
        Class<?> ctxType = Class.forName(LUNAR_HUD_CTX, false, loader);
        Class<?> mouseType = Class.forName(LUNAR_HUD_MOUSE, false, loader);
        lunarHudEventCtor = compatibleCtor(eventType, lunarPovizType,
                ctxType.getSuperclass(), mouseType);
        if (lunarHudEventCtor == null) {
            throw new NoSuchMethodException(LUNAR_HUD_EVENT + " ctor");
        }
        lunarHudMouseCtor = mouseType.getConstructor(double.class, double.class);

        // Legacy (1.8.9) poviz: the public factory with a live partial tick, or the
        // protected (float) constructor the spike used.
        try {
            lunarPovizFactory = lunarPovizType.getMethod("vyttibbnekrmnq", float.class);
        } catch (Throwable missingFactory) {
            lunarPovizFactory = null;
        }
        if (lunarPovizFactory == null) {
            Class<?> legacy = Class.forName(LUNAR_HUD_LEGACY_POVIZ, false, loader);
            lunarPovizLegacyCtor = compatibleCtor(legacy, float.class);
        }
        lunarHudLegacyCtxCtor = compatibleCtor(
                Class.forName(LUNAR_HUD_LEGACY_CTX, false, loader), lunarPovizType);

        lunarRendererType = Class.forName(LUNAR_HUD_RENDERER, false, loader);
        lunarRenderer = resolveLunarRenderer(loader);
        if (lunarRenderer != null) {
            lunarHudCtxCtor = compatibleCtor(ctxType, lunarRendererType);
        }
        if (lunarHudCtxCtor == null && lunarHudLegacyCtxCtor == null) {
            throw new NoSuchMethodException("no Lunar HUD context constructor");
        }

        lunarPartialTickMethod = findMethodLoose(lunarMcType, "bridge$getGamePartialTick");
        lunarDisplayWidthMethod = findMethodLoose(lunarMcType, "bridge$displayWidth");
        lunarDisplayHeightMethod = findMethodLoose(lunarMcType, "bridge$displayHeight");
        lunarGuiScaleMethod = findMethodLoose(lunarMcType, "bridge$getGuiScale");
        lunarTimerMethod = findMethodLoose(lunarMcType, "bridge$getTimer");
        if (lunarTimerMethod != null) {
            lunarTimerPartialTickMethod =
                    findMethodLoose(lunarTimerMethod.getReturnType(), "bridge$partialTick");
        }
        try {
            Class<?> scaledOwner = Class.forName(LUNAR_HUD_SCALED_OWNER, false, loader);
            Class<?> scaledType = Class.forName(LUNAR_HUD_SCALED, false, loader);
            lunarScaledGetMethod = scaledOwner.getMethod("jilskpldzgnnuu");
            lunarScaledWidthMethod = scaledType.getMethod("dnilcivniimlsq");
            lunarScaledHeightMethod = scaledType.getMethod("akiorblhdyrcty");
        } catch (Throwable ignored) {
            lunarScaledGetMethod = null;
        }
        lunarHudReady = true;
        System.out.println("[ojbs-helper] Lunar HUD ready (renderer="
                + (lunarRenderer != null) + ", rendererCtx=" + (lunarHudCtxCtor != null) + ")");
        return true;
    }

    /** One line with the draw-gate values the HUD handler checks before any element runs. */
    private static void logLunarHudGates(Class<?> handlerType) {
        try {
            Object hidden = handlerType.getMethod("bsufjtpibawixg").invoke(null);
            Method other = handlerType.getDeclaredMethod("upqlpsvergfion");
            other.setAccessible(true);
            Object otherValue = other.invoke(null);
            Method allowed = handlerType.getDeclaredMethod("gzrudelwuqtocl", boolean.class);
            allowed.setAccessible(true);
            Object allowedValue = allowed.invoke(null, hidden);
            System.out.println("[ojbs-helper] Lunar HUD gates: hidden=" + hidden
                    + " other=" + otherValue + " allowed=" + allowedValue);
        } catch (Throwable t) {
            logCrashSignature("lunarHudGates", t);
        }
    }

    /** Lists the window stack's HUD elements and whether each is enabled (bounded by Lunar). */
    private static void logLunarHudElements(ClassLoader loader) {
        try {
            Class<?> windows = Class.forName(LUNAR_HUD_WINDOWS, false, loader);
            Object instance = windows.getMethod("buzrpqnfvndhic").invoke(null);
            if (instance == null) {
                return;
            }
            final int[] count = new int[1];
            java.util.function.BiConsumer<Object, Object> consumer = (option, element) -> {
                count[0]++;
                logLunarHudElement(element);
            };
            windows.getMethod("jqkwglyujpynue", java.util.function.BiConsumer.class)
                    .invoke(instance, consumer);
            System.out.println("[ojbs-helper] HUD window entries: " + count[0]);
        } catch (Throwable t) {
            logCrashSignature("lunarHudElements", t);
        }
    }

    /** One bounded line per distinct reason the Lunar HUD frame was skipped. */
    private static void logLunarHudSkip(String reason) {
        synchronized (lunarHudSkipReasons) {
            if (lunarHudSkipReasons.size() >= 8 || !lunarHudSkipReasons.add(reason)) {
                return;
            }
        }
        System.out.println("[ojbs-helper] Lunar HUD skipped: " + reason);
    }

    /** One bounded line per element class, from the registry walk or a real draw. */
    private static void logLunarHudElement(Object element) {
        try {
            if (element == null) {
                return;
            }
            String name = element.getClass().getName();
            synchronized (lunarHudElementsLogged) {
                if (lunarHudElementsLogged.size() >= 64 || !lunarHudElementsLogged.add(name)) {
                    return;
                }
            }
            System.out.println("[ojbs-helper] HUD element " + name);
        } catch (Throwable ignored) {
        }
    }

    /**
     * Draws every enabled HUD element through Lunar's own per-element render method
     * ({@code fffhzjqphggrtu.weuzcolpbkacmn}), bypassing the mod-manager gate that keeps
     * returning early while a manager fails to construct. One element throwing disables
     * nothing but that element for the frame; the failure is counted by the caller.
     */
    private static void drawLunarHudElements(Object event) {
        try {
            ClassLoader loader = lunarLoader();
            Class<?> windowsType = Class.forName(LUNAR_HUD_WINDOWS, false, loader);
            Object windows = windowsType.getMethod("buzrpqnfvndhic").invoke(null);
            if (windows == null || lunarHudHandlerType == null || lunarHudEventType == null) {
                return;
            }
            Class<?> elementType = Class.forName(LUNAR_HUD_ELEMENT, false, loader);
            Method isEnabled = lunarHudHandlerType.getMethod("rpxdrddcafnprl", elementType);
            Method draw = lunarHudHandlerType.getDeclaredMethod("weuzcolpbkacmn",
                    lunarHudEventType, elementType, boolean.class);
            draw.setAccessible(true);
            java.util.function.BiConsumer<Object, Object> consumer =
                    (option, element) -> drawLunarHudElement(draw, isEnabled, event, element);
            windowsType.getMethod("jqkwglyujpynue", java.util.function.BiConsumer.class)
                    .invoke(windows, consumer);
        } catch (Throwable t) {
            logCrashSignature("drawLunarHudElements", t);
        }
    }

    private static void drawLunarHudElement(Method draw, Method isEnabled, Object event,
            Object element) {
        try {
            if (element == null || !Boolean.TRUE.equals(isEnabled.invoke(null, element))) {
                return;
            }
            draw.invoke(null, event, element, Boolean.FALSE);
            logLunarHudElement(element);
        } catch (Throwable t) {
            logCrashSignature("hudElement", t);
        }
    }

    /**
     * The live 2D renderer from the platform handle. Two accessors exist per release and the
     * 1.8.9 module is not part of the shipped jars, so both names are tried and then any
     * no-arg accessor whose return type is the renderer interface [INFERRED: which accessor
     * is the 2D one is confirmed by the first live run, not by the jars].
     */
    private static Object resolveLunarRenderer(ClassLoader loader) {
        try {
            Class<?> holder = Class.forName(LUNAR_PLATFORM_HOLDER, false, loader);
            Object handle = holder.getMethod("dcimwkxwvahmke").invoke(null);
            if (handle == null) {
                return null;
            }
            Class<?> handleType = Class.forName(LUNAR_HANDLE, false, loader);
            String[] accessors = {"awdmkmviinpjpl", "qhscbplsfphnft"};
            for (int i = 0; i < accessors.length; i++) {
                try {
                    Method method = handleType.getMethod(accessors[i]);
                    if (!lunarRendererType.isAssignableFrom(method.getReturnType())) {
                        continue;
                    }
                    Object value = method.invoke(handle);
                    if (value != null) {
                        return value;
                    }
                } catch (Throwable ignored) {
                }
            }
            Method[] methods = handleType.getMethods();
            for (int i = 0; i < methods.length; i++) {
                Method method = methods[i];
                if (method.getParameterCount() != 0
                        || !lunarRendererType.isAssignableFrom(method.getReturnType())) {
                    continue;
                }
                try {
                    Object value = method.invoke(handle);
                    if (value != null) {
                        return value;
                    }
                } catch (Throwable ignored) {
                }
            }
        } catch (Throwable ignored) {
        }
        return null;
    }

    /** Builds the per-frame event: legacy poviz with live ticks, ctx, mouse in GUI units. */
    private static Object buildLunarHudEvent(Object minecraft, int[] size) throws Exception {
        float partial = lunarPartialTick(minecraft);
        Object poviz = lunarPovizFactory != null
                ? lunarPovizFactory.invoke(null, Float.valueOf(partial))
                : lunarPovizLegacyCtor.newInstance(Float.valueOf(partial));
        if (poviz == null) {
            return null;
        }
        Object ctx = lunarHudCtxCtor != null
                ? lunarHudCtxCtor.newInstance(lunarRenderer)
                : lunarHudLegacyCtxCtor.newInstance(poviz);
        if (ctx == null) {
            return null;
        }
        double[] mouse = lunarMouse(minecraft, size);
        Object mouseObject = lunarHudMouseCtor.newInstance(
                Double.valueOf(mouse[0]), Double.valueOf(mouse[1]));
        return lunarHudEventCtor.newInstance(poviz, ctx, mouseObject);
    }

    private static float lunarPartialTick(Object minecraft) {
        try {
            if (lunarBridge == null) {
                return 0.0f;
            }
            if (lunarPartialTickMethod != null) {
                Object value = lunarPartialTickMethod.invoke(lunarBridge);
                if (value instanceof Number) {
                    return ((Number) value).floatValue();
                }
            }
            if (lunarTimerMethod != null && lunarTimerPartialTickMethod != null) {
                Object timer = lunarTimerMethod.invoke(lunarBridge);
                if (timer != null) {
                    Object value = lunarTimerPartialTickMethod.invoke(timer);
                    if (value instanceof Number) {
                        return ((Number) value).floatValue();
                    }
                }
            }
        } catch (Throwable ignored) {
        }
        return 0.0f;
    }

    /** Mouse position in GUI units (the space the HUD elements and the editor use). */
    private static double[] lunarMouse(Object minecraft, int[] size) {
        int displayWidth = lunarInt(invokeQuietly(lunarDisplayWidthMethod, lunarBridge));
        int displayHeight = lunarInt(invokeQuietly(lunarDisplayHeightMethod, lunarBridge));
        try {
            if (displayWidth > 0 && displayHeight > 0) {
                int mouseX = Mouse.getX();
                int mouseY = Mouse.getY();
                double x = (double) mouseX * size[0] / displayWidth;
                double y = size[1] - (double) mouseY * size[1] / displayHeight - 1.0;
                return new double[]{x, y};
            }
        } catch (Throwable ignored) {
        }
        return new double[]{size[0] / 2.0, size[1] / 2.0};
    }

    private static int lunarInt(Object value) {
        return value instanceof Number ? ((Number) value).intValue() : 0;
    }

    /** GUI-space size for the HUD ortho: Lunar's scaled resolution, else display / gui scale. */
    private static int[] lunarGuiSize(Object minecraft) {
        int displayWidth = lunarInt(lunarDisplayWidthMethod == null ? null
                : invokeQuietly(lunarDisplayWidthMethod, lunarBridge));
        int displayHeight = lunarInt(lunarDisplayHeightMethod == null ? null
                : invokeQuietly(lunarDisplayHeightMethod, lunarBridge));
        try {
            if (lunarScaledGetMethod != null) {
                Object scaled = lunarScaledGetMethod.invoke(null);
                if (scaled != null) {
                    int width = (int) ((Number) lunarScaledWidthMethod.invoke(scaled)).doubleValue();
                    int height = (int) ((Number) lunarScaledHeightMethod.invoke(scaled)).doubleValue();
                    if (width > 0 && height > 0) {
                        return new int[]{width, height};
                    }
                }
            }
        } catch (Throwable ignored) {
        }
        int guiScale = lunarInt(lunarGuiScaleMethod == null ? null
                : invokeQuietly(lunarGuiScaleMethod, lunarBridge));
        if (displayWidth > 0 && displayHeight > 0 && guiScale > 1) {
            return new int[]{displayWidth / guiScale, displayHeight / guiScale};
        }
        return new int[]{displayWidth, displayHeight};
    }

    private static Object invokeQuietly(Method method, Object target) {
        try {
            return method.invoke(target);
        } catch (Throwable t) {
            return null;
        }
    }

    /** Minecraft's overlay ortho (bfk.j()): GUI units, origin top-left, depth layer at -2000. */
    private static void lunarHudPushGuiOrtho(int width, int height) {
        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glOrtho(0.0, width, height, 0.0, 1000.0, 3000.0);
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPushMatrix();
        GL11.glLoadIdentity();
        GL11.glTranslatef(0.0f, 0.0f, -2000.0f);
        GL11.glDisable(GL11.GL_DEPTH_TEST);
        GL11.glDisable(GL11.GL_LIGHTING);
        GL11.glDisable(GL11.GL_ALPHA_TEST);
        GL11.glDisable(GL11.GL_CULL_FACE);
        GL11.glDisable(GL11.GL_SCISSOR_TEST);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
    }

    private static void lunarHudPopGuiOrtho() {
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glPopMatrix();
        GL11.glMatrixMode(GL11.GL_PROJECTION);
        GL11.glPopMatrix();
        GL11.glMatrixMode(GL11.GL_MODELVIEW);
        GL11.glDisable(GL11.GL_TEXTURE_2D);
        GL11.glEnable(GL11.GL_BLEND);
        GL11.glBlendFunc(GL11.GL_SRC_ALPHA, GL11.GL_ONE_MINUS_SRC_ALPHA);
        GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
    }

    /**
     * NPE ladder #6 (research/116 section 5): the keystrokes element's width/height come from
     * the key renderer manager, and offscreen it had no entries and no editor bounds. In-game
     * the mod manager has already loaded mods.json, so the real manager is used first; only a
     * still-empty manager gets its init() retried, and only then are the element bounds forced
     * (they anchor the next frame, since the element recomputes them while drawing).
     */
    private static void lunarKeystrokesGuard() {
        try {
            if (!lunarKeystrokesResolved) {
                if (lunarKeystrokesAttempts >= 3) {
                    return;
                }
                lunarKeystrokesAttempts++;
                resolveLunarKeystrokes();
            }
            if (lunarKeystrokesElement == null || lunarKeystrokesWidth == null
                    || lunarKeystrokesHeight == null) {
                return;
            }
            float width = ((Number) lunarKeystrokesWidth.invoke(lunarKeystrokesElement)).floatValue();
            float height = ((Number) lunarKeystrokesHeight.invoke(lunarKeystrokesElement)).floatValue();
            if (width > 0.0f && height > 0.0f && !Float.isNaN(width) && !Float.isInfinite(width)
                    && !Float.isNaN(height) && !Float.isInfinite(height)) {
                return;
            }
            if (lunarKeystrokesManager != null && lunarKeystrokesInit != null) {
                lunarKeystrokesInit.invoke(lunarKeystrokesManager);
            }
            boolean populated = false;
            if (lunarKeystrokesManager != null && lunarKeystrokesKeys != null) {
                Object keys = lunarKeystrokesKeys.invoke(lunarKeystrokesManager);
                populated = keys instanceof java.util.Collection
                        && !((java.util.Collection<?>) keys).isEmpty();
            }
            if (populated || lunarKeystrokesSetSize == null) {
                return;
            }
            lunarKeystrokesSetSize.invoke(lunarKeystrokesElement,
                    Float.valueOf(LUNAR_KEYSTROKE_BOX * 3.0f),
                    Float.valueOf(LUNAR_KEYSTROKE_BOX * 4.0f));
            if (!lunarKeystrokesForcedLogged) {
                lunarKeystrokesForcedLogged = true;
                System.err.println("[ojbs-helper] Keystrokes HUD bounds forced"
                        + " (key manager still empty in this session)");
            }
        } catch (Throwable ignored) {
        }
    }

    /** Finds the KEYSTROKES mod in Lunar's registry and caches its element and manager. */
    private static void resolveLunarKeystrokes() {
        try {
            ClassLoader loader = lunarLoader();
            Class<?> registry = Class.forName(LUNAR_MOD_REGISTRY, false, loader);
            Class<?> managerType = Class.forName(LUNAR_MOD_MANAGER, false, loader);
            Object registryInstance = registry.getMethod("rinmafwnklutqs", Class.class)
                    .invoke(null, managerType);
            if (!(registryInstance instanceof Iterable)) {
                return;
            }
            Object keystrokes = null;
            int seen = 0;
            for (Object mod : (Iterable<?>) registryInstance) {
                if (mod == null) {
                    continue;
                }
                if (++seen > LUNAR_MOD_LIMIT) {
                    break;
                }
                Method id = findMethodLoose(mod.getClass(), "getId");
                if (id != null && "KEYSTROKES".equals(id.invoke(mod))) {
                    keystrokes = mod;
                    break;
                }
            }
            if (keystrokes == null) {
                return;
            }
            Class<?> keystrokesType = Class.forName(LUNAR_KEYSTROKES, false, loader);
            if (!keystrokesType.isInstance(keystrokes)) {
                return;
            }
            Class<?> optionKeys = Class.forName(LUNAR_OPTION_KEYS, false, loader);
            Object hudKey = optionKeys.getField("lkslfrrzcsmmci").get(null);
            Method lookup = null;
            Method[] methods = keystrokesType.getMethods();
            for (int i = 0; i < methods.length; i++) {
                if ("eabkrsiqksurjn".equals(methods[i].getName())
                        && methods[i].getParameterCount() == 1) {
                    lookup = methods[i];
                    break;
                }
            }
            if (lookup == null) {
                return;
            }
            lunarKeystrokesElement = lookup.invoke(keystrokes, hudKey);
            Field managerField = findFieldLoose(keystrokesType, "ptohyquxmhrttz");
            if (managerField != null) {
                lunarKeystrokesManager = managerField.get(keystrokes);
            }
            if (lunarKeystrokesManager != null) {
                lunarKeystrokesInit = findMethodLoose(lunarKeystrokesManager.getClass(), "init");
                lunarKeystrokesKeys =
                        findMethodLoose(lunarKeystrokesManager.getClass(), "ryqmaexqzsiyfw");
            }
            if (lunarKeystrokesElement != null) {
                Class<?> elementType = lunarKeystrokesElement.getClass();
                lunarKeystrokesWidth = findMethodLoose(elementType, "getWidth");
                lunarKeystrokesHeight = findMethodLoose(elementType, "getHeight");
                lunarKeystrokesSetSize =
                        findMethodLoose(elementType, "tpbylmlnywwnpg", float.class, float.class);
            }
            lunarKeystrokesResolved = lunarKeystrokesElement != null;
        } catch (Throwable ignored) {
        }
    }

    private static Method methodByCount(Class<?> type, String name, int parameterCount) {
        for (Class<?> current = type; current != null; current = current.getSuperclass()) {
            Method[] methods = current.getDeclaredMethods();
            for (int i = 0; i < methods.length; i++) {
                if (methods[i].getName().equals(name)
                        && methods[i].getParameterCount() == parameterCount) {
                    return methods[i];
                }
            }
        }
        return null;
    }

    /** First declared constructor whose parameters accept {@code values} in order. */
    private static Constructor<?> compatibleCtor(Class<?> type, Class<?>... values) {
        if (type == null) {
            return null;
        }
        Constructor<?>[] ctors = type.getDeclaredConstructors();
        for (int i = 0; i < ctors.length; i++) {
            Class<?>[] params = ctors[i].getParameterTypes();
            if (params.length != values.length) {
                continue;
            }
            boolean fits = true;
            for (int p = 0; p < params.length; p++) {
                if (values[p] == null || !params[p].isAssignableFrom(values[p])) {
                    fits = false;
                    break;
                }
            }
            if (fits) {
                ctors[i].setAccessible(true);
                return ctors[i];
            }
        }
        return null;
    }

    private static Field findFieldLoose(Class<?> type, String name) {
        for (Class<?> current = type; current != null; current = current.getSuperclass()) {
            try {
                Field field = current.getDeclaredField(name);
                field.setAccessible(true);
                return field;
            } catch (Throwable ignored) {
            }
        }
        return null;
    }

    // ---- Agent JNI bridge (low-latency) --------------------------------------------------
    // Bound by RegisterNatives from crates/ojbs-agent/src/native.rs; the descriptors here
    // and there must match exactly. OjbsHelper resolves these reflectively and treats a
    // missing method as "feature unavailable", so an old agent without the bridge still
    // boots. Every method answers a neutral value instead of throwing.

    /** winmm timeBeginPeriod: raise the scheduler timer resolution; 0 on success. */
    public static native int timeBeginPeriod(int period);

    /** winmm timeEndPeriod: release the period taken by timeBeginPeriod; 0 on success. */
    public static native int timeEndPeriod(int period);

    /** timeBeginPeriod(1)/timeEndPeriod(1) toggle; true while the 1 ms timer is held. */
    public static native boolean timerResolution(boolean on);

    /**
     * Raw mouse input for the game window {@code hwnd}: RIDEV_INPUTSINK registration plus a
     * WM_INPUT subclass of the window procedure. {@code enable=false} removes the
     * registration and restores the original procedure. True when the requested state is held.
     */
    public static native boolean registerRawInput(long hwnd, boolean enable);

    /** Raw mouse X delta since the last read, or Integer.MIN_VALUE when raw input is off. */
    public static native int rawDX();

    /** Raw mouse Y delta since the last read, or Integer.MIN_VALUE when raw input is off. */
    public static native int rawDY();

    public static boolean ready() {
        return ready;
    }

    /** Keeps the dedicated loader strongly reachable (classes stay loaded). */
    static ClassLoader loader() {
        return helperLoader;
    }
}
