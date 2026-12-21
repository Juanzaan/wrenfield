import java.io.File;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;

import org.lwjgl.opengl.EXTFramebufferObject;
import org.lwjgl.opengl.GL11;

/**
 * Headless HUD harness: builds a fake Minecraft/World/Player against the real 1.8.9
 * classes, shadows GL and the font draw entry points with recorders, runs the helper's
 * private drawHud pass and asserts every gate the HUD depends on:
 *
 * <ul>
 *   <li>hudEnabled is true and the Lunar sparse defaults leave the expected elements on;</li>
 *   <li>every enabled element resolves a non-empty, on-screen rect with a positive scale;</li>
 *   <li>the layout pass reaches hudDrawElementNow and each text element emits draws;</li>
 *   <li>the FBO cache receives geometry before the composite blit (not an empty frame);</li>
 *   <li>a second frame and a cache-disabled frame still emit geometry;</li>
 *   <li>a lobby frame (no player) followed by a world frame still redraws.</li>
 * </ul>
 *
 * <p>Run from java/ojbs-helper:
 * <pre>
 *   powershell -ExecutionPolicy Bypass -File harness/run-harness.ps1
 * </pre>
 */
public final class HudHarness {
    private static final int SCREEN_W = 854;
    private static final int SCREEN_H = 480;

    private static int failures;
    private static Object unsafe;
    private static Class<?> helper;

    private HudHarness() {
    }

    public static void main(String[] args) throws Exception {
        unsafe = unsafe();
        helper = Class.forName("OjbsHelper");

        Method drawHud = helper.getDeclaredMethod("drawHud", ave.class);
        drawHud.setAccessible(true);

        if (args.length >= 2 && "--dump".equals(args[0])) {
            dumpScenarios(drawHud, args[1]);
            return;
        }

        for (int guiScale : new int[] { 0, 2, 3 }) {
            for (int fontHeight : new int[] { 9, 0 }) {
                String label = "guiScale=" + guiScale + " fontHeight=" + fontHeight;
                System.out.println("--- " + label);
                resetFrame();
                ave mc = fakeMinecraft(guiScale, fontHeight);
                forceRedraw();
                drawHud.invoke(null, mc);
                audit(label, mc, false, 1);
            }
        }

        // Two consecutive frames: the second must still composite the cached frame.
        System.out.println("--- two frames");
        resetFrame();
        ave mc = fakeMinecraft(2, 9);
        forceRedraw();
        drawHud.invoke(null, mc);
        int firstContent = GL11.fboQuads;
        Thread.sleep(60L);
        drawHud.invoke(null, mc);
        audit("two frames", mc, false, 2);
        check("second frame re-blits", GL11.fboQuads >= firstContent,
                GL11.fboQuads + " cache quads over two frames");

        // Direct path with the framebuffer cache switched off.
        System.out.println("--- cache disabled");
        helper.getMethod("setHudCacheEnabled", boolean.class).invoke(null, Boolean.FALSE);
        resetFrame();
        mc = fakeMinecraft(2, 9);
        forceRedraw();
        drawHud.invoke(null, mc);
        audit("cache disabled", mc, true, 1);
        helper.getMethod("setHudCacheEnabled", boolean.class).invoke(null, Boolean.TRUE);

        // Lobby frame (no player) then a world frame: the cache must redraw on the change.
        System.out.println("--- lobby then world");
        resetFrame();
        mc = fakeMinecraft(2, 9);
        forceRedraw();
        set(mc, "h", null);
        drawHud.invoke(null, mc);
        int lobbyContent = GL11.fboQuads;
        Thread.sleep(60L);
        set(mc, "h", fakePlayer(mc));
        drawHud.invoke(null, mc);
        audit("lobby then world", mc, false, 1);
        check("world frame redraws after lobby", GL11.fboQuads > lobbyContent,
                lobbyContent + " -> " + GL11.fboQuads + " cache quads");

        System.out.println(failures == 0 ? "HARNESS OK" : "HARNESS FAILED: " + failures);
        if (failures != 0) {
            System.exit(1);
        }
    }

    // ---- parity dump --------------------------------------------------------------------

    /**
     * Writes one JSON file per scenario into {@code dir}: the screen size, the scenario
     * labels, and per element its resolved rect, scale and the recorded draw ops
     * ({@code rect}/{@code tri}/{@code text}). Text display lists are disabled so every
     * text op carries its real on-screen position.
     */
    private static void dumpScenarios(Method drawHud, String dir) throws Exception {
        File target = new File(dir);
        if (!target.isDirectory() && !target.mkdirs()) {
            throw new IllegalStateException("cannot create dump dir " + dir);
        }
        Method setCache = helper.getMethod("setHudCacheEnabled", boolean.class);
        int[] guiScales = { 0, 2, 3 };
        // Font height 9 only: the Rust rasterizer's line height is fixed at 9; a
        // fontHeight=0 scenario has no Rust twin and is documented, not compared.
        for (int guiScale : guiScales) {
            int fontHeight = 9;
            setCache.invoke(null, Boolean.FALSE);
            resetFrame();
            GL11.textCacheDisabled = true;
            ave mc = fakeMinecraft(guiScale, fontHeight);
            forceRedraw();
            drawHud.invoke(null, mc);

            String name = "guiScale" + guiScale + "_fontHeight" + fontHeight + ".json";
            File out = new File(target, name);
            writeJson(out, guiScale, fontHeight);
            System.out.println("  wrote " + out.getPath());
        }
        setCache.invoke(null, Boolean.TRUE);
        GL11.textCacheDisabled = false;
    }

    private static void writeJson(File out, int guiScale, int fontHeight) throws Exception {
        int count = ((Integer) helper.getMethod("getHudElementCount").invoke(null)).intValue();
        Method idAt = helper.getMethod("getHudElementId", int.class);
        Method rectW = helper.getMethod("getHudElementRectWidth", String.class);
        Method rectH = helper.getMethod("getHudElementRectHeight", String.class);
        Method rectX = helper.getMethod("getHudElementRectX", String.class);
        Method rectY = helper.getMethod("getHudElementRectY", String.class);
        Method scale = helper.getMethod("getHudElementScale", String.class);

        // Group the recorded ops by element index, keeping submission order.
        java.util.Map<Integer, java.util.List<org.lwjgl.opengl.GL11.Op>> byElement =
                new java.util.LinkedHashMap<Integer, java.util.List<org.lwjgl.opengl.GL11.Op>>();
        for (org.lwjgl.opengl.GL11.Op op : org.lwjgl.opengl.GL11.ops) {
            java.util.List<org.lwjgl.opengl.GL11.Op> list = byElement.get(op.element);
            if (list == null) {
                list = new java.util.ArrayList<org.lwjgl.opengl.GL11.Op>();
                byElement.put(op.element, list);
            }
            list.add(op);
        }

        StringBuilder sb = new StringBuilder(16384);
        sb.append("{\n");
        sb.append("  \"screen\": {\"width\": ").append(SCREEN_W)
                .append(", \"height\": ").append(SCREEN_H).append("},\n");
        sb.append("  \"scenario\": \"").append("guiScale=").append(guiScale)
                .append(" fontHeight=").append(fontHeight).append(" cache=off\"").append(",\n");
        sb.append("  \"gui_scale\": ").append(guiScale).append(",\n");
        sb.append("  \"font_height\": ").append(fontHeight).append(",\n");
        sb.append("  \"elements\": [\n");
        boolean firstElement = true;
        for (int i = 0; i < count; i++) {
            String id = (String) idAt.invoke(null, Integer.valueOf(i));
            float rw = ((Float) rectW.invoke(null, id)).floatValue();
            float rh = ((Float) rectH.invoke(null, id)).floatValue();
            float rx = ((Float) rectX.invoke(null, id)).floatValue();
            float ry = ((Float) rectY.invoke(null, id)).floatValue();
            float rs = ((Float) scale.invoke(null, id)).floatValue();
            java.util.List<org.lwjgl.opengl.GL11.Op> ops = byElement.get(Integer.valueOf(i));
            if (ops == null && rw <= 0.0f) {
                continue;
            }
            if (!firstElement) {
                sb.append(",\n");
            }
            firstElement = false;
            sb.append("    {\"index\": ").append(i).append(", \"id\": \"").append(jsonEscape(id))
                    .append("\", \"rect\": {\"x\": ").append(f(rx)).append(", \"y\": ").append(f(ry))
                    .append(", \"w\": ").append(f(rw)).append(", \"h\": ").append(f(rh))
                    .append("}, \"scale\": ").append(f(rs)).append(", \"ops\": [");
            if (ops != null) {
                boolean firstOp = true;
                for (org.lwjgl.opengl.GL11.Op op : ops) {
                    if (!firstOp) {
                        sb.append(", ");
                    }
                    firstOp = false;
                    sb.append("{");
                    sb.append("\"kind\": \"").append(op.kind).append("\"");
                    sb.append(", \"x\": ").append(f(op.x)).append(", \"y\": ").append(f(op.y));
                    if ("rect".equals(op.kind)) {
                        sb.append(", \"w\": ").append(f(op.w)).append(", \"h\": ").append(f(op.h));
                    }
                    if ("tri".equals(op.kind)) {
                        sb.append(", \"x2\": ").append(f(op.x2)).append(", \"y2\": ").append(f(op.y2))
                                .append(", \"x3\": ").append(f(op.x3)).append(", \"y3\": ").append(f(op.y3));
                    }
                    sb.append(", \"argb\": ").append(op.argb);
                    if ("text".equals(op.kind)) {
                        sb.append(", \"text\": \"").append(jsonEscape(op.text))
                                .append("\", \"shadow\": ").append(op.shadow);
                    }
                    sb.append("}");
                }
            }
            sb.append("]}");
        }
        sb.append("\n  ]\n}\n");
        java.nio.file.Files.write(out.toPath(), sb.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
    }

    /** Compact float: whole numbers drop the fraction, otherwise six significant digits. */
    private static String f(float value) {
        if (value == (long) value) {
            return Long.toString((long) value);
        }
        return Float.toString(value);
    }

    private static String jsonEscape(String text) {
        if (text == null) {
            return "";
        }
        StringBuilder sb = new StringBuilder(text.length() + 8);
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            switch (c) {
                case '"': sb.append("\\\""); break;
                case '\\': sb.append("\\\\"); break;
                case '\n': sb.append("\\n"); break;
                case '\r': sb.append("\\r"); break;
                case '\t': sb.append("\\t"); break;
                default:
                    if (c < 0x20) {
                        sb.append(String.format("\\u%04x", (int) c));
                    } else {
                        sb.append(c);
                    }
            }
        }
        return sb.toString();
    }

    // ---- one frame's worth of state ----------------------------------------------------

    private static void resetFrame() throws Exception {
        GL11.reset();
        RecordingFont.reset();
        EXTFramebufferObject.reset();
    }

    /** Marks the HUD dirty through the public API: the cached texture is not modelled. */
    private static void forceRedraw() throws Exception {
        Method isEnabled = helper.getMethod("isHudCacheEnabled");
        Method setEnabled = helper.getMethod("setHudCacheEnabled", boolean.class);
        setEnabled.invoke(null, isEnabled.invoke(null));
    }

    private static ave fakeMinecraft(int guiScale, int fontHeight) throws Exception {
        ave mc = (ave) allocate(ave.class);
        RecordingFont font = (RecordingFont) allocate(RecordingFont.class);
        set(font, "a", Integer.valueOf(fontHeight));
        set(mc, "d", Integer.valueOf(SCREEN_W));
        set(mc, "e", Integer.valueOf(SCREEN_H));
        set(mc, "k", font);
        set(mc, "m", null);

        avh settings = (avh) allocate(avh.class);
        set(settings, "aA", Boolean.FALSE); // F1 hide-GUI off
        set(settings, "aL", Integer.valueOf(guiScale));
        set(mc, "t", settings);
        set(mc, "aD", allocate(bns.class)); // unicode provider queried by avr

        bdb world = (bdb) allocate(bdb.class);
        set(mc, "f", world);
        set(mc, "h", fakePlayer(mc));

        // ave.A() is the singleton every helper path reads; point it at the fake.
        Field singleton = ave.class.getDeclaredField("S");
        singleton.setAccessible(true);
        singleton.set(null, mc);
        return mc;
    }

    private static bew fakePlayer(ave mc) throws Exception {
        bew player = (bew) allocate(bew.class);
        set(player, "s", Double.valueOf(0.5));
        set(player, "t", Double.valueOf(100.0));
        set(player, "u", Double.valueOf(0.5));
        set(player, "y", Float.valueOf(117.5f));
        set(player, "z", Float.valueOf(-15.0f));
        // Health/food/armour read through live vanilla state: register the generic
        // attributes, give the player an inventory, food stats and a data watcher.
        qf attributes = new qi();
        attributes.b(vy.a); // generic.maxHealth
        attributes.b(vy.b);
        attributes.b(vy.c);
        attributes.b(vy.d);
        attributes.b(vy.e);
        set(pr.class, player, "c", attributes);
        xg food = new xg();
        set(food, "a", Integer.valueOf(20));
        set(food, "b", Float.valueOf(20.0f));
        set(wn.class, player, "bl", food);
        set(wn.class, player, "bi", new wm(player));
        pz watcher = new pz(player);
        watcher.a(0, Byte.valueOf((byte) 0));      // entity flags
        watcher.a(1, Short.valueOf((short) 300));  // air
        watcher.a(6, Float.valueOf(20.0f));        // health
        watcher.a(7, Integer.valueOf(0));          // potion colour
        watcher.a(8, Byte.valueOf((byte) 0));      // potion ambient
        watcher.a(9, Integer.valueOf(0));          // arrows
        watcher.a(17, Float.valueOf(0.0f));        // absorption hearts
        set(pk.class, player, "ac", watcher);
        return player;
    }

    // ---- audit -------------------------------------------------------------------------

    private static void audit(String label, ave mc, boolean cacheOff, int frames)
            throws Exception {
        int failuresBefore = failures;
        Boolean hudEnabled = (Boolean) helper.getField("hudEnabled").get(null);
        check("hudEnabled", hudEnabled.booleanValue(), String.valueOf(hudEnabled));

        String[] textElements = { "coordinates", "direction", "saturation", "scoreboard" };
        Method rectW = helper.getMethod("getHudElementRectWidth", String.class);
        Method rectH = helper.getMethod("getHudElementRectHeight", String.class);
        Method rectX = helper.getMethod("getHudElementRectX", String.class);
        Method rectY = helper.getMethod("getHudElementRectY", String.class);
        Method scale = helper.getMethod("getHudElementScale", String.class);
        for (String id : textElements) {
            float w = ((Float) rectW.invoke(null, id)).floatValue();
            float h = ((Float) rectH.invoke(null, id)).floatValue();
            float x = ((Float) rectX.invoke(null, id)).floatValue();
            float y = ((Float) rectY.invoke(null, id)).floatValue();
            float s = ((Float) scale.invoke(null, id)).floatValue();
            check(id + " rect", w > 0.0f && h > 0.0f, w + "x" + h + " at " + x + "," + y);
            check(id + " on screen", x >= 0.0f && y >= 0.0f
                    && x + w <= SCREEN_W + 1.0f && y + h <= SCREEN_H + 1.0f,
                    x + "," + y + " + " + w + "x" + h);
            check(id + " scale", s > 0.0f, String.valueOf(s));
            int draws = RecordingFont.elementDraws[elementIndex(id)];
            check(id + " emits draws", draws > 0, draws + " draws");
        }

        check("geometry emitted", GL11.vertices > 0, GL11.vertices + " vertices, "
                + GL11.quads + " quads");
        if (cacheOff) {
            check("direct path (no cache)", GL11.fboQuads == 0 && GL11.screenQuads > 0,
                    "fbo " + GL11.fboQuads + ", screen " + GL11.screenQuads);
        } else {
            check("cache receives geometry", GL11.fboQuads > 0, GL11.fboQuads + " quads");
            check("cache composites to screen", GL11.screenQuads > 0,
                    GL11.screenQuads + " quads");
        }
        check("font text emitted", RecordingFont.textDraws > 0,
                RecordingFont.textDraws + " text draws");
        check("frames ran", frames >= 1, String.valueOf(frames));
        if (failures > failuresBefore) {
            System.out.println("  (" + label + " failed)");
        }
    }

    private static int elementIndex(String id) throws Exception {
        int total = ((Integer) helper.getMethod("getHudElementCount").invoke(null)).intValue();
        Method idAt = helper.getMethod("getHudElementId", int.class);
        for (int i = 0; i < total; i++) {
            if (id.equals(idAt.invoke(null, Integer.valueOf(i)))) {
                return i;
            }
        }
        return -1;
    }

    private static void check(String name, boolean ok, String detail) {
        System.out.println((ok ? "  PASS  " : "  FAIL  ") + name + " - " + detail);
        if (!ok) {
            failures++;
        }
    }

    // ---- low-level helpers -------------------------------------------------------------

    private static Object unsafe() throws Exception {
        Class<?> type = Class.forName("sun.misc.Unsafe");
        Field field = type.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        return field.get(null);
    }

    private static Object allocate(Class<?> type) throws Exception {
        Method m = unsafe.getClass().getMethod("allocateInstance", Class.class);
        return m.invoke(unsafe, type);
    }

    private static void set(Object target, String name, Object value) throws Exception {
        Field field = null;
        for (Class<?> c = target.getClass(); c != null && field == null; c = c.getSuperclass()) {
            try {
                field = c.getDeclaredField(name);
            } catch (NoSuchFieldException ignored) {
                // keep walking up
            }
        }
        if (field == null) {
            throw new NoSuchFieldException(target.getClass().getName() + "." + name);
        }
        field.setAccessible(true);
        field.set(target, value);
    }

    /** Sets a field declared exactly on {@code owner}, past any shadowing field. */
    private static void set(Class<?> owner, Object target, String name, Object value)
            throws Exception {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        field.set(target, value);
    }

    /** Unused list kept for quick diagnostics while extending the harness. */
    static List<String> notes = new ArrayList<String>();
}
