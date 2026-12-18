package ojbs.ingame;

import java.lang.reflect.Method;

/**
 * Agent boot shim: defines the default-package helper classes in one dedicated child
 * ClassLoader (avoids the signed 1.8.9 jar signer mismatch) and exposes their static entry
 * points to JNI without a compile-time reference to the default package.
 */
public final class Boot {
    public static final class ByteLoader extends ClassLoader {
        public ByteLoader(ClassLoader parent) {
            super(parent);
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
    private static Method onEntityRenderMethod;
    private static ClassLoader helperLoader;
    private static boolean ready;
    private static boolean worldCallFailureLogged;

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

    public static void openMenu(Object minecraft) {
        if (!ready) {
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

    public static boolean ready() {
        return ready;
    }

    /** Keeps the dedicated loader strongly reachable (classes stay loaded). */
    static ClassLoader loader() {
        return helperLoader;
    }
}
