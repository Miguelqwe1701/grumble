package com.migood.grumble;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.util.LruCache;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;

/** Draws one gremlin and passes on touches. */
final class PetView extends View {
    /** From his feet up to the point he spins around, like MIDDLE in brain.rs. */
    private static final float MIDDLE = 0.27f;
    private static final LruCache<Long, Bitmap> PICTURES = new LruCache<Long, Bitmap>(16 << 20) {
        @Override protected int sizeOf(Long key, Bitmap b) { return b.getByteCount(); }
    };

    /** How many numbers Core.tick returns for each gremlin. */
    static final int NUMBERS = 16;

    int who;
    private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
    private final RectF box = new RectF();
    /** The hat he wears (-1 for none), its brim, tilt and size. */
    private final float[] hat = {-1, 0, 0, 0, 0};
    private Bitmap picture, hatPicture;
    private long key = -1;
    private boolean right;
    private float size, angle, wide, tall, feet;
    /** His feet, seen from the corner of this view. */
    private float footX, footY;

    private float downX, downY;
    private boolean held;
    private final Runnable grab = () -> { held = true; Core.touch(who, Core.GRAB, downX, downY); GremlinService.hurry.run(); };

    PetView(Context c, int who) {
        super(c);
        this.who = who;
        setContentDescription("Grumble");
    }

    /** `a` is what Core.tick returned, and his numbers start at `at`. */
    void show(float[] a, int at, float footX, float footY) {
        long k = ((long) a[at] << 32) | ((long) a[at + 1] << 16) | (long) a[at + 2];
        boolean same = k == key && right == (a[at + 6] == 1) && angle == a[at + 7] && wide == a[at + 8] && tall == a[at + 9]
                && size == a[at + 5] && hat[0] == a[at + 11] && this.footX == footX && this.footY == footY;
        if (same) return;
        if (k != key) {
            key = k;
            picture = PICTURES.get(k);
            if (picture == null) {
                byte[] png = Core.picture((int) a[at], (int) a[at + 1], (int) a[at + 2]);
                if (png != null) picture = BitmapFactory.decodeByteArray(png, 0, png.length);
                if (picture != null) PICTURES.put(k, picture);
            }
        }
        if (hat[0] != a[at + 11]) hatPicture = a[at + 11] < 0 ? null : Snacks.asset(getContext(), "hats/" + Snacks.ids("hats")[(int) a[at + 11]]);
        System.arraycopy(a, at + 11, hat, 0, hat.length);
        size = a[at + 5];
        right = a[at + 6] == 1;
        angle = a[at + 7];
        wide = a[at + 8];
        tall = a[at + 9];
        feet = a[at + 10];
        this.footX = footX;
        this.footY = footY;
        invalidate();
    }

    @Override protected void onDraw(Canvas c) {
        if (picture == null) return;
        // Squash towards his feet, spin around his middle.
        c.translate(footX, footY);
        c.scale(wide, tall);
        c.translate(0, -MIDDLE * size);
        c.rotate(angle);
        c.translate(0, MIDDLE * size);
        c.scale(right ? 1 : -1, 1);
        box.set(-size / 2, -feet * size, size / 2, (1 - feet) * size);
        c.drawBitmap(picture, null, box, paint);
        if (hatPicture == null) return;
        // The middle of the brim is 80% down in every hat picture.
        float w = hat[4] * size;
        c.translate((hat[1] - 0.5f) * size, (hat[2] - feet) * size);
        c.rotate(hat[3]);
        box.set(-w / 2, -0.8f * w, w / 2, 0.2f * w);
        c.drawBitmap(hatPicture, null, box, paint);
    }

    @Override public boolean onTouchEvent(MotionEvent e) {
        float x = e.getRawX(), y = e.getRawY();
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = x;
                downY = y;
                held = false;
                postDelayed(grab, 120);
                return true;
            case MotionEvent.ACTION_MOVE:
                if (!held && Math.hypot(x - downX, y - downY) > ViewConfiguration.get(getContext()).getScaledTouchSlop()) {
                    removeCallbacks(grab);
                    grab.run();
                }
                if (held) Core.touch(who, Core.MOVE, x, y);
                return true;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL:
                removeCallbacks(grab);
                if (held) Core.touch(who, Core.LET_GO, x, y);
                else if (e.getActionMasked() == MotionEvent.ACTION_UP) performClick();
                held = false;
                return true;
            default:
                return true;
        }
    }

    /** A short tap is petting. */
    @Override public boolean performClick() {
        super.performClick();
        Core.touch(who, Core.TAP, 0, 0);
        GremlinService.hurry.run();
        return true;
    }

    @Override protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        removeCallbacks(grab);
        if (held) Core.touch(who, Core.LET_GO, downX, downY);
        held = false;
    }
}
