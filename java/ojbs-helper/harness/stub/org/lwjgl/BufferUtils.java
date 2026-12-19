package org.lwjgl;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/** Direct-buffer factory matching LWJGL's BufferUtils for the harness JVM. */
public final class BufferUtils {
    private BufferUtils() {
    }

    public static FloatBuffer createFloatBuffer(int size) {
        return ByteBuffer.allocateDirect(size << 2).order(ByteOrder.nativeOrder())
                .asFloatBuffer();
    }

    public static IntBuffer createIntBuffer(int size) {
        return ByteBuffer.allocateDirect(size << 2).order(ByteOrder.nativeOrder())
                .asIntBuffer();
    }
}
