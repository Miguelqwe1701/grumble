//! The few things he needs from the computer itself. Each system has its own file.
//!
//! What he looks at: where windows are, where the mouse is, the name of the app in
//! front, and how long ago any key or button was used. He never reads window titles,
//! what is on the screen, or which keys are pressed.

use crate::brain::Win;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Desktop;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::Desktop;

#[derive(Clone, Debug, Default)]
pub struct Front {
    /// Program name in small letters, without ".exe".
    pub app: String,
    pub fullscreen: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

pub trait Eyes {
    /// Open windows, the front one first.
    fn windows(&mut self) -> Vec<Win>;
    fn cursor(&mut self) -> Option<((f64, f64), bool)>;
    fn move_cursor(&mut self, x: f64, y: f64);
    fn front(&mut self) -> Front;
    /// Milliseconds since any key or mouse use.
    fn idle_ms(&mut self) -> Option<u64>;
    fn battery(&mut self) -> Option<Battery>;
    /// Local hour, 0 to 23.
    fn hour(&mut self) -> u32;
}
