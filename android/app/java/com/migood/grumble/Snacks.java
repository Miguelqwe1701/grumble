package com.migood.grumble;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import java.io.IOException;
import java.io.InputStream;

/** The pictures of snacks and hats, the same files the desktop uses. */
final class Snacks {
    static String[] ids() { return ids("foods"); }

    /** The first word of every line in one of his lists. */
    static String[] ids(String list) {
        String[] all = Core.get(list).split("\n");
        for (int i = 0; i < all.length; i++) all[i] = all[i].split("\t")[0];
        return all;
    }

    static String name(int food, int bites) { return ids()[food] + "_" + bites; }

    static Bitmap load(Context c, String name) { return asset(c, "snacks/" + name); }

    static Bitmap asset(Context c, String name) {
        try (InputStream in = c.getAssets().open(name + ".png")) {
            return BitmapFactory.decodeStream(in);
        } catch (IOException e) {
            return null;
        }
    }

    private Snacks() {}
}
