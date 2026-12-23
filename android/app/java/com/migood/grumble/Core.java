package com.migood.grumble;

/** His brain. All of it is Rust, see android/src/java.rs. */
final class Core {
    static { System.loadLibrary("grumble"); }

    static final int GRAB = 0, MOVE = 1, LET_GO = 2, TAP = 3;

    /** Wakes him up. Does nothing if he is awake already. */
    static native void open(String dir);
    static native void screen(int left, int top, int right, int bottom, float scale, boolean keyboard);
    static native float[] tick(float seconds, int hour, int minute, int month, int day, int battery, int charging);
    static native String words(int who);
    static native byte[] picture(int pack, int move, int frame);
    static native void touch(int who, int what, float x, float y);
    static native void feed(String food);
    static native void set(String name, String value);
    static native String get(String name);
    static native void save();
    static native boolean fetch(int wide, int tall);
    static native float[] gift();
    static native void moveGift(float x, float y, boolean held);
    static native void closeGift();
    static native String drawing();

    private Core() {}
}
