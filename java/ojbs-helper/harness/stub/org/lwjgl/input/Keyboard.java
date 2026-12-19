package org.lwjgl.input;

/** Inert keyboard: the harness never presses a key. */
public final class Keyboard {
    public static final int KEY_NONE = 0;
    public static final int KEY_RSHIFT = 54;
    public static final int KEYBOARD_SIZE = 256;

    private Keyboard() {
    }

    public static boolean isKeyDown(int key) {
        return false;
    }

    public static String getKeyName(int key) {
        return key == KEY_NONE ? "NONE" : "KEY" + key;
    }
}
