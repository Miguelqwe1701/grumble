//! The few things he needs from the computer itself. Each system has its own file.
//!
//! What he looks at: where windows are, where the mouse is, the name of the app in
//! front, how long ago any key or button was used, and how hard AI programs work. He
//! never reads window titles, notifications, what is on the screen, or which keys are
//! pressed. If the user says yes to it, he also sees if Discord uses the microphone, how
//! loud it is, and if it makes video. He never records any of it.

use crate::brain::{Rect, Win};
use crate::call::Call;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

#[cfg_attr(target_os = "linux", path = "call_linux.rs")]
#[cfg_attr(windows, path = "call_windows.rs")]
mod call;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Desktop;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{place, place_of_window, soon, Desktop};

#[derive(Clone, Debug, Default)]
pub struct Front {
    /// Program name in small letters, without ".exe".
    pub app: String,
    pub fullscreen: bool,
    pub rect: Option<Rect>,
}

/// A window he can see.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub win: Win,
    /// It fills a whole monitor, like a game does.
    pub full: bool,
    /// It is maximized or fullscreen, so it should not be moved.
    pub fixed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub hour: u32,
    pub minute: u32,
    pub month: u32,
    pub day: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

pub trait Eyes {
    /// Open windows, the front one first.
    fn windows(&mut self) -> Vec<Seen>;
    /// Where one window is now, or nothing if it closed or was hidden.
    fn window(&mut self, id: u64) -> Option<Rect>;
    fn cursor(&mut self) -> Option<((f64, f64), bool)>;
    fn move_cursor(&mut self, x: f64, y: f64);
    /// Put the top left corner of a window here. Its size stays the same.
    fn move_window(&mut self, id: u64, x: f64, y: f64);
    fn front(&mut self) -> Front;
    /// Milliseconds since any key or mouse use.
    fn idle_ms(&mut self) -> Option<u64>;
    fn battery(&mut self) -> Option<Battery>;
    /// Local time.
    fn clock(&mut self) -> Clock;
    /// Seconds of processor time used by each program that `wanted` says yes to.
    fn cpu(&mut self, wanted: fn(&str) -> bool) -> Vec<(u32, f64)>;
}

/// Watches for Discord calls in the background. Only started after the user said yes,
/// and stops when it is dropped. It never opens the microphone.
pub struct Ears {
    now: Arc<Mutex<Call>>,
    stop: Arc<AtomicBool>,
}

impl Ears {
    pub fn open() -> Self {
        let me = Self { now: Arc::default(), stop: Arc::default() };
        let (now, stop) = (me.now.clone(), me.stop.clone());
        std::thread::spawn(move || {
            let mut watch = call::Watch::new();
            while !stop.load(Ordering::Relaxed) {
                let (call, wait) = watch.look();
                *now.lock().unwrap_or_else(|e| e.into_inner()) = call;
                std::thread::sleep(Duration::from_millis(wait));
            }
        });
        me
    }
    pub fn now(&self) -> Call {
        *self.now.lock().unwrap_or_else(|e| e.into_inner())
    }
}
impl Drop for Ears {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
