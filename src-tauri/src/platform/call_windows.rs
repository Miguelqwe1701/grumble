use super::windows::{has_worker, name_of};
use crate::call::{is_discord, Call};
use std::collections::HashMap;
use windows::{
    core::{w, Interface, Result},
    Win32::{
        Media::Audio::{
            eCapture, AudioSessionStateActive, Endpoints::IAudioMeterInformation, IAudioSessionControl2, IAudioSessionManager2,
            IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
            Performance::{
                PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
                PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
            },
        },
    },
};

/// Discord has a worker with this name only while the screen is shared.
const SHARE_WORKER: &str = "golive-thumbnail";

/// Asks Windows which programs have a microphone session, and how loud it is. That is
/// only a number, the same one a volume meter shows. No sound is ever recorded.
pub struct Watch {
    devices: Option<IMMDeviceEnumerator>,
    /// Discord's active microphone session, while in a call.
    mic: Option<(IAudioSessionControl2, IAudioMeterInformation)>,
    video: Option<Video>,
    sharing: bool,
    turn: u32,
}

impl Watch {
    pub fn new() -> Self {
        let devices = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
        };
        Self { devices, mic: None, video: None, sharing: false, turn: 0 }
    }

    /// Returns what is going on, and how many milliseconds to wait before the next look.
    pub fn look(&mut self) -> (Call, u64) {
        let live = |s: &IAudioSessionControl2| unsafe { s.GetState() }.is_ok_and(|s| s == AudioSessionStateActive);
        if self.mic.as_ref().is_some_and(|(s, _)| !live(s)) {
            self.mic = None;
        }
        if self.mic.is_none() {
            self.mic = self.devices.as_ref().and_then(|d| find_mic(d).ok().flatten());
        }
        let Some((session, meter)) = &self.mic else {
            (self.video, self.sharing) = (None, false);
            return (Call::default(), 2000);
        };
        // Sharing only needs a look every two seconds.
        if self.turn.is_multiple_of(20) {
            let pid = unsafe { session.GetProcessId() }.unwrap_or(0);
            if self.video.is_none() {
                self.video = Video::new();
            }
            self.sharing = has_worker(pid, SHARE_WORKER) || self.video.as_ref().is_some_and(|v| v.is_made_by(pid));
        }
        self.turn = self.turn.wrapping_add(1);
        let loud = unsafe { meter.GetPeakValue() }.ok().map(f64::from);
        (Call { on: true, loud, sharing: self.sharing }, 100)
    }
}

fn find_mic(devices: &IMMDeviceEnumerator) -> Result<Option<(IAudioSessionControl2, IAudioMeterInformation)>> {
    unsafe {
        // Any microphone, because Discord may not use the default one.
        let all = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for d in 0..all.GetCount()? {
            let Ok(manager) = all.Item(d)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let sessions = manager.GetSessionEnumerator()?;
            for i in 0..sessions.GetCount()? {
                let s: IAudioSessionControl2 = sessions.GetSession(i)?.cast()?;
                if s.GetState()? == AudioSessionStateActive && is_discord(&name_of(s.GetProcessId().unwrap_or(0))) {
                    let meter = s.cast()?;
                    return Ok(Some((s, meter)));
                }
            }
        }
        Ok(None)
    }
}

/// How busy the graphics card is with making video, per program. Discord does that
/// when the screen is shared (or a camera is on).
struct Video {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl Video {
    fn new() -> Option<Self> {
        unsafe {
            let mut v = Self { query: PDH_HQUERY::default(), counter: PDH_HCOUNTER::default() };
            if PdhOpenQueryW(None, 0, &mut v.query) != 0 {
                return None;
            }
            let path = w!("\\GPU Engine(*engtype_VideoEncode)\\Utilization Percentage");
            if PdhAddEnglishCounterW(v.query, path, 0, &mut v.counter) != 0 {
                return None;
            }
            // It compares two moments, so this first one only gets it started.
            PdhCollectQueryData(v.query);
            Some(v)
        }
    }

    fn is_made_by(&self, pid: u32) -> bool {
        self.use_by_program().get(&pid).is_some_and(|percent| *percent > 0.3)
    }

    fn use_by_program(&self) -> HashMap<u32, f64> {
        let mut out = HashMap::new();
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return out;
            }
            let (mut bytes, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
            // The names come after the list in the same memory. Whole items keep it aligned.
            let size = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(size)];
            if items.is_empty()
                || PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items.as_mut_ptr())) != 0
            {
                return out;
            }
            for item in &items[..count as usize] {
                // Names look like pid_1234_luid_..., and status 0 or 1 means the number is good.
                let name = item.szName.to_string().unwrap_or_default();
                let pid = name.strip_prefix("pid_").and_then(|n| n.split('_').next()).and_then(|n| n.parse::<u32>().ok());
                if let Some(pid) = pid.filter(|_| item.FmtValue.CStatus <= 1) {
                    *out.entry(pid).or_default() += item.FmtValue.Anonymous.doubleValue;
                }
            }
        }
        out
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build machines have no Discord. This checks that asking does not crash.
    #[test]
    fn finds_a_worker_by_its_name() {
        let (stop, wait) = std::sync::mpsc::channel::<()>();
        let worker = std::thread::Builder::new().name(SHARE_WORKER.into()).spawn(move || wait.recv()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(has_worker(std::process::id(), SHARE_WORKER));
        assert!(!has_worker(std::process::id(), "golive"));
        drop(stop);
        let _ = worker.join();
        assert!(!has_worker(std::process::id(), SHARE_WORKER));
    }

    #[test]
    fn looking_is_safe() {
        let mut w = Watch::new();
        assert!(!w.look().0.on);
        if let Some(v) = Video::new() {
            v.use_by_program();
        }
    }
}
