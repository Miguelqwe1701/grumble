package com.migood.grumble;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;
import android.view.WindowInsets;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.ImageButton;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.Switch;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;

/** His settings. */
public final class MainActivity extends Activity {
    private static final int INK = 0xFF26222E, SOFT = 0xFF6B6472, RED = 0xFFC8553D, PAPER = 0xFFFFFFFF;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private LinearLayout page, foods;
    private TextView status, help;
    private Button main, info;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        Core.open(getFilesDir().getPath());

        page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setPadding(dp(20), dp(20), dp(20), dp(140)); // room for him to stand below
        ScrollView scroll = new ScrollView(this);
        scroll.addView(page);
        scroll.setOnApplyWindowInsetsListener((v, i) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets s = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                v.setPadding(s.left, s.top, s.right, s.bottom);
            } else {
                v.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(), i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom());
            }
            return i;
        });
        setContentView(scroll);

        TextView title = text("Grumble", 32, INK);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        status = text("", 16, SOFT);
        help = text("", 15, SOFT);
        main = button("", RED, PAPER, v -> press());
        info = button("Open his app info", PAPER, INK, v -> open(Settings.ACTION_APPLICATION_DETAILS_SETTINGS));

        header("Feed him");
        foods = new LinearLayout(this);
        page.addView(foods);
        for (String food : Snacks.ids()) {
            ImageButton f = new ImageButton(this);
            f.setImageBitmap(Snacks.load(this, food + "_0"));
            f.setScaleType(ImageButton.ScaleType.FIT_CENTER);
            f.setPadding(dp(8), dp(8), dp(8), dp(8));
            f.setBackground(card(PAPER));
            f.setContentDescription(food);
            f.setOnClickListener(v -> Core.feed(food));
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, dp(58), 1);
            p.setMargins(dp(3), 0, dp(3), 0);
            foods.addView(f, p);
        }

        List<String[]> packs = pairs(Core.get("packs"));
        header("Gremlin");
        choose("pack", packs);
        header("Second gremlin");
        List<String[]> second = new ArrayList<>();
        second.add(new String[] {"", "Nobody"});
        second.add(new String[] {"same", "Same as the first"});
        second.addAll(packs);
        choose("second", second);
        header("Size");
        choose("size", pairs("small\tSmall\nnormal\tNormal\nbig\tBig"));

        Switch bouncy = new Switch(this);
        bouncy.setText("Extra bouncy");
        bouncy.setTextSize(17);
        bouncy.setTextColor(INK);
        bouncy.setPadding(0, dp(22), 0, dp(8));
        bouncy.setChecked(Core.get("bouncy").equals("true"));
        bouncy.setOnCheckedChangeListener((v, on) -> Core.set("bouncy", String.valueOf(on)));
        page.addView(bouncy);
        text("Tap him to pet him. Hold him to pick him up, then throw him! He only knows the time and how full your battery is. "
                + "He can't see your screen or your other apps, and he has no internet.", 14, SOFT);
    }

    @Override protected void onResume() {
        super.onResume();
        refresh();
    }

    @Override protected void onPause() {
        super.onPause();
        handler.removeCallbacksAndMessages(null);
    }

    private void refresh() {
        boolean may = Settings.canDrawOverlays(this), here = GremlinService.running;
        status.setText(Core.get("status"));
        main.setText(!may ? "Let him out" : here ? "Hide him" : "Wake him up");
        help.setText(may ? "" : "First, Android has to let him walk over your other apps. Tap the button, find Grumble and turn it on.\n\n"
                + "Does it say \"Restricted setting\"? Open his app info below, tap the three dots at the top and pick \"Allow restricted settings\". Then try again.");
        help.setVisibility(may ? View.GONE : View.VISIBLE);
        info.setVisibility(may ? View.GONE : View.VISIBLE);
        for (int i = 0; i < foods.getChildCount(); i++) {
            foods.getChildAt(i).setEnabled(here);
            foods.getChildAt(i).setAlpha(here ? 1 : 0.4f);
        }
        handler.removeCallbacksAndMessages(null);
        handler.postDelayed(this::refresh, 700);
    }

    /** The big button. */
    private void press() {
        Intent him = new Intent(this, GremlinService.class);
        if (!Settings.canDrawOverlays(this)) {
            open(Settings.ACTION_MANAGE_OVERLAY_PERMISSION);
        } else if (GremlinService.running) {
            stopService(him);
        } else {
            startForegroundService(him);
            // Only for his notification. He works without it too.
            if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
            }
        }
        handler.postDelayed(this::refresh, 150);
    }

    private void open(String page) { startActivity(new Intent(page, Uri.parse("package:" + getPackageName()))); }

    // ---- the page ----

    private int dp(float v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    private static List<String[]> pairs(String s) {
        List<String[]> out = new ArrayList<>();
        for (String line : s.split("\n")) if (!line.isEmpty()) out.add(line.split("\t", 2));
        return out;
    }

    private TextView text(String s, float size, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setPadding(0, dp(4), 0, dp(4));
        page.addView(t);
        return t;
    }

    private void header(String s) {
        TextView t = text(s, 17, INK);
        t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setPadding(0, dp(22), 0, dp(8));
    }

    private RippleDrawable card(int color) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(14));
        d.setStroke(dp(2), INK);
        return new RippleDrawable(ColorStateList.valueOf(0x33000000), d, null);
    }

    private Button button(String s, int back, int front, View.OnClickListener then) {
        Button b = new Button(this);
        b.setText(s);
        b.setAllCaps(false);
        b.setTextSize(18);
        b.setTextColor(front);
        b.setBackground(card(back));
        b.setStateListAnimator(null);
        b.setOnClickListener(then);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, dp(56));
        p.setMargins(0, dp(14), 0, 0);
        page.addView(b, p);
        return b;
    }

    private void choose(String setting, List<String[]> options) {
        Spinner s = new Spinner(this);
        List<String> names = new ArrayList<>();
        int now = 0;
        for (String[] o : options) {
            if (o[0].equals(Core.get(setting))) now = names.size();
            names.add(o[1]);
        }
        ArrayAdapter<String> a = new ArrayAdapter<String>(this, android.R.layout.simple_spinner_item, names) {
            @Override public View getView(int i, View old, ViewGroup in) {
                TextView t = (TextView) super.getView(i, old, in);
                t.setTextSize(17);
                t.setPadding(dp(14), 0, dp(14), 0);
                t.setCompoundDrawablesWithIntrinsicBounds(0, 0, android.R.drawable.arrow_down_float, 0);
                return t;
            }
        };
        a.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        s.setAdapter(a);
        s.setSelection(now);
        s.setBackground(card(PAPER));
        s.setPadding(0, 0, 0, 0);
        s.setGravity(Gravity.CENTER_VERTICAL);
        s.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> p, View v, int i, long id) {
                String want = options.get(i)[0];
                if (!want.equals(Core.get(setting))) Core.set(setting, want);
            }
            @Override public void onNothingSelected(AdapterView<?> p) {}
        });
        page.addView(s, new LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, dp(52)));
    }
}
