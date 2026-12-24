mod brain;
mod duo;
mod food;
mod gift;
mod home;
mod call;
mod pack;
mod pictures;
mod platform;
mod react;
mod settings;

use brain::{Event, Rect, World};
use duo::Duo;
use food::Memory;
use home::{Gremlin, Home, BODY};
use call::CallWatch;
use pictures::Card;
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
use tauri_plugin_dialog::DialogExt;

const WIN_W: f64 = 372.0;
const TALK_H: f64 = 92.0;
/// Room under his feet, so nothing is cut off while he spins.
const UNDER: f64 = 0.2;

/// The windows they live in.
const LABELS: [&str; 2] = ["gremlin", "gremlin2"];

#[derive(Clone)]
struct Grumble {
    inner: Arc<Mutex<Home>>,
    dir: PathBuf,
    /// What is on the picture he brings, for the page that draws it.
    card: Arc<Mutex<Option<Card>>>,
    /// On Wayland he may only walk along the bottom.
    wayland: bool,
}

impl Grumble {
    fn lock(&self) -> MutexGuard<'_, Home> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn card(&self) -> MutexGuard<'_, Option<Card>> {
        self.card.lock().unwrap_or_else(|e| e.into_inner())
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
    /// Name, how many pictures, and where a hat goes in them.
    moves: Vec<(String, usize, Vec<[f64; 3]>)>,
    /// The hat he wears, and how wide it is.
    hat: Option<(String, f64)>,
}

fn look(g: &Gremlin, s: &Settings) -> Look {
    Look {
        no: g.pack_no,
        body: BODY * s.zoom(),
        feet: g.pack.feet(),
        under: UNDER,
        middle: brain::MIDDLE,
        moves: g.pack.moves().map(|(k, m)| (k.clone(), m.frames, (0..m.frames).filter_map(|i| m.hat(i)).collect())).collect(),
        hat: pack::HATS.iter().find(|h| h.0 == s.hat).map(|h| (h.0.into(), g.pack.hat_size)),
    }
}

/// Which gremlin lives in this window?
fn index(window: &tauri::Window, i: &Home) -> Option<usize> {
    LABELS.iter().position(|l| *l == window.label()).filter(|n| *n < i.gremlins.len())
}

#[tauri::command]
fn ready(window: tauri::Window, g: tauri::State<Grumble>) -> Option<Look> {
    let i = &mut *g.lock();
    let n = index(&window, i)?;
    i.gremlins[n].ready = true;
    Some(look(&i.gremlins[n], &i.settings))
}

/// What the snack window shows: the snack, bites taken, which way, and its size.
type SnackLook = (&'static str, usize, bool, f64);

fn snack_look(i: &Home) -> Option<SnackLook> {
    i.snack.as_ref().map(|s| (s.food, s.bites, s.right, food::SNACK * i.settings.zoom()))
}

#[tauri::command]
fn snack(g: tauri::State<Grumble>) -> Option<SnackLook> {
    let i = &mut *g.lock();
    i.plate_ready = true;
    snack_look(i)
}

/// What is on the picture in the picture window.
#[tauri::command]
fn gift(g: tauri::State<Grumble>) -> Option<Card> {
    g.card().clone()
}

/// The mouse took the picture, or let go of it.
#[tauri::command]
fn hold_gift(g: tauri::State<Grumble>, held: bool) {
    if let Some(gift) = g.lock().gift.as_mut().filter(|g| g.here) {
        gift.held = held;
    }
}

#[tauri::command]
fn close_gift(g: tauri::State<Grumble>) {
    g.lock().gift = None;
}

/// The Yes or No button was clicked.
#[tauri::command]
fn answer(app: AppHandle, g: tauri::State<Grumble>, yes: bool) {
    {
        let i = &mut *g.lock();
        let Some(him) = i.gremlins.iter_mut().find(|g| g.brain.asking()) else { return };
        i.settings.discord = Some(yes);
        i.settings.save(&g.dir);
        him.brain.answered(&him.pack, if yes { "yes" } else { "no" });
    }
    refresh_tray(&app);
}

#[tauri::command]
fn grab(window: tauri::Window, g: tauri::State<Grumble>) {
    let i = &mut *g.lock();
    if let Some(n) = index(&window, i) {
        let him = &mut i.gremlins[n];
        him.brain.grab(&him.pack);
    }
}

#[tauri::command]
fn drop_him(window: tauri::Window, g: tauri::State<Grumble>) {
    let i = &mut *g.lock();
    if let Some(n) = index(&window, i) {
        i.world_of(n);
        let him = &mut i.gremlins[n];
        him.brain.drop(&i.world, &him.pack);
    }
}

/// The menu waits until it is closed. If it did that inside the page's own call, the page
/// and the app could end up waiting for each other, so `async` moves it out of there first.
#[tauri::command]
async fn open_menu(window: tauri::Window, app: AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let open = move || {
            if let Ok(m) = build_menu(&a) {
                let _ = m.popup(window);
            }
        };
        #[cfg(windows)]
        platform::soon(open);
        #[cfg(not(windows))]
        open();
    });
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let g = app.state::<Grumble>();
    let (s, behave, lives) = {
        let i = g.lock();
        (i.settings.clone(), i.behave, i.status())
    };
    let check = |id: &str, text: &str, on: bool| CheckMenuItem::with_id(app, id, text, true, on, None::<&str>);
    let packs = Submenu::with_id(app, "packs", "Gremlin", true)?;
    for (id, name) in pack::list(&g.packs_dir()) {
        packs.append(&check(&format!("pack:{id}"), &name, id == s.pack)?)?;
    }
    packs.append(&PredefinedMenuItem::separator(app)?)?;
    packs.append(&MenuItem::with_id(app, "folder", "Add your own...", true, None::<&str>)?)?;
    let second = Submenu::with_id(app, "seconds", "Second gremlin", true)?;
    second.append(&check("second:", "Nobody", s.second.is_empty())?)?;
    second.append(&check("second:same", "Same as the first", s.second == "same")?)?;
    second.append(&PredefinedMenuItem::separator(app)?)?;
    for (id, name) in pack::list(&g.packs_dir()) {
        second.append(&check(&format!("second:{id}"), &name, id == s.second)?)?;
    }
    let feed = Submenu::with_id(app, "feeds", "Feed", !behave)?;
    for (id, name) in food::FOODS {
        feed.append(&MenuItem::with_id(app, format!("feed:{id}"), name, true, None::<&str>)?)?;
    }
    let size = Submenu::with_id(app, "sizes", "Size", true)?;
    for (id, name) in [("small", "Small"), ("normal", "Normal"), ("big", "Big")] {
        size.append(&check(&format!("size:{id}"), name, id == s.size)?)?;
    }
    let hats = Submenu::with_id(app, "hats", "Hat", true)?;
    hats.append(&check("hat:", "No hat", s.hat.is_empty())?)?;
    hats.append(&PredefinedMenuItem::separator(app)?)?;
    for (id, name) in pack::HATS {
        hats.append(&check(&format!("hat:{id}"), name, id == s.hat)?)?;
    }
    let photos = pictures::photos(&g.dir).len();
    let art = Submenu::with_id(app, "art", "Pictures", true)?;
    art.append(&check("pictures", "Let him bring pictures", s.pictures)?)?;
    art.append(&MenuItem::with_id(app, "bring", "Bring one now", s.pictures && !behave, None::<&str>)?)?;
    art.append(&PredefinedMenuItem::separator(app)?)?;
    art.append(&MenuItem::with_id(app, "photos", "Give him photos...", s.pictures && photos < pictures::MOST, None::<&str>)?)?;
    let away = if photos == 0 { "He has no photos".into() } else { format!("Take his photos away ({photos})") };
    art.append(&MenuItem::with_id(app, "no_photos", away, photos > 0, None::<&str>)?)?;
    let menu = Menu::new(app)?;
    for line in lives {
        menu.append(&MenuItem::new(app, line, false, None::<&str>)?)?;
    }
    menu.append(&feed)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&check("behave", "Behave (hide)", behave)?)?;
    menu.append(&packs)?;
    menu.append(&second)?;
    menu.append(&hats)?;
    menu.append(&size)?;
    menu.append(&art)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    if !g.wayland {
        menu.append(&check("steal", "Steal the mouse", s.steal_mouse)?)?;
        menu.append(&check("drag", "Drag my windows", s.drag_windows)?)?;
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
        "quit" => {
            let i = &mut *g.lock();
            i.remember();
            i.memory.save(&g.dir);
            return app.exit(0);
        }
        "folder" => {
            let dir = g.packs_dir();
            let _ = std::fs::create_dir_all(&dir);
            // Written every time, so it fits this version.
            let _ = std::fs::write(dir.join("HOW TO MAKE A PACK.txt"), include_str!("../../docs/make-a-pack.md"));
            // A plain guy to draw over. It is a zip, so he is not in the list until it is unpacked.
            let guy = dir.join("Template Guy.zip");
            if !guy.exists() {
                let _ = std::fs::write(guy, include_bytes!("../../docs/template-guy.zip"));
            }
            let _ = tauri_plugin_opener::open_path(dir, None::<&str>);
        }
        "photos" => pick_photos(app),
        "no_photos" => pictures::forget(&g.dir),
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
                        for n in 0..i.gremlins.len() {
                            i.world_of(n);
                            i.gremlins[n].brain.enter(&i.world);
                        }
                    }
                }
                "steal" => i.settings.steal_mouse = !i.settings.steal_mouse,
                "drag" => i.settings.drag_windows = !i.settings.drag_windows,
                "react" => i.settings.react = !i.settings.react,
                "ai" => i.settings.watch_ai = !i.settings.watch_ai,
                "discord" => {
                    i.settings.discord = Some(i.settings.discord != Some(true));
                    for g in i.gremlins.iter_mut().filter(|g| g.brain.asking()) {
                        g.brain.bubble = None;
                    }
                }
                "bouncy" => i.settings.bouncy = !i.settings.bouncy,
                "pictures" => {
                    i.settings.pictures = !i.settings.pictures;
                    i.gift = None;
                }
                "bring" => {
                    i.bring_now = true;
                    return;
                }
                "fullscreen" => i.settings.hide_in_fullscreen = !i.settings.hide_in_fullscreen,
                _ => {
                    if let Some(size) = id.strip_prefix("size:") {
                        i.settings.size = size.into();
                    } else if let Some(hat) = id.strip_prefix("hat:") {
                        i.set_hat(hat);
                    } else if let Some(food) = id.strip_prefix("feed:") {
                        i.order(food);
                        return;
                    } else if let Some(p) = id.strip_prefix("pack:") {
                        i.set_first(p, &g.packs_dir());
                    } else if let Some(p) = id.strip_prefix("second:") {
                        i.set_second(p, &g.packs_dir());
                    }
                    i.memory.save(&g.dir);
                    for (him, label) in i.gremlins.iter().zip(LABELS) {
                        let _ = app.emit_to(label, "look", look(him, &i.settings));
                    }
                }
            }
            i.settings.save(&g.dir);
        }
    }
    refresh_tray(app);
}

/// The user picks photos for him, and he keeps small copies.
fn pick_photos(app: &AppHandle) {
    let a = app.clone();
    app.dialog().file().set_title("Pick photos for Grumble").add_filter("Photos", &pictures::KINDS).pick_files(move |picked| {
        let Some(picked) = picked else { return };
        // Copying big photos takes a while, so do it out of the way.
        std::thread::spawn(move || {
            let g = a.state::<Grumble>().inner().clone();
            let room = pictures::MOST.saturating_sub(pictures::photos(&g.dir).len());
            let all = picked.len();
            let done = picked.into_iter().take(room).filter_map(|p| p.into_path().ok()).filter(|p| pictures::keep(&g.dir, p).is_ok()).count();
            let say = match done {
                0 => "I can't read that. Got a normal photo?".into(),
                _ if done < all => format!("I took {done} of them. The rest didn't fit or didn't work."),
                1 => "One photo. Mine now.".into(),
                _ => format!("{done} photos. Mine now."),
            };
            g.lock().gremlins[0].brain.shout(say);
            refresh_tray(&a);
        });
    });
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
    /// Did the system move or resize him behind our back? Games, a screen that wakes up and
    /// the taskbar can do that, and it would leave him under the floor while he sits still.
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn is_off(&self, pos: (i32, i32), size: (u32, u32)) -> bool {
        #[cfg(windows)]
        return self.handle.and_then(platform::place_of_window).is_some_and(|real| real != (pos, size));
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

/// What to show of one gremlin right now.
struct Shot {
    id: u32,
    pos: (i32, i32),
    size: (u32, u32),
    /// Move, picture number, looking right, and which pack.
    frame: (String, usize, bool, u32),
    /// Turned by this many degrees, and wide and tall in percent.
    shape: (i32, i32, i32),
    /// The words, how far to slide the bubble, and if it is a question.
    say: Option<(String, i32, bool)>,
    /// The mouse is on him, so he should get the clicks.
    on_him: bool,
}

fn shot(him: &Gremlin, w: &World, zoom: f64, wayland: bool) -> Shot {
    let (s, size, b) = (w.scale, w.size, &him.brain);
    let (name, n) = b.frame(&him.pack);
    let left = b.x - size / 2.0;
    let top = b.y - size * him.pack.feet();
    let on_him = b.is_held()
        || wayland
        || w.cursor.is_some_and(|c| {
            if b.turned() {
                // Good enough while he spins: a circle around his middle.
                return (c.0 - b.x).hypot(c.1 - b.y + size * brain::MIDDLE) < size * 0.36;
            }
            let u = (c.0 - left) / size;
            him.pack.solid(&name, n, if b.right { u } else { 1.0 - u }, (c.1 - top) / size)
        });
    let win_w = WIN_W.max(BODY * zoom) * s;
    let say = b.bubble.as_ref().map(|talk| {
        // Slide the bubble sideways if it would leave the screen.
        let a = w.nearest_area(b.x, b.y - 1.0).unwrap_or(w.areas[0]);
        let half = 118.0 * s;
        let x = b.x.clamp(a.l + half, (a.r - half).max(a.l + half));
        (talk.text.clone(), ((x - b.x) / s).round() as i32, talk.ask)
    });
    // While he asks something, his bubble can be clicked too.
    let on_him = on_him
        || w.cursor.zip(say.as_ref().filter(|t| t.2)).is_some_and(|(c, t)| {
            (c.0 - b.x - f64::from(t.1) * s).abs() < 116.0 * s && c.1 < top + 4.0 * s && c.1 > top - TALK_H * s
        });
    let (angle, wide, tall) = b.shape();
    Shot {
        id: him.id,
        pos: ((b.x - win_w / 2.0).round() as i32, (top - TALK_H * s).round() as i32),
        size: (win_w.round() as u32, ((BODY * zoom * (1.0 + UNDER) + TALK_H) * s).round() as u32),
        frame: (name, n, b.right, him.pack_no),
        shape: (angle.round() as i32, (wide * 100.0).round() as i32, (tall * 100.0).round() as i32),
        say,
        on_him,
    }
}

/// A see-through window on top of everything.
fn open_window(app: &AppHandle, label: &str, page: &str, (wide, tall): (f64, f64)) -> Option<WebviewWindow> {
    let win = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title("Grumble")
        .inner_size(wide, tall)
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
        .build()
        .ok()?;
    #[cfg(target_os = "linux")]
    {
        // Panels may sit anywhere and stay on top. Normal windows get pushed around.
        let w = win.clone();
        let _ = win.run_on_main_thread(move || {
            use gtk::prelude::*;
            if let Ok(w) = w.gtk_window() {
                w.set_type_hint(gtk::gdk::WindowTypeHint::Dock);
            }
        });
    }
    Some(win)
}

/// One window, and what it showed last. Only changes are sent.
struct View {
    id: u32,
    label: &'static str,
    win: WebviewWindow,
    mover: Mover,
    through: ClickThrough,
    born: Instant,
    shown: bool,
    pos: (i32, i32),
    size: (u32, u32),
    frame: (String, usize, bool, u32),
    shape: (i32, i32, i32),
    say: Option<(String, i32, bool)>,
    /// Keep putting it in place for this many more seconds.
    settle: f64,
    /// On Wayland the clickable part still has to be set.
    clip: bool,
}

impl View {
    fn open(app: &AppHandle, label: &'static str, page: &str, size: (f64, f64), id: u32) -> Option<Self> {
        let win = open_window(app, label, page, size)?;
        Some(Self {
            id,
            label,
            mover: Mover::new(&win),
            win,
            through: ClickThrough(None),
            born: Instant::now(),
            shown: false,
            pos: (i32::MIN, i32::MIN),
            size: (0, 0),
            frame: Default::default(),
            shape: (0, 100, 100),
            say: None,
            settle: 0.0,
            clip: false,
        })
    }

    fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            let _ = self.win.hide();
        }
    }

    fn place(&mut self, dt: f64, pos: (i32, i32), size: (u32, u32), check: bool) {
        if size != self.size {
            self.size = size;
            self.clip = true;
            let _ = self.win.set_size(PhysicalSize::new(size.0, size.1));
            self.settle = 0.7;
        } else if check && pos == self.pos && self.mover.is_off(pos, size) {
            self.settle = 0.1;
        }
        // The system may move or resize a window when it shows up or changes screens, so
        // insist for a moment.
        self.settle -= dt;
        if pos != self.pos || self.settle > 0.0 {
            self.pos = pos;
            self.mover.go(&self.win, pos, size);
        }
    }

    /// Put it in front of the others that are always on top.
    fn raise(&self) {
        #[cfg(windows)]
        if let Some(h) = self.mover.handle {
            platform::raise(h);
        }
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::*;
            let w = self.win.clone();
            let _ = self.win.run_on_main_thread(move || {
                if let Some(g) = w.gtk_window().ok().and_then(|g| g.window()) {
                    g.raise();
                }
            });
        }
    }

    fn show(&mut self) {
        if !self.shown {
            self.shown = true;
            self.settle = 0.7;
            let _ = self.win.show();
            self.through = ClickThrough(None);
        }
    }

    fn update(&mut self, app: &AppHandle, dt: f64, new: Shot, check: bool) {
        self.place(dt, new.pos, new.size, check);
        if new.frame != self.frame {
            let _ = app.emit_to(self.label, "frame", (&new.frame.0, new.frame.1, new.frame.2));
            self.frame = new.frame;
        }
        if new.shape != self.shape {
            self.shape = new.shape;
            let _ = app.emit_to(self.label, "shape", new.shape);
        }
        if new.say != self.say {
            let _ = app.emit_to(self.label, "say", &new.say);
            self.say = new.say;
        }
        self.show();
        self.through.set(&self.win, !new.on_him);
    }
}

/// The snack window is wider than a snack, because Windows does not like tiny windows.
/// `ui/snack.js` and `ui/style.css` count on these numbers.
const SNACK_WIN: (f64, f64) = (160.0, 80.0);
/// Close it when nobody was fed for this long.
const SNACK_REST: f64 = 60.0;

/// Seconds until he brings the next picture.
fn next_picture() -> f64 {
    240.0 + 300.0 * fastrand::f64()
}

fn monitors_now(app: &AppHandle) -> Vec<Monitor> {
    let main = app.primary_monitor().ok().flatten().map(|m| *m.position());
    let mut v: Vec<_> = app.available_monitors().unwrap_or_default();
    v.sort_by_key(|m| Some(*m.position()) != main);
    #[allow(unused_mut)]
    let mut out: Vec<Monitor> = v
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
    if std::env::var_os("GRUMBLE_TWO_SCREENS").is_some() && out.len() == 1 {
        let (a, scale) = (out[0].area, out[0].scale);
        out.push(Monitor { area: Rect::new(a.r, a.t, a.r + (a.r - a.l), a.b), scale });
    }
    out
}

/// The scale of the monitor at this spot. It can also be a bit outside, like high in the air.
fn scale_at(monitors: &[Monitor], x: f64, y: f64) -> f64 {
    let far = |m: &Monitor| m.area.distance(x, y);
    monitors.iter().min_by(|a, b| far(a).total_cmp(&far(b))).map_or(1.0, |m| m.scale)
}

fn live(app: &AppHandle, g: &Grumble) {
    let Some(mut eyes) = Desktop::new() else {
        eprintln!("Grumble cannot see this desktop. On Linux he needs X11 or XWayland.");
        return app.exit(1);
    };
    let mut senses = Senses::new();
    let mut last = Instant::now();
    let (mut t_wins, mut t_slow, mut t_ai, mut t_save) = (0.0f64, 0.0f64, 0.0f64, 60.0f64);
    let mut front = Front::default();
    let mut old_cursor = (0.0, 0.0);
    let mut monitors: Vec<Monitor> = Vec::new();
    let mut seen: Vec<Seen> = Vec::new();
    let mut game: Option<f64> = None;
    let mut views: Vec<View> = Vec::new();
    // Windows that are stood on or dragged. Those are followed more closely.
    let mut follow: Vec<u64> = Vec::new();
    let mut loose = [0.0; LABELS.len()];
    let mut duo = Duo::new();
    let mut plate: Option<View> = None;
    let mut old_snack: Option<SnackLook> = None;
    let mut t_plate = 0.0;
    let mut easel: Option<View> = None;
    let mut t_gift = 90.0 + 90.0 * fastrand::f64();
    let mut last_photo: Option<PathBuf> = None;
    #[cfg(debug_assertions)]
    if std::env::var_os("GRUMBLE_ARTIST").is_some() {
        t_gift = 4.0;
    }
    // Where the mouse holds the picture, and if that is a new grab.
    let mut grip: Option<(f64, f64)> = None;
    let mut ears: Option<Ears> = None;
    let mut calls = CallWatch::default();
    let mut asked = false;

    loop {
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        t_wins -= dt;
        t_slow -= dt;
        t_ai -= dt;
        t_save -= dt;

        // Things that change slowly.
        let slow = t_slow <= 0.0;
        if slow {
            t_slow = 1.0;
            front = eyes.front();
            monitors = monitors_now(app);
        }
        if t_wins <= 0.0 {
            seen = eyes.windows();
            t_wins = 0.2;
        } else {
            for id in &follow {
                match (seen.iter_mut().find(|s| s.win.id == *id), eyes.window(*id)) {
                    (Some(s), Some(r)) => s.win.rect = r,
                    _ => t_wins = 0.0,
                }
            }
        }
        if monitors.is_empty() {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }

        // Every gremlin needs a window, and a window without a gremlin has to go.
        let ids: Vec<u32> = g.lock().gremlins.iter().map(|g| g.id).collect();
        for n in (0..views.len()).rev() {
            if ids.get(n) != Some(&views[n].id) {
                let _ = views.remove(n).win.destroy();
            }
        }
        if let Some(id) = ids.get(views.len()) {
            // When the old window is still closing this fails, and the next round tries again.
            let size = (WIN_W, BODY * (1.0 + UNDER) + TALK_H);
            views.extend(View::open(app, LABELS[views.len()], "index.html", size, *id));
        }
        let cursor = eyes.cursor();

        let mut guard = g.lock();
        let i = &mut *guard;
        for him in &mut i.gremlins {
            him.scale = scale_at(&monitors, him.brain.x, him.brain.y - 1.0);
        }
        // Leave monitors with a fullscreen game alone, if he is asked to.
        let taken = |m: &Monitor| i.settings.hide_in_fullscreen && m.is_taken(&seen);
        let any_taken = monitors.iter().any(taken);
        let free: Vec<Rect> = monitors.iter().filter(|m| !taken(m)).map(|m| m.area).collect();
        let zoom = i.settings.zoom();
        i.world.can_climb = !g.wayland;

        // With no free monitor left, he hides.
        let hide = i.behave || free.is_empty();
        if !free.is_empty() {
            i.world.areas = free;
        }
        if hide {
            // Finish being held first, so he never gets stuck to the mouse.
            for n in 0..i.gremlins.len() {
                i.world_of(n);
                let him = &mut i.gremlins[n];
                him.brain.drop(&i.world, &him.pack);
            }
            i.snack = None;
            i.feed.clear();
            i.gift = None;
            drop(guard);
            if let Some(e) = easel.take() {
                let _ = e.win.destroy();
            }
            views.iter_mut().chain(&mut plate).for_each(View::hide);
            std::thread::sleep(Duration::from_millis(400));
            last = Instant::now();
            continue;
        }

        i.world.wins = seen.iter().map(|s| s.win).collect();
        i.world.fixed = seen.iter().filter(|s| s.fixed).map(|s| s.win.id).collect();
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

        // React to what the user is doing.
        let at = i.world.cursor.unwrap_or_default();
        let mouse_used = at != old_cursor || i.world.mouse_down || i.gremlins.iter().any(|g| g.brain.push_cursor.is_some());
        old_cursor = at;
        let idle = eyes.idle_ms();
        let quick = senses.quick(dt, idle, mouse_used);
        let clock = eyes.clock();
        for him in &mut i.gremlins {
            him.brain.time_text = react::say_time(clock);
        }
        let news = std::mem::take(&mut i.ai_news);
        if i.settings.watch_ai {
            let mut ai: Vec<Event> = news.iter().filter_map(|n| senses.ai.tell(n)).collect();
            if t_ai <= 0.0 {
                let touching = react::watch_ai(&front.app) && idle.is_some_and(|ms| ms < 2500);
                ai.extend(senses.ai.look(2.0 - t_ai, &eyes.cpu(react::watch_ai), touching));
                t_ai = 2.0;
            }
            ai.into_iter().for_each(|e| i.tell(e));
        }
        i.world.ai_busy = i.settings.watch_ai && senses.ai.busy;
        let slow_event = if slow { senses.slow(&front, eyes.battery(), clock, i.world.wins.len()) } else { None };
        if i.settings.react {
            quick.into_iter().chain(slow_event).for_each(|e| i.tell(e));
        }

        // Discord calls, only after a yes.
        if i.settings.discord == Some(true) {
            let now = ears.get_or_insert_with(Ears::open).now();
            if let Some(e) = calls.look(dt, now) {
                i.tell(e);
            }
        } else if ears.take().is_some() {
            calls = CallWatch::default();
        }
        (i.world.in_call, i.world.sharing) = (calls.in_call(), calls.sharing());
        // Ask once, when Discord is open. On Wayland the buttons would not get clicks, so
        // there it can only be turned on in the menu.
        if slow && !asked && !g.wayland && i.settings.react && i.settings.discord.is_none() && call::is_discord(&front.app) {
            i.world_of(0);
            let him = &mut i.gremlins[0];
            let text = him.pack.lines("ask_discord").first().cloned().unwrap_or_default();
            asked = him.brain.ask(&text, &i.world, TALK_H * i.world.scale);
        }

        // Now each of them does one step.
        // The mouse belongs to the game, also when he does not react to anything.
        let playing = game.is_some() || react::is_game(&front) || any_taken;
        let hands_off = idle.is_none_or(|ms| ms > 1200);
        let mut shots = Vec::new();
        for (n, view) in views.iter().enumerate() {
            let Some(him) = i.gremlins.get(n).filter(|g| g.id == view.id) else { continue };
            // Wait for the page, so his first words are not lost.
            if !him.ready && view.born.elapsed() < Duration::from_secs(5) {
                continue;
            }
            let thief = i.gremlins.iter().enumerate().any(|(o, g)| o != n && g.brain.is_thief());
            let mover = i.gremlins.iter().enumerate().any(|(o, g)| o != n && g.brain.is_dragging());
            let started = him.brain.is_dragging();
            i.world_of(n);
            i.world.can_steal = !g.wayland && i.settings.steal_mouse && !thief && !playing;
            i.world.can_drag = !g.wayland && i.settings.drag_windows && !mover && !i.world.sharing && game.is_none() && (hands_off || started);
            let him = &mut i.gremlins[n];
            if let Some(topic) = him.greet.take() {
                him.brain.enter(&i.world);
                him.brain.say(&him.pack, topic, true);
                #[cfg(debug_assertions)]
                him.brain.itch(std::env::var_os("GRUMBLE_THIEF").is_some(), std::env::var_os("GRUMBLE_MOVER").is_some());
            }
            // If the mouse button came up without us hearing about it, let him go.
            loose[n] = if him.brain.is_held() && !i.world.mouse_down { loose[n] + dt } else { 0.0 };
            if loose[n] > 0.12 {
                him.brain.drop(&i.world, &him.pack);
            }
            him.brain.tick(dt, &i.world, &him.pack);
            if let Some((x, y)) = him.brain.push_cursor {
                eyes.move_cursor(x, y);
                old_cursor = (x.trunc(), y.trunc());
            }
            if let Some((id, x, y)) = him.brain.push_win {
                eyes.move_window(id, x, y);
            }
            shots.push(shot(him, &i.world, zoom, g.wayland));
        }

        // Snacks. The first one waits until its window is ready.
        let want_plate = plate.is_none() && !i.feed.is_empty();
        if want_plate {
            i.plate_ready = false;
        } else if i.snack.is_none() && plate.as_ref().is_some_and(|p| i.plate_ready || p.born.elapsed() > Duration::from_secs(4)) {
            i.serve();
        }
        if !shots.is_empty() {
            i.together(dt, &mut duo);
        }

        // Pictures. Not while others can see the screen, and not next to a game.
        t_gift -= dt;
        if std::mem::take(&mut i.bring_now) {
            t_gift = 0.0;
        }
        let mut want_easel = None;
        if i.gift.is_none() && easel.is_none() && t_gift <= 0.0 && i.settings.pictures && !shots.is_empty() {
            t_gift = 5.0; // look again soon if he is busy now
            if !i.world.sharing && !any_taken && game.is_none() {
                let who = fastrand::usize(..i.gremlins.len());
                let card = pictures::next(&g.dir, &i.gremlins[who], last_photo.as_deref());
                if i.fetch(card.wide, card.tall) {
                    last_photo = card.file.clone();
                    want_easel = Some((card.wide, card.tall));
                    *g.card() = Some(card);
                }
            }
        }
        if i.world.sharing || any_taken {
            i.gift = None;
        }
        let holding = i.gift.as_ref().is_some_and(|p| p.held);
        if let (true, Some(c)) = (holding, i.world.cursor) {
            let at = i.gift.as_ref().map_or(c, |p| (p.x, p.y));
            let (dx, dy) = *grip.get_or_insert((c.0 - at.0, c.1 - at.1));
            i.move_gift(c.0 - dx, c.1 - dy, i.world.mouse_down);
        } else {
            grip = None;
        }
        let size = g.card().as_ref().map(|c| (c.wide, c.tall));
        if let (Some(p), Some((wide, tall))) = (i.gift.as_mut().filter(|p| p.here), size) {
            // On another screen it can need another size.
            let s = scale_at(&monitors, p.x + p.wide / 2.0, p.y + p.tall / 2.0);
            (p.wide, p.tall) = (wide * s, tall * s);
        }
        let sliding = i.carry(dt) || holding;
        let gift_at = i.gift.as_ref().map(|p| (p.is_away(), p.x, p.y, p.wide, p.tall));

        let snack = snack_look(i);
        let snack_at = i.snack.as_ref().map(|s| (s.x, s.y));

        if t_save <= 0.0 {
            t_save = 60.0;
            i.remember();
            i.memory.save(&g.dir);
        }
        follow = i.gremlins.iter().filter_map(|g| g.brain.on_window()).chain(i.snack.as_ref().and_then(|s| s.ground)).collect();
        follow.extend(i.gremlins.iter().filter_map(|g| g.brain.dragged()));
        follow.sort_unstable();
        follow.dedup();
        let mut wait = i.gremlins.iter().map(|g| g.brain.next_tick_ms()).min().unwrap_or(100);
        if snack.is_some() || sliding {
            wait = wait.min(16);
        }
        // Opening a window waits for the main thread, and that one may want the lock.
        drop(guard);
        if want_plate {
            plate = View::open(app, "snack", "snack.html", SNACK_WIN, 0);
        }
        if let Some(size) = want_easel {
            easel = View::open(app, "gift", "gift.html", size, 0);
            if easel.is_none() {
                // The old window is still closing.
                g.lock().gift = None;
                t_gift = 1.0;
            }
        }

        for new in shots {
            let Some(view) = views.iter_mut().find(|v| v.id == new.id) else { continue };
            view.update(app, dt, new, slow);
            if g.wayland && std::mem::take(&mut view.clip) {
                only_body_clicks(&view.win, BODY * zoom);
            }
        }
        match (&mut easel, gift_at) {
            (Some(e), Some((away, x, y, wide, tall))) => {
                if !away {
                    let new = !e.shown;
                    e.place(dt, (x.round() as i32, y.round() as i32), (wide.round() as u32, tall.round() as u32), slow);
                    e.show();
                    if new {
                        // So his words are not behind it.
                        views.iter().for_each(View::raise);
                    }
                }
            }
            (Some(e), None) => {
                let _ = e.win.destroy();
                easel = None;
                t_gift = next_picture();
            }
            _ => {}
        }
        if let Some(p) = &mut plate {
            if let Some((x, y)) = snack_at {
                t_plate = 0.0;
                let s = scale_at(&monitors, x, y - 1.0);
                let size = ((SNACK_WIN.0 * s).round() as u32, (SNACK_WIN.1 * s).round() as u32);
                p.place(dt, ((x - SNACK_WIN.0 * s / 2.0).round() as i32, (y - SNACK_WIN.1 * s).round() as i32), size, slow);
                if snack != old_snack {
                    let _ = app.emit_to("snack", "snack", snack);
                }
                p.show();
                p.through.set(&p.win, true);
            } else {
                p.hide();
                t_plate += dt;
            }
            old_snack = snack;
        }
        if t_plate > SNACK_REST {
            t_plate = 0.0;
            if let Some(p) = plate.take() {
                let _ = p.win.destroy();
            }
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
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("gremlin", |ctx, req| {
            // Addresses look like /3~walk~0: pack number, move, frame. Or /photo~name, and then he
            // only ever gives the one that he is bringing.
            let path = req.uri().path().trim_start_matches('/').replace("%7E", "~");
            if path.starts_with("photo~") {
                let file = ctx.app_handle().state::<Grumble>().card().as_ref().and_then(|c| c.file.clone());
                let photo = file.and_then(|f| std::fs::read(f).ok());
                let r = tauri::http::Response::builder().header("Content-Type", "image/jpeg").status(if photo.is_some() { 200 } else { 404 });
                return r.body(photo.unwrap_or_default()).expect("simple response");
            }
            let mut parts = path.split('~');
            let no = parts.next().and_then(|n| n.parse::<u32>().ok());
            let png = (|| {
                let (name, i) = (parts.next()?, parts.next()?.parse().ok()?);
                let g = ctx.app_handle().state::<Grumble>();
                let inner = g.lock();
                let him = inner.gremlins.iter().find(|g| Some(g.pack_no) == no)?;
                him.pack.png(name, i).map(<[u8]>::to_vec)
            })();
            let r = tauri::http::Response::builder();
            match png {
                Some(b) => r.header("Content-Type", "image/png").body(b),
                None => r.status(404).body(Vec::new()),
            }
            .expect("simple response")
        })
        .invoke_handler(tauri::generate_handler![ready, snack, gift, hold_gift, close_gift, answer, grab, drop_him, open_menu])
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
            let mut inner = Home::new(settings.clone(), Memory::load(&dir));
            inner.move_in(&settings.pack, pack, settings.pack.clone());
            if inner.seat_second(&dir.join("packs")).is_err() {
                inner.settings.second.clear();
            }
            let g = Grumble { inner: Arc::new(Mutex::new(inner)), dir, card: Arc::default(), wayland };
            app.manage(g.clone());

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
            std::thread::spawn(move || live(&handle, &g));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Grumble could not start");
}
