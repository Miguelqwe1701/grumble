package com.migood.grumble;

import android.content.Context;
import android.graphics.*;
import android.os.*;
import android.util.Log;
import android.view.*;
import android.view.WindowManager.LayoutParams;

/** Which floating windows get told about the keyboard? */
final class Probe {
    static final class Eye extends View {
        final String name; String said = "";
        Eye(Context c, String n) { super(c); name = n; }
        void look(String why) {
            int[] at = new int[2]; getLocationOnScreen(at);
            Rect seen = new Rect(); getWindowVisibleDisplayFrame(seen);
            WindowInsets i = getRootWindowInsets();
            String ime = "?";
            if (i != null && Build.VERSION.SDK_INT >= 30) ime = i.getInsets(WindowInsets.Type.ime()).bottom + "/" + i.isVisible(WindowInsets.Type.ime());
            String s = name + " ime=" + ime + " y=" + at[1] + " h=" + getHeight() + " seen=" + seen.top + ".." + seen.bottom;
            if (!s.equals(said)) { said = s; Log.i("PROBE", s); }
        }
    }
    static void start(Context c, WindowManager w) {
        Handler h = new Handler(Looper.getMainLooper());
        java.util.List<Eye> all = new java.util.ArrayList<>();
        int base = LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCHABLE;
        int n = 0;
        for (int alt : new int[] {0, LayoutParams.FLAG_ALT_FOCUSABLE_IM})
            for (int lim : new int[] {0, LayoutParams.FLAG_LAYOUT_NO_LIMITS | LayoutParams.FLAG_LAYOUT_IN_SCREEN})
                for (int fit = 0; fit < 3; fit++) {
                    String name = (alt != 0 ? "alt" : "noalt") + (lim != 0 ? "+free" : "+std") + "+fit" + fit;
                    LayoutParams p = new LayoutParams(3, LayoutParams.MATCH_PARENT, LayoutParams.TYPE_APPLICATION_OVERLAY, base | alt | lim, PixelFormat.TRANSLUCENT);
                    p.gravity = Gravity.LEFT | Gravity.TOP; p.x = 6 * n++;
                    p.softInputMode = LayoutParams.SOFT_INPUT_ADJUST_RESIZE;
                    if (Build.VERSION.SDK_INT >= 30 && fit > 0) p.setFitInsetsTypes(fit == 1 ? 0 : WindowInsets.Type.systemBars() | WindowInsets.Type.ime());
                    Eye e = new Eye(c, name);
                    e.setOnApplyWindowInsetsListener((v, i) -> { h.post(() -> e.look("insets")); return i; });
                    w.addView(e, p); all.add(e);
                }
        h.post(new Runnable() { int k; String[] said = new String[9]; void tell(int i, String s) { if (!s.equals(said[i])) { said[i] = s; Log.i("PROBE", s); } }
          public void run() {
            k++;
            for (Eye e : all) e.look("time");
            if (Build.VERSION.SDK_INT >= 30) {
                int t = WindowInsets.Type.ime();
                WindowInsets a = w.getMaximumWindowMetrics().getWindowInsets(), b = w.getCurrentWindowMetrics().getWindowInsets();
                tell(0, "max metrics ime=" + a.getInsets(t).bottom + "/" + a.isVisible(t));
                tell(1, "cur metrics ime=" + b.getInsets(t).bottom + "/" + b.isVisible(t));
            }
            // From the 8th second on, nudge every window a bit.
            if (k > 20) for (Eye e : all) { LayoutParams p = (LayoutParams) e.getLayoutParams(); p.alpha = k % 2 == 0 ? 0.5f : 0.6f; p.x += k % 2 == 0 ? 1 : -1; w.updateViewLayout(e, p); }
            h.postDelayed(this, 400); } });
    }
    private Probe() {}
}
