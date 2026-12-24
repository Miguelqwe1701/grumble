//! Pictures he brings, only when he is allowed to. This is where the picture is. What is on it
//! is up to the app that shows it.

use crate::{
    home::Home,
    pack::{self, Pack},
};

/// A picture goes away by itself after this many seconds.
const SECS: f64 = 45.0;
/// Far outside every screen.
const AWAY: f64 = -99_999.0;

/// It lies on the screen until it is closed or gets old.
pub struct Gift {
    pub who: usize,
    /// He has let go of it.
    pub here: bool,
    /// The user is dragging it.
    pub held: bool,
    pub x: f64,
    pub y: f64,
    pub wide: f64,
    pub tall: f64,
    left: f64,
}

impl Gift {
    /// Has he not shown it yet?
    pub fn is_away(&self) -> bool {
        self.x == AWAY
    }
}

impl Home {
    /// Send somebody to get a picture of this size. False if nobody has time. The size is for
    /// a normal screen, so it still has to be made bigger for a sharp one.
    pub fn fetch(&mut self, wide: f64, tall: f64) -> bool {
        if self.gift.is_some() || !self.settings.pictures {
            return false;
        }
        for who in 0..self.gremlins.len() {
            self.world_of(who);
            let him = &mut self.gremlins[who];
            let (wide, tall) = (wide * him.scale, tall * him.scale);
            if him.brain.fetch(wide, &self.world, &him.pack) {
                self.gift = Some(Gift { who, here: false, held: false, x: AWAY, y: 0.0, wide, tall, left: SECS });
                return true;
            }
        }
        false
    }

    /// Moves the picture along. True while it is moving.
    pub fn carry(&mut self, dt: f64) -> bool {
        let Some(who) = self.gift.as_ref().map(|g| g.who) else { return false };
        if who >= self.gremlins.len() {
            self.gift = None;
            return false;
        }
        self.world_of(who);
        let (w, him) = (&self.world, &self.gremlins[who]);
        let Some(g) = &mut self.gift else { return false };
        if !g.here {
            if let Some(x) = him.brain.pushing(w, &him.pack) {
                (g.x, g.y) = (x, him.brain.y - g.tall);
                return true;
            }
            if him.brain.is_fetching() {
                return false; // still on his way
            }
            if g.is_away() {
                self.gift = None; // he never got it
                return false;
            }
            g.here = true;
        }
        if g.held {
            return false;
        }
        g.left -= dt;
        let Some(a) = w.nearest_area(g.x + g.wide / 2.0, g.y + g.tall / 2.0).filter(|_| g.left > 0.0) else {
            self.gift = None;
            return false;
        };
        // Keep it on the screen, also when that gets smaller.
        let to = (g.x.min(a.r - g.wide).max(a.l), g.y.min(a.b - g.tall).max(a.t));
        let k = 1.0 - (-dt * 12.0).exp();
        g.x += (to.0 - g.x) * k;
        g.y += (to.1 - g.y) * k;
        (to.0 - g.x).abs() + (to.1 - g.y).abs() > 1.0
    }

    /// The user moves the picture. `held` is false when they let go.
    pub fn move_gift(&mut self, x: f64, y: f64, held: bool) {
        if let Some(g) = self.gift.as_mut().filter(|g| g.here) {
            (g.x, g.y, g.held) = (x, y, held);
            // They like it, so it stays longer.
            g.left = g.left.max(120.0);
        }
    }
}

/// One of his own drawings: a move to show the first picture of, and the words below it.
pub fn drawing(pack: &Pack) -> (usize, String) {
    const POSES: [&str; 7] = ["happy", "dance", "angry", "sit", "nap", "juggle", "game"];
    let pose = pack.find(POSES[fastrand::usize(..POSES.len())]).0;
    let lines = pack.lines("note");
    let words = if lines.is_empty() { String::new() } else { lines[fastrand::usize(..lines.len())].clone() };
    (pack::MOVES.iter().position(|m| m.0 == pose).unwrap_or(0), words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{brain::Rect, food::Memory, settings::Settings};

    /// Two screens of different heights and scales next to each other.
    #[test]
    fn never_pushes_a_picture_through_the_other_screen() {
        let (left, right) = (Rect::new(0.0, 0.0, 2880.0, 1704.0), Rect::new(2880.0, 0.0, 4800.0, 1032.0));
        let mut brought = [0; 2];
        for round in 0..12 {
            let mut h = Home::new(Settings { pictures: true, ..Settings::default() }, Memory::default());
            h.world.areas = vec![left, right];
            h.move_in("migood", pack::built_in("migood").unwrap(), "migood".into());
            let home = round % 2;
            let area = [left, right][home];
            h.gremlins[0].scale = [2.0, 1.0][home];
            h.world_of(0);
            h.world.areas = vec![area];
            h.gremlins[0].brain.enter(&h.world);
            let mut asked = false;
            for _ in 0..60 * 240 {
                h.world_of(0);
                let him = &mut h.gremlins[0];
                him.brain.tick(0.016, &h.world, &him.pack);
                if !asked {
                    h.world.areas = vec![left, right];
                    asked = h.fetch(180.0, 206.0);
                    if !asked {
                        h.world.areas = vec![area];
                    }
                }
                h.carry(0.016);
                let Some(g) = h.gift.as_ref().filter(|g| !g.is_away()) else { continue };
                assert!((g.y + g.tall - area.b).abs() < 2.0, "it stands on his own floor");
                if home == 0 {
                    assert!(g.x + g.wide < left.r, "came in from the middle");
                } else {
                    assert!(g.x > right.l, "came in from the middle");
                }
                if g.here {
                    brought[home] += 1;
                    break;
                }
            }
        }
        assert!(brought[0] > 0 && brought[1] > 0, "{brought:?}");
    }
}
