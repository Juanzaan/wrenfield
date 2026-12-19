package org.lwjgl.input;

/** Inert mouse: no buttons, no motion, no wheel. */
public final class Mouse {
    private Mouse() {
    }

    public static boolean isButtonDown(int button) {
        return false;
    }

    public static int getX() {
        return 0;
    }

    public static int getY() {
        return 0;
    }

    public static int getDX() {
        return 0;
    }

    public static int getDY() {
        return 0;
    }

    public static int getEventDX() {
        return 0;
    }

    public static int getEventDY() {
        return 0;
    }
}
