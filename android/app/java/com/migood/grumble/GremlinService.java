package com.migood.grumble;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Insets;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.graphics.Rect;
import android.hardware.display.DisplayManager;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.provider.Settings;
import android.view.Choreographer;
import android.view.Display;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.WindowManager.LayoutParams;
import android.widget.ImageView;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.List;

/** Keeps him walking over the other apps. */
public final class GremlinService extends Service {
    static final String HIDE = "hide", FEED = "feed", FETCH = "fetch";
    static boolean running;
    /** Makes him take his next step right now, when a finger wants something. */
    static Runnable hurry = () -> {};

    /** One gremlin's window, and the one with his words. */
    private final class Pet {
        final PetView view;
        final LayoutParams at = floating(true);
        final BubbleView bubble = new BubbleView(context);
        final LayoutParams bubbleAt = floating(false);
        boolean bubbleShown;
        private long bigUntil;

        Pet(int who) {
            view = new PetView(context, who);
            // Calm until the first step.
            at.width = at.height = 1;
            windows.addView(view, at);
        }

        void remove() {
            windows.removeView(view);
            if (bubbleShown) windows.removeView(bubble);
        }

        void show(float[] a, int from) {
            float x = a[from + 3], y = a[from + 4], size = a[from + 5], angle = a[from + 7], tall = a[from + 9];
            // While he spins he needs more room. The rest of the time the window stays
            // small, because what is under it cannot be touched.
            // It stays big for a moment, because changing the size often makes him lag.
            if (Math.abs(angle) > 1 || Math.abs(tall - 1) > 0.12f) bigUntil = last + 400_000_000L;
            boolean big = last < bigUntil;
            boolean hat = a[from + 11] >= 0;
            int wide = Math.round(size * (big ? 1.5f : 0.86f)), high = Math.round(size * (big ? 1.5f : hat ? 1.1f : 0.98f));
            float footX = wide / 2f, footY = high - size * (big ? 0.48f : 0.04f);
            int left = Math.round(x - footX), top = Math.round(y - footY);
            move(view, at, left, top, wide, high);
            view.show(a, from, x - left, y - top);

            String words = Core.words(view.who);
            if (words == null) {
                if (bubbleShown) windows.removeView(bubble);
                bubbleShown = false;
                return;
            }
            bubble.say(words);
            int bx = Math.round(Math.max(area.left, Math.min(area.right - bubble.wide, x - bubble.wide / 2f)));
            int by = Math.round(Math.max(area.top, y - size * (hat ? 0.95f : 0.78f) - bubble.tall));
            bubble.point(x - bx);
            // The window has one size, and the bubble sits in the bottom middle of it.
            bx -= (bubble.boxWide - bubble.wide) / 2;
            by -= bubble.boxTall - bubble.tall;
            if (bubbleShown) {
                move(bubble, bubbleAt, bx, by, bubble.boxWide, bubble.boxTall);
            } else {
                bubbleAt.x = bx;
                bubbleAt.y = by;
                bubbleAt.width = bubble.boxWide;
                bubbleAt.height = bubble.boxTall;
                windows.addView(bubble, bubbleAt);
                bubbleShown = true;
            }
        }
    }

    private Context context;
    private WindowManager windows;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final List<Pet> pets = new ArrayList<>();
    private final Rect area = new Rect();
    private ImageView snack;
    private LayoutParams snackAt;
    private String snackPicture = "";
    private boolean awake, waiting, resting;
    private long last, lookedAt;
    private GiftView gift;
    private LayoutParams giftAt;
    /** Seconds that he is awake until he brings the next picture. */
    private float nextGift = 90 + (float) Math.random() * 90;
    private int battery = -1, charging;

    private final BroadcastReceiver news = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            switch (String.valueOf(i.getAction())) {
                case Intent.ACTION_BATTERY_CHANGED:
                    int scale = i.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
                    battery = i.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) * 100 / Math.max(1, scale);
                    charging = i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0);
                    break;
                case Intent.ACTION_SCREEN_OFF:
                    // Nobody is watching, so he rests and uses no battery.
                    awake = false;
                    Core.save();
                    break;
                default:
                    wake();
            }
        }
    };

    private final Runnable look = this::measure;

    private final DisplayManager.DisplayListener turns = new DisplayManager.DisplayListener() {
        @Override public void onDisplayAdded(int id) {}
        @Override public void onDisplayRemoved(int id) {}
        @Override public void onDisplayChanged(int id) {
            if (id == Display.DEFAULT_DISPLAY) turned();
        }
    };

    @Override public void onCreate() {
        super.onCreate();
        running = true;
        tellAndroid();
        if (!Settings.canDrawOverlays(this)) {
            stopSelf();
            return;
        }
        Core.open(getFilesDir().getPath());
        context = this;
        if (Build.VERSION.SDK_INT >= 30) {
            Display d = getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
            context = createDisplayContext(d).createWindowContext(LayoutParams.TYPE_APPLICATION_OVERLAY, null);
        }
        windows = context.getSystemService(WindowManager.class);
        IntentFilter f = new IntentFilter(Intent.ACTION_BATTERY_CHANGED);
        f.addAction(Intent.ACTION_SCREEN_OFF);
        f.addAction(Intent.ACTION_SCREEN_ON);
        registerReceiver(news, f);
        getSystemService(DisplayManager.class).registerDisplayListener(turns, handler);
        measure();
        hurry = this::now;
        wake();
    }

    @Override public int onStartCommand(Intent i, int flags, int id) {
        String what = i == null ? null : i.getAction();
        if (HIDE.equals(what)) stopSelf();
        else if (FEED.equals(what)) Core.feed(i.getStringExtra(FEED));
        else if (FETCH.equals(what)) nextGift = 0;
        return START_STICKY;
    }

    @Override public void onDestroy() {
        running = false;
        awake = false;
        hurry = () -> {};
        handler.removeCallbacksAndMessages(null);
        if (windows != null) {
            pets.forEach(Pet::remove);
            pets.clear();
            if (snack != null) windows.removeView(snack);
            if (gift != null) windows.removeView(gift);
            Core.closeGift();
            unregisterReceiver(news);
            getSystemService(DisplayManager.class).unregisterDisplayListener(turns);
            Core.save();
        }
        super.onDestroy();
    }

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        if (windows != null) turned();
    }

    /** News of a turned phone can come before the new size does, so look again a bit later. */
    private void turned() {
        handler.removeCallbacks(look);
        measure();
        handler.postDelayed(look, 300);
        handler.postDelayed(look, 1200);
    }

    private void tellAndroid() {
        NotificationManager all = getSystemService(NotificationManager.class);
        all.createNotificationChannel(new NotificationChannel("here", "Grumble is here", NotificationManager.IMPORTANCE_LOW));
        int fixed = PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT;
        Intent feed = new Intent(this, GremlinService.class).setAction(FEED).putExtra(FEED, "cookie");
        Intent hide = new Intent(this, GremlinService.class).setAction(HIDE);
        Notification n = new Notification.Builder(this, "here")
                .setSmallIcon(R.drawable.small)
                .setContentTitle("Grumble is on your screen")
                .setContentText("Tap to feed him or change him.")
                .setOngoing(true)
                .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, MainActivity.class), fixed))
                .addAction(new Notification.Action.Builder(null, "Give a cookie", PendingIntent.getService(this, 1, feed, fixed)).build())
                .addAction(new Notification.Action.Builder(null, "Hide him", PendingIntent.getService(this, 2, hide, fixed)).build())
                .build();
        if (Build.VERSION.SDK_INT >= 34) startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        else startForeground(1, n);
    }

    private static LayoutParams floating(boolean touch) {
        int flags = LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_LAYOUT_NO_LIMITS | LayoutParams.FLAG_LAYOUT_IN_SCREEN
                | LayoutParams.FLAG_HARDWARE_ACCELERATED;
        if (!touch) flags |= LayoutParams.FLAG_NOT_TOUCHABLE;
        LayoutParams p = new LayoutParams(LayoutParams.TYPE_APPLICATION_OVERLAY, flags, PixelFormat.TRANSLUCENT);
        p.gravity = Gravity.TOP | Gravity.LEFT;
        p.setTitle(touch ? "Grumble" : "His words");
        noSliding(p);
        // Android only lets touches through to the app below when a window is a bit see-through.
        if (!touch) p.alpha = 0.8f;
        if (Build.VERSION.SDK_INT >= 28) p.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        if (Build.VERSION.SDK_INT >= 30) {
            p.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
            p.setFitInsetsTypes(0);
        }
        return p;
    }

    /** Android likes to slide a window to its new place. He moves all the time, so that only makes him late. */
    private static void noSliding(LayoutParams p) {
        if (Build.VERSION.SDK_INT >= 34) {
            p.setCanPlayMoveAnimation(false);
            return;
        }
        try {
            // Older Androids have the same switch, but without a method for it.
            java.lang.reflect.Field f = LayoutParams.class.getField("privateFlags");
            f.setInt(p, f.getInt(p) | 0x40);
        } catch (ReflectiveOperationException e) {
            // Then he slides a bit.
        }
    }

    private void move(View v, LayoutParams at, int x, int y, int wide, int high) {
        if (at.x == x && at.y == y && at.width == wide && at.height == high) return;
        at.x = x;
        at.y = y;
        at.width = wide;
        at.height = high;
        windows.updateViewLayout(v, at);
    }

    /**
     * The part of the screen between the status bar and the buttons at the bottom, or the keyboard.
     * Android only says how tall the keyboard is, never what is typed.
     */
    private void measure() {
        float scale = context.getResources().getDisplayMetrics().density;
        boolean keyboard = false;
        lookedAt = System.nanoTime();
        if (Build.VERSION.SDK_INT >= 30) {
            android.view.WindowMetrics m = windows.getMaximumWindowMetrics();
            WindowInsets all = m.getWindowInsets();
            Insets i = all.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            int keys = all.isVisible(WindowInsets.Type.ime()) ? all.getInsets(WindowInsets.Type.ime()).bottom : 0;
            keyboard = keys > i.bottom;
            area.set(m.getBounds());
            area.set(area.left + i.left, area.top + i.top, area.right - i.right, area.bottom - Math.max(i.bottom, keys));
        } else {
            // getSize leaves out the buttons, but not the status bar.
            Point p = new Point();
            windows.getDefaultDisplay().getSize(p);
            int id = getResources().getIdentifier("status_bar_height", "dimen", "android");
            area.set(0, id > 0 ? getResources().getDimensionPixelSize(id) : 0, p.x, p.y);
        }
        Core.screen(area.left, area.top, area.right, area.bottom, scale, keyboard);
    }

    private void wake() {
        awake = true;
        last = System.nanoTime();
        plan(0);
    }

    /** The next step: with the next picture of the screen when he moves, later when he rests. */
    private void plan(long wait) {
        if (waiting || !awake) return;
        waiting = true;
        if (wait <= 16) Choreographer.getInstance().postFrameCallback(t -> step());
        else {
            resting = true;
            handler.postDelayed(later, wait);
        }
    }

    private final Runnable later = this::step;

    private void now() {
        if (!resting) return;
        handler.removeCallbacks(later);
        resting = waiting = false;
        plan(0);
    }

    private void step() {
        resting = waiting = false;
        if (!awake) return;
        long now = System.nanoTime();
        float seconds = (now - last) / 1e9f;
        last = now;
        // Nobody tells a floating app that the keyboard opened, so he looks a few times a second.
        if (now - lookedAt > 200_000_000L) measure();
        Calendar c = Calendar.getInstance();
        float[] a = Core.tick(seconds, c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE), c.get(Calendar.MONTH) + 1,
                c.get(Calendar.DAY_OF_MONTH), battery, charging);
        if (a == null) {
            // Something broke in there. Start him again.
            Core.open(getFilesDir().getPath());
            measure();
            plan(500);
            return;
        }
        int count = (int) a[1], at = 2;
        while (pets.size() > count) pets.remove(pets.size() - 1).remove();
        while (pets.size() < count) pets.add(new Pet(pets.size()));
        for (Pet p : pets) {
            p.show(a, at);
            at += PetView.NUMBERS;
        }
        showSnack(a, at);
        showGift(seconds);
        plan(Math.min(200, (long) a[0]));
    }

    private void showGift(float seconds) {
        if (gift == null) {
            nextGift -= seconds;
            if (nextGift > 0) return;
            nextGift = 5; // try again soon if he is busy now
            if (!Core.get("pictures").equals("true")) return;
            Bitmap b = Pictures.next(this, context.getResources().getDisplayMetrics().density);
            if (!Core.fetch(b.getWidth(), b.getHeight())) return;
            gift = new GiftView(context, b);
            giftAt = floating(true);
            giftAt.setTitle("His picture");
            giftAt.width = b.getWidth();
            giftAt.height = b.getHeight();
            giftAt.x = giftAt.y = -9999;
            windows.addView(gift, giftAt);
        }
        float[] at = Core.gift();
        if (at == null) {
            windows.removeView(gift);
            gift = null;
            nextGift = 240 + (float) Math.random() * 300;
            return;
        }
        gift.left = Math.round(at[0]);
        gift.top = Math.round(at[1]);
        move(gift, giftAt, gift.left, gift.top, gift.wide(), gift.tall());
    }

    private void showSnack(float[] a, int at) {
        if (a.length <= at) {
            if (snack != null) windows.removeView(snack);
            snack = null;
            return;
        }
        int size = Math.round(a[at + 5]), x = Math.round(a[at + 3] - size / 2f), y = Math.round(a[at + 4]) - size;
        if (snack == null) {
            snack = new ImageView(context);
            snackPicture = "";
            snackAt = floating(true);
            snackAt.width = snackAt.height = size;
            snackAt.x = x;
            snackAt.y = y;
            windows.addView(snack, snackAt);
        }
        String picture = Snacks.name((int) a[at], (int) a[at + 1]);
        if (!picture.equals(snackPicture)) {
            snackPicture = picture;
            snack.setImageBitmap(Snacks.load(this, picture));
        }
        // The bites are on the side of his mouth.
        snack.setScaleX(a[at + 2] == 1 ? 1 : -1);
        move(snack, snackAt, x, y, size, size);
    }
}
