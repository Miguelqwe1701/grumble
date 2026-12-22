use super::{Battery, Eyes, Front};
use crate::brain::{Rect, Win};
use std::{ffi::c_void, mem::{size_of, zeroed}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    },
    System::{
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        SystemInformation::{GetLocalTime, GetTickCount},
        Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_RBUTTON},
        WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect,
            GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetCursorPos, GWL_EXSTYLE,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
        },
    },
};

pub struct Desktop;

impl Desktop {
    pub fn new() -> Option<Self> {
        Some(Self)
    }
}

/// The desktop and taskbar are not windows he can stand on.
fn is_shell(h: HWND) -> bool {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    matches!(
        String::from_utf16_lossy(&buf[..n]).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
    )
}

fn frame(h: HWND) -> Option<RECT> {
    unsafe {
        let mut r: RECT = zeroed();
        // The real edges, without the invisible border Windows adds.
        let ok = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut _ as *mut c_void, size_of::<RECT>() as u32) == 0
            || GetWindowRect(h, &mut r) != 0;
        ok.then_some(r)
    }
}

unsafe extern "system" fn add(h: HWND, out: LPARAM) -> i32 {
    let out = &mut *(out as *mut Vec<Win>);
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || GetWindowTextLengthW(h) == 0 {
        return 1;
    }
    let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) != 0 || is_shell(h) {
        return 1;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == GetCurrentProcessId() {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut c_void, 4);
    if cloaked != 0 {
        return 1;
    }
    if let Some(r) = frame(h).filter(|r| r.right - r.left > 80 && r.bottom - r.top > 40) {
        out.push(Win { id: h as usize as u64, rect: Rect::new(r.left.into(), r.top.into(), r.right.into(), r.bottom.into()) });
    }
    1
}

impl Eyes for Desktop {
    fn windows(&mut self) -> Vec<Win> {
        let mut out: Vec<Win> = Vec::new();
        unsafe { EnumWindows(Some(add), &mut out as *mut _ as LPARAM) };
        out
    }

    fn cursor(&mut self) -> Option<((f64, f64), bool)> {
        unsafe {
            let mut p: POINT = zeroed();
            if GetCursorPos(&mut p) == 0 {
                return None;
            }
            let down = |k: u16| GetAsyncKeyState(k.into()) < 0;
            Some(((p.x.into(), p.y.into()), down(VK_LBUTTON) || down(VK_RBUTTON)))
        }
    }

    fn move_cursor(&mut self, x: f64, y: f64) {
        unsafe { SetCursorPos(x as i32, y as i32) };
    }

    fn front(&mut self) -> Front {
        unsafe {
            let h = GetForegroundWindow();
            if h.is_null() || is_shell(h) {
                return Front::default();
            }
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
            let m = mi.rcMonitor;
            let mut r: RECT = zeroed();
            GetWindowRect(h, &mut r);
            // A maximized window hangs a little over the edges, a fullscreen one fits exactly.
            let fullscreen = (r.left, r.top, r.right, r.bottom) == (m.left, m.top, m.right, m.bottom);

            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            let mut app = String::new();
            if !p.is_null() {
                let mut buf = [0u16; 512];
                let mut n = buf.len() as u32;
                if QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n) != 0 {
                    let path = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
                    let file = path.rsplit('\\').next().unwrap_or_default();
                    app = file.trim_end_matches(".exe").to_string();
                }
                CloseHandle(p);
            }
            Front { app, fullscreen }
        }
    }

    fn idle_ms(&mut self) -> Option<u64> {
        unsafe {
            let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            (GetLastInputInfo(&mut i) != 0).then(|| GetTickCount().wrapping_sub(i.dwTime).into())
        }
    }

    fn battery(&mut self) -> Option<Battery> {
        unsafe {
            let mut s: SYSTEM_POWER_STATUS = zeroed();
            if GetSystemPowerStatus(&mut s) == 0 || s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
                return None;
            }
            Some(Battery { percent: s.BatteryLifePercent, charging: s.ACLineStatus == 1 })
        }
    }

    fn hour(&mut self) -> u32 {
        unsafe {
            let mut t = zeroed();
            GetLocalTime(&mut t);
            t.wHour.into()
        }
    }
}
