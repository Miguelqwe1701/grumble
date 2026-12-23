package com.migood.grumble;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import java.io.IOException;
import java.io.InputStream;

/** The pictures of snacks, the same files the desktop uses. */
final class Snacks {
    static String[] ids() {
        String[] all = Core.get("foods").split("\n");
        for (int i = 0; i < all.length; i++) all[i] = all[i].split("\t")[0];
        return all;
    }

    static String name(int food, int bites) { return ids()[food] + "_" + bites; }

    static Bitmap load(Context c, String name) {
        try (InputStream in = c.getAssets().open("snacks/" + name + ".png")) {
            return BitmapFactory.decodeStream(in);
        } catch (IOException e) {
            return null;
        }
    }

    private Snacks() {}
}
