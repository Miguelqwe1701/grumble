package com.migood.grumble;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.MotionEvent;
import android.view.View;

/** A picture he brought. Drag it around, or close it with the X. */
final class GiftView extends View {
    private final Bitmap picture;
    private final float dp;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private float fromX, fromY;
    private boolean closing;
    /** Where its window is now. */
    int left, top;

    GiftView(Context c, Bitmap picture) {
        super(c);
        this.picture = picture;
        dp = getResources().getDisplayMetrics().density;
        setContentDescription("Picture from Grumble");
    }

    int wide() { return picture.getWidth(); }
    int tall() { return picture.getHeight(); }

    @Override protected void onDraw(Canvas c) {
        c.drawBitmap(picture, 0, 0, null);
        float x = getWidth() - 17 * dp, y = 17 * dp, arm = 4 * dp;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xFF26222E);
        c.drawCircle(x, y, 11 * dp, paint);
        paint.setColor(0xFFFFFFFF);
        paint.setStrokeWidth(2 * dp);
        paint.setStrokeCap(Paint.Cap.ROUND);
        c.drawLine(x - arm, y - arm, x + arm, y + arm, paint);
        c.drawLine(x - arm, y + arm, x + arm, y - arm, paint);
    }

    private boolean onX(MotionEvent e) { return e.getX() > getWidth() - 44 * dp && e.getY() < 44 * dp; }

    @Override public boolean onTouchEvent(MotionEvent e) {
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                closing = onX(e);
                fromX = e.getRawX() - left;
                fromY = e.getRawY() - top;
                break;
            case MotionEvent.ACTION_MOVE:
                if (!closing) Core.moveGift(e.getRawX() - fromX, e.getRawY() - fromY, true);
                break;
            case MotionEvent.ACTION_UP:
                if (closing && onX(e)) performClick();
                letGo(e);
                break;
            case MotionEvent.ACTION_CANCEL:
                letGo(e);
                break;
            default:
        }
        GremlinService.hurry.run();
        return true;
    }

    private void letGo(MotionEvent e) {
        if (!closing) Core.moveGift(e.getRawX() - fromX, e.getRawY() - fromY, false);
    }

    @Override public boolean performClick() {
        super.performClick();
        Core.closeGift();
        return true;
    }
}
