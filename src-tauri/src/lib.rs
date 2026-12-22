mod brain;
mod pack;
mod platform;
mod react;
mod settings;

use brain::{Brain, Event, Rect, World};
use pack::Pack;
use platform::{Desktop, Eyes, Front};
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

struct Inner {
    brain: Brain,
    pack: Pack,
    /// Goes up when the pack changes, so old pictures are not reused.
    pack_no: u32,
    settings: Settings,
    behave: bool,
    /// The page that draws him has loaded.
    ready: bool,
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
    moves: Vec<(String, usize)>,
}

fn look(i: &Inner) -> Look {
    Look {
        no: i.pack_no,
        body: BODY * i.settings.zoom(),
        moves: i.pack.moves().map(|(k, m)| (k.clone(), m.frames)).collect(),
    }
}

#[tauri::command]
fn ready(g: tauri::State<Grumble>) -> Look {
    let mut i = g.lock();
    i.ready = true;
    look(&i)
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

#[tauri::command]
fn open_menu(window: tauri::Window, app: AppHandle) {
    if let Ok(m) = build_menu(&app) {
        let _ = m.popup(window);
    }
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
    menu.append(&check("fullscreen", "Hide in fullscreen games", s.hide_in_fullscreen)?)?;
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
    // Rebuild the menu so the check marks match.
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
    let mut old_say: Option<(String, i32)> = None;
    let mut old_cursor = (0.0, 0.0);
    let mut loose = 0.0;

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

        // Things that change slowly.
        let slow = t_slow <= 0.0;
        if slow {
            t_slow = 1.0;
            front = eyes.front();
        }
        let areas: Option<Vec<(Rect, f64)>> = slow.then(|| {
            let main = app.primary_monitor().ok().flatten().map(|m| *m.position());
            let mut v: Vec<_> = app.available_monitors().unwrap_or_default();
            v.sort_by_key(|m| Some(*m.position()) != main);
            v.iter()
                .map(|m| {
                    let a = m.work_area();
                    let (x, y) = (f64::from(a.position.x), f64::from(a.position.y));
                    (Rect::new(x, y, x + f64::from(a.size.width), y + f64::from(a.size.height)), m.scale_factor())
                })
                .collect()
        });
        let cursor = eyes.cursor();

        let mut guard = g.lock();
        let i = &mut *guard;
        if let Some(areas) = areas.filter(|a| !a.is_empty()) {
            // Use the scale of the monitor he is on.
            let here = areas.iter().find(|(r, _)| r.has(i.brain.x, i.brain.y - 1.0)).unwrap_or(&areas[0]);
            i.world.scale = here.1;
            i.world.areas = areas.iter().map(|a| a.0).collect();
        }
        if i.world.areas.is_empty() {
            drop(guard);
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let zoom = i.settings.zoom();
        i.world.size = BODY * zoom * i.world.scale;
        i.world.can_climb = !g.wayland;
        i.world.can_steal = !g.wayland && i.settings.steal_mouse;

        let hide = i.behave || (i.settings.hide_in_fullscreen && front.fullscreen);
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

        if t_wins <= 0.0 && !g.wayland {
            i.world.wins = eyes.windows();
            // Look more often while he stands on a window, so he can ride along.
            t_wins = if i.brain.on_window() { 0.0 } else { 0.2 };
        }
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
        let quick = senses.quick(dt, eyes.idle_ms(), mouse_used);
        let slow_event = if slow { senses.slow(&front, eyes.battery(), eyes.hour(), i.world.wins.len()) } else { None };
        if i.settings.react {
            for e in quick.into_iter().chain(slow_event) {
                i.brain.event(e, &i.pack);
            }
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
                let u = (c.0 - left) / size;
                i.pack.solid(&name, n, if i.brain.right { u } else { 1.0 - u }, (c.1 - top) / size)
            });
        let win_w = WIN_W.max(BODY * zoom) * s;
        let win_size = (win_w.round() as u32, ((BODY * zoom + TALK_H) * s).round() as u32);
        let pos = ((i.brain.x - win_w / 2.0).round() as i32, (top - TALK_H * s).round() as i32);
        let say = i.brain.bubble.as_ref().map(|b| {
            // Slide the bubble sideways if it would leave the screen.
            let a = i.world.nearest_area(i.brain.x, i.brain.y - 1.0).unwrap_or(i.world.areas[0]);
            let half = 118.0 * s;
            let x = i.brain.x.clamp(a.l + half, (a.r - half).max(a.l + half));
            (b.text.clone(), ((x - i.brain.x) / s).round() as i32)
        });
        let frame = (name, n, i.brain.right, i.pack_no);
        let wait = i.brain.next_tick_ms();
        drop(guard);

        if win_size != old_size {
            old_size = win_size;
            let _ = win.set_size(PhysicalSize::new(win_size.0, win_size.1));
        }
        if pos != old_pos {
            old_pos = pos;
            let _ = win.set_position(PhysicalPosition::new(pos.0, pos.1));
        }
        if frame != old_frame {
            let _ = win.emit("frame", (&frame.0, frame.1, frame.2));
            old_frame = frame;
        }
        if say != old_say {
            let _ = win.emit("say", &say);
            old_say = say;
        }
        if !shown {
            shown = true;
            let _ = win.show();
            through = ClickThrough(None);
        }
        through.set(&win, !on_him);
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
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if app.state::<Grumble>().lock().behave {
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
        .invoke_handler(tauri::generate_handler![ready, grab, drop_him, open_menu])
        .on_menu_event(|app, e| on_menu(app, e.id().as_ref()))
        .setup(move |app| {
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
                    world: World::default(),
                })),
                dir,
                wayland,
            };
            app.manage(g.clone());

            let win = WebviewWindowBuilder::new(app, "gremlin", WebviewUrl::App("index.html".into()))
                .title("Grumble")
                .inner_size(WIN_W, BODY + TALK_H)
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
