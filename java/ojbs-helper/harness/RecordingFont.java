import java.lang.reflect.Field;

import org.lwjgl.opengl.GL11;

/**
 * Real 1.8.9 FontRenderer subclass with the draw entry points overridden, so the
 * helper's calls are recorded per HUD element instead of running the texture pipeline.
 * Allocated with Unsafe by the harness: no constructor means no resource loading.
 *
 * <p>{@link #a(String)} reproduces the real 1.8.9 {@code getStringWidth} advance table
 * (the same {@code ascii.png} metrics the Rust font module uses), so the layout the
 * helper measures matches the software rasterizer byte for byte. Every text draw is also
 * recorded through {@link GL11#recordText} at its real on-screen position.
 */
public class RecordingFont extends avn {
    public static int textDraws;
    public static int lastColor;
    public static String lastText;
    /** Draws attributed to each HUD element via OjbsHelper.hudCurrentElement. */
    public static final int[] elementDraws = new int[128];

    private static Field currentElement;

    /** 1.8.9 ascii.png advances for chars 32..126, indexed by c - 32. */
    private static final int[] ASCII_WIDTHS = {
        // 32..=47  " !\"#$%&'()*+,-./"
        4, 2, 5, 6, 6, 6, 6, 3, 5, 5, 5, 6, 2, 6, 2, 6,
        // 48..=63  "0123456789:;<=>?"
        6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 2, 2, 5, 6, 5, 6,
        // 64..=79  "@ABCDEFGHIJKLMNO"
        7, 6, 6, 6, 6, 6, 6, 6, 6, 4, 6, 6, 6, 6, 6, 6,
        // 80..=95  "PQRSTUVWXYZ[\\]^"
        6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 4, 6, 4, 6,
        // 96..=111 "`abcdefghijklmno"
        3, 6, 6, 6, 6, 6, 5, 6, 6, 2, 6, 5, 3, 6, 6, 6,
        // 112..=126 "pqrstuvwxyz{|}~"
        6, 6, 6, 6, 4, 6, 6, 6, 6, 6, 6, 5, 2, 5, 7,
    };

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

    /** Advance of one character: {@code §}=-1, space 4, ASCII table, else 9 (unicode cell). */
    private static int charWidth(char c) {
        if (c == 167) {
            return -1;
        }
        if (c == ' ') {
            return 4;
        }
        if (c >= 32 && c <= 126) {
            return ASCII_WIDTHS[c - 32];
        }
        return 9;
    }

    /** True for a known 1.8.9 formatting code (colour or style), else the code renders. */
    private static boolean isFormatCode(char c) {
        switch (Character.toLowerCase(c)) {
            case '0': case '1': case '2': case '3': case '4': case '5': case '6': case '7':
            case '8': case '9': case 'a': case 'b': case 'c': case 'd': case 'e': case 'f':
            case 'k': case 'l': case 'm': case 'n': case 'o': case 'r':
                return true;
            default:
                return false;
        }
    }

    @Override
    public int a(String text) {
        if (text == null) {
            return 0;
        }
        boolean bold = false;
        int width = 0;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            int w = charWidth(c);
            if (w < 0 && i < text.length() - 1) {
                // A § code consumes the next character as its format code.
                i++;
                char code = text.charAt(i);
                if (!isFormatCode(code)) {
                    width += charWidth(code) + (bold ? 1 : 0);
                } else if (code == 'l' || code == 'L') {
                    bold = true;
                } else if (code == 'r' || code == 'R') {
                    bold = false;
                }
                continue;
            }
            if (w > 0) {
                width += w + (bold ? 1 : 0);
            }
        }
        return width;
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
        GL11.recordText(x, y, color, text, shadow, element);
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
