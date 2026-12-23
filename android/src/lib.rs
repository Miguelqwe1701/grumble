//! Grumble on a phone. His brain, packs, snacks and memory are the same files as on the
//! desktop. This part only connects them to the Java side, which draws him and gets touches.
#![allow(dead_code)] // The desktop uses more of the shared files.

#[path = "../../src-tauri/src/brain.rs"]
mod brain;
#[path = "../../src-tauri/src/call.rs"]
mod call;
#[path = "../../src-tauri/src/duo.rs"]
mod duo;
#[path = "../../src-tauri/src/food.rs"]
mod food;
#[path = "../../src-tauri/src/home.rs"]
mod home;
mod java;
#[path = "../../src-tauri/src/pack.rs"]
mod pack;
#[path = "../../src-tauri/src/react.rs"]
mod react;
#[path = "../../src-tauri/src/settings.rs"]
mod settings;

use brain::Rect;
use duo::Duo;
use food::Memory;
use home::{Home, BODY};
use react::{Battery, Clock, Front, Senses};
use settings::Settings;
use std::path::{Path, PathBuf};

/// What one gremlin looks like right now. Everything is in screen pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub pack_no: u32,
    /// Which move (its place in `pack::MOVES`) and which picture of it.
    pub the_move: usize,
    pub frame: usize,
    pub x: f64,
    /// Where his feet are.
    pub y: f64,
    pub size: f64,
    pub right: bool,
    pub angle: f64,
    pub wide: f64,
    pub tall: f64,
    /// How far down his feet are in the picture, from 0 to 1.
    pub feet: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnackShot {
    /// Its place in `food::FOODS`.
    pub food: usize,
    pub bites: usize,
    pub right: bool,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

/// What the phone knows about itself.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub clock: Clock,
    pub battery: Option<Battery>,
}

/// A picture he brings. It lies on the screen until it is closed or gets old.
struct Gift {
    who: usize,
    /// He has let go of it.
    here: bool,
    /// A finger holds it.
    held: bool,
    x: f64,
    y: f64,
    wide: f64,
    tall: f64,
    left: f64,
}

/// A picture goes away by itself after this many seconds.
const GIFT_SECS: f64 = 45.0;

pub struct Phone {
    home: Home,
    gift: Option<Gift>,
    /// How long the keyboard has been open, or None.
    keyboard: Option<f64>,
    typing_wait: f64,
    dir: PathBuf,
    duo: Duo,
    senses: Senses,
    /// The finger that holds each gremlin.
    fingers: [Option<(f64, f64)>; 2],
    t_save: f64,
    t_slow: f64,
}

impl Phone {
    pub fn open(dir: &Path) -> Self {
        let mut settings = Settings::load(dir);
        let pack = pack::load(&settings.pack, &dir.join("packs")).unwrap_or_else(|_| {
            settings.pack = Settings::default().pack;
            pack::built_in(&settings.pack).expect("the built-in packs are ours")
        });
        let id = settings.pack.clone();
        let mut home = Home::new(settings, Memory::load(dir));
        home.world.can_climb = true;
        home.move_in(&id, pack, id.clone());
        let second = home.settings.second.clone();
        home.set_second(&second, &dir.join("packs"));
        Self { home, gift: None, keyboard: None, typing_wait: 0.0, dir: dir.into(), duo: Duo::new(), senses: Senses::new(), fingers: [None; 2], t_save: 60.0, t_slow: 0.0 }
    }

    /// The part of the screen he may use, and how many pixels are in one normal one.
    /// With the keyboard open it ends at the top of that.
    pub fn screen(&mut self, area: Rect, scale: f64, keyboard: bool) {
        self.keyboard = keyboard.then(|| self.keyboard.unwrap_or(0.0));
        self.home.world.areas = vec![area];
        self.home.gremlins.iter_mut().for_each(|g| g.scale = scale);
        self.home.world.scale = scale;
    }

    /// One step of their lives. Returns how many milliseconds the next one can wait.
    pub fn tick(&mut self, dt: f64, facts: Facts) -> u64 {
        let h = &mut self.home;
        if h.world.areas.is_empty() {
            return 100;
        }
        h.world.bouncy = h.settings.bouncy;
        let scale = h.world.scale;
        for him in &mut h.gremlins {
            him.scale = scale;
            him.brain.time_text = react::say_time(facts.clock);
        }

        self.senses.quick(dt, None, false);
        self.t_slow -= dt;
        if self.t_slow <= 0.0 {
            self.t_slow = 1.0;
            let e = self.senses.slow(&Front::default(), facts.battery, facts.clock, 0);
            if let Some(e) = e.filter(|_| h.settings.react) {
                h.tell(e);
            }
        }

        for n in 0..h.gremlins.len() {
            h.world_of(n);
            h.world.cursor = self.fingers[n];
            h.world.mouse_down = self.fingers[n].is_some();
            let him = &mut h.gremlins[n];
            if let Some(topic) = him.greet.take() {
                him.brain.enter(&h.world);
                him.brain.say(&him.pack, topic, true);
            }
            him.brain.tick(dt, &h.world, &him.pack);
        }
        if h.snack.is_none() && !h.feed.is_empty() {
            h.serve();
        }
        h.together(dt, &mut self.duo);
        let sliding = self.carry(dt);
        self.typing(dt);

        self.t_save -= dt;
        if self.t_save <= 0.0 {
            self.t_save = 60.0;
            self.save();
        }
        let h = &self.home;
        let wait = h.gremlins.iter().map(|g| g.brain.next_tick_ms()).min().unwrap_or(100);
        if h.snack.is_some() || sliding { wait.min(16) } else { wait }
    }

    /// The keyboard is his floor now, so typing shakes him.
    fn typing(&mut self, dt: f64) {
        self.typing_wait -= dt;
        let Some(open) = &mut self.keyboard else { return };
        *open += dt;
        if *open > 12.0 && self.typing_wait <= 0.0 && self.home.settings.react {
            self.typing_wait = 600.0;
            self.home.tell(brain::Event::Typing);
        }
    }

    // ---- pictures ----

    /// Send somebody to get a picture of this size. False if nobody has time.
    pub fn fetch(&mut self, wide: f64, tall: f64) -> bool {
        if self.gift.is_some() || self.keyboard.is_some() || !self.home.settings.pictures {
            return false;
        }
        for who in 0..self.home.gremlins.len() {
            self.home.world_of(who);
            let him = &mut self.home.gremlins[who];
            if him.brain.fetch(wide, &self.home.world, &him.pack) {
                self.gift = Some(Gift { who, here: false, held: false, x: -9999.0, y: 0.0, wide, tall, left: GIFT_SECS });
                return true;
            }
        }
        false
    }

    /// Moves the picture along. True while it is moving.
    fn carry(&mut self, dt: f64) -> bool {
        let Some(who) = self.gift.as_ref().map(|g| g.who) else { return false };
        if who >= self.home.gremlins.len() {
            self.gift = None;
            return false;
        }
        self.home.world_of(who);
        let (w, him) = (&self.home.world, &self.home.gremlins[who]);
        let (Some(a), Some(g)) = (w.areas.first(), &mut self.gift) else { return false };
        if !g.here {
            if let Some(x) = him.brain.pushing(w, &him.pack) {
                (g.x, g.y) = (x, a.b - g.tall);
                return true;
            }
            if him.brain.is_fetching() {
                return false; // still on his way
            }
            if g.x < -9000.0 {
                self.gift = None; // he never got it
                return false;
            }
            g.here = true;
        }
        if g.held {
            return false;
        }
        g.left -= dt;
        if g.left <= 0.0 {
            self.gift = None;
            return false;
        }
        // Keep it on the screen, also when the keyboard opens.
        let to = (g.x.min(a.r - g.wide).max(a.l), g.y.min(a.b - g.tall).max(a.t));
        let k = 1.0 - (-dt * 12.0).exp();
        g.x += (to.0 - g.x) * k;
        g.y += (to.1 - g.y) * k;
        (to.0 - g.x).abs() + (to.1 - g.y).abs() > 1.0
    }

    /// Where the picture is, once he is back with it.
    pub fn gift(&self) -> Option<(f64, f64)> {
        self.gift.as_ref().map(|g| (g.x, g.y))
    }

    /// A finger moves the picture. `held` is false when it lets go.
    pub fn move_gift(&mut self, x: f64, y: f64, held: bool) {
        if let Some(g) = self.gift.as_mut().filter(|g| g.here) {
            (g.x, g.y, g.held) = (x, y, held);
            // They like it, so it stays longer.
            g.left = g.left.max(120.0);
        }
    }

    pub fn close_gift(&mut self) {
        self.gift = None;
    }

    /// One of his own drawings: the pack, the move and picture in it, and the words below.
    pub fn drawing(&self) -> (u32, usize, usize, String) {
        const POSES: [&str; 7] = ["happy", "dance", "angry", "sit", "nap", "juggle", "game"];
        let g = &self.home.gremlins[fastrand::usize(..self.home.gremlins.len())];
        let pose = POSES[fastrand::usize(..POSES.len())];
        let lines = g.pack.lines("note");
        let words = if lines.is_empty() { String::new() } else { lines[fastrand::usize(..lines.len())].clone() };
        (g.pack_no, pack::MOVES.iter().position(|m| m.0 == pose).unwrap_or(0), 0, words)
    }

    pub fn shots(&self) -> Vec<Shot> {
        let h = &self.home;
        let one = |g: &home::Gremlin| {
            let (name, frame) = g.brain.frame(&g.pack);
            let (angle, wide, tall) = g.brain.shape();
            Shot {
                pack_no: g.pack_no,
                the_move: pack::MOVES.iter().position(|m| m.0 == name).unwrap_or(0),
                frame,
                x: g.brain.x,
                y: g.brain.y,
                size: BODY * h.settings.zoom() * h.world.scale,
                right: g.brain.right,
                angle,
                wide,
                tall,
                feet: g.pack.feet(),
            }
        };
        h.gremlins.iter().map(one).collect()
    }

    pub fn snack(&self) -> Option<SnackShot> {
        let s = self.home.snack.as_ref()?;
        Some(SnackShot {
            food: food::FOODS.iter().position(|f| f.0 == s.food)?,
            bites: s.bites,
            right: s.right,
            x: s.x,
            y: s.y,
            size: food::SNACK * self.home.settings.zoom() * self.home.world.scale,
        })
    }

    pub fn words(&self, n: usize) -> Option<String> {
        self.home.gremlins.get(n)?.brain.bubble.as_ref().map(|b| b.text.clone())
    }

    pub fn picture(&self, pack_no: u32, the_move: usize, frame: usize) -> Option<Vec<u8>> {
        let him = self.home.gremlins.iter().find(|g| g.pack_no == pack_no)?;
        him.pack.png(pack::MOVES.get(the_move)?.0, frame).map(<[u8]>::to_vec)
    }

    pub fn grab(&mut self, n: usize, x: f64, y: f64) {
        if let Some(him) = self.home.gremlins.get_mut(n) {
            self.fingers[n] = Some((x, y));
            him.brain.grab(&him.pack);
        }
    }

    pub fn drag(&mut self, n: usize, x: f64, y: f64) {
        if let Some(finger) = self.fingers.get_mut(n).filter(|f| f.is_some()) {
            *finger = Some((x, y));
        }
    }

    pub fn let_go(&mut self, n: usize) {
        if self.fingers.get_mut(n).and_then(Option::take).is_some() && n < self.home.gremlins.len() {
            self.home.world_of(n);
            let him = &mut self.home.gremlins[n];
            him.brain.drop(&self.home.world, &him.pack);
        }
    }

    /// A short tap is petting.
    pub fn tap(&mut self, n: usize) {
        if let Some(him) = self.home.gremlins.get_mut(n).filter(|g| g.brain.can_pet()) {
            him.brain.pet(&him.pack);
        }
    }

    pub fn feed(&mut self, food: &str) {
        self.home.order(food);
    }

    /// Change a setting. The names are the ones in `settings.toml`.
    pub fn set(&mut self, name: &str, value: &str) {
        let packs = self.dir.join("packs");
        let h = &mut self.home;
        match name {
            "pack" => h.set_first(value, &packs),
            "second" => h.set_second(value, &packs),
            "size" => h.settings.size = value.into(),
            "bouncy" => h.settings.bouncy = value == "true",
            "react" => h.settings.react = value == "true",
            "pictures" => h.settings.pictures = value == "true",
            _ => return,
        }
        if h.gremlins.len() < 2 {
            self.fingers[1] = None;
        }
        self.home.settings.save(&self.dir);
        self.save();
    }

    pub fn get(&self, name: &str) -> String {
        let s = &self.home.settings;
        match name {
            "pack" => s.pack.clone(),
            "second" => s.second.clone(),
            "size" => s.size.clone(),
            "bouncy" => s.bouncy.to_string(),
            "react" => s.react.to_string(),
            "pictures" => s.pictures.to_string(),
            // Lists have one thing per line.
            "status" => self.home.status().join("\n"),
            "packs" => pack::list(&self.dir.join("packs")).iter().map(|(id, name)| format!("{id}\t{name}")).collect::<Vec<_>>().join("\n"),
            "foods" => food::FOODS.map(|(id, name)| format!("{id}\t{name}")).join("\n"),
            _ => String::new(),
        }
    }

    pub fn save(&mut self) {
        self.home.remember();
        self.home.memory.save(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACTS: Facts = Facts { clock: Clock { hour: 15, minute: 20, month: 6, day: 2 }, battery: None };

    fn phone(name: &str) -> Phone {
        let dir = std::env::temp_dir().join(format!("grumble-phone-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Phone::open(&dir);
        p.screen(Rect::new(0.0, 80.0, 1080.0, 2280.0), 2.6, false);
        p
    }

    #[test]
    fn two_of_them_live_on_a_phone_for_a_while() {
        let mut p = phone("live");
        p.set("second", "same");
        let mut highest = f64::MAX;
        for _ in 0..60 * 600 {
            p.tick(0.016, FACTS);
            for s in p.shots() {
                assert!((0.0..=1080.0).contains(&s.x) && s.y <= 2281.0, "he left the screen: {s:?}");
                assert!(p.picture(s.pack_no, s.the_move, s.frame).is_some());
                highest = highest.min(s.y);
            }
        }
        assert!(highest < 2000.0, "he never climbed anything");
        // Turn the phone on its side.
        p.screen(Rect::new(80.0, 0.0, 2280.0, 1000.0), 2.6, false);
        for _ in 0..60 * 20 {
            p.tick(0.016, FACTS);
        }
        assert!(p.shots().iter().all(|s| s.y <= 1001.0));
    }

    #[test]
    fn can_be_thrown_petted_and_fed() {
        let mut p = phone("play");
        for _ in 0..300 {
            p.tick(0.016, FACTS);
        }
        let s = p.shots()[0].clone();
        p.grab(0, s.x, s.y - 100.0);
        for k in 0..20 {
            p.drag(0, s.x, s.y - 100.0 - 60.0 * f64::from(k));
            p.tick(0.016, FACTS);
        }
        p.let_go(0);
        p.tick(0.016, FACTS);
        assert!(p.shots()[0].y < s.y - 300.0);
        for _ in 0..60 * 15 {
            p.tick(0.016, FACTS);
            p.tap(0);
        }
        p.feed("pizza");
        let mut seen = false;
        for _ in 0..60 * 30 {
            p.tick(0.016, FACTS);
            seen |= p.snack().is_some();
        }
        assert!(seen && p.snack().is_none(), "the pizza was not eaten");
        let life = &p.home.gremlins[0].brain.life;
        assert!(life.throws == 1 && life.pets > 0 && life.meals == 1);
        p.save();
        assert_eq!(Phone::open(&p.dir).home.gremlins[0].brain.life.meals, 1);
    }

    #[test]
    fn sits_on_the_keyboard_and_comes_down_after() {
        for _ in 0..8 {
            let mut p = phone("keys");
            for _ in 0..60 * 8 {
                p.tick(0.016, FACTS);
            }
            p.screen(Rect::new(0.0, 80.0, 1080.0, 1400.0), 2.6, true);
            for k in 0..60 * 40 {
                p.tick(0.016, FACTS);
                let s = &p.shots()[0];
                assert!(k < 60 * 2 || s.y <= 1402.0, "he is on the keys: {s:?}");
            }
            p.screen(Rect::new(0.0, 80.0, 1080.0, 2280.0), 2.6, false);
            let mut lowest = 0.0f64;
            for _ in 0..60 * 60 {
                p.tick(0.016, FACTS);
                lowest = lowest.max(p.shots()[0].y);
            }
            assert!(lowest > 2270.0, "he stayed up there");
        }
    }

    #[test]
    fn brings_a_picture_only_when_allowed() {
        let mut p = phone("gift");
        let step = |p: &mut Phone, n: usize| (0..n).for_each(|_| { p.tick(0.016, FACTS); });
        step(&mut p, 600);
        assert!((0..600).all(|_| { step(&mut p, 1); !p.fetch(440.0, 520.0) }), "nobody said yes");
        p.set("pictures", "true");
        assert!((0..60 * 200).any(|_| { step(&mut p, 1); p.fetch(440.0, 520.0) }), "he never had time");
        let mut seen_moving = false;
        for _ in 0..60 * 20 {
            step(&mut p, 1);
            seen_moving |= p.gift().is_some_and(|g| (0.0..640.0).contains(&g.0));
        }
        assert!(seen_moving);
        let g = p.gift().expect("it lies there");
        assert!(g.0 >= -1.0 && g.0 <= 641.0 && (g.1 - 1760.0).abs() < 2.0, "{g:?}");
        let s = &p.shots()[0];
        assert!((0.0..=1080.0).contains(&s.x), "he is back too");
        p.move_gift(300.0, 300.0, true);
        p.move_gift(300.0, 300.0, false);
        step(&mut p, 60);
        assert_eq!(p.gift(), Some((300.0, 300.0)));
        // It goes away by itself.
        step(&mut p, 60 * 140);
        assert!(p.gift().is_none());
        assert!(!p.drawing().3.is_empty());
    }

    #[test]
    fn cares_about_the_battery() {
        let mut p = phone("battery");
        let mut say = |percent, charging| {
            let facts = Facts { battery: Some(Battery { percent, charging }), ..FACTS };
            let mut said = Vec::new();
            for _ in 0..60 * 12 {
                p.tick(0.016, facts);
                said.extend(p.words(0));
            }
            let pack = &p.home.gremlins[0].pack;
            ["battery", "battery_empty", "charging"].map(|t| pack.lines(t).iter().any(|l| said.contains(l)))
        };
        assert_eq!(say(60, false), [false; 3]);
        assert_eq!(say(18, false), [true, false, false]);
        assert_eq!(say(7, false), [false, true, false]);
        assert_eq!(say(7, true), [false, false, true]);
    }
}
