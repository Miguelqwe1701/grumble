//! What two gremlins do together.

use crate::brain::{Brain, World};
use crate::pack::Pack;

#[derive(Default)]
pub struct Duo {
    wait: f64,
    /// Who answers next, with which lines, and in how many seconds.
    reply: Option<(usize, &'static str, f64)>,
}

impl Duo {
    pub fn new() -> Self {
        Self { wait: 14.0, reply: None }
    }

    pub fn tick(&mut self, dt: f64, w: &World, who: &mut [(&mut Brain, &Pack, f64)], snack: bool) {
        let [(a, pa, size), (b, pb, _)] = who else { return };
        if let Some((i, topic, left)) = self.reply {
            if left > 0.0 {
                self.reply = Some((i, topic, left - dt));
            } else {
                self.reply = None;
                let (me, pack) = if i == 0 { (&mut **a, *pa) } else { (&mut **b, *pb) };
                if me.is_calm() {
                    if topic == "argue_back" {
                        me.pose("angry", 3.0);
                    }
                    me.say(pack, topic, true);
                }
            }
        }
        self.wait -= dt;
        // Snacks, games and naps come first.
        if self.wait > 0.0 || snack || !a.is_calm() || !b.is_calm() {
            return;
        }
        // One of them starts it.
        let first = a.dice(2);
        let (me, pack, you) = if first == 0 { (a, *pa, b) } else { (b, *pb, a) };
        let other = 1 - first;
        let gap = you.x - me.x;
        if me.ground() != you.ground() || gap.abs() > *size * 1.6 || (me.y - you.y).abs() > 6.0 {
            // Too far away. Go and visit.
            me.visit(you.x - gap.signum() * *size * 0.8, you.floor(), w);
            self.wait = 6.0;
            return;
        }
        me.right = gap > 0.0;
        you.right = gap < 0.0;
        self.wait = 35.0 + 5.0 * me.dice(14) as f64;
        match me.dice(5) {
            0 | 1 => {
                me.pose("angry", 4.5);
                you.pose("idle", 5.0);
                me.say(pack, "argue", true);
                self.reply = Some((other, "argue_back", 2.4));
            }
            2 => {
                me.pose("dance", 7.0);
                you.pose("dance", 7.0);
                me.say(pack, "together", true);
            }
            3 => {
                // Tag! One runs away and the other one runs after him.
                me.right = !me.right;
                me.run(5.0);
                you.right = me.right;
                you.run(5.0);
                me.say(pack, "tag", true);
            }
            _ => {
                me.pose("happy", 2.5);
                me.say(pack, "shove", true);
                you.shoved(gap.signum(), w);
                self.reply = Some((other, "shoved", 3.2));
            }
        }
    }
}
