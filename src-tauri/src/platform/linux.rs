use super::{Battery, Clock, Eyes, Front, Seen};
use crate::brain::{Rect, Win};
use gtk::glib;
use x11rb::{
    connection::Connection,
    protocol::{
        screensaver::ConnectionExt as _,
        xproto::{Atom, AtomEnum, ConfigureWindowAux, ConnectionExt as _, KeyButMask, Window},
    },
    rust_connection::RustConnection,
};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_CLIENT_LIST_STACKING,
        _NET_ACTIVE_WINDOW,
        _NET_FRAME_EXTENTS,
        _GTK_FRAME_EXTENTS,
        _NET_CURRENT_DESKTOP,
        _NET_WM_DESKTOP,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_DESKTOP,
    }
}

pub struct Desktop {
    c: RustConnection,
    root: Window,
    a: Atoms,
}

impl Desktop {
    pub fn new() -> Option<Self> {
        let (c, n) = x11rb::connect(None).ok()?;
        let root = c.setup().roots[n].root;
        let a = Atoms::new(&c).ok()?.reply().ok()?;
        Some(Self { c, root, a })
    }

    fn list(&self, w: Window, p: Atom) -> Vec<u32> {
        let get = || self.c.get_property(false, w, p, AtomEnum::ANY, 0, 4096).ok()?.reply().ok();
        get().and_then(|r| r.value32().map(Iterator::collect)).unwrap_or_default()
    }

    fn rect(&self, w: Window) -> Option<Rect> {
        let g = self.c.get_geometry(w).ok()?.reply().ok()?;
        let p = self.c.translate_coordinates(w, self.root, 0, 0).ok()?.reply().ok()?;
        let (x, y) = (f64::from(p.dst_x), f64::from(p.dst_y));
        let mut r = Rect::new(x, y, x + f64::from(g.width), y + f64::from(g.height));
        // The title bar sits outside the window. GTK's soft shadow sits inside it.
        for (atom, sign) in [(self.a._NET_FRAME_EXTENTS, 1.0), (self.a._GTK_FRAME_EXTENTS, -1.0)] {
            if let [l, right, t, b] = self.list(w, atom)[..] {
                r.l -= sign * f64::from(l);
                r.r += sign * f64::from(right);
                r.t -= sign * f64::from(t);
                r.b += sign * f64::from(b);
            }
        }
        Some(r)
    }
}

impl Eyes for Desktop {
    fn windows(&mut self) -> Vec<Seen> {
        let desk = self.list(self.root, self.a._NET_CURRENT_DESKTOP).first().copied();
        let mut ids = self.list(self.root, self.a._NET_CLIENT_LIST_STACKING);
        ids.reverse();
        ids.into_iter()
            .filter(|&w| {
                let kind = self.list(w, self.a._NET_WM_WINDOW_TYPE);
                let on = self.list(w, self.a._NET_WM_DESKTOP).first().copied();
                !kind.contains(&self.a._NET_WM_WINDOW_TYPE_DOCK)
                    && !kind.contains(&self.a._NET_WM_WINDOW_TYPE_DESKTOP)
                    && !self.list(w, self.a._NET_WM_STATE).contains(&self.a._NET_WM_STATE_HIDDEN)
                    && (on.is_none() || on == desk || on == Some(u32::MAX))
            })
            .filter_map(|w| {
                let state = self.list(w, self.a._NET_WM_STATE);
                let is = |a| state.contains(&a);
                let full = is(self.a._NET_WM_STATE_FULLSCREEN);
                let fixed = full || is(self.a._NET_WM_STATE_MAXIMIZED_HORZ) || is(self.a._NET_WM_STATE_MAXIMIZED_VERT);
                Some(Seen { win: Win { id: w.into(), rect: self.rect(w)? }, full, fixed })
            })
            .filter(|s| s.win.rect.r - s.win.rect.l > 80.0 && s.win.rect.b - s.win.rect.t > 40.0)
            .collect()
    }

    fn window(&mut self, id: u64) -> Option<Rect> {
        let w = u32::try_from(id).ok()?;
        let hidden = self.list(w, self.a._NET_WM_STATE).contains(&self.a._NET_WM_STATE_HIDDEN);
        if hidden { None } else { self.rect(w) }
    }

    fn cursor(&mut self) -> Option<((f64, f64), bool)> {
        let p = self.c.query_pointer(self.root).ok()?.reply().ok()?;
        let down = p.mask.contains(KeyButMask::BUTTON1) || p.mask.contains(KeyButMask::BUTTON3);
        Some(((p.root_x.into(), p.root_y.into()), down))
    }

    fn move_cursor(&mut self, x: f64, y: f64) {
        let _ = self.c.warp_pointer(x11rb::NONE, self.root, 0, 0, 0, 0, x as i16, y as i16);
        let _ = self.c.flush();
    }

    fn move_window(&mut self, id: u64, x: f64, y: f64) {
        let Ok(w) = u32::try_from(id) else { return };
        // GTK draws its soft shadow inside the window.
        let (l, t) = match self.list(w, self.a._GTK_FRAME_EXTENTS)[..] {
            [l, _, t, _] => (f64::from(l), f64::from(t)),
            _ => (0.0, 0.0),
        };
        let to = ConfigureWindowAux::new().x((x - l).round() as i32).y((y - t).round() as i32);
        let _ = self.c.configure_window(w, &to);
        let _ = self.c.flush();
    }

    fn front(&mut self) -> Front {
        let Some(&w) = self.list(self.root, self.a._NET_ACTIVE_WINDOW).first().filter(|w| **w != 0) else {
            return Front::default();
        };
        let class = || self.c.get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).ok()?.reply().ok();
        let class = class().map(|r| String::from_utf8_lossy(&r.value).to_lowercase()).unwrap_or_default();
        Front {
            app: class.trim_end_matches('\0').rsplit('\0').next().unwrap_or_default().to_string(),
            fullscreen: self.list(w, self.a._NET_WM_STATE).contains(&self.a._NET_WM_STATE_FULLSCREEN),
            rect: self.rect(w),
        }
    }

    fn idle_ms(&mut self) -> Option<u64> {
        let r = self.c.screensaver_query_info(self.root).ok()?.reply().ok()?;
        Some(r.ms_since_user_input.into())
    }

    fn battery(&mut self) -> Option<Battery> {
        std::fs::read_dir("/sys/class/power_supply").ok()?.flatten().find_map(|e| {
            let read = |f: &str| std::fs::read_to_string(e.path().join(f)).ok().map(|s| s.trim().to_string());
            // Wireless mice have batteries too. Those say scope "Device".
            if read("type")? != "Battery" || read("scope").as_deref() == Some("Device") {
                return None;
            }
            Some(Battery { percent: read("capacity")?.parse().ok()?, charging: read("status")? != "Discharging" })
        })
    }

    fn clock(&mut self) -> Clock {
        glib::DateTime::now_local().map_or(Clock { hour: 12, minute: 30, month: 6, day: 15 }, |t| Clock {
            hour: t.hour() as u32,
            minute: t.minute() as u32,
            month: t.month() as u32,
            day: t.day_of_month() as u32,
        })
    }

    fn cpu(&mut self, wanted: fn(&str) -> bool) -> Vec<(u32, f64)> {
        let one = |e: std::fs::DirEntry| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(e.path().join("stat")).ok()?;
            // Looks like: 123 (name) S 1 2 3 ... The name may have spaces in it.
            let (head, rest) = stat.rsplit_once(')')?;
            if !wanted(&head.split_once('(')?.1.to_lowercase()) {
                return None;
            }
            let mut nums = rest.split_whitespace().skip(11);
            let ticks = nums.next()?.parse::<f64>().ok()? + nums.next()?.parse::<f64>().ok()?;
            Some((pid, ticks / 100.0))
        };
        std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(one).collect()
    }
}
