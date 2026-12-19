import java.lang.reflect.Field;

/**
 * Real 1.8.9 FontRenderer subclass with the draw entry points overridden, so the
 * helper's calls are recorded per HUD element instead of running the texture pipeline.
 * Allocated with Unsafe by the harness: no constructor means no resource loading.
 */
public class RecordingFont extends avn {
    public static int textDraws;
    public static int lastColor;
    public static String lastText;
    /** Draws attributed to each HUD element via OjbsHelper.hudCurrentElement. */
    public static final int[] elementDraws = new int[128];

    private static Field currentElement;

    /** Never executed: the harness allocates with Unsafe, skipping construction. */
    public RecordingFont() {
        super(null, null, null, false);
    }

    public static void reset() {
        textDraws = 0;
        lastColor = 0;
        lastText = null;
        java.util.Arrays.fill(elementDraws, 0);
    }

    @Override
    public int a(String text) {
        return text == null ? 0 : text.length() * 6;
    }

    @Override
    public int a(String text, float x, float y, int color, boolean shadow) {
        textDraws++;
        lastColor = color;
        lastText = text;
        int element = currentElement();
        if (element >= 0 && element < elementDraws.length) {
            elementDraws[element]++;
        }
        return a(text);
    }

    @Override
    public int a(String text, int x, int y, int color) {
        return a(text, (float) x, (float) y, color, true);
    }

    private static int currentElement() {
        try {
            if (currentElement == null) {
                Field field = Class.forName("OjbsHelper")
                        .getDeclaredField("hudCurrentElement");
                field.setAccessible(true);
                currentElement = field;
            }
            return currentElement.getInt(null);
        } catch (Throwable t) {
            return -1;
        }
    }
}
