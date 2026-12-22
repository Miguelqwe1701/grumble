//! Snacks, and what a gremlin remembers: how full he is and how much he likes you.

use crate::brain::{Brain, Floor, Rect, World, GRAVITY};
use crate::pack::Pack;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

/// Every snack: the name of its pictures, and what the menu says.
pub const FOODS: [(&str, &str); 5] =
    [("cookie", "Cookie"), ("pizza", "Pizza"), ("noodles", "Noodles"), ("strawberry", "Strawberry"), ("broccoli", "Broccoli")];

/// How big a snack is, in normal pixels.
pub const SNACK: f64 = 40.0;
/// How long one snack takes to eat, in seconds.
pub const MEAL: f64 = 3.3;
/// He is hungry below this.
const HUNGRY: f64 = 0.3;
/// How fast he gets hungry, per hour.
const PER_HOUR: f64 = 0.2;
const DAY: i64 = 86_400;

/// What one gremlin remembers. Saved in `memory.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Life {
    /// From 0 (starving, he says) to 1 (full).
    pub full: f64,
    /// How much he likes you, from 0 to 100.
    pub love: f64,
    pub meals: u32,
    pub pets: u32,
    pub throws: u32,
    /// When you met, and when he last saw you. Seconds since 1970.
    pub met: i64,
    pub seen: i64,
}

impl Default for Life {
    fn default() -> Self {
        Self { full: 0.6, love: 0.0, meals: 0, pets: 0, throws: 0, met: 0, seen: 0 }
    }
}

impl Life {
    pub fn hungry(&self) -> bool {
        self.full < HUNGRY
    }
    pub fn stuffed(&self) -> bool {
        self.full > 0.92
    }
    pub fn hearts(&self) -> usize {
        [5.0, 15.0, 30.0, 55.0, 85.0].iter().filter(|at| self.love >= **at).count()
    }
    pub fn like(&mut self, more: f64) {
        self.love = (self.love + more).clamp(0.0, 100.0);
    }
    pub fn digest(&mut self, secs: f64) {
        self.full = (self.full - secs / 3600.0 * PER_HOUR).max(0.0);
    }
    pub fn days(&self) -> i64 {
        if self.met == 0 { 0 } else { ((self.seen - self.met) / DAY).max(0) }
    }

    /// Wake up at `now`. Returns how many hours he was gone, or nothing if you never met.
    pub fn wake(&mut self, now: i64) -> Option<f64> {
        let away = (self.seen > 0).then(|| (now - self.seen).max(0) as f64 / 3600.0);
        if self.met == 0 {
            self.met = now;
        }
        self.seen = now;
        if let Some(h) = away {
            // He gets hungry while the PC is off as well, but never comes back starving.
            self.full = (self.full - h * PER_HOUR * 0.5).max(self.full.min(0.2));
        }
        away
    }

    /// What the menu shows.
    pub fn tummy(&self) -> &'static str {
        match self.full {
            f if f < HUNGRY => "Hungry!",
            f if f < 0.6 => "Could eat",
            f if f <= 0.92 => "Happy tummy",
            _ => "Stuffed",
        }
    }
}

/// Every gremlin's memory, by the name of his pack.
#[derive(Default, Serialize, Deserialize)]
pub struct Memory(HashMap<String, Life>);

impl Memory {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("memory.toml")).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) {
        if let Ok(t) = toml::to_string(self) {
            // Write next to it first, so a crash halfway never eats his memory.
            let tmp = dir.join("memory.tmp");
            let _ = std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&tmp, t))
                .and_then(|()| std::fs::rename(&tmp, dir.join("memory.toml")));
        }
    }
    pub fn get(&self, who: &str) -> Life {
        self.0.get(who).cloned().unwrap_or_default()
    }
    pub fn put(&mut self, who: &str, life: &Life) {
        self.0.insert(who.into(), life.clone());
    }
}

/// A snack on the screen.
#[derive(Debug)]
pub struct Snack {
    pub food: &'static str,
    /// The middle of its bottom.
    pub x: f64,
    pub y: f64,
    vy: f64,
    /// The window it lies on, or nothing for the floor.
    pub ground: Option<u64>,
    ground_rect: Option<Rect>,
    pub landed: bool,
    eater: Option<usize>,
    pub bites: usize,
    eaten: f64,
    age: f64,
    pub right: bool,
}

/// Nobody wants it after this long, so it goes away.
const OLD: f64 = 120.0;

impl Snack {
    pub fn drop(food: &'static str, x: f64, y: f64) -> Self {
        Self {
            food,
            x,
            y,
            vy: 0.0,
            ground: None,
            ground_rect: None,
            landed: false,
            eater: None,
            bites: 0,
            eaten: 0.0,
            age: 0.0,
            right: true,
        }
    }

    pub fn floor(&self) -> Floor {
        Floor { l: self.x, r: self.x, y: self.y, win: self.ground }
    }

    /// One step. Returns false when it is gone.
    pub fn tick(&mut self, dt: f64, w: &World, who: &mut [(&mut Brain, &Pack, f64)]) -> bool {
        self.age += dt;
        if let Some(e) = self.eater {
            if let Some((b, pack, size)) = who.get_mut(e).filter(|(b, _, _)| b.is_eating()) {
                self.eaten += dt;
                self.bites = ((self.eaten / MEAL * 3.0) as usize).min(2);
                let (hx, hy) = pack.hand();
                let dir = if b.right { 1.0 } else { -1.0 };
                self.right = b.right;
                self.x = b.x + dir * (hx - 0.5) * *size;
                self.y = b.y - (pack.feet() - hy) * *size + SNACK * 0.5 * *size / 128.0;
                if self.eaten >= MEAL {
                    b.ate(self.food, pack);
                    return false;
                }
                return true;
            }
            // Someone grabbed him. The snack falls down again.
            (self.eater, self.landed, self.vy) = (None, false, 0.0);
        }
        self.fall(dt, w);
        if self.landed {
            let near = |b: &Brain, size: f64| b.wants_snack() && b.ground() == self.ground && (b.x - self.x).abs() < size * 0.24;
            if let Some(e) = who.iter().position(|(b, _, size)| near(b, *size)) {
                self.eater = Some(e);
                for (i, (b, pack, _)) in who.iter_mut().enumerate() {
                    if i == e {
                        b.eat(MEAL + 0.5);
                    } else if b.wants_snack() {
                        b.missed_out(pack);
                    }
                }
            }
        }
        self.age < OLD
    }

    fn fall(&mut self, dt: f64, w: &World) {
        if self.landed {
            // Ride along with the window it lies on.
            let now = self.ground.and_then(|id| w.win(id));
            if let (Some(a), Some(b)) = (self.ground_rect, now) {
                self.x += b.l - a.l;
                self.y = b.t;
            }
            self.ground_rect = now;
            let still = w.floors().iter().any(|f| f.win == self.ground && self.x >= f.l && self.x <= f.r && (f.y - self.y).abs() < 4.0);
            if still {
                return;
            }
            self.landed = false;
            self.vy = 0.0;
        }
        let Some(a) = w.nearest_area(self.x, self.y - 1.0) else { return };
        self.x = self.x.clamp(a.l + 20.0, a.r - 20.0);
        let y0 = self.y;
        self.vy = (self.vy + GRAVITY * 0.7 * w.scale * dt).min(1600.0 * w.scale);
        self.y += self.vy * dt;
        let hit = w
            .floors()
            .into_iter()
            .filter(|f| self.vy >= 0.0 && self.x >= f.l && self.x <= f.r && f.y >= y0 - 1.0 && f.y <= self.y)
            .min_by(|a, b| a.y.total_cmp(&b.y));
        if let Some(f) = hit {
            self.y = f.y;
            if self.vy > 260.0 * w.scale {
                self.vy *= -0.35;
            } else {
                (self.landed, self.vy, self.ground) = (true, 0.0, f.win);
                self.ground_rect = f.win.and_then(|id| w.win(id));
            }
        } else if self.y > a.b {
            (self.y, self.vy) = (a.b, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("grumble-memory-{}", std::process::id()));
        let mut m = Memory::load(&dir);
        let mut life = m.get("migood");
        assert_eq!(life.wake(1000), None);
        life.meals = 3;
        life.like(20.0);
        m.put("migood", &life);
        m.save(&dir);
        let mut back = Memory::load(&dir).get("migood");
        assert_eq!(back, life);
        let _ = std::fs::remove_dir_all(&dir);
        // Three days later.
        assert_eq!(back.wake(1000 + 3 * DAY), Some(72.0));
        assert_eq!((back.days(), back.meals, back.hearts()), (3, 3, 2));
        assert!(back.hungry() && back.full > 0.1);
    }

    #[test]
    fn a_broken_memory_file_starts_fresh() {
        let dir = std::env::temp_dir().join(format!("grumble-broken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("memory.toml"), "not = [toml").unwrap();
        assert_eq!(Memory::load(&dir).get("x"), Life::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gets_hungry_in_a_few_hours() {
        let mut l = Life { full: 1.0, ..Life::default() };
        l.digest(3600.0);
        assert!(!l.hungry());
        l.digest(4.0 * 3600.0);
        assert!(l.hungry());
    }
}
