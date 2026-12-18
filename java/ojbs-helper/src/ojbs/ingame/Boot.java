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
    private static ClassLoader helperLoader;
    private static boolean ready;

    private Boot() {}

    /** Define OjbsScreen + OjbsHelper in one child loader and cache the static entry points. */
    public static synchronized boolean init(byte[] helperBytes, byte[] screenBytes) {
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
            helperLoader = loader;
            ready = true;
            System.err.println("[ojbs-helper] Boot ready (helper=" + helper.getName()
                    + ", screen=" + screen.getName() + ")");
            return true;
        } catch (Throwable t) {
            System.err.println("[ojbs-helper] Boot.init failed: " + t);
            return false;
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
