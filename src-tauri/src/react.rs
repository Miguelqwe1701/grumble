//! Turns what is happening on the computer into events he can grumble about.

use crate::brain::Event;
use crate::platform::{Battery, Front};
use std::collections::HashMap;

pub struct Senses {
    now: f64,
    app: String,
    app_since: f64,
    app_told: bool,
    last_idle: u64,
    keys: f64,
    away: bool,
    next: HashMap<u8, f64>,
}

/// What kind of app is this? Only the program's name is used.
fn kind(app: &str) -> Option<Event> {
    let any = |names: &[&str]| names.iter().any(|n| app.contains(n));
    // Checked in this order, because some names contain others.
    if any(&["spotify", "rhythmbox", "itunes", "applemusic", "music.ui", "deezer", "tidal", "audacious", "foobar"]) {
        Some(Event::Music)
    } else if any(&["roblox", "minecraft", "javaw", "steam", "epicgames", "fortnite", "lutris", "heroic", "prismlauncher", "retroarch"]) {
        Some(Event::Game)
    } else if any(&["code", "devenv", "idea", "pycharm", "rustrover", "sublime", "notepad++", "cursor", "zed", "godot", "terminal", "powershell", "cmd", "xterm", "konsole", "claude"]) {
        Some(Event::Code)
    } else if any(&["discord", "slack", "telegram", "whatsapp", "signal", "teams", "vesktop"]) {
        Some(Event::Chat)
    } else if any(&["vlc", "mpv", "netflix", "video.ui", "totem", "obs"]) {
        Some(Event::Video)
    } else if any(&["photoshop", "gimp", "krita", "blender", "aseprite", "paint", "inkscape", "figma"]) {
        Some(Event::Art)
    } else if any(&["chrome", "firefox", "msedge", "brave", "opera", "vivaldi", "chromium", "librewolf", "browser"]) {
        Some(Event::Browser)
    } else {
        None
    }
}

const AWAY_MS: u64 = 5 * 60 * 1000;

impl Senses {
    pub fn new() -> Self {
        Self { now: 0.0, app: String::new(), app_since: 0.0, app_told: true, last_idle: 0, keys: 0.0, away: false, next: HashMap::new() }
    }

    /// Lets something through, then blocks it for `mins` minutes.
    fn once(&mut self, key: u8, mins: f64) -> bool {
        let ok = self.next.get(&key).is_none_or(|t| self.now >= *t);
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
        if self.keys > 22.0 && kind(&self.app) != Some(Event::Game) && self.once(0, 4.0) {
            self.keys = 0.0;
            return Some(Event::Typing);
        }
        None
    }

    /// Called about once a second.
    pub fn slow(&mut self, front: &Front, battery: Option<Battery>, hour: u32, windows: usize) -> Option<Event> {
        if front.app != self.app {
            self.app = front.app.clone();
            self.app_since = self.now;
            self.app_told = false;
        }
        if self.away {
            return None;
        }
        if battery.is_some_and(|b| !b.charging && b.percent <= 20) && self.once(1, 20.0) {
            return Some(Event::LowBattery);
        }
        // Wait a few seconds, so quick switches between apps do not set him off.
        if !self.app_told && self.now - self.app_since > 4.0 {
            self.app_told = true;
            if let Some(e) = kind(&self.app) {
                if self.once(10 + e as u8, 12.0) {
                    return Some(e);
                }
            }
        }
        if hour < 5 && self.now > 90.0 && self.once(2, 45.0) {
            return Some(Event::Late);
        }
        if (6..9).contains(&hour) && self.now > 60.0 && self.once(3, 600.0) {
            return Some(Event::Morning);
        }
        if windows >= 12 && self.once(4, 60.0) {
            return Some(Event::ManyWindows);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front(app: &str) -> Front {
        Front { app: app.into(), fullscreen: false }
    }

    #[test]
    fn knows_apps_by_name() {
        assert_eq!(kind("robloxplayerbeta"), Some(Event::Game));
        assert_eq!(kind("msedge"), Some(Event::Browser));
        assert_eq!(kind("discord"), Some(Event::Chat));
        assert_eq!(kind("spotify"), Some(Event::Music));
        assert_eq!(kind("code"), Some(Event::Code));
        assert_eq!(kind("explorer"), None);
    }

    #[test]
    fn talks_about_an_app_once_after_a_moment() {
        let mut s = Senses::new();
        let mut got = vec![];
        for _ in 0..60 {
            s.quick(1.0, Some(5000), false);
            got.extend(s.slow(&front("firefox"), None, 14, 3));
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
            let e = s.quick(0.04, Some(5 + (i % 12) * 40), false);
            assert_eq!(e, None);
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
        assert_eq!(s.slow(&front(""), b(true), 14, 0), None);
        assert_eq!(s.slow(&front(""), b(false), 14, 0), Some(Event::LowBattery));
        assert_eq!(s.slow(&front(""), b(false), 14, 0), None);
    }
}
