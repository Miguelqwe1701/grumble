//! Everyone who lives here, and what they share: the world, the snacks and the memory.
//! The desktop app and the phone app both use this.

use crate::{
    brain::{Brain, Event, World},
    duo::Duo,
    food::{self, Memory, Snack},
    gift::Gift,
    pack::{self, Pack},
    settings::Settings,
};
use std::{collections::VecDeque, path::Path};

/// His picture is this big at normal size. The window has extra room for speech.
pub const BODY: f64 = 128.0;

/// One gremlin, and there can be two.
pub struct Gremlin {
    /// New for every gremlin that moves in, so a window never shows the wrong one.
    pub id: u32,
    pub brain: Brain,
    pub pack: Pack,
    pub pack_id: String,
    /// Changes with the pack, so old pictures are not reused.
    pub pack_no: u32,
    /// His name in the memory file.
    pub key: String,
    /// The page that draws him has loaded.
    pub ready: bool,
    /// The lines for his first words, until he has said them.
    pub greet: Option<&'static str>,
    pub scale: f64,
}

pub struct Home {
    pub gremlins: Vec<Gremlin>,
    pub last_no: u32,
    pub settings: Settings,
    pub memory: Memory,
    pub behave: bool,
    /// What an AI told us with `--ai`, waiting to be used.
    pub ai_news: Vec<String>,
    pub world: World,
    /// Snacks that still have to fall, and the one that is out now.
    pub feed: VecDeque<&'static str>,
    pub snack: Option<Snack>,
    /// The picture somebody is bringing, or that lies there.
    pub gift: Option<Gift>,
    /// The user asked for a picture right now.
    pub bring_now: bool,
    /// The page that draws snacks has loaded.
    pub plate_ready: bool,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Home {
    pub fn new(settings: Settings, memory: Memory) -> Self {
        Self {
            gremlins: Vec::new(),
            last_no: 0,
            settings,
            memory,
            behave: false,
            ai_news: Vec::new(),
            world: World::default(),
            feed: VecDeque::new(),
            snack: None,
            gift: None,
            bring_now: false,
            plate_ready: false,
        }
    }

    /// How each of them is doing, for the menu.
    pub fn status(&self) -> Vec<String> {
        let line = |g: &Gremlin| {
            let hearts = g.brain.life.hearts();
            format!("{}: {}  {}{}", g.pack.name, g.brain.life.tummy(), "\u{2665}".repeat(hearts), "\u{2661}".repeat(5 - hearts))
        };
        self.gremlins.iter().map(line).collect()
    }

    fn next_no(&mut self) -> u32 {
        self.last_no += 1;
        self.last_no
    }

    pub fn move_in(&mut self, pack_id: &str, pack: Pack, key: String) {
        let (id, pack_no) = (self.next_no(), self.next_no());
        let mut brain = Brain::new(fastrand::u64(..));
        brain.life = self.memory.get(&key);
        let greet = match brain.life.wake(now()) {
            _ if !self.gremlins.is_empty() && brain.life.meals == 0 => "meet",
            Some(hours) if hours > 40.0 => "missed",
            Some(_) if brain.life.hearts() >= 3 => "hello_friend",
            _ => "hello",
        };
        self.gremlins.push(Gremlin { id, brain, pack, pack_id: pack_id.into(), pack_no, key, ready: false, greet: Some(greet), scale: 1.0 });
    }

    /// Give a gremlin another look. The new one has his own memory.
    pub fn dress(&mut self, n: usize, pack_id: &str, pack: Pack, key: String) {
        self.remember();
        let pack_no = self.next_no();
        let mut life = self.memory.get(&key);
        life.wake(now());
        let g = &mut self.gremlins[n];
        (g.pack, g.pack_id, g.pack_no, g.key, g.brain.life) = (pack, pack_id.into(), pack_no, key, life);
        g.brain.say(&g.pack, "hello", true);
    }

    /// Make the second gremlin match the settings: gone, the same, or another one.
    pub fn seat_second(&mut self, packs: &Path) -> Result<(), String> {
        let want = match self.settings.second.as_str() {
            "" => {
                self.remember();
                self.gremlins.truncate(1);
                return Ok(());
            }
            "same" => self.gremlins[0].pack_id.clone(),
            id => id.to_string(),
        };
        let key = if want == self.gremlins[0].pack_id { format!("{want}-2") } else { want.clone() };
        match self.gremlins.get(1) {
            Some(g) if g.pack_id == want && g.key == key => {}
            Some(_) => {
                let pack = pack::load(&want, packs)?;
                self.dress(1, &want, pack, key);
            }
            None => {
                let pack = pack::load(&want, packs)?;
                self.move_in(&want, pack, key);
            }
        }
        Ok(())
    }

    /// Somebody else moves in as the first one.
    pub fn set_first(&mut self, id: &str, packs: &Path) {
        match pack::load(id, packs) {
            Ok(new) => {
                self.settings.pack = id.into();
                self.dress(0, id, new, id.into());
            }
            Err(why) => self.gremlins[0].brain.shout(format!("That pack is broken: {why}")),
        }
        // The second one may have to change along with the first.
        self.set_second(&self.settings.second.clone(), packs);
    }

    pub fn set_second(&mut self, id: &str, packs: &Path) {
        self.settings.second = id.into();
        if let Err(why) = self.seat_second(packs) {
            self.settings.second.clear();
            self.gremlins.truncate(1);
            self.gremlins[0].brain.shout(format!("That pack is broken: {why}"));
        }
    }

    /// Put a hat on everyone, or take it off when it is empty.
    pub fn set_hat(&mut self, hat: &str) {
        if self.settings.hat == hat || !(hat.is_empty() || pack::HATS.iter().any(|h| h.0 == hat)) {
            return;
        }
        self.settings.hat = hat.into();
        let g = &mut self.gremlins[0];
        g.brain.say(&g.pack, if hat.is_empty() { "hat_off" } else { "hat" }, true);
    }

    /// Somebody picked a snack in the menu.
    pub fn order(&mut self, food: &str) {
        let Some((food, _)) = food::FOODS.iter().find(|f| f.0 == food) else { return };
        if self.gremlins.iter().all(|g| g.brain.life.stuffed()) {
            let g = &mut self.gremlins[0];
            g.brain.say(&g.pack, "stuffed", true);
        } else if self.feed.len() < 5 {
            self.feed.push_back(food);
        }
    }

    /// Put what they know into the memory. Saving it to disk is separate.
    pub fn remember(&mut self) {
        let now = now();
        for g in &mut self.gremlins {
            g.brain.life.seen = now;
            self.memory.put(&g.key, &g.brain.life);
        }
    }

    /// Set the world to how this gremlin sees it. Screens can have different scales.
    pub fn world_of(&mut self, n: usize) {
        self.world.scale = self.gremlins[n].scale;
        self.world.size = BODY * self.settings.zoom() * self.world.scale;
    }
}

impl Home {
    /// Something happened. They both react, but only one of them talks about it.
    pub fn tell(&mut self, e: Event) {
        let talker = fastrand::usize(..self.gremlins.len());
        for (n, g) in self.gremlins.iter_mut().enumerate() {
            g.brain.mute = n != talker;
            g.brain.event(e, &g.pack);
            g.brain.mute = false;
        }
    }

    /// Drop the next snack close to the hungriest one.
    pub fn serve(&mut self) {
        let Some(him) = self.gremlins.iter().min_by(|a, b| a.brain.life.full.total_cmp(&b.brain.life.full)) else { return };
        let (b, s) = (&him.brain, him.scale);
        let Some(a) = self.world.nearest_area(b.x, b.y - 1.0) else { return };
        let Some(food) = self.feed.pop_front() else { return };
        let side = if b.x > (a.l + a.r) / 2.0 { -1.0 } else { 1.0 };
        let x = b.x + side * (110.0 + 90.0 * fastrand::f64()) * s;
        self.snack = Some(Snack::drop(food, x, (b.y - 280.0 * s).max(a.t + 60.0 * s)));
    }

    /// The things they do together, and the snack.
    pub fn together(&mut self, dt: f64, duo: &mut Duo) {
        self.world_of(0);
        let zoom = self.settings.zoom();
        let mut who: Vec<_> = self.gremlins.iter_mut().map(|g| (&mut g.brain, &g.pack, BODY * zoom * g.scale)).collect();
        if self.snack.as_mut().is_some_and(|s| !s.tick(dt, &self.world, &mut who)) {
            self.snack = None;
        }
        duo.tick(dt, &self.world, &mut who, self.snack.is_some());
        let eating = self.gremlins.iter().any(|g| g.brain.is_eating());
        self.world.snack = self.snack.as_ref().filter(|s| s.landed && !eating).map(|s| (s.floor(), s.food));
    }
}
