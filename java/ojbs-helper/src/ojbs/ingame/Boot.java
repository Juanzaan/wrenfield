package ojbs.ingame;

import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.net.URL;
import java.net.URLClassLoader;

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
    private static boolean lunarMenuFailureLogged;
    private static int lunarMenuFailures;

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
    private static final String LUNAR_VIEW =
            "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.viyeftxhtqjajc";
    private static final int MAX_LUNAR_MENU_FAILURES = 3;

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
        try {
            Method method = onFrameMethod;
            if (method != null) {
                method.invoke(null, minecraft);
            }
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.onFrame failed: " + t);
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
     * Opens Lunar's mod menu in the running game and returns true when it was displayed.
     *
     * <p>Resolution is parent-first: the game's own loader already holds the Lunar classes, so
     * the dedicated {@link URLClassLoader} only ever defines them when they were not loaded
     * (jars listed on {@code java.class.path}). The screen is constructed with the current
     * screen bridge and {@code MOD_MENU_KEYBIND}, then shown through
     * {@code bridge$displayScreen} (the Lunar screen is not a vanilla {@code axu}, so
     * {@code mc.a((axu) screen)} would throw a ClassCastException; research/52 section 1.2).
     * {@code init()} runs after the display because the root widget is created by initGui.
     *
     * <p>Any Throwable is logged once, counted, and answered with false so the caller falls
     * back to the ojbs screen.
     */
    public static boolean openLunarMenu(Object minecraft) {
        if (!ready || minecraft == null || lunarMenuFailures >= MAX_LUNAR_MENU_FAILURES) {
            return false;
        }
        try {
            ClassLoader loader = lunarLoader();
            Class<?> screenClass = Class.forName(LUNAR_SCREEN, true, loader);
            Class<?> mcBridgeClass = Class.forName(LUNAR_MC_BRIDGE, false, loader);
            if (!mcBridgeClass.isInstance(minecraft)) {
                return false;
            }
            Class<?> screenBridgeClass = Class.forName(LUNAR_SCREEN_BRIDGE, false, loader);
            Object bridge = mcBridgeClass.getMethod("bridge$getCurrentScreen").invoke(minecraft);
            if (bridge == null || !screenBridgeClass.isInstance(bridge)) {
                // In-world the current screen is null; the rewind bridge is the screen the menu
                // returns to, and is a valid unvfyvqjemomyl when the platform exposes it.
                try {
                    Object rewind = mcBridgeClass.getMethod("bridge$getCurrentScreenOrRewind").invoke(minecraft);
                    if (rewind != null && screenBridgeClass.isInstance(rewind)) {
                        bridge = rewind;
                    }
                } catch (Throwable missingRewind) {
                    // older platform bridge: stay with the null answer
                }
            }
            if (bridge == null || !screenBridgeClass.isInstance(bridge)) {
                return false;
            }
            Class<?> reasonClass = Class.forName(LUNAR_OPEN_REASON, false, loader);
            Object reason = reasonClass.getField("MOD_MENU_KEYBIND").get(null);
            Constructor<?> constructor =
                    screenClass.getConstructor(screenBridgeClass, reasonClass);
            Object screen = constructor.newInstance(bridge, reason);

            // The 1.8.9 Minecraft bridge casts displayScreen's argument to a GuiScreen, which the
            // Lunar screen is not; the platform handle wraps it into the GuiScreen adapter first
            // (research/96 section 4). Fall back to the raw screen when the handle is absent.
            Object shown = wrapLunarScreen(loader, screen);
            Method display = mcBridgeClass.getMethod("bridge$displayScreen", screenBridgeClass);
            display.invoke(minecraft, shown);
            try {
                screenClass.getMethod("init").invoke(screen);
            } catch (Throwable initFailure) {
                logLunarMenuFailure("init", initFailure);
            }
            lunarMenuFailures = 0;
            return true;
        } catch (Throwable t) {
            logLunarMenuFailure("open", t);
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
            Class<?> holder = Class.forName(LUNAR_PLATFORM_HOLDER, false, loader);
            Object handle = holder.getMethod("dcimwkxwvahmke").invoke(null);
            if (handle == null) {
                return screen;
            }
            Class<?> viewType = Class.forName(LUNAR_VIEW, false, loader);
            if (!viewType.isInstance(screen)) {
                return screen;
            }
            Class<?> handleType = Class.forName(LUNAR_HANDLE, false, loader);
            Object wrapped = handleType.getMethod("afasfiixlowaxu", viewType).invoke(handle, screen);
            return wrapped != null ? wrapped : screen;
        } catch (Throwable t) {
            return screen;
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
        lunarLoader = new URLClassLoader(urls, parent);
        return lunarLoader;
    }

    /** File URLs for the Lunar jars on {@code java.class.path} (empty when none are listed). */
    private static URL[] lunarJarUrls() throws Exception {
        String classpath = System.getProperty("java.class.path", "");
        String[] entries = classpath.split(java.util.regex.Pattern.quote(File.pathSeparator));
        URL[] urls = new URL[entries.length];
        int count = 0;
        for (int i = 0; i < entries.length; i++) {
            String entry = entries[i];
            if (entry.length() == 0 || !isLunarJar(entry)) {
                continue;
            }
            File file = new File(entry);
            if (file.isFile()) {
                urls[count++] = file.toURI().toURL();
            }
        }
        URL[] trimmed = new URL[count];
        System.arraycopy(urls, 0, trimmed, 0, count);
        return trimmed;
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
        if (!lunarMenuFailureLogged) {
            lunarMenuFailureLogged = true;
            System.err.println("[ojbs-helper] Boot.openLunarMenu " + call
                    + " failed, falling back to the ojbs screen: " + t);
        }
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
