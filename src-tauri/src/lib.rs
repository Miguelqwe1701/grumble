mod brain;
mod call;
mod pack;
mod platform;
mod react;
mod settings;

use brain::{Brain, Event, Rect, World};
use pack::Pack;
use call::CallWatch;
use platform::{Desktop, Ears, Eyes, Front, Seen};
use react::Senses;
use settings::Settings;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tauri::{
    menu::{CheckMenuItem, ContextMenu, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_autostart::ManagerExt;

/// His picture is this big at normal size. The window has extra room for speech.
const BODY: f64 = 128.0;
const WIN_W: f64 = 300.0;
const TALK_H: f64 = 92.0;
/// Room under his feet, so nothing is cut off while he spins.
const UNDER: f64 = 0.2;

struct Inner {
    brain: Brain,
    pack: Pack,
    /// Goes up when the pack changes, so old pictures are not reused.
    pack_no: u32,
    settings: Settings,
    behave: bool,
    /// The page that draws him has loaded.
    ready: bool,
    /// What an AI told us with `--ai`, waiting to be used.
    ai_news: Vec<String>,
    world: World,
}

#[derive(Clone)]
struct Grumble {
    inner: Arc<Mutex<Inner>>,
    dir: PathBuf,
    /// On Wayland he may only walk along the bottom.
    wayland: bool,
}

impl Grumble {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn packs_dir(&self) -> PathBuf {
        self.dir.join("packs")
    }
}

#[derive(Clone, serde::Serialize)]
struct Look {
    no: u32,
    body: f64,
    feet: f64,
    under: f64,
    middle: f64,
    moves: Vec<(String, usize)>,
}

fn look(i: &Inner) -> Look {
    Look {
        no: i.pack_no,
        body: BODY * i.settings.zoom(),
        feet: i.pack.feet(),
        under: UNDER,
        middle: brain::MIDDLE,
        moves: i.pack.moves().map(|(k, m)| (k.clone(), m.frames)).collect(),
    }
}

#[tauri::command]
fn ready(g: tauri::State<Grumble>) -> Look {
    let mut i = g.lock();
    i.ready = true;
    look(&i)
}

/// The Yes or No button was clicked.
#[tauri::command]
fn answer(app: AppHandle, g: tauri::State<Grumble>, yes: bool) {
    {
        let i = &mut *g.lock();
        if !i.brain.asking() {
            return;
        }
        i.settings.discord = Some(yes);
        i.settings.save(&g.dir);
        i.brain.answered(&i.pack, if yes { "yes" } else { "no" });
    }
    refresh_tray(&app);
}

#[tauri::command]
fn grab(g: tauri::State<Grumble>) {
    let i = &mut *g.lock();
    i.brain.grab(&i.pack);
}

#[tauri::command]
fn drop_him(g: tauri::State<Grumble>) {
    let i = &mut *g.lock();
    i.brain.drop(&i.world, &i.pack);
}

/// The menu waits until it is closed. If it did that inside the page's own call, the page
/// and the app could end up waiting for each other, so `async` moves it out of there first.
#[tauri::command]
async fn open_menu(window: tauri::Window, app: AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Ok(m) = build_menu(&a) {
            let _ = m.popup(window);
        }
    });
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let g = app.state::<Grumble>();
    let (s, behave) = {
        let i = g.lock();
        (i.settings.clone(), i.behave)
    };
    let check = |id: &str, text: &str, on: bool| CheckMenuItem::with_id(app, id, text, true, on, None::<&str>);
    let packs = Submenu::with_id(app, "packs", "Gremlin", true)?;
    for (id, name) in pack::list(&g.packs_dir()) {
        packs.append(&check(&format!("pack:{id}"), &name, id == s.pack)?)?;
    }
    packs.append(&PredefinedMenuItem::separator(app)?)?;
    packs.append(&MenuItem::with_id(app, "folder", "Add your own...", true, None::<&str>)?)?;
    let size = Submenu::with_id(app, "sizes", "Size", true)?;
    for (id, name) in [("small", "Small"), ("normal", "Normal"), ("big", "Big")] {
        size.append(&check(&format!("size:{id}"), name, id == s.size)?)?;
    }
    let menu = Menu::new(app)?;
    menu.append(&check("behave", "Behave (hide)", behave)?)?;
    menu.append(&packs)?;
    menu.append(&size)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    if !g.wayland {
        menu.append(&check("steal", "Steal the mouse", s.steal_mouse)?)?;
    }
    menu.append(&check("react", "React to what I do", s.react)?)?;
    menu.append(&check("ai", "Watch my AI", s.watch_ai)?)?;
    menu.append(&check("discord", "Notice Discord calls", s.discord == Some(true))?)?;
    menu.append(&check("bouncy", "Extra bouncy", s.bouncy)?)?;
    menu.append(&check("fullscreen", "Stay out of fullscreen games", s.hide_in_fullscreen)?)?;
    menu.append(&check("autostart", "Start with the PC", app.autolaunch().is_enabled().unwrap_or(false))?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;
    Ok(menu)
}

fn on_menu(app: &AppHandle, id: &str) {
    let g = app.state::<Grumble>().inner().clone();
    match id {
        "quit" => return app.exit(0),
        "folder" => {
            let dir = g.packs_dir();
            let _ = std::fs::create_dir_all(&dir);
            let help = dir.join("HOW TO MAKE A PACK.txt");
            if !help.exists() {
                let _ = std::fs::write(help, include_str!("../../docs/make-a-pack.md"));
            }
            let _ = tauri_plugin_opener::open_path(dir, None::<&str>);
        }
        "autostart" => {
            let a = app.autolaunch();
            let _ = if a.is_enabled().unwrap_or(false) { a.disable() } else { a.enable() };
        }
        _ => {
            let i = &mut *g.lock();
            match id {
                "behave" => {
                    i.behave = !i.behave;
                    if !i.behave {
                        i.brain.enter(&i.world);
                    }
                }
                "steal" => i.settings.steal_mouse = !i.settings.steal_mouse,
                "react" => i.settings.react = !i.settings.react,
                "ai" => i.settings.watch_ai = !i.settings.watch_ai,
                "discord" => {
                    i.settings.discord = Some(i.settings.discord != Some(true));
                    if i.brain.asking() {
                        i.brain.bubble = None;
                    }
                }
                "bouncy" => i.settings.bouncy = !i.settings.bouncy,
                "fullscreen" => i.settings.hide_in_fullscreen = !i.settings.hide_in_fullscreen,
                _ => {
                    if let Some(size) = id.strip_prefix("size:") {
                        i.settings.size = size.into();
                    } else if let Some(p) = id.strip_prefix("pack:") {
                        match pack::load(p, &g.packs_dir()) {
                            Ok(new) => {
                                i.pack = new;
                                i.pack_no += 1;
                                i.settings.pack = p.into();
                                i.brain.say(&i.pack, "hello", true);
                            }
                            Err(why) => i.brain.shout(format!("That pack is broken: {why}")),
                        }
                    }
                    let _ = app.emit("look", look(i));
                }
            }
            i.settings.save(&g.dir);
        }
    }
    refresh_tray(app);
}

/// Rebuild the menu so the check marks match.
fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("tray"), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// Let clicks go through everything except him.
struct ClickThrough(Option<bool>);
impl ClickThrough {
    fn set(&mut self, w: &WebviewWindow, through: bool) {
        if self.0 != Some(through) && w.set_ignore_cursor_events(through).is_ok() {
            self.0 = Some(through);
        }
    }
}

/// Moves his window.
struct Mover {
    #[cfg(windows)]
    handle: Option<isize>,
}
impl Mover {
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn new(win: &WebviewWindow) -> Self {
        Self {
            #[cfg(windows)]
            handle: win.hwnd().ok().map(|h| h.0 as isize),
        }
    }
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn go(&self, win: &WebviewWindow, pos: (i32, i32), size: (u32, u32)) {
        #[cfg(windows)]
        if let Some(h) = self.handle {
            return platform::place(h, pos, size);
        }
        let _ = win.set_position(PhysicalPosition::new(pos.0, pos.1));
    }
    /// Did the system change his size behind our back?
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn wrong_size(&self, size: (u32, u32)) -> bool {
        #[cfg(windows)]
        return self.handle.and_then(platform::size_of_window).is_some_and(|real| real != size);
        #[cfg(not(windows))]
        false
    }
}

/// One monitor, without its taskbar.
struct Monitor {
    area: Rect,
    scale: f64,
}
impl Monitor {
    /// Is the front window here a fullscreen one?
    fn is_taken(&self, seen: &[Seen]) -> bool {
        let (x, y) = ((self.area.l + self.area.r) / 2.0, (self.area.t + self.area.b) / 2.0);
        seen.iter().find(|s| s.win.rect.has(x, y)).is_some_and(|s| s.full)
    }
}

/// On Wayland we cannot see the mouse until it is on him, so `ClickThrough` cannot
/// work. Instead, only the part of the window with his body takes clicks.
fn only_body_clicks(win: &WebviewWindow, body: f64) {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        let w = win.clone();
        let _ = win.run_on_main_thread(move || {
            if let Ok(g) = w.gtk_window() {
                let left = (WIN_W.max(body) - body * 0.6) / 2.0;
                let r = gtk::cairo::RectangleInt::new(left as i32, (TALK_H + body * 0.15) as i32, (body * 0.6) as i32, (body * 0.8) as i32);
                g.input_shape_combine_region(Some(&gtk::cairo::Region::create_rectangle(&r)));
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (win, body);
}

/// Finds the word after `--ai` in the start command.
fn ai_word(args: &[String]) -> Option<String> {
    let at = args.iter().position(|a| a == "--ai")?;
    Some(args.get(at + 1).cloned().unwrap_or_default())
}

fn live(app: AppHandle, g: Grumble, win: WebviewWindow) {
    let Some(mut eyes) = Desktop::new() else {
        eprintln!("Grumble cannot see this desktop. On Linux he needs X11 or XWayland.");
        return app.exit(1);
    };
    let mut senses = Senses::new();
    let mut through = ClickThrough(None);
    let mut last = Instant::now();
    let (mut t_wins, mut t_slow) = (0.0f64, 0.0f64);
    let mut front = Front::default();
    let mut shown = false;
    let mut started = false;
    let mut old_pos = (i32::MIN, i32::MIN);
    let mut old_size = (0, 0);
    let mut old_frame = (String::new(), 0, false, 0);
    let mut old_say: Option<(String, i32, bool)> = None;
    let mut old_cursor = (0.0, 0.0);
    let mut loose = 0.0;
    let mut t_ai = 0.0f64;
    let mut t_shape = 0.0f64;
    let mut settle = 0.0f64;
    let mut monitors: Vec<Monitor> = Vec::new();
    let mut seen: Vec<Seen> = Vec::new();
    let mut game: Option<f64> = None;
    let mut old_shape = (0, 100, 100);
    let mut on_window = None;
    let mover = Mover::new(&win);
    let mut ears: Option<Ears> = None;
    let mut calls = CallWatch::default();
    let mut asked = false;

    // Wait for the page, so his first words are not lost.
    let born = Instant::now();
    while !g.lock().ready && born.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(30));
    }

    loop {
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        t_wins -= dt;
        t_slow -= dt;
        t_ai -= dt;

        // Things that change slowly.
        let slow = t_slow <= 0.0;
        if slow {
            t_slow = 1.0;
            front = eyes.front();
        }
        if slow {
            let main = app.primary_monitor().ok().flatten().map(|m| *m.position());
            let mut v: Vec<_> = app.available_monitors().unwrap_or_default();
            v.sort_by_key(|m| Some(*m.position()) != main);
            monitors = v
                .iter()
                .map(|m| {
                    let a = m.work_area();
                    let (x, y) = (f64::from(a.position.x), f64::from(a.position.y));
                    Monitor {
                        area: Rect::new(x, y, x + f64::from(a.size.width), y + f64::from(a.size.height)),
                        scale: m.scale_factor(),
                    }
                })
                .collect();
            // For testing without a second monitor: act as if there is one on the right.
            #[cfg(debug_assertions)]
            if std::env::var_os("GRUMBLE_TWO_SCREENS").is_some() && monitors.len() == 1 {
                let (a, scale) = (monitors[0].area, monitors[0].scale);
                monitors.push(Monitor { area: Rect::new(a.r, a.t, a.r + (a.r - a.l), a.b), scale });
            }
        }
        if t_wins <= 0.0 {
            seen = eyes.windows();
            t_wins = 0.2;
        } else if let Some(id) = on_window {
            // Follow the one he is on more closely, so he can ride along.
            match (seen.iter_mut().find(|s| s.win.id == id), eyes.window(id)) {
                (Some(s), Some(r)) => s.win.rect = r,
                _ => t_wins = 0.0,
            }
        }
        if monitors.is_empty() {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let cursor = eyes.cursor();

        let mut guard = g.lock();
        let i = &mut *guard;
        // Use the scale of the monitor he is on.
        // He can also be a bit outside of it, like high in the air.
        let far = |m: &Monitor| m.area.distance(i.brain.x, i.brain.y - 1.0);
        let here = monitors.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(&monitors[0]);
        i.world.scale = here.scale;
        // Leave monitors with a fullscreen game alone, if he is asked to.
        let taken = |m: &Monitor| i.settings.hide_in_fullscreen && m.is_taken(&seen);
        let free: Vec<Rect> = monitors.iter().filter(|m| !taken(m)).map(|m| m.area).collect();
        let zoom = i.settings.zoom();
        i.world.size = BODY * zoom * i.world.scale;
        i.world.can_climb = !g.wayland;
        i.world.can_steal = !g.wayland && i.settings.steal_mouse;

        // With no free monitor left, he hides.
        let hide = i.behave || free.is_empty();
        if !free.is_empty() {
            i.world.areas = free;
        }
        if hide {
            // Finish being held first, so he never gets stuck to the mouse.
            i.brain.drop(&i.world, &i.pack);
            drop(guard);
            if shown {
                let _ = win.hide();
                shown = false;
            }
            std::thread::sleep(Duration::from_millis(400));
            last = Instant::now();
            continue;
        }

        i.world.wins = seen.iter().map(|s| s.win).collect();
        i.world.bouncy = i.settings.bouncy;
        // Where is the game? A fullscreen one stays on, even when another app is in front.
        if !i.settings.react {
            game = None;
        } else if slow {
            if react::is_game(&front) {
                game = front.rect.map(|r| (r.l + r.r) / 2.0);
            } else if !monitors.iter().any(|m| m.is_taken(&seen) && game.is_some_and(|x| x >= m.area.l && x < m.area.r)) {
                game = None;
            }
        }
        i.world.game = game;
        i.world.cursor = cursor.map(|c| c.0);
        i.world.mouse_down = cursor.is_some_and(|c| c.1);
        if !started {
            started = true;
            i.brain.enter(&i.world);
            i.brain.event(Event::Hello, &i.pack);
            #[cfg(debug_assertions)]
            if std::env::var_os("GRUMBLE_THIEF").is_some() {
                i.brain.itch();
            }
        }

        // React to what the user is doing.
        let at = i.world.cursor.unwrap_or_default();
        let mouse_used = at != old_cursor || i.world.mouse_down || i.brain.push_cursor.is_some();
        old_cursor = at;
        let idle = eyes.idle_ms();
        let quick = senses.quick(dt, idle, mouse_used);
        let clock = eyes.clock();
        i.brain.time_text = react::say_time(clock);
        let news = std::mem::take(&mut i.ai_news);
        if i.settings.watch_ai {
            let mut ai: Vec<Event> = news.iter().filter_map(|n| senses.ai.tell(n)).collect();
            if t_ai <= 0.0 {
                let touching = react::watch_ai(&front.app) && idle.is_some_and(|ms| ms < 2500);
                ai.extend(senses.ai.look(2.0 - t_ai, &eyes.cpu(react::watch_ai), touching));
                t_ai = 2.0;
            }
            for e in ai {
                i.brain.event(e, &i.pack);
            }
        }
        i.world.ai_busy = i.settings.watch_ai && senses.ai.busy;
        let slow_event = if slow { senses.slow(&front, eyes.battery(), clock, i.world.wins.len()) } else { None };
        if i.settings.react {
            for e in quick.into_iter().chain(slow_event) {
                i.brain.event(e, &i.pack);
            }
        }

        // Discord calls, only after a yes.
        if i.settings.discord == Some(true) {
            let now = ears.get_or_insert_with(Ears::open).now();
            if let Some(e) = calls.look(dt, now) {
                i.brain.event(e, &i.pack);
            }
        } else if ears.take().is_some() {
            calls = CallWatch::default();
        }
        (i.world.in_call, i.world.sharing) = (calls.in_call(), calls.sharing());
        // Ask once, when Discord is open. On Wayland the buttons would not get clicks, so
        // there it can only be turned on in the menu.
        if slow && !asked && !g.wayland && i.settings.react && i.settings.discord.is_none() && call::is_discord(&front.app) {
            let text = i.pack.lines("ask_discord").first().cloned().unwrap_or_default();
            asked = i.brain.ask(&text, &i.world, TALK_H * i.world.scale);
        }

        // If the mouse button came up without us hearing about it, let him go.
        loose = if i.brain.is_held() && !i.world.mouse_down { loose + dt } else { 0.0 };
        if loose > 0.12 {
            i.brain.drop(&i.world, &i.pack);
        }

        i.brain.tick(dt, &i.world, &i.pack);
        if let Some((x, y)) = i.brain.push_cursor {
            eyes.move_cursor(x, y);
            old_cursor = (x.trunc(), y.trunc());
        }

        // Work out what to show.
        let (s, size) = (i.world.scale, i.world.size);
        let (name, n) = i.brain.frame(&i.pack);
        let left = i.brain.x - size / 2.0;
        let top = i.brain.y - size * i.pack.feet();
        let on_him = i.brain.is_held()
            || g.wayland
            || i.world.cursor.is_some_and(|c| {
                if i.brain.turned() {
                    // Good enough while he spins: a circle around his middle.
                    return (c.0 - i.brain.x).hypot(c.1 - i.brain.y + size * brain::MIDDLE) < size * 0.36;
                }
                let u = (c.0 - left) / size;
                i.pack.solid(&name, n, if i.brain.right { u } else { 1.0 - u }, (c.1 - top) / size)
            });
        let win_w = WIN_W.max(BODY * zoom) * s;
        let win_size = (win_w.round() as u32, ((BODY * zoom * (1.0 + UNDER) + TALK_H) * s).round() as u32);
        let pos = ((i.brain.x - win_w / 2.0).round() as i32, (top - TALK_H * s).round() as i32);
        let say = i.brain.bubble.as_ref().map(|b| {
            // Slide the bubble sideways if it would leave the screen.
            let a = i.world.nearest_area(i.brain.x, i.brain.y - 1.0).unwrap_or(i.world.areas[0]);
            let half = 118.0 * s;
            let x = i.brain.x.clamp(a.l + half, (a.r - half).max(a.l + half));
            (b.text.clone(), ((x - i.brain.x) / s).round() as i32, b.ask)
        });
        // While he asks something, his bubble can be clicked too.
        let on_him = on_him
            || i.world.cursor.zip(say.as_ref().filter(|b| b.2)).is_some_and(|(c, b)| {
                (c.0 - i.brain.x - f64::from(b.1) * s).abs() < 116.0 * s && c.1 < top + 4.0 * s && c.1 > top - TALK_H * s
            });
        let frame = (name, n, i.brain.right, i.pack_no);
        let (angle, wide, tall) = i.brain.shape();
        let shape = (angle.round() as i32, (wide * 100.0).round() as i32, (tall * 100.0).round() as i32);
        let wait = i.brain.next_tick_ms();
        on_window = i.brain.on_window();
        drop(guard);

        if win_size != old_size {
            old_size = win_size;
            t_shape = 0.0;
            let _ = win.set_size(PhysicalSize::new(win_size.0, win_size.1));
            settle = 0.7;
        } else if slow && mover.wrong_size(win_size) {
            settle = 0.1;
        }
        // The system may move or resize a window when it shows up or changes screens, so
        // insist for a moment.
        settle -= dt;
        if pos != old_pos || settle > 0.0 {
            old_pos = pos;
            mover.go(&win, pos, win_size);
        }
        if frame != old_frame {
            let _ = win.emit("frame", (&frame.0, frame.1, frame.2));
            old_frame = frame;
        }
        if shape != old_shape {
            old_shape = shape;
            let _ = win.emit("shape", shape);
        }
        if say != old_say {
            let _ = win.emit("say", &say);
            old_say = say;
        }
        if !shown {
            shown = true;
            settle = 0.7;
            let _ = win.show();
            through = ClickThrough(None);
        }
        through.set(&win, !on_him);
        if g.wayland && t_shape <= 0.0 {
            t_shape = f64::MAX;
            only_body_clicks(&win, BODY * zoom);
        }
        std::thread::sleep(Duration::from_millis(wait).saturating_sub(last.elapsed()));
    }
}

/// `true` when the desktop is Wayland. He then runs through XWayland, because plain
/// Wayland does not let an app choose where its window goes.
fn prepare_linux() -> bool {
    #[cfg(target_os = "linux")]
    {
        // Saves memory, and avoids blank windows on some graphics cards.
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        std::env::set_var("GDK_BACKEND", "x11");
        std::env::var_os("WAYLAND_DISPLAY").is_some()
    }
    #[cfg(not(target_os = "linux"))]
    false
}

pub fn run() {
    let wayland = prepare_linux();
    tauri::Builder::default()
        // Starting him twice wakes him up if he was told to behave.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(word) = ai_word(&args) {
                app.state::<Grumble>().lock().ai_news.push(word);
            } else if app.state::<Grumble>().lock().behave {
                on_menu(app, "behave");
            }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .register_uri_scheme_protocol("gremlin", |ctx, req| {
            // Addresses look like /3~walk~0: pack number, move, frame.
            let path = req.uri().path().trim_start_matches('/').replace("%7E", "~");
            let mut parts = path.split('~').skip(1);
            let png = (|| {
                let (name, i) = (parts.next()?, parts.next()?.parse().ok()?);
                ctx.app_handle().state::<Grumble>().lock().pack.png(name, i).map(<[u8]>::to_vec)
            })();
            let r = tauri::http::Response::builder();
            match png {
                Some(b) => r.header("Content-Type", "image/png").body(b),
                None => r.status(404).body(Vec::new()),
            }
            .expect("simple response")
        })
        .invoke_handler(tauri::generate_handler![ready, answer, grab, drop_him, open_menu])
        .on_menu_event(|app, e| on_menu(app, e.id().as_ref()))
        .setup(move |app| {
            // `grumble --ai done` only passes on news. It never starts him.
            if ai_word(&std::env::args().collect::<Vec<_>>()).is_some() {
                std::process::exit(0);
            }
            let dir = app.path().app_config_dir()?;
            let mut settings = Settings::load(&dir);
            let pack = pack::load(&settings.pack, &dir.join("packs")).or_else(|why| {
                eprintln!("Could not load {}: {why}", settings.pack);
                settings.pack = Settings::default().pack;
                pack::built_in(&settings.pack)
            })?;
            let g = Grumble {
                inner: Arc::new(Mutex::new(Inner {
                    brain: Brain::new(fastrand::u64(..)),
                    pack,
                    pack_no: 1,
                    settings,
                    behave: false,
                    ready: false,
                    ai_news: Vec::new(),
                    world: World::default(),
                })),
                dir,
                wayland,
            };
            app.manage(g.clone());

            let win = WebviewWindowBuilder::new(app, "gremlin", WebviewUrl::App("index.html".into()))
                .title("Grumble")
                .inner_size(WIN_W, BODY * (1.0 + UNDER) + TALK_H)
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .always_on_top(true)
                .visible_on_all_workspaces(true)
                .skip_taskbar(true)
                .resizable(false)
                .focused(false)
                .focusable(false)
                .visible(false)
                .build()?;
            #[cfg(target_os = "linux")]
            {
                use gtk::prelude::*;
                // Panels may sit anywhere and stay on top. Normal windows get pushed around.
                if let Ok(w) = win.gtk_window() {
                    w.set_type_hint(gtk::gdk::WindowTypeHint::Dock);
                }
            }

            let handle = app.handle().clone();
            // On Linux the tray needs an extra system library. Without it he still has
            // the same menu on a right click, so a missing tray is not a problem.
            let tray = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                TrayIconBuilder::with_id("tray")
                    .icon(tauri::include_image!("icons/32x32.png"))
                    .tooltip("Grumble")
                    .menu(&build_menu(&handle)?)
                    .build(&handle)
            }));
            if !matches!(tray, Ok(Ok(_))) {
                eprintln!("No tray icon here. Right click Grumble for his menu.");
            }
            std::thread::spawn(move || live(handle, g, win));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Grumble could not start");
}
