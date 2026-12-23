package com.migood.grumble;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Typeface;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.view.View;

/** What he says. */
final class BubbleView extends View {
    private static final int INK = 0xFF26222E, PAPER = 0xFFFFFDF6;
    private final float dp;
    private final TextPaint text = new TextPaint(Paint.ANTI_ALIAS_FLAG);
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path tail = new Path();
    private StaticLayout lines;
    private String words;
    private float tailX;
    int wide, tall;
    /** The window around it. It keeps its size, because Android is slow to change that. */
    final int boxWide;
    int boxTall;

    BubbleView(Context c) {
        super(c);
        dp = getResources().getDisplayMetrics().density;
        text.setColor(INK);
        text.setTextSize(14 * getResources().getDisplayMetrics().scaledDensity);
        text.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        paint.setStrokeJoin(Paint.Join.ROUND);
        boxWide = (int) (240 * dp);
        boxTall = (int) (110 * dp);
    }

    void say(String w) {
        if (w.equals(words)) return;
        words = w;
        int max = (int) (210 * dp);
        int width = (int) Math.min(max, Math.ceil(Layout.getDesiredWidth(w, text)));
        lines = StaticLayout.Builder.obtain(w, 0, w.length(), text, width).setAlignment(Layout.Alignment.ALIGN_CENTER).build();
        wide = (int) (width + 28 * dp);
        tall = (int) (lines.getHeight() + 28 * dp);
        boxTall = Math.max(boxTall, tall);
        invalidate();
    }

    /** Where the tail points, from the left of this view. */
    void point(float x) {
        x = Math.max(20 * dp, Math.min(wide - 20 * dp, x));
        if (x != tailX) {
            tailX = x;
            invalidate();
        }
    }

    @Override protected void onDraw(Canvas c) {
        if (lines == null) return;
        c.translate((boxWide - wide) / 2, boxTall - tall);
        float edge = 1.5f * dp, bottom = tall - 10 * dp, round = 14 * dp;
        tail.rewind();
        tail.moveTo(tailX - 7 * dp, bottom - dp);
        tail.lineTo(tailX, tall - 2 * dp);
        tail.lineTo(tailX + 7 * dp, bottom - dp);
        // First everything a bit bigger in ink, then the paper on top.
        paint.setStyle(Paint.Style.FILL_AND_STROKE);
        paint.setStrokeWidth(2 * edge);
        paint.setColor(INK);
        c.drawRoundRect(2 * edge, 2 * edge, wide - 2 * edge, bottom, round, round, paint);
        c.drawPath(tail, paint);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(PAPER);
        c.drawRoundRect(2 * edge, 2 * edge, wide - 2 * edge, bottom, round, round, paint);
        c.drawPath(tail, paint);
        c.translate((wide - lines.getWidth()) / 2f, 2 * edge + (bottom - 2 * edge - lines.getHeight()) / 2f);
        lines.draw(c);
    }
}
