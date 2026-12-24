//! Grumble's brain: where he is, how he feels, and what he does next.
//! No windows or drawing in here, so all of it can be tested on its own.

use crate::{food::Life, pack::Pack};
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
    /// How far away a spot is, or 0 when it is inside.
    pub fn distance(&self, x: f64, y: f64) -> f64 {
        (self.l - x).max(x - self.r).max(0.0).hypot((self.t - y).max(y - self.b).max(0.0))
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
    pub can_drag: bool,
    /// Windows that must stay where they are, like maximized ones.
    pub fixed: Vec<u64>,
    /// Width and height of his picture on screen.
    pub size: f64,
    /// Screen pixels per "normal" pixel.
    pub scale: f64,
    /// Bounces for much longer.
    pub bouncy: bool,
    /// The middle of the game being played, if there is one.
    pub game: Option<f64>,
    /// An AI is busy right now.
    pub ai_busy: bool,
    /// A snack that lies on something. He can go and get it.
    pub snack: Option<(Floor, &'static str)>,
    pub in_call: bool,
    /// The user is showing their screen to others.
    pub sharing: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub l: f64,
    pub r: f64,
    pub y: f64,
    pub win: Option<u64>,
}

impl World {
    pub fn floors(&self) -> Vec<Floor> {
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

    pub fn win(&self, id: u64) -> Option<Rect> {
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
        self.areas.iter().min_by(|a, b| a.distance(x, y).total_cmp(&b.distance(x, y))).copied()
    }
}

/// Things that happen on the computer that he can have an opinion on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Typing,
    Browser,
    Code,
    /// A game was opened. Popular ones have their own lines.
    Game(&'static str),
    Music,
    Video,
    Chat,
    Art,
    /// An AI app was opened.
    Ai,
    /// An AI started working, finished, or wants an answer.
    AiStart,
    AiDone,
    AiAsks,
    Away,
    Back,
    Late,
    Morning,
    Hour,
    Holiday(&'static str),
    LowBattery,
    /// Almost empty.
    DyingBattery,
    /// The charger went in.
    Charging,
    FullBattery,
    ManyWindows,
    /// Discord calls. Only if the user allowed it.
    CallStart,
    CallEnd,
    ShareStart,
    ShareEnd,
    Chatty,
    Silent,
    Loud,
}

impl Event {
    /// The name of the lines he picks from.
    pub fn topic(self) -> &'static str {
        match self {
            Event::Typing => "typing",
            Event::Browser => "browser",
            Event::Code => "code",
            Event::Game(name) | Event::Holiday(name) => name,
            Event::Music => "music",
            Event::Video => "video",
            Event::Chat => "chat",
            Event::Art => "art",
            Event::Ai => "ai",
            Event::AiStart => "ai_start",
            Event::AiDone => "ai_done",
            Event::AiAsks => "ai_asks",
            Event::Away => "away",
            Event::Back => "back",
            Event::Late => "late",
            Event::Morning => "morning",
            Event::Hour => "hour",
            Event::LowBattery => "battery",
            Event::DyingBattery => "battery_empty",
            Event::Charging => "charging",
            Event::FullBattery => "battery_full",
            Event::ManyWindows => "windows",
            Event::CallStart => "call_start",
            Event::CallEnd => "call_end",
            Event::ShareStart => "share_start",
            Event::ShareEnd => "share_end",
            Event::Chatty => "chatty",
            Event::Silent => "silent",
            Event::Loud => "loud",
        }
    }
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
    /// Rolling along the ground after a throw.
    Roll,
    /// Turning the right way up again.
    GetUp,
    /// A big jump to another monitor. Goes from 0 to 1.
    Hop(f64),
    /// Running at the mouse. The number is how long before he gives up.
    Chase(f64),
    Leap(f64),
    /// He has the mouse! For this many more seconds.
    Carry(f64),
    /// Running to a snack.
    Seek,
    Eat(f64),
    /// Playing tag with the other gremlin.
    Run(f64),
    /// Moving somebody's window for this many more seconds.
    Drag(u64, Grip, f64),
    /// Getting a picture of this width: first out of the screen, then back with it.
    Fetch(Trip, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Trip {
    Out,
    Back,
}

/// How he holds the window he is dragging.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Push,
    Pull,
    /// He stands on it and makes it go.
    Ride,
}

/// How long he waits for an answer.
const ASK_SECS: f64 = 45.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub text: String,
    /// It is a question with a Yes and a No button.
    pub ask: bool,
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
    /// How far he is turned, in degrees, and how fast he turns.
    angle: f64,
    turn: f64,
    /// Squashed (below 0) or stretched (above 0), like a spring.
    squash: f64,
    squash_v: f64,
    hop: [(f64, f64); 2],
    swing_v: f64,
    held_for: f64,
    dt: f64,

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
    /// Like "3 PM". Goes in lines that have {time} in them.
    pub time_text: String,

    /// Set when he wants the real mouse moved here.
    pub push_cursor: Option<(f64, f64)>,

    /// Set when he wants this window moved: which one, and its new left and top.
    pub push_win: Option<(u64, f64, f64)>,
    drag_wait: f64,
    /// Where the dragged window started, and where its left side should be now.
    drag_from: f64,
    drag_to: f64,

    pub life: Life,
    /// Jumps he made to reach the snack. After a few he gives up.
    tries: u32,
    petted: f64,
    /// He has nothing to say about this one.
    pub mute: bool,
}

pub const GRAVITY: f64 = 1900.0;
const WALK: f64 = 62.0;
const CLIMB: f64 = 70.0;
const RUN: f64 = 260.0;
/// From his feet up to the point he spins around, as a part of his size.
pub const MIDDLE: f64 = 0.27;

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
            angle: 0.0,
            turn: 0.0,
            squash: 0.0,
            squash_v: 0.0,
            hop: [(0.0, 0.0); 2],
            swing_v: 0.0,
            held_for: 0.0,
            dt: 0.016,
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
            time_text: String::new(),
            push_cursor: None,
            push_win: None,
            drag_wait: 40.0,
            drag_from: 0.0,
            drag_to: 0.0,
            life: Life::default(),
            tries: 0,
            petted: -100.0,
            mute: false,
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

    /// How to draw him: turned by this many degrees, and stretched this much (wide, tall).
    pub fn shape(&self) -> (f64, f64, f64) {
        let tall = 1.0 + self.squash;
        (self.angle, 1.0 / tall.sqrt(), tall)
    }

    /// Is he turned enough that his picture no longer matches the upright one?
    pub fn turned(&self) -> bool {
        self.angle.abs() > 12.0
    }

    pub fn is_held(&self) -> bool {
        self.doing == Doing::Held
    }

    /// The window he stands on or climbs.
    pub fn on_window(&self) -> Option<u64> {
        match self.doing {
            Doing::Climb(Edge::Window(id), _) => Some(id),
            _ => self.ground,
        }
    }

    /// The window he is moving.
    pub fn dragged(&self) -> Option<u64> {
        if let Doing::Drag(id, ..) = self.doing { Some(id) } else { None }
    }
    pub fn is_dragging(&self) -> bool {
        self.dragged().is_some()
    }

    /// For testing: he wants the mouse or a window right away.
    #[cfg(debug_assertions)]
    pub fn itch(&mut self, mouse: bool, window: bool) {
        if mouse {
            self.steal_wait = 0.0;
        }
        if window {
            self.drag_wait = 0.0;
        }
    }

    /// Say exactly this.
    pub fn shout(&mut self, text: String) {
        self.bubble = Some(Bubble { text, ask: false, left: 8.0 });
        self.quiet = 20.0;
    }

    /// Ask a yes or no question, and wait next to it. Returns false when it is a bad
    /// moment, like in the air or with no room for the bubble.
    pub fn ask(&mut self, text: &str, w: &World, room: f64) -> bool {
        let area = w.nearest_area(self.x, self.y - 1.0);
        let fits = area.is_some_and(|a| self.y - w.size - room > a.t);
        if !matches!(self.doing, Doing::Pose(..) | Doing::Walk(_)) || !fits {
            return false;
        }
        self.set(Doing::Pose("idle", ASK_SECS));
        self.bubble = Some(Bubble { text: text.into(), ask: true, left: ASK_SECS });
        true
    }

    pub fn asking(&self) -> bool {
        self.bubble.as_ref().is_some_and(|b| b.ask)
    }

    /// The question was answered.
    pub fn answered(&mut self, pack: &Pack, topic: &str) {
        self.bubble = None;
        self.set(Doing::Pose(if topic == "yes" { "happy" } else { "idle" }, 3.0));
        self.say(pack, topic, true);
    }

    /// How long the app can wait before the next step. Resting is cheap.
    pub fn next_tick_ms(&self) -> u64 {
        match self.doing {
            _ if self.squash.abs() > 0.01 || self.squash_v.abs() > 0.1 => 16,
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
        self.swing_v = 0.0;
        self.held_for = 0.0;
        self.squash_v += 3.0;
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
            self.life.throws += 1;
            self.life.like(-0.4);
            self.say(pack, "thrown", true);
        }
        let swing = self.swing_v.to_degrees();
        self.start_fall(vx, vy, thrown || swing.abs() > 400.0);
        self.turn = swing + vx / (w.size * 0.35) * 25.0;
    }

    pub fn event(&mut self, e: Event, pack: &Pack) {
        // He is waiting for an answer.
        if self.asking() {
            return;
        }
        let resting = matches!(self.doing, Doing::Pose(..) | Doing::Walk(_) | Doing::Nap(_));
        let pose = |b: &mut Self, name: &'static str, secs: f64| {
            if resting {
                b.set(Doing::Pose(name, secs));
            }
        };
        match e {
            Event::Typing => {
                self.anger = (self.anger + 0.2).min(1.0);
                pose(self, "cover", 3.5);
            }
            Event::Music => {
                self.joy = (self.joy + 0.5).min(1.0);
                self.bored = 0.0;
                pose(self, "dance", 9.0);
            }
            Event::Video => {
                self.bored = 0.0;
                pose(self, "watch", 14.0);
            }
            Event::Game(_) => {
                self.joy = (self.joy + 0.3).min(1.0);
                self.bored = 0.0;
                pose(self, "watch", 16.0);
            }
            Event::AiStart => pose(self, "laptop", 10.0),
            Event::AiDone => {
                self.joy = (self.joy + 0.3).min(1.0);
                self.squash_v += 4.0;
                pose(self, "happy", 5.0);
            }
            Event::Holiday(_) => pose(self, "dance", 6.0),
            Event::CallStart => pose(self, "sit", 6.0),
            Event::ShareStart => {
                self.joy = (self.joy + 0.4).min(1.0);
                self.bored = 0.0;
                self.squash_v += 4.0;
                pose(self, "happy", 5.0);
            }
            Event::Chatty => pose(self, "watch", 8.0),
            Event::Silent => self.bored = (self.bored + 0.3).min(1.0),
            Event::Loud => {
                self.anger = (self.anger + 0.15).min(1.0);
                self.squash_v += 6.0;
                pose(self, "cover", 4.0);
            }
            Event::Away => {
                if resting {
                    self.set(Doing::Nap(f64::MAX));
                }
                return;
            }
            Event::Back if matches!(self.doing, Doing::Nap(_)) => self.set(Doing::Pose("idle", 3.0)),
            Event::Late => {
                self.tired = self.tired.max(0.8);
                pose(self, "sleepy", 8.0);
            }
            // The battery is his tummy too.
            Event::LowBattery => {
                self.tired = self.tired.max(0.6);
                pose(self, "sleepy", 6.0);
            }
            Event::DyingBattery => {
                self.squash_v += 5.0;
                pose(self, "cover", 7.0);
            }
            Event::Charging => {
                self.joy = (self.joy + 0.4).min(1.0);
                self.tired = (self.tired - 0.4).max(0.0);
                self.squash_v += 4.0;
                pose(self, "happy", 5.0);
            }
            Event::FullBattery => pose(self, "dance", 5.0),
            _ => {}
        }
        let urgent = matches!(e, Event::Back | Event::LowBattery | Event::DyingBattery | Event::Charging | Event::AiDone | Event::AiAsks | Event::CallStart | Event::ShareStart);
        let topic = if matches!(e, Event::Game(_)) && pack.lines(e.topic()).is_empty() { "game" } else { e.topic() };
        self.say(pack, topic, urgent);
    }

    /// Say a line about `topic`. Unless it is urgent, he will not talk too often.
    pub fn say(&mut self, pack: &Pack, topic: &str, urgent: bool) {
        if self.mute || self.asking() || (!urgent && self.quiet > 0.0) {
            return;
        }
        let lines = pack.lines(topic);
        if lines.is_empty() {
            return;
        }
        // Skip lines about things that did not happen (enough) yet.
        let life = self.life.clone();
        let counts = [("{meals}", i64::from(life.meals)), ("{pets}", i64::from(life.pets)), ("{throws}", i64::from(life.throws)), ("{days}", life.days())];
        let lines: Vec<&String> = lines.iter().filter(|l| counts.iter().all(|(k, n)| *n > 1 || !l.contains(k))).collect();
        if lines.is_empty() {
            return;
        }
        let mut line = lines[self.rng.usize(..lines.len())];
        if *line == self.last_line {
            line = lines[self.rng.usize(..lines.len())];
        }
        self.last_line = line.clone();
        let secs = 2.2 + line.chars().count() as f64 * 0.055;
        let mut text = line.replace("{time}", &self.time_text);
        for (k, n) in counts {
            text = text.replace(k, &n.to_string());
        }
        self.bubble = Some(Bubble { text, ask: false, left: secs });
        self.quiet = secs + 22.0;
    }

    // ---- one step of his life ----

    pub fn tick(&mut self, dt: f64, w: &World, pack: &Pack) {
        let dt = dt.clamp(0.0, 0.1);
        self.dt = dt.max(0.001);
        self.now += dt;
        self.clock += dt;
        self.push_cursor = None;
        self.push_win = None;
        self.drag_wait = (self.drag_wait - dt).max(0.0);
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
        self.life.digest(dt);
        self.wobble(dt);
        // His monitor is gone, or a fullscreen game took it. Jump to another one!
        let busy = matches!(self.doing, Doing::Held | Doing::Hop(_) | Doing::Fetch(..));
        if !busy && !w.areas.iter().any(|a| self.x >= a.l - 1.0 && self.x <= a.r + 1.0 && self.y > a.t - w.size * 5.0 && self.y <= a.b + 2.0) {
            self.start_hop(w);
            self.say(pack, "hop", true);
        }
        self.feel_rub(dt, w, pack);

        // Stay on the thing he is standing on, or fall off it.
        if matches!(self.doing, Doing::Pose(..) | Doing::Walk(_) | Doing::Nap(_) | Doing::Land(_) | Doing::Chase(_) | Doing::Roll | Doing::GetUp | Doing::Seek | Doing::Eat(_) | Doing::Run(_) | Doing::Drag(..)) {
            self.follow_ground(w, pack);
        }

        self.smell(w);
        match self.doing {
            Doing::Seek => self.seek(dt, w, pack),
            Doing::Fetch(trip, wide) => self.fetching(trip, wide, dt, w, pack),
            Doing::Drag(id, grip, left) => self.drag(id, grip, left - dt, dt, w, pack),
            Doing::Eat(left) if left > dt => self.doing = Doing::Eat(left - dt),
            Doing::Eat(_) => self.set(Doing::Pose("idle", 1.0)),
            Doing::Run(left) => {
                if left <= dt {
                    self.set(Doing::Pose("happy", 1.5));
                } else {
                    self.doing = Doing::Run(left - dt);
                    self.step(RUN * 0.75 * w.scale * dt, w, pack);
                }
            }
            Doing::Pose(name, left) => {
                let game_over = name == "watch" && w.game.is_none() && left > 14.0;
                if left <= dt || game_over {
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
            Doing::Roll => self.roll(dt, w),
            Doing::GetUp => {
                self.angle *= (-dt * 9.0).exp();
                if self.angle.abs() < 3.0 {
                    self.angle = 0.0;
                    self.set(Doing::Land(0.9));
                }
            }
            Doing::Hop(k) => self.hop_along(k + dt / 0.75, w),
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
            Doing::Roll | Doing::GetUp | Doing::Hop(_) => "tumble",
            Doing::Fall | Doing::Leap(_) => "fall",
            Doing::Land(_) => "land",
            Doing::Held => "held",
            Doing::Chase(_) | Doing::Carry(_) | Doing::Seek | Doing::Run(_) => "steal",
            Doing::Eat(_) => "eat",
            Doing::Drag(_, Grip::Pull, _) | Doing::Fetch(Trip::Out, _) => "walk",
            Doing::Drag(..) | Doing::Fetch(..) => "steal",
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

    /// The squash and stretch spring.
    fn wobble(&mut self, dt: f64) {
        let mut left = dt;
        while left > 0.0 {
            let d = left.min(0.008);
            self.squash_v += (-420.0 * self.squash - 13.0 * self.squash_v) * d;
            self.squash = (self.squash + self.squash_v * d).clamp(-0.45, 0.4);
            left -= d;
        }
        // In normal falls and walks he turns upright again by himself.
        if !self.spin && !matches!(self.doing, Doing::Held | Doing::Roll | Doing::GetUp | Doing::Hop(_)) {
            self.angle *= (-dt * 10.0).exp();
        }
    }

    /// Rubbing the mouse over him counts as petting. He likes it. Do not tell anyone.
    fn feel_rub(&mut self, dt: f64, w: &World, pack: &Pack) {
        let last = std::mem::replace(&mut self.last_cursor, w.cursor);
        self.rub = (self.rub - dt * 0.35).max(0.0);
        let (Some(c), Some(l)) = (w.cursor, last) else { return };
        let on_him = (c.0 - self.x).abs() < w.size * 0.3 && c.1 < self.y && c.1 > self.y - w.size * 0.8;
        if !on_him || w.mouse_down || !self.can_pet() {
            return;
        }
        self.rub += (c.0 - l.0).hypot(c.1 - l.1) / (w.size * 5.0);
        if self.rub > 1.0 {
            self.pet(pack);
        }
    }

    pub fn can_pet(&self) -> bool {
        matches!(self.doing, Doing::Pose(..) | Doing::Walk(_) | Doing::Nap(_))
    }
    pub fn pet(&mut self, pack: &Pack) {
        self.rub = 0.0;
        self.joy = 1.0;
        self.anger = 0.0;
        self.bored = 0.0;
        self.life.pets += 1;
        // Petting him again and again counts less and less.
        self.life.like(if self.now - self.petted > 60.0 { 1.0 } else { 0.1 });
        self.petted = self.now;
        self.set(Doing::Pose("happy", 2.6));
        self.say(pack, "pet", true);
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
            // He teases his friends less often.
            self.steal_wait = (240.0 + 360.0 * self.rng.f64()) * (1.0 + 0.3 * self.life.hearts() as f64);
            return self.set(Doing::Chase(4.0));
        }
        if self.life.hungry() && roll < 0.25 {
            self.set(Doing::Pose("bored", 4.0));
            return self.say(pack, "hungry", false);
        }
        if self.tired > 0.45 && roll < self.tired * 0.4 {
            self.set(Doing::Nap(35.0 + 60.0 * self.rng.f64()));
            return self.say(pack, "nap", false);
        }
        // Sit down and watch the game, until he gets bored of it.
        if let Some(x) = w.game.filter(|_| self.bored < 0.8 && roll < 0.8) {
            self.right = x >= self.x;
            self.set(Doing::Pose("watch", 14.0 + 16.0 * self.rng.f64()));
            if self.rng.f64() < 0.35 {
                self.say(pack, "watching", false);
            }
            return;
        }
        // Others can see him, so he shows off.
        if w.sharing && roll < 0.5 {
            let act = ["dance", "juggle", "happy"][self.rng.usize(..3)];
            self.set(Doing::Pose(act, 4.0 + 5.0 * self.rng.f64()));
            if self.rng.f64() < 0.35 {
                self.say(pack, "sharing", false);
            }
            return;
        }
        if w.ai_busy && self.bored < 0.8 && roll < 0.55 {
            self.set(Doing::Pose("laptop", 8.0 + 10.0 * self.rng.f64()));
            if self.rng.f64() < 0.3 {
                self.say(pack, "ai_busy", false);
            }
            return;
        }
        // Talk less while the user is in a call.
        if self.rng.f64() < if w.in_call { 0.12 } else { 0.3 } {
            let topic = match mood {
                // Sometimes he just tells you the time.
                Mood::Fine if self.rng.f64() < 0.15 => "time",
                // Things he remembers about you.
                Mood::Fine if self.rng.f64() < 0.15 => "memory",
                Mood::Fine | Mood::Happy if self.life.hearts() >= 3 && self.rng.f64() < 0.3 => "friend",
                Mood::Fine => "idle",
                Mood::Bored => "bored",
                Mood::Sleepy => "sleepy",
                Mood::Angry => "angry",
                Mood::Happy => "happy",
            };
            self.say(pack, topic, false);
        }
        // Find something to do. What he picks depends on his mood.
        let (chance, fun): (f64, &[&'static str]) = match mood {
            Mood::Bored => (0.55, &["game", "game", "juggle", "laptop", "dance"]),
            Mood::Happy => (0.45, &["dance", "juggle", "game"]),
            Mood::Fine => (0.2, &["laptop", "game", "juggle", "sit"]),
            Mood::Angry | Mood::Sleepy => (0.0, &[]),
        };
        if self.rng.f64() < chance {
            let name = fun[self.rng.usize(..fun.len())];
            self.bored = (self.bored - 0.35).max(0.0);
            self.set(Doing::Pose(name, 8.0 + 12.0 * self.rng.f64()));
            if name == "game" {
                self.say(pack, "playing", false);
            }
            return;
        }
        // Take the window he stands on for a ride.
        if let Some(id) = self.ground.filter(|_| self.rng.f64() < 0.6) {
            if self.start_drag(id, Grip::Ride, self.rng.f64() < 0.5, w, pack) {
                return;
            }
        }
        let jumpy = if mood == Mood::Bored || mood == Mood::Happy { 0.4 } else { 0.25 };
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
            && !w.sharing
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
                    // Flung! He keeps the speed of the window.
                    let top = 1500.0 * w.scale;
                    let (vx, vy) = ((dx / self.dt).clamp(-top, top), (dy / self.dt).clamp(-top, 0.0));
                    self.start_fall(vx, vy - 200.0 * w.scale, true);
                    self.turn = vx / (w.size * 0.35) * 30.0;
                    return;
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
                let clear = !w.covered(win.id, edge + dir, self.y - w.size * 0.6);
                let low = win.rect.t < self.y - w.size * 0.6 && win.rect.b > self.y - w.size * 0.6;
                if crossed && low && clear && matches!(self.doing, Doing::Walk(_)) && self.rng.f64() < 0.75 {
                    let grip = if self.rng.f64() < 0.5 { Grip::Push } else { Grip::Pull };
                    // To pull it, he turns around first.
                    let (id, right) = (win.id, self.right == (grip == Grip::Push));
                    if self.start_drag(id, grip, right, w, pack) {
                        return;
                    }
                }
                if crossed && tall && room && clear && self.rng.f64() < 0.65 {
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

    // ---- moving windows ----

    fn may_drag(&self, id: u64, w: &World) -> bool {
        w.can_drag && w.can_climb && !w.mouse_down && !w.fixed.contains(&id)
    }

    fn start_drag(&mut self, id: u64, grip: Grip, right: bool, w: &World, pack: &Pack) -> bool {
        let (Some(r), Some(a)) = (w.win(id), w.nearest_area(self.x, self.y - 1.0)) else { return false };
        // No room on that side? Then it is not worth it.
        let room = if right { a.r - r.r } else { r.l - a.l };
        if self.drag_wait > 0.0 || !self.may_drag(id, w) || room < 90.0 * w.scale {
            return false;
        }
        self.right = right;
        (self.drag_from, self.drag_to) = (r.l, r.l);
        self.set(Doing::Drag(id, grip, 2.0 + 2.0 * self.rng.f64()));
        self.say(pack, "drag", true);
        true
    }

    fn let_go(&mut self, pose: &'static str) {
        self.drag_wait = 70.0 + 110.0 * self.rng.f64();
        self.bored *= 0.4;
        self.set(Doing::Pose(pose, 2.0));
    }

    /// Heave-ho! The window goes along the screen, but never off it.
    fn drag(&mut self, id: u64, grip: Grip, left: f64, dt: f64, w: &World, pack: &Pack) {
        let (Some(r), Some(a)) = (w.win(id), w.nearest_area(self.x, self.y - 1.0)) else { return self.let_go("idle") };
        // Somebody else moved it, or wants to use it.
        if !self.may_drag(id, w) || (r.l - self.drag_to).abs() > 160.0 * w.scale {
            return self.let_go("idle");
        }
        let dir = if self.right { 1.0 } else { -1.0 };
        let asked = (self.drag_to - self.drag_from).abs();
        if asked > 70.0 * w.scale && (r.l - self.drag_from).abs() < 5.0 {
            // Some windows are not allowed to be moved by other programs.
            self.say(pack, "stuck", true);
            return self.let_go("angry");
        }
        // He does it in jerks, because it is heavy.
        let heave = 0.35 + 1.3 * (self.now * 8.0).sin().abs();
        let to = self.drag_to + dir * WALK * 2.2 * heave * w.scale * dt;
        let end = if self.right { to + r.r - r.l > a.r } else { to < a.l };
        if left <= 0.0 || end {
            self.joy = (self.joy + 0.3).min(1.0);
            return self.let_go("happy");
        }
        if grip != Grip::Ride {
            let reach = pack.wall_offset() * w.size;
            // On the left side of it when he pushes right or pulls left.
            let x = if (grip == Grip::Push) == self.right { r.l - reach } else { r.r + reach };
            let floor = |f: &Floor| f.win == self.ground && (f.y - self.y).abs() < 6.0 && x >= f.l && x <= f.r;
            if !w.floors().iter().any(floor) {
                return self.let_go("happy");
            }
            self.x = x;
        }
        self.drag_to = to;
        self.push_win = Some((id, to, r.t));
        self.doing = Doing::Drag(id, grip, left);
    }

    // ---- pictures ----

    /// Go and get a picture. False when he has something better to do.
    pub fn fetch(&mut self, wide: f64, w: &World, pack: &Pack) -> bool {
        let Some(a) = w.nearest_area(self.x, self.y - 1.0) else { return false };
        if !self.is_calm() || self.ground.is_some() || (a.b - self.y).abs() > 6.0 {
            return false;
        }
        // He has to leave the screen, so he can't go where the next monitor starts.
        let open = |x: f64| !w.areas.iter().any(|o| x > o.l && x < o.r && o.t < a.b && o.b > a.t);
        self.right = match (open(a.l - 2.0), open(a.r + 2.0)) {
            (true, true) => self.x > (a.l + a.r) / 2.0,
            (false, true) => true,
            (true, false) => false,
            _ => return false,
        };
        self.set(Doing::Fetch(Trip::Out, wide));
        self.say(pack, "fetch", true);
        true
    }

    pub fn is_fetching(&self) -> bool {
        matches!(self.doing, Doing::Fetch(..))
    }

    /// The left side of the picture he is pushing.
    pub fn pushing(&self, w: &World, pack: &Pack) -> Option<f64> {
        let Doing::Fetch(Trip::Back, wide) = self.doing else { return None };
        let reach = pack.wall_offset() * w.size;
        Some(if self.right { self.x + reach } else { self.x - reach - wide })
    }

    fn fetching(&mut self, trip: Trip, wide: f64, dt: f64, w: &World, pack: &Pack) {
        let Some(a) = w.nearest_area(self.x, self.y - 1.0) else { return };
        self.y = a.b;
        let dir = if self.right { 1.0 } else { -1.0 };
        match trip {
            Trip::Out => {
                self.x += dir * RUN * 0.6 * w.scale * dt;
                let edge = if self.right { a.r } else { a.l };
                if (self.x - edge) * dir > w.size * 0.6 {
                    // Far enough away that the picture is still outside too.
                    self.x = edge + dir * (wide + (pack.wall_offset() + 0.1) * w.size);
                    self.right = !self.right;
                    self.set(Doing::Fetch(Trip::Back, wide));
                }
            }
            Trip::Back => {
                let edge = if self.right { a.l } else { a.r };
                // The screen can get smaller while he is away.
                let far = wide + (pack.wall_offset() + 0.1) * w.size;
                if (edge - self.x) * dir > far {
                    self.x = edge - dir * far;
                }
                let heave = 0.35 + 1.3 * (self.now * 8.0).sin().abs();
                self.x += dir * WALK * 2.2 * heave * w.scale * dt;
                if (self.x - edge) * dir > w.size * 0.45 {
                    self.joy = (self.joy + 0.3).min(1.0);
                    self.bored *= 0.4;
                    self.set(Doing::Pose("happy", 3.0));
                    self.say(pack, "gift", true);
                }
            }
        }
    }

    // ---- snacks ----

    /// Is there a snack? Then drop everything.
    fn smell(&mut self, w: &World) {
        let free = matches!(self.doing, Doing::Pose(..) | Doing::Walk(_) | Doing::Nap(_) | Doing::Run(_)) && !self.asking();
        match w.snack {
            None => {
                self.tries = 0;
                if self.doing == Doing::Seek {
                    self.set(Doing::Pose("idle", 1.0));
                }
            }
            Some(_) if free && self.tries < 6 && !self.life.stuffed() => self.set(Doing::Seek),
            Some(_) => {}
        }
    }

    fn seek(&mut self, dt: f64, w: &World, pack: &Pack) {
        let Some((spot, _)) = w.snack else { return };
        let dx = spot.l - self.x;
        self.right = dx > 0.0;
        if spot.win == self.ground && (spot.y - self.y).abs() < 8.0 {
            let before = self.x;
            // Straight at it. He does not climb things on the way.
            let to = self.x + dx.signum() * (RUN * w.scale * dt).min(dx.abs());
            if w.floors().iter().any(|f| f.win == self.ground && (f.y - self.y).abs() < 6.0 && to >= f.l && to <= f.r) {
                self.x = to;
            }
            if self.x != before || dx.abs() < w.size * 0.2 {
                return;
            }
        }
        self.tries += 1;
        if self.tries >= 6 {
            self.set(Doing::Pose("angry", 2.0));
            return self.say(pack, "too_far", true);
        }
        self.jump_to(spot.l, spot.y, w);
    }

    pub fn wants_snack(&self) -> bool {
        self.doing == Doing::Seek
    }
    pub fn is_eating(&self) -> bool {
        matches!(self.doing, Doing::Eat(_))
    }
    pub fn eat(&mut self, secs: f64) {
        self.set(Doing::Eat(secs));
    }

    /// The last bite is gone.
    pub fn ate(&mut self, food: &str, pack: &Pack) {
        let best = food == pack.favorite;
        let yuck = food == "broccoli" && !best;
        self.life.like(if best { 3.0 } else if yuck { 0.3 } else { 1.5 } + if self.life.hungry() { 1.5 } else { 0.0 });
        self.life.full = (self.life.full + if yuck { 0.15 } else { 0.3 }).min(1.0);
        self.life.meals += 1;
        self.bored = 0.0;
        self.squash_v += 4.0;
        if yuck {
            self.anger = (self.anger + 0.3).min(1.0);
            self.set(Doing::Pose("angry", 2.5));
        } else {
            self.joy = (self.joy + if best { 0.8 } else { 0.4 }).min(1.0);
            self.anger *= 0.3;
            self.set(Doing::Pose("happy", if best { 4.0 } else { 2.5 }));
        }
        self.say(pack, if best { "favorite" } else if yuck { "yuck" } else if self.life.stuffed() { "full" } else { "yum" }, true);
    }

    /// The other one was faster.
    pub fn missed_out(&mut self, pack: &Pack) {
        self.anger = (self.anger + 0.25).min(1.0);
        self.tries = 6;
        self.set(Doing::Pose("angry", 3.0));
        self.say(pack, "lost_snack", true);
    }

    // ---- the other gremlin ----

    pub fn ground(&self) -> Option<u64> {
        self.ground
    }
    pub fn floor(&self) -> Floor {
        Floor { l: self.x, r: self.x, y: self.y, win: self.ground }
    }
    /// A number from 0 up to (not including) `n`.
    pub fn dice(&self, n: usize) -> usize {
        self.rng.usize(..n)
    }
    /// Not busy with something better.
    pub fn is_calm(&self) -> bool {
        matches!(self.doing, Doing::Pose("idle" | "sit" | "bored" | "happy" | "angry" | "juggle" | "laptop", _) | Doing::Walk(_)) && !self.asking()
    }
    pub fn is_thief(&self) -> bool {
        matches!(self.doing, Doing::Chase(_) | Doing::Leap(_) | Doing::Carry(_))
    }
    pub fn pose(&mut self, name: &'static str, secs: f64) {
        self.set(Doing::Pose(name, secs));
    }
    pub fn run(&mut self, secs: f64) {
        self.set(Doing::Run(secs));
    }
    /// Walk or jump to the other one.
    pub fn visit(&mut self, x: f64, floor: Floor, w: &World) {
        if floor.win == self.ground && (floor.y - self.y).abs() < 6.0 {
            self.right = x > self.x;
            self.set(Doing::Walk(((x - self.x).abs() / (WALK * w.scale)).clamp(0.3, 12.0)));
        } else if w.can_climb {
            self.jump_to(x, floor.y, w);
        }
    }
    pub fn shoved(&mut self, dir: f64, w: &World) {
        self.anger = (self.anger + 0.2).min(1.0);
        self.start_fall(dir * 420.0 * w.scale, -420.0 * w.scale, true);
        self.turn = dir * 700.0;
    }

    /// One big jump that comes down at this spot.
    fn jump_to(&mut self, x: f64, y: f64, w: &World) {
        let g = GRAVITY * w.scale;
        let far = (x - self.x).abs();
        let above = (60.0 * w.scale + far * 0.12).min(260.0 * w.scale);
        let rise = (self.y - y).max(0.0) + above;
        let vy = (2.0 * g * rise).sqrt();
        let down = (y - (self.y - rise)).max(0.0);
        let time = vy / g + (2.0 * down / g).sqrt();
        self.start_fall((x - self.x) / time, -vy, false);
        self.right = x > self.x;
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
        self.start_fall((tx - self.x) / time, -vy, false);
        self.right = tx >= f64::midpoint(f.l, f.r) || self.vx > 0.0;
        true
    }

    fn start_fall(&mut self, vx: f64, vy: f64, spin: bool) {
        (self.vx, self.vy, self.spin) = (vx, vy, spin);
        self.ground = None;
        self.ground_rect = None;
        if vx.abs() > 1.0 {
            self.right = vx > 0.0;
        }
        if vy < -100.0 {
            self.squash_v += 3.5;
        }
        self.set(Doing::Fall);
    }

    /// Fly through the air and land on the first thing below him.
    fn fly(&mut self, dt: f64, w: &World, pack: &Pack) {
        let y0 = self.y;
        self.vy = (self.vy + GRAVITY * w.scale * dt).min(2800.0 * w.scale);
        if self.spin {
            self.turn = self.turn.clamp(-1400.0, 1400.0);
            self.angle += self.turn * dt;
        }
        let x0 = self.x;
        self.x += self.vx * dt;
        self.y += self.vy * dt;

        let b = w.bounds();
        let half = w.size * 0.2;
        if w.blocked(self.x, y0) && !w.blocked(x0, y0) {
            // The side of a lower monitor works like a wall.
            self.x = x0;
            self.hit_wall(w);
        }
        if self.x < b.l + half || self.x > b.r - half {
            self.x = self.x.clamp(b.l + half, b.r - half);
            self.hit_wall(w);
        }
        // Bonk! Thrown gremlins bounce off the top of the screen too.
        let top = w.nearest_area(self.x, self.y).map_or(b.t, |a| a.t);
        if self.spin && self.vy < 0.0 && self.y - w.size * 0.7 < top {
            self.vy = -self.vy * self.bounce(w);
            self.squash_v -= 5.0;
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
                let x = self.x.clamp(a.l + half, a.r - half);
                if (x - self.x).abs() > w.size || self.y > a.b + w.size * 2.0 {
                    return self.start_hop(w);
                }
                self.x = x;
                self.land(Floor { l: a.l, r: a.r, y: a.b, win: None }, w, pack);
            }
        }
    }

    fn bounce(&self, w: &World) -> f64 {
        if w.bouncy { 0.82 } else { 0.55 }
    }

    fn hit_wall(&mut self, w: &World) {
        self.vx = -self.vx * self.bounce(w);
        self.turn = -self.turn * 0.8;
        self.right = self.vx > 0.0;
        self.squash_v += self.vx.abs() / w.scale / 220.0;
    }

    fn land(&mut self, f: Floor, w: &World, pack: &Pack) {
        let speed = self.vy / w.scale;
        self.y = f.y;
        self.squash_v -= speed / 170.0;
        // A hard fall turns into a bounce as well.
        if !self.spin && speed > 1300.0 {
            self.spin = true;
            self.turn = if self.right { 260.0 } else { -260.0 };
        }
        if self.spin {
            let rolling = self.vx / (w.size * 0.35) * 57.3;
            if speed > 260.0 {
                self.vy = -self.vy * self.bounce(w);
                self.vx *= 0.86;
                self.turn = self.turn * 0.35 + rolling * 0.65;
                return self.say(pack, "bounce", false);
            }
            self.stand_on(f, w);
            self.turn = rolling;
            return self.set(Doing::Roll);
        }
        self.stand_on(f, w);
        self.vx = 0.0;
        self.set(Doing::Land(if speed > 900.0 { 0.7 } else { 0.35 }));
    }

    fn stand_on(&mut self, f: Floor, w: &World) {
        self.ground = f.win;
        self.ground_rect = f.win.and_then(|id| w.win(id));
        self.vy = 0.0;
        self.spin = false;
    }

    fn roll(&mut self, dt: f64, w: &World) {
        let slow = if w.bouncy { 260.0 } else { 480.0 } * w.scale * dt;
        self.vx -= self.vx.signum() * slow.min(self.vx.abs());
        if self.vx.abs() < 45.0 * w.scale {
            self.vx = 0.0;
            // Take the short way back to standing.
            self.angle = (self.angle + 180.0).rem_euclid(360.0) - 180.0;
            return self.set(Doing::GetUp);
        }
        self.angle += self.vx * dt / (w.size * 0.35) * 57.3;
        let nx = self.x + self.vx * dt;
        let ok = w.floors().iter().any(|f| f.win == self.ground && (f.y - self.y).abs() < 6.0 && nx >= f.l && nx <= f.r);
        if ok {
            self.x = nx;
        } else if self.ground.is_some() || w.areas.iter().any(|a| a.has(nx, self.y - 2.0)) {
            // Rolled right off the edge.
            let (vx, turn) = (self.vx, self.vx / (w.size * 0.35) * 57.3);
            self.x = nx;
            self.start_fall(vx, 0.0, true);
            self.turn = turn;
        } else {
            self.hit_wall(w);
        }
    }

    fn start_hop(&mut self, w: &World) {
        let Some(a) = w.nearest_area(self.x, self.y) else { return };
        let pad = (w.size * 0.8).min((a.r - a.l) / 2.0);
        let inside = (a.r - a.l) * 0.3 * self.rng.f64();
        let x = if self.x < (a.l + a.r) / 2.0 { a.l + pad + inside } else { a.r - pad - inside };
        self.hop = [(self.x, self.y), (x.clamp(a.l + pad, a.r - pad), a.t + (a.b - a.t) * 0.55)];
        self.right = self.hop[1].0 > self.x;
        self.ground = None;
        self.ground_rect = None;
        self.spin = false;
        self.squash_v += 6.0;
        self.set(Doing::Hop(0.0));
    }

    fn hop_along(&mut self, k: f64, w: &World) {
        let [(x0, y0), (x1, y1)] = self.hop;
        let k = k.min(1.0);
        self.x = x0 + (x1 - x0) * k;
        self.y = y0 + (y1 - y0) * k - 4.0 * k * (1.0 - k) * 240.0 * w.scale;
        self.angle = 360.0 * k * (x1 - x0).signum();
        self.doing = Doing::Hop(k);
        if k >= 1.0 {
            self.angle = 0.0;
            self.start_fall((x1 - x0).signum() * 120.0 * w.scale, 0.0, false);
        }
    }

    /// He hangs from the mouse by his hands and swings like a pendulum.
    fn dangle(&mut self, dt: f64, w: &World) {
        let Some(c) = w.cursor else { return };
        let before = self.trail.last().copied();
        self.trail.push((self.now, c.0, c.1));
        let now = self.now;
        self.trail.retain(|p| now - p.0 < 0.09);
        let len = w.size * 0.47;
        let speed = before.map_or(0.0, |b| (c.0 - b.1) / dt.max(0.004));
        let push = ((speed - self.vx) / dt.max(0.004)).clamp(-26000.0 * w.scale, 26000.0 * w.scale);
        self.vx = speed;
        let mut a = self.angle.to_radians();
        let mut left = dt;
        while left > 0.0 {
            let d = left.min(0.004);
            let pull = push * a.cos() - GRAVITY * w.scale * a.sin();
            self.swing_v = (self.swing_v + (pull / len - 1.6 * self.swing_v) * d).clamp(-24.0, 24.0);
            a += self.swing_v * d;
            left -= d;
        }
        self.angle = a.to_degrees();
        // His feet are drawn below his middle, whichever way he is turned.
        let to = (c.0 - len * a.sin(), c.1 + len * a.cos() + w.size * MIDDLE);
        self.held_for += dt;
        let k = if self.held_for > 0.2 { 1.0 } else { 1.0 - (-dt * 22.0).exp() };
        self.x += (to.0 - self.x) * k;
        self.y += (to.1 - self.y) * k;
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
        run(&mut b, &w, &p, 7.0);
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
        run(&mut b, &w, &p, 5.0);
        assert_eq!(b.y, 1040.0);
        assert!(b.angle.abs() < 1.0 && b.squash.abs() < 0.01, "upright again");
    }

    #[test]
    fn swings_when_shaken_and_hangs_straight_after() {
        let (mut w, p) = (world(), pack());
        let mut b = at(500.0, 700.0);
        b.grab(&p);
        let mut most = 0.0f64;
        for i in 0..90 {
            w.cursor = Some((500.0 + 120.0 * (i as f64 * 0.12).sin(), 500.0));
            b.tick(1.0 / 60.0, &w, &p);
            most = most.max(b.angle.abs());
        }
        assert!(most > 20.0, "{most}");
        run(&mut b, &w, &p, 6.0);
        assert!(b.angle.rem_euclid(360.0).min(360.0 - b.angle.rem_euclid(360.0)) < 3.0);
        assert!((b.y - (500.0 + 128.0 * 0.74)).abs() < 2.0);
    }

    #[test]
    fn bouncy_mode_bounces_longer() {
        let time = |bouncy| {
            let (mut w, p) = (world(), pack());
            w.bouncy = bouncy;
            let mut b = at(900.0, 300.0);
            b.start_fall(700.0, 0.0, true);
            (0..3000).take_while(|_| {
                b.tick(1.0 / 60.0, &w, &p);
                !matches!(b.doing, Doing::Pose(..))
            }).count()
        };
        assert!(time(true) > time(false) + 60);
        assert!(time(true) < 1500, "he does stop");
    }

    #[test]
    fn jumps_to_the_free_monitor() {
        let (mut w, p) = (world(), pack());
        let mut b = at(500.0, 1040.0);
        b.set(Doing::Pose("idle", 5.0));
        w.areas = vec![Rect::new(1920.0, 0.0, 3840.0, 1040.0)];
        b.tick(0.016, &w, &p);
        assert!(matches!(b.doing, Doing::Hop(_)));
        run(&mut b, &w, &p, 3.0);
        assert!(b.x > 1920.0 && b.y == 1040.0);
    }

    #[test]
    fn watches_games_but_gets_bored_and_plays() {
        let (mut w, p) = (world(), pack());
        w.game = Some(1500.0);
        let mut b = at(500.0, 1040.0);
        b.event(Event::Game("roblox"), &p);
        let mut time = std::collections::HashMap::new();
        for _ in 0..60 * 60 * 15 {
            b.tick(1.0 / 60.0, &w, &p);
            *time.entry(b.move_name).or_insert(0) += 1;
        }
        assert!(time["watch"] > 60 * 60 * 3, "{time:?}");
        assert!(time.contains_key("game") || time.contains_key("juggle"), "{time:?}");
    }

    #[test]
    fn tells_the_time() {
        let mut b = at(500.0, 1040.0);
        b.time_text = "3 PM".into();
        b.event(Event::Hour, &pack());
        assert!(b.bubble.unwrap().text.contains("3 PM"));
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
    fn drags_a_window_but_never_off_the_screen() {
        for seed in 0..30 {
            let (mut w, p) = (world(), pack());
            w.can_drag = true;
            w.wins.push(Win { id: 7, rect: Rect::new(700.0, 600.0, 1200.0, 1000.0) });
            let mut b = Brain::new(seed);
            let start = w.wins[0].rect;
            let (mut moved, mut grips) = (0.0f64, 0);
            b.enter(&w);
            for _ in 0..60 * 400 {
                b.drag_wait = b.drag_wait.min(5.0);
                b.tick(0.016, &w, &p);
                if let Some((id, x, _)) = b.push_win {
                    let r = &mut w.wins.iter_mut().find(|v| v.id == id).unwrap().rect;
                    let wide = r.r - r.l;
                    assert!(x >= w.areas[0].l - 1.0 && x + wide <= w.areas[0].r + 1.0, "pushed off the screen");
                    (r.l, r.r) = (x, x + wide);
                    grips += 1;
                }
                moved = moved.max((w.wins[0].rect.l - start.l).abs());
            }
            assert!(grips > 0 && moved > 40.0, "seed {seed} never moved a window");
        }
    }

    #[test]
    fn leaves_windows_alone_when_told_to() {
        let (mut w, p) = (world(), pack());
        w.wins.push(Win { id: 7, rect: Rect::new(700.0, 600.0, 1200.0, 1000.0) });
        let mut b = Brain::new(3);
        b.enter(&w);
        for step in 0..60 * 600 {
            // First turned off, then only fixed windows.
            if step == 60 * 300 {
                w.can_drag = true;
                w.fixed = w.wins.iter().map(|v| v.id).collect();
            }
            b.drag_wait = 0.0;
            b.tick(0.016, &w, &p);
            assert!(b.push_win.is_none());
        }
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

    #[test]
    fn asks_and_waits_for_an_answer() {
        let (mut b, p, w) = (Brain::new(3), pack(), world());
        b.enter(&w);
        run(&mut b, &w, &p, 8.0);
        b.set(Doing::Pose("idle", 5.0));
        // No room for the bubble, so not now.
        assert!(!b.ask("Can I?", &w, 5000.0));
        assert!(b.ask("Can I?", &w, 92.0));
        // Nothing talks over the question.
        b.event(Event::AiDone, &p);
        run(&mut b, &w, &p, 20.0);
        assert!(b.asking() && b.bubble.as_ref().unwrap().text == "Can I?");
        b.answered(&p, "yes");
        assert!(!b.asking() && b.bubble.is_some());
        // No answer means he drops it.
        run(&mut b, &w, &p, 8.0);
        b.set(Doing::Pose("idle", 5.0));
        assert!(b.ask("Can I?", &w, 92.0));
        run(&mut b, &w, &p, 50.0);
        assert!(!b.asking());
    }
}
