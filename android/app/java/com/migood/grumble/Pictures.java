package com.migood.grumble;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.ImageDecoder;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Random;
import java.util.UUID;

/**
 * What he can bring: his own drawings, and photos that the user picked for him. Those are small
 * copies inside his app. He never sees the gallery and never touches the real photos.
 */
final class Pictures {
    static final int MOST = 30;
    private static final int INK = 0xFF26222E;
    private static final int[] PAPERS = {0xFFFFF3B0, 0xFFFFD6E0, 0xFFD3F0E3, 0xFFDCE6FF};
    private static final Random DICE = new Random();
    private static String last = "";

    /** Not part of Android's backup, so the copies stay on this phone. */
    private static File folder(Context c) { return new File(c.getNoBackupFilesDir(), "pictures"); }

    static File[] photos(Context c) {
        File[] all = folder(c).listFiles((d, n) -> n.endsWith(".jpg"));
        return all == null ? new File[0] : all;
    }

    static void forget(Context c) {
        for (File f : photos(c)) f.delete();
    }

    /** Makes a small copy of a photo. Slow, so not on the main thread. */
    static boolean keep(Context c, Uri photo) {
        File dir = folder(c), part = new File(dir, "new.part");
        if (photos(c).length >= MOST || !(dir.isDirectory() || dir.mkdirs())) return false;
        try {
            Bitmap b = read(c, photo);
            if (b == null) return false;
            Bitmap flat = Bitmap.createBitmap(b.getWidth(), b.getHeight(), Bitmap.Config.ARGB_8888);
            flat.eraseColor(0xFFFFFFFF);
            new Canvas(flat).drawBitmap(b, 0, 0, null);
            try (FileOutputStream out = new FileOutputStream(part)) {
                if (!flat.compress(Bitmap.CompressFormat.JPEG, 88, out)) return false;
            }
            return part.renameTo(new File(dir, UUID.randomUUID() + ".jpg"));
        } catch (IOException | RuntimeException e) {
            return false; // Not a picture, or it is gone.
        }
    }

    private static Bitmap read(Context c, Uri photo) throws IOException {
        final int max = 900;
        if (Build.VERSION.SDK_INT >= 28) {
            return ImageDecoder.decodeBitmap(ImageDecoder.createSource(c.getContentResolver(), photo), (d, info, s) -> {
                int big = Math.max(info.getSize().getWidth(), info.getSize().getHeight());
                float k = Math.min(1, max / (float) big);
                d.setTargetSize(Math.max(1, Math.round(info.getSize().getWidth() * k)), Math.max(1, Math.round(info.getSize().getHeight() * k)));
                d.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            });
        }
        BitmapFactory.Options o = new BitmapFactory.Options();
        o.inJustDecodeBounds = true;
        try (InputStream in = c.getContentResolver().openInputStream(photo)) { BitmapFactory.decodeStream(in, null, o); }
        o.inSampleSize = Math.max(1, Integer.highestOneBit(Math.max(1, Math.max(o.outWidth, o.outHeight) / max)));
        o.inJustDecodeBounds = false;
        try (InputStream in = c.getContentResolver().openInputStream(photo)) { return BitmapFactory.decodeStream(in, null, o); }
    }

    /** The next thing he brings, ready to show. */
    static Bitmap next(Context c, float dp) {
        File[] mine = photos(c);
        if (mine.length > 0 && DICE.nextInt(3) > 0) {
            File f = mine[DICE.nextInt(mine.length)];
            if (f.getName().equals(last)) f = mine[DICE.nextInt(mine.length)];
            last = f.getName();
            Bitmap b = BitmapFactory.decodeFile(f.getPath());
            if (b != null) return photo(b, dp);
        }
        return drawing(dp);
    }

    /** With a white edge, like a printed photo. */
    private static Bitmap photo(Bitmap b, float dp) {
        float k = Math.min(164 * dp / b.getWidth(), 210 * dp / b.getHeight()), edge = 8 * dp;
        float w = Math.max(70 * dp, b.getWidth() * k), h = Math.max(70 * dp, b.getHeight() * k);
        Bitmap out = Bitmap.createBitmap(Math.round(w + 2 * edge), Math.round(h + 3 * edge), Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(out);
        paper(c, out, 0xFFFFFFFF, dp);
        Matrix m = new Matrix();
        m.postScale(k, k);
        m.postTranslate(edge + (w - b.getWidth() * k) / 2, edge + (h - b.getHeight() * k) / 2);
        c.drawBitmap(b, m, new Paint(Paint.FILTER_BITMAP_FLAG));
        return out;
    }

    /** A note with a picture of himself. */
    private static Bitmap drawing(float dp) {
        String[] d = Core.drawing().split("\n", 4);
        Bitmap out = Bitmap.createBitmap(Math.round(164 * dp), Math.round(188 * dp), Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(out);
        paper(c, out, PAPERS[DICE.nextInt(PAPERS.length)], dp);
        if (d.length < 4) return out;
        byte[] png = Core.picture(Integer.parseInt(d[0]), Integer.parseInt(d[1]), Integer.parseInt(d[2]));
        Bitmap him = png == null ? null : BitmapFactory.decodeByteArray(png, 0, png.length);
        if (him != null) c.drawBitmap(him, null, new RectF(24 * dp, 14 * dp, 140 * dp, 130 * dp), new Paint(Paint.FILTER_BITMAP_FLAG));
        TextPaint t = new TextPaint(Paint.ANTI_ALIAS_FLAG);
        t.setColor(INK);
        t.setTextSize(16 * dp);
        t.setTypeface(Typeface.create("casual", Typeface.BOLD));
        StaticLayout words = StaticLayout.Builder.obtain(d[3], 0, d[3].length(), t, Math.round(144 * dp))
                .setAlignment(Layout.Alignment.ALIGN_CENTER).setMaxLines(2).build();
        c.translate(10 * dp, 156 * dp - words.getHeight() / 2f);
        c.rotate(-2, 72 * dp, 0);
        words.draw(c);
        return out;
    }

    private static void paper(Canvas c, Bitmap b, int color, float dp) {
        RectF r = new RectF(dp, dp, b.getWidth() - dp, b.getHeight() - dp);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setColor(color);
        c.drawRoundRect(r, 6 * dp, 6 * dp, p);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(2 * dp);
        p.setColor(INK);
        c.drawRoundRect(r, 6 * dp, 6 * dp, p);
    }

    private Pictures() {}
}
