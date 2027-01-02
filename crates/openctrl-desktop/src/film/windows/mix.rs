//! What becomes of the sound of the computer before it gets into the video. Only computes.

use std::time::Duration;

/// So loud is what comes from the middle, from behind and from the sides, if it has to come from the two in front.
const OTHERS: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// More than that no process is away from the first one.
const MOST_STEPS: usize = 64;

/// Two channels of however many there are, in the order in which Windows has them: left, right, middle, the deep one, then those
/// behind and beside, left and right by turns.
pub fn two_channels(samples: &[f32], channels: usize) -> Vec<f32> {
    match channels {
        0 => Vec::new(),
        1 => samples.iter().flat_map(|it| [*it, *it]).collect(),
        2 => samples.to_vec(),
        _ => samples.chunks_exact(channels).flat_map(folded).collect(),
    }
}

/// One moment. What gets too loud together is made quieter where the video is written.
fn folded(moment: &[f32]) -> [f32; 2] {
    // Four are two in front and two behind, and there is no middle.
    let (middle, sides) = match moment.len() {
        4 => (0.0, 2),
        _ => (moment.get(2).copied().unwrap_or(0.0), 4),
    };
    let side = |first: usize| -> f32 { moment.iter().skip(sides + first).step_by(2).sum() };
    [0, 1].map(|at| moment[at] + OTHERS * (middle + side(at)))
}

/// Whether one hears an app that openctrl has started. Windows counts those to openctrl, and can leave out only all of them together.
/// `parents` is every process with the one that started it.
pub fn plays_for(own: u32, players: &[u32], parents: &[(u32, u32)]) -> bool {
    let parent = |it: &u32| parents.iter().find(|(pid, _)| pid == it).map(|it| it.1);
    let is_ours = |player: &u32| {
        let mut above = std::iter::successors(parent(player), parent).take(MOST_STEPS);
        above.any(|it| it == own)
    };
    players.iter().any(is_ours)
}

/// Whom Windows is to leave out, with everything that it started. That can be only one. Those that nobody may hear come before
/// openctrl. `hidden` are those of them that play now, and `before` is the one that is left out already, if it still runs: it stays,
/// because its next sound would be heard for a moment otherwise. `own` is openctrl, if it can be left out at all.
pub fn left_out(hidden: &[u32], before: Option<u32>, own: Option<u32>) -> Option<u32> {
    let stays = before.filter(|it| hidden.is_empty() || hidden.contains(it));
    stays.or(hidden.first().copied()).or(own)
}

/// From this number on Windows can leave a program out:
/// <https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ne-audioclientactivationparams-process_loopback_mode>
const CAN_LEAVE_OUT: u32 = 20_348;
/// So long until Windows is asked again after it did not do that.
const ASK_AGAIN: Duration = Duration::from_secs(10);

/// Whether Windows leaves a program out of the sound if it is asked now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LeavesOut {
    Yes,
    /// This Windows is too old.
    Never,
    /// It did not the last time, and that says little: the computer can be busy, or somebody has just plugged something in. Until it
    /// is asked again at this moment, everything is heard.
    AskAt(Duration),
}

impl LeavesOut {
    /// By the number that Windows gives itself.
    pub fn of_build(build: u32) -> LeavesOut {
        match build >= CAN_LEAVE_OUT {
            true => LeavesOut::Yes,
            false => LeavesOut::Never,
        }
    }

    pub fn is_due(self, now: Duration) -> bool {
        matches!(self, LeavesOut::AskAt(at) if now >= at)
    }

    /// What it did when it was asked.
    pub fn answered(&mut self, now: Duration, worked: bool) {
        *self = match worked {
            true => LeavesOut::Yes,
            false => LeavesOut::AskAt(now + ASK_AGAIN),
        };
    }

    /// Another speaker is used from now on, so it can be different.
    pub fn has_another_speaker(&mut self, now: Duration) {
        if let LeavesOut::AskAt(at) = self {
            *at = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows was busy once. The app that the person has hidden must not be heard until the end because of that.
    #[test]
    fn one_failure_does_not_end_leaving_out_an_app() {
        let seconds = Duration::from_secs;
        let mut windows = LeavesOut::of_build(22_631);
        assert_eq!(windows, LeavesOut::Yes);
        windows.answered(seconds(5), false);
        assert_ne!(windows, LeavesOut::Yes, "everything is heard meanwhile");
        assert!(!windows.is_due(seconds(5)) && !windows.is_due(seconds(14)));
        assert!(windows.is_due(seconds(15)));
        windows.answered(seconds(16), false);
        assert!(!windows.is_due(seconds(20)));
        windows.has_another_speaker(seconds(20));
        assert!(windows.is_due(seconds(20)));
        windows.answered(seconds(21), true);
        assert_eq!(windows, LeavesOut::Yes);
        windows.has_another_speaker(seconds(22));
        assert_eq!(windows, LeavesOut::Yes);
    }

    #[test]
    fn windows_10_is_never_asked() {
        let mut windows = LeavesOut::of_build(19_045);
        windows.has_another_speaker(Duration::ZERO);
        assert_eq!(windows, LeavesOut::Never);
        assert!(!windows.is_due(Duration::MAX));
    }

    fn near(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
    }

    #[test]
    fn two_channels_stay_as_they_are_and_one_goes_to_both() {
        assert_eq!(two_channels(&[0.1, 0.2, 0.3, 0.4], 2), [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(two_channels(&[0.1, 0.2], 1), [0.1, 0.1, 0.2, 0.2]);
        assert_eq!(two_channels(&[0.1, 0.2], 0), [] as [f32; 0]);
    }

    /// In a film the voices come from the middle, so that one must not get lost.
    #[test]
    fn the_middle_is_heard_on_both_sides() {
        let middle = [0.0, 0.0, 0.5, 0.0, 0.0, 0.0];
        let heard = two_channels(&middle, 6);
        assert!(
            heard[0] > 0.3 && (heard[0] - heard[1]).abs() < 1e-6,
            "{heard:?}"
        );
        let left = two_channels(&[0.4, 0.0, 0.0, 0.0, 0.2, 0.0], 6);
        assert!(left[0] > 0.4 && left[1] == 0.0, "{left:?}");
        // The deep one says nothing that the others do not say as well.
        assert!(near(
            &two_channels(&[0.0, 0.0, 0.0, 0.9, 0.0, 0.0], 6),
            &[0.0, 0.0]
        ));
        let behind = two_channels(&[0.0, 0.0, 0.5, 0.0], 4);
        assert!(behind[0] > 0.3 && behind[1] == 0.0, "{behind:?}");
        // An eighth of a whole moment is missing at the end, and nobody makes one up.
        assert_eq!(two_channels(&[0.1; 15], 8).len(), 2);
    }

    #[test]
    fn only_an_app_that_openctrl_started_and_that_plays_counts() {
        let parents = [(10, 1), (20, 10), (30, 20), (40, 1), (1, 1)];
        assert!(
            plays_for(10, &[30], &parents),
            "started by what openctrl started"
        );
        assert!(plays_for(10, &[40, 20], &parents));
        assert!(!plays_for(10, &[40], &parents));
        assert!(!plays_for(10, &[10], &parents), "openctrl itself");
        assert!(!plays_for(10, &[], &parents), "nobody plays");
        assert!(!plays_for(10, &[99, 0], &parents), "one that is gone again");
    }

    #[test]
    fn a_hidden_app_is_left_out_before_openctrl() {
        const OWN: Option<u32> = Some(10);
        assert_eq!(left_out(&[], None, OWN), OWN);
        assert_eq!(left_out(&[], None, None), None, "everything is heard");
        assert_eq!(left_out(&[20, 30], None, OWN), Some(20));
        assert_eq!(left_out(&[20, 30], Some(30), OWN), Some(30), "it stays");
        assert_eq!(left_out(&[], Some(30), OWN), Some(30), "it may play again");
        assert_eq!(left_out(&[20], Some(30), None), Some(20));
    }

    #[test]
    fn a_circle_of_processes_ends() {
        // Windows gives the number of a process that is gone to a new one.
        assert!(!plays_for(10, &[20], &[(20, 30), (30, 20)]));
    }
}
