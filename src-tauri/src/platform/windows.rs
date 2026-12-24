use super::{Battery, Clock, Eyes, Front, Seen};
use crate::brain::{Rect, Win};
use std::{cell::RefCell, ffi::c_void, mem::{size_of, zeroed}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree, FILETIME, HWND, INVALID_HANDLE_VALUE, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
            TH32CS_SNAPTHREAD, THREADENTRY32,
        },
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        SystemInformation::{GetLocalTime, GetTickCount},
        Threading::{GetCurrentProcessId, GetProcessTimes, GetThreadDescription, OpenProcess, OpenThread, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION, THREAD_QUERY_LIMITED_INFORMATION},
    },
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_RBUTTON},
        WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect,
            GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, KillTimer, SetTimer, SetCursorPos, SetWindowPos, GWL_EXSTYLE,
            GWL_STYLE, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
        },
    },
};

pub struct Desktop;

impl Desktop {
    pub fn new() -> Option<Self> {
        Some(Self)
    }
}

/// The name of a program, in small letters and without ".exe". Empty if unknown.
pub fn name_of(pid: u32) -> String {
    let mut app = String::new();
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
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
    }
    app
}

/// Does this program have a worker (a thread) with this name right now?
pub fn has_worker(pid: u32, name: &str) -> bool {
    let name: Vec<u16> = name.encode_utf16().collect();
    let mut found = false;
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if all == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut e: THREADENTRY32 = zeroed();
        e.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(all, &mut e);
        while more != 0 && !found {
            if e.th32OwnerProcessID == pid {
                let t = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, e.th32ThreadID);
                if !t.is_null() {
                    let mut text = std::ptr::null_mut();
                    if GetThreadDescription(t, &mut text) >= 0 && !text.is_null() {
                        let len = (0..).take_while(|i| *text.add(*i) != 0).count();
                        found = std::slice::from_raw_parts(text, len) == name;
                        LocalFree(text.cast());
                    }
                    CloseHandle(t);
                }
            }
            more = Thread32Next(all, &mut e);
        }
        CloseHandle(all);
    }
    found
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

/// Does this window fill its whole monitor? Maximized windows keep their title bar.
fn is_full(h: HWND) -> bool {
    unsafe {
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        let mut r: RECT = zeroed();
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 || GetWindowRect(h, &mut r) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        let fits = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        fits && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION
    }
}

fn to_rect(r: RECT) -> Rect {
    Rect::new(r.left.into(), r.top.into(), r.right.into(), r.bottom.into())
}

unsafe extern "system" fn add(h: HWND, out: LPARAM) -> i32 {
    let out = &mut *(out as *mut Vec<Seen>);
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
        return 1;
    }
    // Skip his own windows before asking them anything. An answer would have to come
    // from the main thread, and that may be busy.
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == GetCurrentProcessId() || GetWindowTextLengthW(h) == 0 {
        return 1;
    }
    let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) != 0 || is_shell(h) {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut c_void, 4);
    if cloaked != 0 {
        return 1;
    }
    if let Some(r) = frame(h).filter(|r| r.right - r.left > 80 && r.bottom - r.top > 40) {
        let full = is_full(h);
        out.push(Seen { win: Win { id: h as usize as u64, rect: to_rect(r) }, full, fixed: full || IsZoomed(h) != 0 });
    }
    1
}

/// Moves his window. Tauri's own way also redraws the whole window on every step.
///
/// The size goes along every time. When he crosses to a screen with another scale,
/// Windows resizes his window by itself, and that would leave him at the wrong size.
pub fn place(h: isize, (x, y): (i32, i32), (wide, tall): (u32, u32)) {
    let how = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER;
    unsafe { SetWindowPos(h as HWND, std::ptr::null_mut(), x, y, wide as i32, tall as i32, how) };
}

/// In front of the other windows that are always on top.
pub fn raise(h: isize) {
    let how = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;
    unsafe { SetWindowPos(h as HWND, HWND_TOPMOST, 0, 0, 0, 0, how) };
}

type Job = Box<dyn FnOnce()>;
thread_local! {
    static JOBS: RefCell<Vec<Job>> = const { RefCell::new(Vec::new()) };
}

/// Run this on the current thread in a moment, straight from the Windows message loop.
///
/// An open menu blocks whoever opened it. When that is one of Tauri's own events, all
/// other events wait for the menu too, and he freezes. A timer does not have that problem.
pub fn soon(job: impl FnOnce() + 'static) {
    unsafe extern "system" fn ring(_: HWND, _: u32, id: usize, _: u32) {
        KillTimer(std::ptr::null_mut(), id);
        let jobs = JOBS.with_borrow_mut(std::mem::take);
        jobs.into_iter().for_each(|job| job());
    }
    JOBS.with_borrow_mut(|j| j.push(Box::new(job)));
    unsafe { SetTimer(std::ptr::null_mut(), 0, 1, Some(ring)) };
}

/// Where his window really is, and its real size.
pub fn place_of_window(h: isize) -> Option<((i32, i32), (u32, u32))> {
    unsafe {
        let mut r: RECT = zeroed();
        (GetWindowRect(h as HWND, &mut r) != 0).then(|| ((r.left, r.top), ((r.right - r.left) as u32, (r.bottom - r.top) as u32)))
    }
}

impl Eyes for Desktop {
    fn windows(&mut self) -> Vec<Seen> {
        let mut out: Vec<Seen> = Vec::new();
        unsafe { EnumWindows(Some(add), &mut out as *mut _ as LPARAM) };
        out
    }

    fn window(&mut self, id: u64) -> Option<Rect> {
        let h = id as usize as HWND;
        let gone = unsafe { IsWindowVisible(h) == 0 || IsIconic(h) != 0 };
        if gone { None } else { frame(h).map(to_rect) }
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

    fn move_window(&mut self, id: u64, x: f64, y: f64) {
        let h = id as usize as HWND;
        unsafe {
            // Windows adds an invisible border around most windows.
            let mut all: RECT = zeroed();
            let Some(seen) = frame(h).filter(|_| GetWindowRect(h, &mut all) != 0) else { return };
            let (x, y) = (x.round() as i32 - (seen.left - all.left), y.round() as i32 - (seen.top - all.top));
            let how = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER | SWP_NOSIZE;
            SetWindowPos(h, std::ptr::null_mut(), x, y, 0, 0, how);
        }
    }

    fn front(&mut self) -> Front {
        unsafe {
            let h = GetForegroundWindow();
            if h.is_null() || is_shell(h) {
                return Front::default();
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            Front { app: name_of(pid), fullscreen: is_full(h), rect: frame(h).map(to_rect) }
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

    fn clock(&mut self) -> Clock {
        unsafe {
            let mut t = zeroed();
            GetLocalTime(&mut t);
            Clock { hour: t.wHour.into(), minute: t.wMinute.into(), month: t.wMonth.into(), day: t.wDay.into() }
        }
    }

    fn cpu(&mut self, wanted: fn(&str) -> bool) -> Vec<(u32, f64)> {
        let mut out = Vec::new();
        unsafe {
            let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if all == INVALID_HANDLE_VALUE {
                return out;
            }
            let mut e: PROCESSENTRY32W = zeroed();
            e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(all, &mut e);
            while more != 0 {
                let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
                if wanted(&String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase()) {
                    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                    if !p.is_null() {
                        let [mut a, mut b, mut kernel, mut user]: [FILETIME; 4] = zeroed();
                        if GetProcessTimes(p, &mut a, &mut b, &mut kernel, &mut user) != 0 {
                            // Windows counts in steps of 100 nanoseconds.
                            let secs = |t: FILETIME| ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) as f64 / 1e7;
                            out.push((e.th32ProcessID, secs(kernel) + secs(user)));
                        }
                        CloseHandle(p);
                    }
                }
                more = Process32NextW(all, &mut e);
            }
            CloseHandle(all);
        }
        out
    }
}
