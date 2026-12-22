//! Grumble's brain: where he is, how he feels, and what he does next.
//! No windows or drawing in here, so all of it can be tested on its own.

use crate::pack::Pack;
use std::cell::RefCell;

/// Random numbers without needing `&mut`.
struct Dice(RefCell<fastrand::Rng>);
impl Dice {
    fn f64(&self) -> f64 {
        self.0.borrow_mut().f64()
    }
    fn usize(&self, below: std::ops::RangeTo<usize>) -> usize {
        self.0.borrow_mut().usize(below)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub l: f64,
    pub t: f64,
    pub r: f64,
    pub b: f64,
}

impl Rect {
    pub fn new(l: f64, t: f64, r: f64, b: f64) -> Self {
        Self { l, t, r, b }
    }
    pub fn has(&self, x: f64, y: f64) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Win {
    pub id: u64,
    pub rect: Rect,
}

/// What he can see right now. Everything is in real screen pixels.
#[derive(Clone, Debug, Default)]
pub struct World {
    /// The usable part of each monitor (without the taskbar).
    pub areas: Vec<Rect>,
    /// Open windows, the front one first.
    pub wins: Vec<Win>,
    pub cursor: Option<(f64, f64)>,
    pub mouse_down: bool,
    pub can_climb: bool,
    pub can_steal: bool,
    /// Width and height of his picture on screen.
    pub size: f64,
    /// Screen pixels per "normal" pixel.
    pub scale: f64,
}

#[derive(Clone, Copy, Debug)]
struct Floor {
    l: f64,
    r: f64,
    y: f64,
    win: Option<u64>,
}

impl World {
    fn floors(&self) -> Vec<Floor> {
        let mut out: Vec<Floor> =
            self.areas.iter().map(|a| Floor { l: a.l, r: a.r, y: a.b, win: None }).collect();
        if !self.can_climb {
            return out;
        }
        for (i, w) in self.wins.iter().enumerate() {
            let y = w.rect.t;
            for a in &self.areas {
                // He needs room to stand, and very low windows are just the floor.
                if y - self.size * 0.85 < a.t || y > a.b - self.size * 0.25 {
                    continue;
                }
                let mut open = vec![(w.rect.l.max(a.l), w.rect.r.min(a.r))];
                for front in &self.wins[..i] {
                    let f = front.rect;
                    // Hidden behind another window at the height of his feet?
                    if f.t < y && f.b > y {
                        open = open
                            .into_iter()
                            .flat_map(|(l, r)| [(l, r.min(f.l)), (l.max(f.r), r)])
                            .collect();
                    }
                }
                out.extend(
                    open.into_iter()
                        .filter(|(l, r)| r - l > self.size * 0.4)
                        .map(|(l, r)| Floor { l, r, y, win: Some(w.id) }),
                );
            }
        }
        out
    }

    fn win(&self, id: u64) -> Option<Rect> {
        self.wins.iter().find(|w| w.id == id).map(|w| w.rect)
    }

    /// Is this spot covered by a window in front of `id`?
    fn covered(&self, id: u64, x: f64, y: f64) -> bool {
        self.wins.iter().take_while(|w| w.id != id).any(|w| w.rect.has(x, y))
    }

    fn bounds(&self) -> Rect {
        self.areas.iter().fold(Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN), |m, a| {
            Rect::new(m.l.min(a.l), m.t.min(a.t), m.r.max(a.r), m.b.max(a.b))
        })
    }

    /// Is this spot under the floor of a monitor, or past the side of all of them?
    fn blocked(&self, x: f64, y: f64) -> bool {
        !self.areas.iter().any(|a| x >= a.l && x <= a.r && y <= a.b + 1.0)
    }

    pub fn nearest_area(&self, x: f64, y: f64) -> Option<Rect> {
        let far = |a: &Rect| {
            let dx = (a.l - x).max(x - a.r).max(0.0);
            let dy = (a.t - y).max(y - a.b).max(0.0);
            dx * dx + dy * dy
        };
        self.areas.iter().min_by(|a, b| far(a).total_cmp(&far(b))).copied()
    }
}

/// Things that happen on the computer that he can have an opinion on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Hello,
    Typing,
    Browser,
    Code,
    Game,
    Music,
    Video,
    Chat,
    Art,
    Away,
    Back,
    Late,
    Morning,
    LowBattery,
    ManyWindows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Fine,
    Bored,
    Sleepy,
    Angry,
    Happy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    Window(u64),
    Screen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    /// Standing around with one of the still moves (idle, sit, dance, angry...).
    Pose(&'static str, f64),
    Walk(f64),
    Climb(Edge, f64),
    Nap(f64),
    Fall,
    Land(f64),
    Held,
    /// Running at the mouse. The number is how long before he gives up.
    Chase(f64),
    Leap(f64),
    /// He has the mouse! For this many more seconds.
    Carry(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub text: String,
    left: f64,
}

pub struct Brain {
    pub x: f64,
    /// Where his feet are.
    pub y: f64,
    vx: f64,
    vy: f64,
    pub right: bool,
    doing: Doing,
    ground: Option<u64>,
    ground_rect: Option<Rect>,
    spin: bool,

    anger: f64,
    joy: f64,
    tired: f64,
    bored: f64,

    move_name: &'static str,
    clock: f64,
    pub bubble: Option<Bubble>,
    quiet: f64,
    steal_wait: f64,
    rub: f64,
    last_cursor: Option<(f64, f64)>,
    trail: Vec<(f64, f64, f64)>,
    now: f64,
    rng: Dice,
    last_line: String,

    /// Set when he wants the real mouse moved here.
    pub push_cursor: Option<(f64, f64)>,
}

const GRAVITY: f64 = 1900.0;
const WALK: f64 = 62.0;
const CLIMB: f64 = 70.0;
const RUN: f64 = 260.0;

impl Brain {
    pub fn new(seed: u64) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            right: true,
            doing: Doing::Fall,
            ground: None,
            ground_rect: None,
            spin: false,
            anger: 0.0,
            joy: 0.0,
            tired: 0.1,
            bored: 0.0,
            move_name: "fall",
            clock: 0.0,
            bubble: None,
            quiet: 0.0,
            steal_wait: 150.0,
            rub: 0.0,
            last_cursor: None,
            trail: Vec::new(),
            now: 0.0,
            rng: Dice(RefCell::new(fastrand::Rng::with_seed(seed))),
            last_line: String::new(),
            push_cursor: None,
        }
    }

    /// Drop him in from the top of the main screen.
    pub fn enter(&mut self, w: &World) {
        if let Some(a) = w.areas.first() {
            self.x = a.l + (a.r - a.l) * (0.25 + 0.5 * self.rng.f64());
            self.y = a.t + w.size;
            self.start_fall(0.0, 0.0, false);
        }
    }

    pub fn mood(&self) -> Mood {
        [
            (self.anger, Mood::Angry),
            (self.joy, Mood::Happy),
            (self.tired, Mood::Sleepy),
            (self.bored, Mood::Bored),
        ]
        .into_iter()
        .filter(|(v, _)| *v > 0.5)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Mood::Fine, |(_, m)| m)
    }

    pub fn is_held(&self) -> bool {
        self.doing == Doing::Held
    }

    pub fn on_window(&self) -> bool {
        self.ground.is_some() || matches!(self.doing, Doing::Climb(Edge::Window(_), _))
    }

    /// For testing: he wants the mouse right away.
    #[cfg(debug_assertions)]
    pub fn itch(&mut self) {
        self.steal_wait = 0.0;
    }

    /// Say exactly this.
    pub fn shout(&mut self, text: String) {
        self.bubble = Some(Bubble { text, left: 8.0 });
        self.quiet = 20.0;
    }

    /// How long the app can wait before the next step. Resting is cheap.
    pub fn next_tick_ms(&self) -> u64 {
        match self.doing {
            Doing::Pose(..) | Doing::Land(_) => 40,
            Doing::Nap(_) => 90,
            _ => 16,
        }
    }

    /// The picture to show: move name and frame number (from 0).
    pub fn frame(&self, pack: &Pack) -> (String, usize) {
        let (name, m) = pack.find(self.move_name);
        let n = (self.clock * m.fps) as usize;
        let i = if m.looped { n % m.frames } else { n.min(m.frames - 1) };
        (name.to_string(), i)
    }

    // ---- things the user does ----

    pub fn grab(&mut self, pack: &Pack) {
        self.doing = Doing::Held;
        self.trail.clear();
        self.ground = None;
        self.bored = 0.0;
        self.tired *= 0.6;
        self.anger = (self.anger + 0.14).min(1.0);
        self.say(pack, "held", true);
    }

    pub fn drop(&mut self, w: &World, pack: &Pack) {
        if self.doing != Doing::Held {
            return;
        }
        let (mut vx, mut vy) = (0.0, 0.0);
        if let (Some(a), Some(b)) = (self.trail.first(), self.trail.last()) {
            let dt = b.0 - a.0;
            if dt > 0.01 {
                vx = (b.1 - a.1) / dt;
                vy = (b.2 - a.2) / dt;
            }
        }
        let top = 2600.0 * w.scale;
        let speed = vx.hypot(vy);
        if speed > top {
            vx *= top / speed;
            vy *= top / speed;
        }
        let thrown = speed > 500.0 * w.scale;
        if thrown {
            self.anger = (self.anger + 0.25).min(1.0);
            self.say(pack, "thrown", true);
        }
        self.start_fall(vx, vy, thrown);
    }

    pub fn event(&mut self, e: Event, pack: &Pack) {
        let resting = matches!(self.doing, Doing::Pose(..) | Doing::Walk(_) | Doing::Nap(_));
        let pose = |b: &mut Self, name: &'static str, secs: f64| {
            if resting {
                b.set(Doing::Pose(name, secs));
            }
        };
        let topic = match e {
            Event::Hello => "hello",
            Event::Typing => {
                self.anger = (self.anger + 0.2).min(1.0);
                pose(self, "cover", 3.5);
                "typing"
            }
            Event::Music => {
                self.joy = (self.joy + 0.5).min(1.0);
                self.bored = 0.0;
                pose(self, "dance", 9.0);
                "music"
            }
            Event::Video => {
                self.bored = 0.0;
                pose(self, "sit", 14.0);
                "video"
            }
            Event::Game => {
                self.joy = (self.joy + 0.3).min(1.0);
                "game"
            }
            Event::Browser => "browser",
            Event::Code => "code",
            Event::Chat => "chat",
            Event::Art => "art",
            Event::Away => {
                if resting {
                    self.set(Doing::Nap(f64::MAX));
                }
                return;
            }
            Event::Back => {
                if matches!(self.doing, Doing::Nap(_)) {
                    self.set(Doing::Pose("idle", 3.0));
                }
                "back"
            }
            Event::Late => {
                self.tired = self.tired.max(0.8);
                "late"
            }
            Event::Morning => "morning",
            Event::LowBattery => "battery",
            Event::ManyWindows => "windows",
        };
        self.say(pack, topic, matches!(e, Event::Hello | Event::Back | Event::LowBattery));
    }

    /// Say a line about `topic`. Unless it is urgent, he will not talk too often.
    pub fn say(&mut self, pack: &Pack, topic: &str, urgent: bool) {
        if !urgent && self.quiet > 0.0 {
            return;
        }
        let lines = pack.lines(topic);
        if lines.is_empty() {
            return;
        }
        let mut line = &lines[self.rng.usize(..lines.len())];
        if *line == self.last_line {
            line = &lines[self.rng.usize(..lines.len())];
        }
        self.last_line = line.clone();
        let secs = 2.2 + line.chars().count() as f64 * 0.055;
        self.bubble = Some(Bubble { text: line.clone(), left: secs });
        self.quiet = secs + 22.0;
    }

    // ---- one step of his life ----

    pub fn tick(&mut self, dt: f64, w: &World, pack: &Pack) {
        let dt = dt.clamp(0.0, 0.1);
        self.now += dt;
        self.clock += dt;
        self.push_cursor = None;
        self.quiet = (self.quiet - dt).max(0.0);
        self.steal_wait = (self.steal_wait - dt).max(0.0);
        if let Some(b) = &mut self.bubble {
            b.left -= dt;
            if b.left <= 0.0 {
                self.bubble = None;
            }
        }
        if w.areas.is_empty() {
            return;
        }
        self.feel(dt);
        self.feel_rub(dt, w, pack);

        // Stay on the thing he is standing on, or fall off it.
        if matches!(self.doing, Doing::Pose(..) | Doing::Walk(_) | Doing::Nap(_) | Doing::Land(_) | Doing::Chase(_)) {
            self.follow_ground(w, pack);
        }

        match self.doing {
            Doing::Pose(name, left) => {
                if left <= dt {
                    self.choose(w, pack);
                } else {
                    self.doing = Doing::Pose(name, left - dt);
                }
            }
            Doing::Nap(left) => {
                self.tired = (self.tired - dt * 0.02).max(0.0);
                self.bored = (self.bored - dt * 0.01).max(0.0);
                if left <= dt {
                    self.set(Doing::Pose("idle", 2.0));
                    self.say(pack, "wake", false);
                } else {
                    self.doing = Doing::Nap(left - dt);
                }
            }
            Doing::Land(left) => {
                if left <= dt {
                    self.set(Doing::Pose("idle", 1.0 + self.rng.f64()));
                } else {
                    self.doing = Doing::Land(left - dt);
                }
            }
            Doing::Walk(left) => {
                if left <= dt {
                    self.set(Doing::Pose(self.still(), 1.5 + 3.0 * self.rng.f64()));
                } else {
                    self.doing = Doing::Walk(left - dt);
                    let speed = if self.mood() == Mood::Angry { WALK * 1.5 } else { WALK };
                    self.step(speed * w.scale * dt, w, pack);
                }
            }
            Doing::Climb(edge, until) => self.climb(edge, until, dt, w, pack),
            Doing::Held => self.dangle(dt, w),
            Doing::Fall => self.fly(dt, w, pack),
            Doing::Chase(left) => self.chase(left - dt, dt, w, pack),
            Doing::Leap(_) => {
                self.fly(dt, w, pack);
                if let (Doing::Leap(left), Some(c)) = (self.doing, w.cursor) {
                    let hands = (self.x, self.y - w.size * 0.75);
                    if (c.0 - hands.0).hypot(c.1 - hands.1) < w.size * 0.45 && !w.mouse_down {
                        self.set(Doing::Carry(1.2));
                        self.joy = (self.joy + 0.4).min(1.0);
                        self.say(pack, "steal", true);
                    } else if left < dt {
                        self.set(Doing::Fall);
                    } else {
                        self.doing = Doing::Leap(left - dt);
                    }
                }
            }
            Doing::Carry(left) => self.carry(left - dt, dt, w),
        }
        self.pick_move();
    }

    fn set(&mut self, d: Doing) {
        self.doing = d;
        self.pick_move();
    }

    fn pick_move(&mut self) {
        let name = match self.doing {
            Doing::Pose(n, _) => n,
            Doing::Walk(_) => "walk",
            Doing::Climb(..) => "climb",
            Doing::Nap(_) => "nap",
            Doing::Fall if self.spin => "tumble",
            Doing::Fall | Doing::Leap(_) => "fall",
            Doing::Land(_) => "land",
            Doing::Held => "held",
            Doing::Chase(_) | Doing::Carry(_) => "steal",
        };
        if name != self.move_name {
            self.move_name = name;
            self.clock = 0.0;
        }
    }

    fn feel(&mut self, dt: f64) {
        self.anger = (self.anger - dt / 60.0).max(0.0);
        self.joy = (self.joy - dt / 70.0).max(0.0);
        if !matches!(self.doing, Doing::Nap(_)) {
            self.tired = (self.tired + dt / 700.0).min(1.0);
            self.bored = (self.bored + dt / 300.0).min(1.0);
        }
    }

    /// Rubbing the mouse over him counts as petting. He likes it. Do not tell anyone.
    fn feel_rub(&mut self, dt: f64, w: &World, pack: &Pack) {
        let last = std::mem::replace(&mut self.last_cursor, w.cursor);
        self.rub = (self.rub - dt * 0.35).max(0.0);
        let (Some(c), Some(l)) = (w.cursor, last) else { return };
        let on_him = (c.0 - self.x).abs() < w.size * 0.3 && c.1 < self.y && c.1 > self.y - w.size * 0.8;
        if !on_him || w.mouse_down || !matches!(self.doing, Doing::Pose(..) | Doing::Walk(_) | Doing::Nap(_)) {
            return;
        }
        self.rub += (c.0 - l.0).hypot(c.1 - l.1) / (w.size * 5.0);
        if self.rub > 1.0 {
            self.rub = 0.0;
            self.joy = 1.0;
            self.anger = 0.0;
            self.bored = 0.0;
            self.set(Doing::Pose("happy", 2.6));
            self.say(pack, "pet", true);
        }
    }

    fn still(&self) -> &'static str {
        match self.mood() {
            Mood::Fine => "idle",
            Mood::Bored => "bored",
            Mood::Sleepy => "sleepy",
            Mood::Angry => "angry",
            Mood::Happy => "happy",
        }
    }

    /// Decide what to do next.
    fn choose(&mut self, w: &World, pack: &Pack) {
        let mood = self.mood();
        let roll = self.rng.f64();
        if self.wants_mouse(w) {
            self.steal_wait = 240.0 + 360.0 * self.rng.f64();
            self.set(Doing::Chase(4.0));
            return;
        }
        if self.tired > 0.45 && roll < self.tired * 0.4 {
            self.set(Doing::Nap(35.0 + 60.0 * self.rng.f64()));
            self.say(pack, "nap", false);
            return;
        }
        if self.rng.f64() < 0.3 {
            let topic = match mood {
                Mood::Fine => "idle",
                Mood::Bored => "bored",
                Mood::Sleepy => "sleepy",
                Mood::Angry => "angry",
                Mood::Happy => "happy",
            };
            self.say(pack, topic, false);
        }
        let jumpy = if mood == Mood::Bored || mood == Mood::Happy { 0.22 } else { 0.1 };
        if self.rng.f64() < jumpy && self.jump_to_window(w) {
            self.bored *= 0.5;
            return;
        }
        if roll < 0.6 {
            if self.rng.f64() < 0.4 {
                self.right = !self.right;
            }
            self.set(Doing::Walk(2.5 + 7.0 * self.rng.f64()));
        } else if roll < 0.75 {
            self.set(Doing::Pose("sit", 5.0 + 8.0 * self.rng.f64()));
        } else {
            self.set(Doing::Pose(self.still(), 2.0 + 4.0 * self.rng.f64()));
        }
    }

    fn wants_mouse(&self, w: &World) -> bool {
        let Some(c) = w.cursor else { return false };
        w.can_steal
            && !w.mouse_down
            && self.steal_wait <= 0.0
            && self.mood() != Mood::Sleepy
            && (c.0 - self.x).abs() < 700.0 * w.scale
            && c.1 < self.y
            && self.y - c.1 < 480.0 * w.scale
    }

    fn follow_ground(&mut self, w: &World, pack: &Pack) {
        let floors = w.floors();
        if let Some(id) = self.ground {
            let Some(rect) = w.win(id) else { return self.start_fall(0.0, 0.0, false) };
            if let Some(old) = self.ground_rect {
                let (dx, dy) = (rect.l - old.l, rect.t - old.t);
                if dx.abs() > w.size * 0.8 || dy.abs() > w.size * 0.6 {
                    self.say(pack, "shaken", false);
                    self.anger = (self.anger + 0.1).min(1.0);
                    return self.start_fall(dx.signum() * 120.0 * w.scale, -160.0 * w.scale, true);
                }
                // Resizing from the left moves the edge, but not the floor under him.
                if (rect.r - old.r - dx).abs() < 1.0 {
                    self.x += dx;
                }
            }
            self.ground_rect = Some(rect);
            self.y = rect.t;
        }
        let here = |f: &&Floor| f.win == self.ground && self.x >= f.l - 1.0 && self.x <= f.r + 1.0;
        let best = floors
            .iter()
            .filter(here)
            .min_by(|a, b| (a.y - self.y).abs().total_cmp(&(b.y - self.y).abs()))
            .copied();
        match best {
            Some(f) if f.y - self.y > 4.0 => self.start_fall(0.0, 0.0, false),
            Some(f) => self.y = f.y,
            None => self.start_fall(0.0, 0.0, false),
        }
    }

    /// Move sideways on the current floor. Handles ends, walls and climbing.
    fn step(&mut self, dist: f64, w: &World, pack: &Pack) {
        let dir = if self.right { 1.0 } else { -1.0 };
        let reach = pack.wall_offset() * w.size;
        let (hand0, nx) = (self.x + dir * reach, self.x + dir * dist);
        let hand1 = nx + dir * reach;

        // Did his hands just reach the side of a window?
        if w.can_climb {
            for win in &w.wins {
                if Some(win.id) == self.ground {
                    continue;
                }
                let edge = if self.right { win.rect.l } else { win.rect.r };
                let crossed = (edge - hand0) * dir >= 0.0 && (hand1 - edge) * dir > 0.0;
                let tall = win.rect.t < self.y - w.size && win.rect.b > self.y - w.size * 1.2;
                let room = w.floors().iter().any(|f| f.win == Some(win.id));
                if crossed && tall && room && !w.covered(win.id, edge + dir, self.y - w.size * 0.6) && self.rng.f64() < 0.4 {
                    self.set(Doing::Climb(Edge::Window(win.id), 0.0));
                    self.ground = None;
                    self.say(pack, "climb", false);
                    return;
                }
            }
        }

        let floors = w.floors();
        let on = |x: f64| floors.iter().any(|f| f.win == self.ground && (f.y - self.y).abs() < 6.0 && x >= f.l && x <= f.r);
        let ahead = nx + dir * w.size * 0.12;
        if on(ahead) || (on(nx) && self.ground.is_some()) {
            self.x = nx;
            return;
        }
        if self.ground.is_some() {
            // The end of a window. Hop off, or turn around.
            if self.rng.f64() < 0.4 {
                self.x = nx + dir * w.size * 0.1;
                self.start_fall(dir * 90.0 * w.scale, -140.0 * w.scale, false);
            } else {
                self.right = !self.right;
            }
            return;
        }
        if w.areas.iter().any(|a| a.has(ahead, self.y - 2.0)) {
            // The next monitor's floor is lower, so he drops down to it.
            self.x = ahead;
            return self.start_fall(dir * WALK * w.scale, 0.0, false);
        }
        // The side of the screen.
        if w.can_climb && self.rng.f64() < 0.3 {
            if let Some(a) = w.nearest_area(self.x, self.y - 1.0) {
                let tall = a.b - a.t;
                let until = a.t + w.size * 1.1 + self.rng.f64() * tall * 0.5;
                self.set(Doing::Climb(Edge::Screen, until));
                self.say(pack, "climb", false);
                return;
            }
        }
        self.right = !self.right;
    }

    fn climb(&mut self, edge: Edge, until: f64, dt: f64, w: &World, pack: &Pack) {
        let dir = if self.right { 1.0 } else { -1.0 };
        let reach = pack.wall_offset() * w.size;
        self.y -= CLIMB * w.scale * dt;
        match edge {
            Edge::Window(id) => {
                let Some(r) = w.win(id) else { return self.start_fall(0.0, 0.0, false) };
                let side = if self.right { r.l } else { r.r };
                let x = side - dir * reach;
                if (x - self.x).abs() > w.size * 0.6 || w.covered(id, side + dir, self.y - w.size * 0.4) || self.y < r.t - 2.0 && self.y < r.t - w.size {
                    return self.start_fall(-dir * 80.0 * w.scale, 0.0, false);
                }
                self.x = x;
                if self.y <= r.t + w.size * 0.25 {
                    // Over the top!
                    self.x = side + dir * w.size * 0.22;
                    self.y = r.t;
                    self.ground = Some(id);
                    self.ground_rect = Some(r);
                    self.bored *= 0.4;
                    self.set(Doing::Pose("idle", 1.2));
                }
            }
            Edge::Screen => {
                let Some(a) = w.nearest_area(self.x, self.y - 1.0) else { return };
                self.x = if self.right { a.r } else { a.l } - dir * reach;
                if self.y <= until {
                    self.right = !self.right;
                    self.start_fall(-dir * (160.0 + 260.0 * self.rng.f64()) * w.scale, -260.0 * w.scale, false);
                }
            }
        }
    }

    fn jump_to_window(&mut self, w: &World) -> bool {
        let (up, side) = (430.0 * w.scale, 520.0 * w.scale);
        let spots: Vec<Floor> = w
            .floors()
            .into_iter()
            .filter(|f| f.win.is_some() && f.win != self.ground)
            .filter(|f| f.y < self.y - w.size * 0.5 && f.y > self.y - up)
            .filter(|f| f.l - self.x < side && self.x - f.r < side)
            .collect();
        if spots.is_empty() {
            return false;
        }
        let f = spots[self.rng.usize(..spots.len())];
        let pad = ((f.r - f.l) * 0.3).min(w.size * 0.5);
        let tx = self.x.clamp(f.l + pad, f.r - pad);
        let g = GRAVITY * w.scale;
        let rise = self.y - f.y + 40.0 * w.scale;
        let vy = (2.0 * g * rise).sqrt();
        let time = vy / g + (2.0 * 40.0 * w.scale / g).sqrt();
        self.right = tx >= self.x;
        self.start_fall((tx - self.x) / time, -vy, false);
        true
    }

    fn start_fall(&mut self, vx: f64, vy: f64, spin: bool) {
        (self.vx, self.vy, self.spin) = (vx, vy, spin);
        self.ground = None;
        self.ground_rect = None;
        if vx.abs() > 1.0 {
            self.right = vx > 0.0;
        }
        self.set(Doing::Fall);
    }

    /// Fly through the air and land on the first thing below him.
    fn fly(&mut self, dt: f64, w: &World, pack: &Pack) {
        let y0 = self.y;
        self.vy = (self.vy + GRAVITY * w.scale * dt).min(2800.0 * w.scale);
        let x0 = self.x;
        self.x += self.vx * dt;
        self.y += self.vy * dt;

        let b = w.bounds();
        let half = w.size * 0.2;
        if w.blocked(self.x, y0) && !w.blocked(x0, y0) {
            // The side of a lower monitor works like a wall.
            self.x = x0;
            self.vx = -self.vx * 0.55;
            self.right = self.vx > 0.0;
        }
        if self.x < b.l + half || self.x > b.r - half {
            self.x = self.x.clamp(b.l + half, b.r - half);
            self.vx = -self.vx * 0.55;
            self.right = self.vx > 0.0;
        }
        if self.y - w.size < b.t - w.size * 3.0 && self.vy < 0.0 {
            self.vy *= 0.5;
        }
        if self.vy < 0.0 {
            return;
        }
        let hit = w
            .floors()
            .into_iter()
            .filter(|f| self.x >= f.l && self.x <= f.r && f.y >= y0 - 1.0 && f.y <= self.y)
            .min_by(|a, b| a.y.total_cmp(&b.y));
        if let Some(f) = hit {
            return self.land(f, w, pack);
        }
        // Between monitors, or under every floor: put him back on the closest one.
        if self.y > b.b || !w.areas.iter().any(|a| self.x >= a.l && self.x <= a.r && self.y <= a.b) {
            if let Some(a) = w.nearest_area(self.x, self.y) {
                self.x = self.x.clamp(a.l + half, a.r - half);
                self.land(Floor { l: a.l, r: a.r, y: a.b, win: None }, w, pack);
            }
        }
    }

    fn land(&mut self, f: Floor, w: &World, pack: &Pack) {
        let hard = self.vy > 1250.0 * w.scale || self.spin;
        self.y = f.y;
        if self.spin && self.vy > 500.0 * w.scale {
            // One little bounce first.
            self.vy = -self.vy * 0.32;
            self.vx *= 0.5;
            if self.vy > -420.0 * w.scale {
                self.spin = false;
            }
            return;
        }
        self.ground = f.win;
        self.ground_rect = f.win.and_then(|id| w.win(id));
        self.vx = 0.0;
        self.vy = 0.0;
        self.spin = false;
        self.set(Doing::Land(if hard { 0.9 } else { 0.35 }));
        if hard {
            self.say(pack, "land", false);
        }
    }

    fn dangle(&mut self, dt: f64, w: &World) {
        let Some(c) = w.cursor else { return };
        self.trail.push((self.now, c.0, c.1));
        let now = self.now;
        self.trail.retain(|p| now - p.0 < 0.09);
        // Swing over to hang from the mouse instead of jumping there.
        let k = 1.0 - (-dt * 22.0f64).exp();
        self.x += (c.0 - self.x) * k;
        self.y += (c.1 + w.size * 0.74 - self.y) * k;
    }

    fn chase(&mut self, left: f64, dt: f64, w: &World, pack: &Pack) {
        let (Some(c), true) = (w.cursor, left > 0.0 && w.can_steal && !w.mouse_down) else {
            return self.set(Doing::Pose("angry", 1.5));
        };
        let dx = c.0 - self.x;
        self.right = dx > 0.0;
        if dx.abs() < 190.0 * w.scale {
            // Close enough. Jump so his hands meet the mouse.
            let time = 0.42;
            let dy = c.1 - (self.y - w.size * 0.75);
            let (vx, vy) = (dx / time, dy / time - GRAVITY * w.scale * time / 2.0);
            self.start_fall(vx, vy, false);
            return self.set(Doing::Leap(time + 0.25));
        }
        self.doing = Doing::Chase(left);
        let before = self.x;
        self.step(RUN * w.scale * dt, w, pack);
        if self.x == before && matches!(self.doing, Doing::Chase(_)) {
            self.set(Doing::Pose("angry", 1.5));
        }
    }

    fn carry(&mut self, left: f64, dt: f64, w: &World) {
        if left <= 0.0 || !w.can_steal || w.mouse_down {
            return self.start_fall(self.vx * 0.3, self.vy.max(0.0), false);
        }
        let dir = if self.right { 1.0 } else { -1.0 };
        self.vx = dir * RUN * w.scale;
        self.vy += GRAVITY * w.scale * dt;
        let (x0, y0) = (self.x, self.y);
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if w.blocked(self.x, y0) {
            self.x = x0;
            self.right = !self.right;
        }
        let b = w.bounds();
        if self.x < b.l + w.size * 0.3 || self.x > b.r - w.size * 0.3 {
            self.x = self.x.clamp(b.l + w.size * 0.3, b.r - w.size * 0.3);
            self.right = !self.right;
        }
        let floor = w
            .floors()
            .into_iter()
            .filter(|f| self.vy >= 0.0 && self.x >= f.l && self.x <= f.r && f.y >= y0 - 1.0 && f.y <= self.y)
            .map(|f| f.y)
            .min_by(f64::total_cmp);
        if let Some(y) = floor {
            self.y = y;
            self.vy = 0.0;
        }
        self.push_cursor = Some((self.x, self.y - w.size * 0.84));
        self.doing = Doing::Carry(left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World {
            areas: vec![Rect::new(0.0, 0.0, 1920.0, 1040.0)],
            can_climb: true,
            can_steal: true,
            size: 128.0,
            scale: 1.0,
            ..Default::default()
        }
    }
    fn pack() -> Pack {
        crate::pack::built_in("grumble").unwrap()
    }
    fn at(x: f64, y: f64) -> Brain {
        let mut b = Brain::new(7);
        (b.x, b.y) = (x, y);
        b
    }
    fn run(b: &mut Brain, w: &World, p: &Pack, secs: f64) {
        for _ in 0..(secs * 60.0) as usize {
            b.tick(1.0 / 60.0, w, p);
        }
    }

    #[test]
    fn falls_and_lands_on_the_floor() {
        let (w, p) = (world(), pack());
        let mut b = at(500.0, 200.0);
        run(&mut b, &w, &p, 1.5);
        assert_eq!(b.y, 1040.0);
        assert_eq!(b.ground, None);
    }

    #[test]
    fn lands_on_a_window_and_rides_it() {
        let (mut w, p) = (world(), pack());
        w.wins.push(Win { id: 5, rect: Rect::new(300.0, 600.0, 900.0, 900.0) });
        let mut b = at(500.0, 300.0);
        run(&mut b, &w, &p, 0.8);
        assert_eq!((b.y, b.ground), (600.0, Some(5)));
        b.set(Doing::Pose("idle", 9.0));
        w.wins[0].rect = Rect::new(310.0, 590.0, 910.0, 890.0);
        b.tick(0.016, &w, &p);
        assert_eq!((b.x, b.y), (510.0, 590.0));
        w.wins.clear();
        run(&mut b, &w, &p, 2.0);
        assert_eq!(b.y, 1040.0);
    }

    #[test]
    fn does_not_stand_on_covered_parts() {
        let mut w = world();
        w.wins.push(Win { id: 1, rect: Rect::new(400.0, 300.0, 700.0, 900.0) });
        w.wins.push(Win { id: 2, rect: Rect::new(300.0, 600.0, 1000.0, 900.0) });
        let f: Vec<_> = w.floors().into_iter().filter(|f| f.win == Some(2)).map(|f| (f.l, f.r)).collect();
        assert_eq!(f, [(300.0, 400.0), (700.0, 1000.0)]);
    }

    #[test]
    fn climbs_to_the_top_of_a_window() {
        let (mut w, p) = (world(), pack());
        w.wins.push(Win { id: 9, rect: Rect::new(800.0, 500.0, 1400.0, 1000.0) });
        let mut b = at(800.0 - p.wall_offset() * 128.0, 1040.0);
        b.set(Doing::Climb(Edge::Window(9), 0.0));
        run(&mut b, &w, &p, 9.0);
        assert_eq!((b.y, b.ground), (500.0, Some(9)));
    }

    #[test]
    fn stays_on_the_bottom_when_he_cannot_climb() {
        let (mut w, p) = (world(), pack());
        w.can_climb = false;
        w.can_steal = false;
        w.cursor = Some((900.0, 900.0));
        w.wins.push(Win { id: 9, rect: Rect::new(300.0, 500.0, 1400.0, 1000.0) });
        let mut b = at(500.0, 1040.0);
        for _ in 0..60 * 60 * 20 {
            b.tick(1.0 / 60.0, &w, &p);
            assert!(b.y > 1039.0 && b.push_cursor.is_none());
        }
    }

    #[test]
    fn a_throw_makes_him_fly_and_angry() {
        let (mut w, p) = (world(), pack());
        let mut b = at(500.0, 1040.0);
        b.grab(&p);
        for i in 0..12 {
            w.cursor = Some((500.0 + 20.0 * i as f64, 500.0));
            b.tick(1.0 / 60.0, &w, &p);
        }
        let (x, anger) = (b.x, b.anger);
        b.drop(&w, &p);
        assert!(b.anger > anger && b.spin);
        run(&mut b, &w, &p, 3.0);
        assert!(b.x > x + 200.0);
        assert_eq!(b.y, 1040.0);
    }

    #[test]
    fn steals_the_mouse_only_for_a_second() {
        let (mut w, p) = (world(), pack());
        let mut b = at(500.0, 1040.0);
        w.cursor = Some((650.0, 800.0));
        b.set(Doing::Chase(4.0));
        let mut stolen = 0;
        for _ in 0..60 * 8 {
            b.tick(1.0 / 60.0, &w, &p);
            if let Some(c) = b.push_cursor {
                w.cursor = Some(c);
                stolen += 1;
            }
        }
        assert!(stolen > 30 && stolen < 90, "{stolen} ticks");
    }

    #[test]
    fn never_steals_while_a_button_is_down_or_when_turned_off() {
        for (down, on) in [(true, true), (false, false)] {
            let (mut w, p) = (world(), pack());
            (w.mouse_down, w.can_steal) = (down, on);
            w.cursor = Some((650.0, 900.0));
            let mut b = at(500.0, 1040.0);
            b.steal_wait = 0.0;
            for _ in 0..60 * 300 {
                b.tick(1.0 / 60.0, &w, &p);
                assert!(b.push_cursor.is_none());
            }
        }
    }

    #[test]
    fn a_long_life_stays_on_the_screens() {
        for seed in 0..12 {
            let (mut w, p) = (world(), pack());
            w.areas.push(Rect::new(1920.0, 200.0, 3200.0, 1200.0));
            w.wins.push(Win { id: 1, rect: Rect::new(200.0, 700.0, 800.0, 1040.0) });
            w.wins.push(Win { id: 2, rect: Rect::new(1500.0, 400.0, 2300.0, 900.0) });
            let mut b = Brain::new(seed);
            b.enter(&w);
            let mut moves = std::collections::HashSet::new();
            for i in 0..30 * 60 * 20 {
                if i % 5000 == 0 {
                    w.wins[0].rect.l = 100.0 + (i % 700) as f64;
                    w.cursor = Some(((i % 3000) as f64, 900.0));
                }
                b.tick(1.0 / 30.0, &w, &p);
                moves.insert(b.move_name);
                assert!(b.x >= 0.0 && b.x <= 3200.0 && b.y <= 1200.0 && b.y > -400.0, "seed {seed}: {} {}", b.x, b.y);
            }
            assert!(moves.contains("walk") && moves.contains("nap") && moves.contains("climb"), "{moves:?}");
        }
    }

    #[test]
    fn petting_makes_him_happy() {
        let (mut w, p) = (world(), pack());
        let mut b = at(500.0, 1040.0);
        b.set(Doing::Pose("idle", 60.0));
        for i in 0..90 {
            w.cursor = Some((490.0 + 20.0 * (i % 2) as f64, 1000.0));
            b.tick(1.0 / 60.0, &w, &p);
        }
        assert_eq!(b.mood(), Mood::Happy);
    }
}
