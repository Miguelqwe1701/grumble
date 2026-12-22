use crate::call::{is_discord, Call};
use std::process::Command;

/// Asks PulseAudio or PipeWire who is using a microphone. How loud it is and screen
/// sharing cannot be seen on Linux.
pub struct Watch;

impl Watch {
    pub fn new() -> Self {
        Self
    }

    pub fn look(&mut self) -> (Call, u64) {
        let out = Command::new("pactl").env("LC_ALL", "C").args(["list", "source-outputs"]).output();
        let on = out.is_ok_and(|o| uses_mic(&String::from_utf8_lossy(&o.stdout)));
        (Call { on, ..Default::default() }, 2500)
    }
}

fn uses_mic(list: &str) -> bool {
    list.lines()
        .filter_map(|l| l.trim().strip_prefix("application.process.binary = "))
        .any(|name| is_discord(name.trim_matches('"').trim_start_matches('.').to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::uses_mic;

    #[test]
    fn finds_discord_in_the_list() {
        let list = |name: &str| format!("Source Output #7\n\tMute: no\n\tProperties:\n\t\tapplication.process.binary = \"{name}\"\n");
        assert!(uses_mic(&list("Discord")));
        assert!(uses_mic(&list("vesktop")));
        assert!(!uses_mic(&list("obs")));
        assert!(!uses_mic(""));
    }
}
