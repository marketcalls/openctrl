//! What plays, as Windows shows it beside the volume. Whoever tells it there takes "play" and "pause" as two commands. The key
//! on a keyboard only turns one into the other, and it goes to whatever was used last, which can be something else.

use crate::microphone;
use openctrl_core::screen::{Signal, Trouble};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Sessions,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Foundation::E_FAIL;
use windows::core::Result as Answer;

/// For each answer of an app.
const LIMIT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Play,
    Pause,
}

/// Pauses what plays, or lets go on what was used last if nothing does. Whether an app took that. If not, only the key is left.
pub fn play_or_pause(signal: &Signal) -> Result<bool, Trouble> {
    microphone::prepare();
    let (all, last) = sessions().unwrap_or_default();
    turn(&all, last, signal)
}

fn turn(all: &[Session], last: Option<usize>, signal: &Signal) -> Result<bool, Trouble> {
    let playing: Vec<bool> = all.iter().map(is_playing).collect();
    let mut is_taken = false;
    for (index, turn) in plan(&playing, last) {
        signal.check()?;
        let took = in_time(|answer| {
            let asked = match turn {
                Turn::Play => all[index].TryPlayAsync()?,
                Turn::Pause => all[index].TryPauseAsync()?,
            };
            // Whoever asked may have given up.
            asked.when(move |it| drop(answer.send(it)))
        });
        let took = took.unwrap_or(false);
        if took && turn == Turn::Pause {
            // Who says "continue" next means the music.
            microphone::it_was_paused();
        }
        is_taken |= took;
    }
    Ok(is_taken)
}

/// What to do with which of them. `last` is the one that was used last.
fn plan(playing: &[bool], last: Option<usize>) -> Vec<(usize, Turn)> {
    let all = (0..playing.len()).filter(|&it| playing[it]);
    let pause: Vec<_> = all.map(|it| (it, Turn::Pause)).collect();
    match pause.is_empty() {
        true => last.map(|it| (it, Turn::Play)).into_iter().collect(),
        false => pause,
    }
}

/// All that Windows knows, and which of them was used last.
fn sessions() -> Answer<(Vec<Session>, Option<usize>)> {
    let known: Sessions =
        in_time(|answer| Sessions::RequestAsync()?.when(move |it| drop(answer.send(it))))?;
    let all: Vec<Session> = known.GetSessions()?.into_iter().collect();
    let last = known.GetCurrentSession().ok();
    let last = last.and_then(|last| all.iter().position(|it| *it == last));
    Ok((all, last))
}

fn is_playing(session: &Session) -> bool {
    let state = session.GetPlaybackInfo().and_then(|it| it.PlaybackStatus());
    state == Ok(Status::Playing)
}

/// An app that hangs must not hold up openctrl. `ask` gets where the answer goes.
fn in_time<T>(ask: impl FnOnce(Sender<Answer<T>>) -> Answer<()>) -> Answer<T> {
    let (send, receive) = channel();
    ask(send)?;
    receive.recv_timeout(LIMIT).unwrap_or(Err(E_FAIL.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::thread;
    use std::time::Instant;
    use windows::Win32::Media::Audio::waveOutGetNumDevs;

    #[test]
    fn what_plays_is_paused_and_never_what_was_paused_before() {
        // The one that was used last is paused already, and the key would start it again.
        assert_eq!(plan(&[false, true], Some(0)), [(1, Turn::Pause)]);
        let both = [(0, Turn::Pause), (2, Turn::Pause)];
        assert_eq!(plan(&[true, false, true], Some(1)), both);
    }

    #[test]
    fn in_silence_what_was_used_last_goes_on() {
        assert_eq!(plan(&[false, false], Some(1)), [(1, Turn::Play)]);
        assert_eq!(plan(&[], None), []);
        assert_eq!(plan(&[false], None), []);
    }

    /// A player of our own, so that nobody's music stops. It plays silence.
    const PLAYER: &str = "
        $file = [Windows.Media.Core.MediaSource, Windows.Media, ContentType = WindowsRuntime]::CreateFromUri($env:SILENCE)
        $player = [Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime]::new()
        $player.IsLoopingEnabled = $true
        $player.Source = $file
        $player.Play()
        Start-Sleep 25";

    /// Two seconds of nothing, as a file.
    fn silence() -> Vec<u8> {
        const RATE: u32 = 8_000;
        let length = RATE * 2 * 2;
        let mut file = [
            &b"RIFF"[..],
            &(36 + length).to_le_bytes(),
            b"WAVEfmt ",
            &16_u32.to_le_bytes(),
            &1_u16.to_le_bytes(),
            &1_u16.to_le_bytes(),
            &RATE.to_le_bytes(),
            &(RATE * 2).to_le_bytes(),
            &2_u16.to_le_bytes(),
            &16_u16.to_le_bytes(),
            b"data",
            &length.to_le_bytes(),
        ]
        .concat();
        file.resize(file.len() + length as usize, 0);
        file
    }

    #[test]
    #[ignore = "starts a player that plays silence"]
    fn on_screen_a_player_is_paused_and_goes_on() {
        // SAFETY: it takes nothing and only counts.
        if unsafe { waveOutGetNumDevs() } == 0 {
            println!("NOT TESTED: this computer has no speakers, so nothing plays.");
            return;
        }
        microphone::prepare();
        let file =
            std::env::temp_dir().join(format!("openctrl-silence-{}.wav", std::process::id()));
        std::fs::write(&file, silence()).unwrap();
        let ours = || -> Vec<Session> {
            let is_ours = |it: &Session| {
                let id = it.SourceAppUserModelId().unwrap_or_default().to_string();
                id.to_lowercase().contains("powershell")
            };
            let all = sessions().unwrap_or_default().0;
            all.into_iter().filter(is_ours).collect()
        };
        assert!(ours().is_empty(), "somebody else plays from there");
        let mut player = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", PLAYER])
            .env("SILENCE", format!("file:///{}", file.display()))
            .spawn()
            .unwrap();
        let becomes = |wanted: bool| {
            let end = Instant::now() + Duration::from_secs(10);
            loop {
                let all = ours();
                if all.len() == 1 && is_playing(&all[0]) == wanted {
                    return true;
                }
                if Instant::now() > end {
                    return false;
                }
                thread::sleep(Duration::from_millis(50));
            }
        };
        let signal = Signal::default();
        let turn_it = || turn(&ours(), Some(0), &signal);
        let start = Instant::now();
        let after = |step: bool| (step, start.elapsed().as_millis());
        let steps = [
            after(becomes(true)),
            after(turn_it() == Ok(true) && becomes(false)),
            after(turn_it() == Ok(true) && becomes(true)),
        ];
        let _ = player.kill();
        let _ = player.wait();
        let _ = std::fs::remove_file(&file);
        println!("begins, pauses, goes on, each with its milliseconds: {steps:?}");
        assert!(steps.iter().all(|it| it.0), "{steps:?}");
    }

    /// Only reads. What plays on this computer is not for a test to say.
    #[test]
    fn windows_answers_soon_what_plays() {
        microphone::prepare();
        let start = Instant::now();
        let known = sessions();
        assert!(start.elapsed() < LIMIT * 2, "{:?}", start.elapsed());
        if let Ok((all, last)) = known {
            assert!(last.is_none_or(|last| last < all.len()));
        }
    }
}
