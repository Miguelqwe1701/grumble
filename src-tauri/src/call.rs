//! Turns "Discord uses the microphone" into calls he can grumble about. Only used after
//! the user said yes. He never hears or records anything: all he gets is how loud it is.

use crate::brain::Event;

/// What can be seen of a call right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Call {
    pub on: bool,
    /// How loud the microphone is, from 0 to 1. Nothing if this system cannot tell.
    pub loud: Option<f64>,
    pub sharing: bool,
}

/// Is this program Discord, or another app for Discord?
pub fn is_discord(app: &str) -> bool {
    ["discord", "vesktop"].iter().any(|n| app.starts_with(n))
}

/// Louder than this counts as talking.
const TALKING: f64 = 0.04;
const VERY_LOUD: f64 = 0.75;

/// A yes or no that only changes after it stayed the same for a while.
#[derive(Default)]
struct Steady {
    on: bool,
    other_for: f64,
}
impl Steady {
    fn look(&mut self, now: bool, dt: f64, start: f64, stop: f64) -> Option<bool> {
        self.other_for = if now == self.on { 0.0 } else { self.other_for + dt };
        if self.other_for < if now { start } else { stop } {
            return None;
        }
        self.other_for = 0.0;
        (now != self.on).then(|| {
            self.on = now;
            now
        })
    }
}

#[derive(Default)]
pub struct CallWatch {
    call: Steady,
    share: Steady,
    talked: f64,
    silent: f64,
    loud: f64,
    /// Seconds until he may joke about how you talk again.
    wait: f64,
}

impl CallWatch {
    pub fn in_call(&self) -> bool {
        self.call.on
    }
    pub fn sharing(&self) -> bool {
        self.share.on
    }

    pub fn look(&mut self, dt: f64, now: Call) -> Option<Event> {
        if let Some(on) = self.call.look(now.on, dt, 3.0, 5.0) {
            (self.talked, self.silent, self.loud, self.wait) = (0.0, 0.0, 0.0, 30.0);
            if !on {
                self.share = Steady::default();
            }
            return Some(if on { Event::CallStart } else { Event::CallEnd });
        }
        if !self.call.on {
            return None;
        }
        if let Some(on) = self.share.look(now.on && now.sharing, dt, 3.0, 8.0) {
            return Some(if on { Event::ShareStart } else { Event::ShareEnd });
        }
        let loud = now.loud?;
        self.wait -= dt;
        // Talking fills this up, being quiet slowly empties it.
        self.talked = if loud > TALKING { self.talked + dt } else { (self.talked - dt * 0.7).max(0.0) };
        self.silent = if loud > TALKING { 0.0 } else { self.silent + dt };
        self.loud = if loud > VERY_LOUD { self.loud + dt } else { (self.loud - dt * 0.3).max(0.0) };
        if self.wait > 0.0 {
            return None;
        }
        let e = if self.loud > 0.4 {
            Event::Loud
        } else if self.talked > 20.0 {
            Event::Chatty
        } else if self.silent > 150.0 {
            Event::Silent
        } else {
            return None;
        };
        (self.talked, self.silent, self.loud, self.wait) = (0.0, 0.0, 0.0, 300.0);
        Some(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(w: &mut CallWatch, secs: f64, now: Call) -> Vec<Event> {
        (0..(secs * 10.0) as usize).filter_map(|_| w.look(0.1, now)).collect()
    }
    const IN: Call = Call { on: true, loud: None, sharing: false };

    #[test]
    fn notices_a_call_but_not_a_blip() {
        let mut w = CallWatch::default();
        assert!(run(&mut w, 2.0, IN).is_empty());
        assert!(run(&mut w, 1.0, Call::default()).is_empty());
        assert_eq!(run(&mut w, 5.0, IN), [Event::CallStart]);
        // Changing headphones drops the microphone for a moment.
        assert!(run(&mut w, 3.0, Call::default()).is_empty());
        assert_eq!(run(&mut w, 9.0, Call::default()), [Event::CallEnd]);
        assert!(!w.in_call());
    }

    #[test]
    fn sharing_needs_a_call_and_ends_with_it() {
        let mut w = CallWatch::default();
        assert!(run(&mut w, 9.0, Call { on: false, sharing: true, loud: None }).is_empty());
        assert_eq!(run(&mut w, 9.0, Call { sharing: true, ..IN }), [Event::CallStart, Event::ShareStart]);
        assert_eq!(run(&mut w, 12.0, IN), [Event::ShareEnd]);
        run(&mut w, 9.0, Call { sharing: true, ..IN });
        assert!(run(&mut w, 9.0, Call::default()).contains(&Event::CallEnd));
        assert!(!w.sharing());
    }

    #[test]
    fn jokes_about_talking_only_sometimes() {
        let with = |loud| Call { loud: Some(loud), ..IN };
        let mut w = CallWatch::default();
        assert_eq!(run(&mut w, 200.0, with(0.2)), [Event::CallStart, Event::Chatty]);
        let mut w = CallWatch::default();
        assert_eq!(run(&mut w, 200.0, with(0.0)), [Event::CallStart, Event::Silent]);
        let mut w = CallWatch::default();
        run(&mut w, 40.0, with(0.0));
        assert_eq!(run(&mut w, 2.0, with(0.9)), [Event::Loud]);
        // Without a loudness he stays out of it.
        let mut w = CallWatch::default();
        assert_eq!(run(&mut w, 400.0, IN), [Event::CallStart]);
    }
}
