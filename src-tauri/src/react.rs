//! Turns what is happening on the computer into events he can grumble about.

use crate::brain::{Event, Rect};
use crate::call::is_discord;
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct Front {
    /// Program name in small letters, without ".exe".
    pub app: String,
    pub fullscreen: bool,
    pub rect: Option<Rect>,
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub hour: u32,
    pub minute: u32,
    pub month: u32,
    pub day: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}
pub struct Senses {
    now: f64,
    app: String,
    app_since: f64,
    app_told: bool,
    last_idle: u64,
    keys: f64,
    away: bool,
    next: HashMap<&'static str, f64>,
    charging: Option<bool>,
    pub ai: AiWatch,
}

/// Popular games, by a part of the program's name. The second part is the name of
/// their own lines in lines.toml, or just "game".
const GAMES: [(&str, &str); 33] = [
    ("roblox", "roblox"),
    ("minecraft", "minecraft"),
    ("javaw", "minecraft"),
    ("fortnite", "fortnite"),
    ("valorant", "valorant"),
    ("geometrydash", "geometrydash"),
    ("terraria", "terraria"),
    ("league of legends", "game"),
    ("overwatch", "game"),
    ("r5apex", "game"),
    ("rocketleague", "game"),
    ("genshinimpact", "game"),
    ("stardew", "game"),
    ("among us", "game"),
    ("palworld", "game"),
    ("undertale", "game"),
    ("deltarune", "game"),
    ("hollow knight", "game"),
    ("silksong", "game"),
    ("lethal company", "game"),
    ("eldenring", "game"),
    ("gta5", "game"),
    ("gtav", "game"),
    ("rdr2", "game"),
    ("cyberpunk2077", "game"),
    ("fallguys", "game"),
    ("dota2", "game"),
    ("left4dead", "game"),
    ("skyrim", "game"),
    ("ddlc", "game"),
    ("celeste", "game"),
    ("retroarch", "game"),
    ("dolphin-emu", "game"),
];
/// Short names must match fully, so "cs2" is not found inside something else.
const SHORT_GAMES: [&str; 7] = ["cs2", "osu!", "osu", "hl2", "tf_win64", "rust", "cod"];

/// Programs that are an AI, or run one.
fn is_ai(app: &str) -> bool {
    ["claude", "chatgpt", "codex", "ollama", "lm studio", "lm-studio", "llama-server", "opencode", "aider", "copilot"]
        .iter()
        .any(|n| app.starts_with(n))
}

/// Is this program one of the AIs he keeps an eye on?
pub fn watch_ai(app: &str) -> bool {
    is_ai(app)
}

/// What kind of app is this? Only the program's name is used.
fn kind(app: &str) -> Option<Event> {
    let any = |names: &[&str]| names.iter().any(|n| app.contains(n));
    if SHORT_GAMES.contains(&app) {
        return Some(Event::Game("game"));
    }
    // Making a game is not playing one.
    if app.contains("robloxstudio") {
        return Some(Event::Code);
    }
    // Checked in this order, because some names contain others.
    if let Some((_, lines)) = GAMES.iter().find(|(n, _)| app.contains(n)) {
        Some(Event::Game(lines))
    } else if is_ai(app) {
        Some(Event::Ai)
    } else if any(&["spotify", "rhythmbox", "itunes", "applemusic", "music.ui", "deezer", "tidal", "audacious", "foobar"]) {
        Some(Event::Music)
    } else if any(&["devenv", "idea64", "pycharm", "rustrover", "sublime", "notepad++", "godot", "terminal", "powershell", "xterm", "konsole", "vscodium"])
        || ["code", "cursor", "zed", "cmd", "kitty", "alacritty"].contains(&app)
    {
        Some(Event::Code)
    } else if is_discord(app) || any(&["slack", "telegram", "whatsapp", "signal", "teams"]) {
        Some(Event::Chat)
    } else if any(&["vlc", "netflix", "video.ui", "totem"]) || ["mpv", "obs", "obs64"].contains(&app) {
        Some(Event::Video)
    } else if any(&["photoshop", "gimp", "krita", "blender", "aseprite", "paint", "inkscape", "figma"]) {
        Some(Event::Art)
    } else if any(&["chrome", "firefox", "msedge", "brave", "opera", "vivaldi", "thorium", "chromium", "librewolf", "browser"]) {
        Some(Event::Browser)
    } else {
        None
    }
}

/// Like `kind`, but an unknown app that fills the whole screen is most likely a game.
fn kind_of(front: &Front) -> Option<Event> {
    kind(&front.app).or_else(|| (front.fullscreen && !front.app.is_empty()).then_some(Event::Game("game")))
}

pub fn is_game(front: &Front) -> bool {
    matches!(kind_of(front), Some(Event::Game(_)))
}

const AWAY_MS: u64 = 5 * 60 * 1000;

impl Senses {
    pub fn new() -> Self {
        Self {
            now: 0.0,
            app: String::new(),
            app_since: 0.0,
            app_told: true,
            last_idle: 0,
            keys: 0.0,
            away: false,
            next: HashMap::new(),
            charging: None,
            ai: AiWatch::default(),
        }
    }

    /// Lets something through, then blocks it for `mins` minutes.
    fn once(&mut self, key: &'static str, mins: f64) -> bool {
        let ok = self.next.get(key).is_none_or(|t| self.now >= *t);
        if ok {
            self.next.insert(key, self.now + mins * 60.0);
        }
        ok
    }

    /// Called many times a second. Notices fast typing without knowing any keys:
    /// something was pressed, but the mouse did not move and no button is down.
    pub fn quick(&mut self, dt: f64, idle_ms: Option<u64>, mouse_used: bool) -> Option<Event> {
        self.now += dt;
        let idle = idle_ms?;
        let used = idle < self.last_idle || (idle as f64) < dt * 1000.0 * 0.5;
        self.last_idle = idle;
        if idle > AWAY_MS && !self.away {
            self.away = true;
            return Some(Event::Away);
        }
        if used && self.away {
            self.away = false;
            return Some(Event::Back);
        }
        self.keys *= (-dt / 5.0f64).exp();
        if used && !mouse_used {
            self.keys += 1.0;
        }
        // About 5 or more keys a second for a while. Held keys in games do not count.
        if self.keys > 22.0 && !matches!(kind(&self.app), Some(Event::Game(_))) && self.once("typing", 4.0) {
            self.keys = 0.0;
            return Some(Event::Typing);
        }
        None
    }

    fn battery(&mut self, b: Battery) -> Option<Event> {
        // A loose cable goes in and out all the time.
        if self.charging.replace(b.charging) == Some(false) && b.charging && self.once("charging", 3.0) {
            return Some(Event::Charging);
        }
        if b.charging {
            // Full is only news after charging, and not every time it drops to 99.
            let full = b.percent >= 100 && self.next.contains_key("charging") && self.once("full", 240.0);
            return full.then_some(Event::FullBattery);
        }
        if b.percent <= 8 && self.once("dying", 12.0) {
            self.next.insert("battery", self.now + 12.0 * 60.0);
            return Some(Event::DyingBattery);
        }
        (b.percent <= 20 && self.once("battery", 20.0)).then_some(Event::LowBattery)
    }

    /// Called about once a second.
    pub fn slow(&mut self, front: &Front, battery: Option<Battery>, clock: Clock, windows: usize) -> Option<Event> {
        if front.app != self.app {
            self.app = front.app.clone();
            self.app_since = self.now;
            self.app_told = false;
        }
        if self.away {
            return None;
        }
        if let Some(e) = battery.and_then(|b| self.battery(b)) {
            return Some(e);
        }
        // Wait a few seconds, so quick switches between apps do not set him off.
        if !self.app_told && self.now - self.app_since > 4.0 {
            self.app_told = true;
            if let Some(e) = kind_of(front) {
                if self.once(e.topic(), 12.0) {
                    return Some(e);
                }
            }
        }
        let day = match (clock.month, clock.day) {
            (12, 24 | 25) => Some("christmas"),
            (1, 1) => Some("newyear"),
            (10, 31) => Some("halloween"),
            _ => None,
        };
        if let Some(d) = day.filter(|_| self.now > 30.0) {
            if self.once("holiday", 240.0) {
                return Some(Event::Holiday(d));
            }
        }
        if clock.hour < 5 && self.now > 90.0 && self.once("late", 45.0) {
            return Some(Event::Late);
        }
        if (6..9).contains(&clock.hour) && self.now > 60.0 && self.once("morning", 600.0) {
            return Some(Event::Morning);
        }
        if clock.minute == 0 && self.now > 60.0 && self.once("hour", 30.0) {
            return Some(Event::Hour);
        }
        if windows >= 12 && self.once("windows", 60.0) {
            return Some(Event::ManyWindows);
        }
        None
    }
}

/// Guesses if an AI is busy from how hard its program works. If something tells him
/// for sure (`grumble --ai done`), he stops guessing.
#[derive(Default)]
pub struct AiWatch {
    seen: HashMap<u32, f64>,
    high: f64,
    low: f64,
    worked: f64,
    pub busy: bool,
    told: bool,
    quiet_for: f64,
}

impl AiWatch {
    /// `cpu` is every AI process with the seconds of processor time it has used so far.
    /// `touching` means the user is clicking or typing in the AI app, which also makes
    /// it work, so those moments do not count as a start.
    pub fn look(&mut self, dt: f64, cpu: &[(u32, f64)], touching: bool) -> Option<Event> {
        let used: f64 = cpu.iter().filter_map(|(id, s)| Some((s - self.seen.get(id)?).max(0.0))).sum();
        self.seen = cpu.iter().copied().collect();
        if self.told || dt <= 0.0 {
            // A "done" that never comes should not keep him working forever.
            self.quiet_for += dt;
            if self.busy && self.quiet_for > 3600.0 {
                self.busy = false;
            }
            return None;
        }
        let load = used / dt;
        if self.busy {
            self.worked += dt;
            self.low = if load < 0.025 { self.low + dt } else { 0.0 };
            if self.low >= 8.0 {
                self.busy = false;
                self.high = 0.0;
                return (self.worked > 20.0).then_some(Event::AiDone);
            }
        } else {
            self.high = if load > 0.06 && !touching { self.high + dt } else { 0.0 };
            if self.high >= 6.0 {
                (self.busy, self.low, self.worked) = (true, 0.0, self.high);
                return Some(Event::AiStart);
            }
        }
        None
    }

    /// Someone told him: "start", "done" or "ask".
    pub fn tell(&mut self, what: &str) -> Option<Event> {
        let (busy, e) = match what {
            "start" => (true, Event::AiStart),
            "done" => (false, Event::AiDone),
            "ask" => (false, Event::AiAsks),
            _ => return None,
        };
        self.told = true;
        self.quiet_for = 0.0;
        self.busy = busy;
        Some(e)
    }
}

/// "3 PM" or "3:25 PM".
pub fn say_time(c: Clock) -> String {
    let h = if c.hour.is_multiple_of(12) { 12 } else { c.hour % 12 };
    let half = if c.hour < 12 { "AM" } else { "PM" };
    if c.minute == 0 { format!("{h} {half}") } else { format!("{h}:{:02} {half}", c.minute) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front(app: &str) -> Front {
        Front { app: app.into(), ..Default::default() }
    }
    fn clock(hour: u32, minute: u32) -> Clock {
        Clock { hour, minute, month: 5, day: 5 }
    }

    #[test]
    fn knows_apps_by_name() {
        assert_eq!(kind("robloxplayerbeta"), Some(Event::Game("roblox")));
        assert_eq!(kind("robloxstudiobeta"), Some(Event::Code));
        assert_eq!(kind("cs2"), Some(Event::Game("game")));
        assert_eq!(kind("msedge"), Some(Event::Browser));
        assert_eq!(kind("discord"), Some(Event::Chat));
        assert_eq!(kind("spotify"), Some(Event::Music));
        assert_eq!(kind("code"), Some(Event::Code));
        assert_eq!(kind("claude"), Some(Event::Ai));
        for none in ["explorer", "obsidian", "steam", "settings", "ideas"] {
            assert_eq!(kind(none), None, "{none}");
        }
    }

    #[test]
    fn unknown_fullscreen_apps_are_games_but_browsers_are_not() {
        let full = |app: &str| Front { app: app.into(), fullscreen: true, ..Default::default() };
        assert!(is_game(&full("mycoolgame")) && !is_game(&full("chrome")) && !is_game(&full("vlc")));
        assert!(!is_game(&front("mycoolgame")));
    }

    #[test]
    fn talks_about_an_app_once_after_a_moment() {
        let mut s = Senses::new();
        let mut got = vec![];
        for _ in 0..60 {
            s.quick(1.0, Some(5000), false);
            got.extend(s.slow(&front("firefox"), None, clock(14, 5), 3));
        }
        assert_eq!(got, [Event::Browser]);
    }

    #[test]
    fn notices_typing_but_not_the_mouse() {
        for (mouse, want) in [(false, 1), (true, 0)] {
            let mut s = Senses::new();
            // 8 key presses a second for 15 seconds, checked 25 times a second.
            let (mut n, mut since) = (0, 0.0f64);
            for i in 0..375 {
                since += 40.0;
                if i % 3 == 0 {
                    since = 5.0;
                }
                n += usize::from(s.quick(0.04, Some(since as u64), mouse) == Some(Event::Typing));
            }
            assert_eq!(n, want, "mouse {mouse}");
        }
    }

    #[test]
    fn slow_typing_is_fine() {
        let mut s = Senses::new();
        for i in 0..1500u64 {
            assert_eq!(s.quick(0.04, Some(5 + (i % 12) * 40), false), None);
        }
    }

    #[test]
    fn notices_away_and_back() {
        let mut s = Senses::new();
        assert_eq!(s.quick(0.04, Some(AWAY_MS + 1), false), Some(Event::Away));
        assert_eq!(s.quick(0.04, Some(AWAY_MS + 41), false), None);
        assert_eq!(s.quick(0.04, Some(3), true), Some(Event::Back));
    }

    #[test]
    fn low_battery_only_when_unplugged() {
        let mut s = Senses::new();
        let b = |charging| Some(Battery { percent: 12, charging });
        assert_eq!(s.slow(&front(""), b(true), clock(14, 5), 0), None);
        assert_eq!(s.slow(&front(""), b(false), clock(14, 5), 0), Some(Event::LowBattery));
        assert_eq!(s.slow(&front(""), b(false), clock(14, 5), 0), None);
    }

    #[test]
    fn says_the_hour_once() {
        let mut s = Senses::new();
        s.now = 100.0;
        assert_eq!(s.slow(&front(""), None, clock(15, 0), 0), Some(Event::Hour));
        assert_eq!(s.slow(&front(""), None, clock(15, 0), 0), None);
        assert_eq!(say_time(clock(15, 0)), "3 PM");
        assert_eq!(say_time(clock(0, 7)), "12:07 AM");
    }

    #[test]
    fn notices_an_ai_working_and_finishing() {
        let mut a = AiWatch::default();
        let (mut cpu, mut got) = (100.0, vec![]);
        for i in 0..60 {
            cpu += if (5..30).contains(&i) { 0.5 } else { 0.01 };
            got.extend(a.look(2.0, &[(7, cpu)], false));
        }
        assert_eq!(got, [Event::AiStart, Event::AiDone]);
        // Someone scrolling around in the app is not the AI working.
        let mut a = AiWatch::default();
        for i in 0..60 {
            assert_eq!(a.look(2.0, &[(7, f64::from(i))], true), None);
        }
    }

    #[test]
    fn stops_guessing_once_told() {
        let mut a = AiWatch::default();
        assert_eq!(a.tell("start"), Some(Event::AiStart));
        assert!(a.busy);
        for i in 0..30 {
            assert_eq!(a.look(2.0, &[(7, f64::from(i) * 0.001)], false), None);
        }
        assert_eq!(a.tell("done"), Some(Event::AiDone));
        assert_eq!(a.tell("rm -rf"), None);
    }
}
