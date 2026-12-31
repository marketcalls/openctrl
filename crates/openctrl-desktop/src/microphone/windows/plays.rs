//! Whether another program plays sound, on any speaker. Windows only tells how loud something is at an instant.

use super::super::others::is_openctrl;
use super::{active_devices, file, prepare, sessions_of};
use crate::microphone::Program;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{IMMDevice, eRender};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{Interface, Result};

/// Below this nobody hears anything.
const SILENT: f32 = 0.000_5;

/// A song has quiet moments, and over the air the sound comes out later than Windows measures it. So whatever has played goes on
/// for as long again, within these limits. The sound of a new message is over before it counts as a film, see `SHORT_SOUND`
/// where openctrl listens. What comes back within the longer limit is still the same film.
const AT_LEAST: Duration = Duration::from_secs(1);
const AT_MOST: Duration = Duration::from_secs(3);

/// What played last.
static HEARD: Mutex<Option<Heard>> = Mutex::new(None);

#[derive(Clone, Copy, Debug)]
struct Heard {
    since: Instant,
    last: Instant,
}

impl Heard {
    fn is_on(&self, now: Instant) -> bool {
        let played = self.last.saturating_duration_since(self.since);
        now.saturating_duration_since(self.last) < played.clamp(AT_LEAST, AT_MOST)
    }
}

pub fn computer_plays() -> bool {
    let is_loud = is_loud(std::process::id());
    let mut heard = HEARD.lock().unwrap_or_else(PoisonError::into_inner);
    goes_on(&mut heard, is_loud, Instant::now())
}

/// What played was paused by openctrl. Otherwise "continue" would not count for the music in the first moment after it.
pub fn it_was_paused() {
    *HEARD.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

fn goes_on(heard: &mut Option<Heard>, is_loud: bool, now: Instant) -> bool {
    *heard = heard.filter(|it| now.saturating_duration_since(it.last) < AT_MOST);
    if is_loud {
        let since = heard.map_or(now, |it| it.since);
        *heard = Some(Heard { since, last: now });
    }
    heard.is_some_and(|it| it.is_on(now))
}

/// Whether anybody but this process and its helpers can be heard at this moment.
fn is_loud(own: u32) -> bool {
    prepare();
    let program = |pid| Program {
        pid,
        file: file(pid),
        id: None,
    };
    let own = program(own);
    let mut players = active_devices(eRender).into_iter().flat_map(|speaker| {
        // One that has just been pulled out must not hide the others.
        players_at(&speaker).unwrap_or_default()
    });
    players.any(|pid| !is_openctrl(&program(pid), &own))
}

/// The programs that can be heard at this speaker. One that is switched off in the mixer is loud for itself, but not for the
/// speaker.
fn players_at(speaker: &IMMDevice) -> Result<Vec<u32>> {
    // SAFETY: `prepare` made this part of the system ready for every thread, and only a number is read.
    let peak = unsafe {
        speaker
            .Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)?
            .GetPeakValue()?
    };
    if peak <= SILENT {
        return Ok(Vec::new());
    }
    let is_loud = |meter: IAudioMeterInformation| {
        // SAFETY: as above.
        unsafe { meter.GetPeakValue() }.is_ok_and(|peak| peak > SILENT)
    };
    let players = sessions_of(speaker)?.into_iter();
    let players = players.filter(|(_, session)| session.cast().is_ok_and(is_loud));
    Ok(players.map(|(pid, _)| pid).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use windows::Win32::Media::Audio::waveOutGetNumDevs;

    /// What openctrl knows after each look, one every half a second. `loud` are the looks at which something could be heard.
    fn looks(loud: &[bool]) -> Vec<bool> {
        let (start, mut heard) = (Instant::now(), None);
        let look = |(at, is_loud): (u32, &bool)| {
            let now = start + Duration::from_millis(500) * at;
            goes_on(&mut heard, *is_loud, now)
        };
        (0..).zip(loud).map(look).collect()
    }

    /// Otherwise the next words of the song count as those of the person.
    #[test]
    fn a_song_still_plays_in_its_quiet_moments() {
        let song = [[true; 6], [false; 6]].concat();
        let known = looks(&[&song[..10], &[true, false, false, true]].concat());
        assert_eq!(known, [true; 14]);
    }

    /// People in a film speak like that.
    #[test]
    fn short_sounds_with_pauses_between_them_are_one_that_goes_on() {
        let talk = [true, false, false, false].repeat(6);
        assert!(!looks(&talk)[4..].contains(&false));
    }

    #[test]
    fn a_song_that_is_over_does_not_play_for_long() {
        let known = looks(&[[true; 12], [false; 12]].concat());
        assert_eq!(known.iter().filter(|it| **it).count(), 17, "{known:?}");
        assert!(!known[17..].contains(&true));
    }

    /// Whoever speaks goes on speaking. After two seconds it would count as a film, and the words would be taken away.
    #[test]
    fn the_sound_of_a_new_message_is_soon_over() {
        for sound in [&[true][..], &[true, true]] {
            let known = looks(&[sound, &[false; 6]].concat());
            let long = known.iter().filter(|it| **it).count();
            assert!(long < 4, "{long} looks of half a second");
        }
    }

    #[test]
    fn after_silence_a_new_sound_begins_anew() {
        let known = looks(&[&[true; 8][..], &[false; 8], &[true], &[false; 3]].concat());
        assert_eq!(known[16..], [true, true, false, false]);
    }

    /// Half a second of a tone that is hardly heard, and then a second and a half of silence, as a file.
    fn tone_with_a_pause() -> Vec<u8> {
        const RATE: u32 = 44_100;
        let sample = |at: u32| {
            let angle = at as f32 / RATE as f32 * 220.0 * std::f32::consts::TAU;
            let loud = if at < RATE / 2 { SILENT * 8.0 } else { 0.0 };
            (angle.sin() * f32::from(i16::MAX) * loud) as i16
        };
        let sound: Vec<u8> = (0..RATE * 2)
            .flat_map(|at| sample(at).to_le_bytes())
            .collect();
        let length = sound.len() as u32;
        [
            b"RIFF".to_vec(),
            (36 + length).to_le_bytes().to_vec(),
            b"WAVEfmt ".to_vec(),
            16_u32.to_le_bytes().to_vec(),
            [1_u16, 1].map(u16::to_le_bytes).concat(),
            [RATE, RATE * 2].map(u32::to_le_bytes).concat(),
            [2_u16, 16].map(u16::to_le_bytes).concat(),
            b"data".to_vec(),
            length.to_le_bytes().to_vec(),
            sound,
        ]
        .concat()
    }

    /// Another program plays, because openctrl itself does not count.
    #[test]
    #[ignore = "plays a tone that is hardly heard for some seconds, and needs speakers"]
    fn on_screen_another_program_plays_also_while_it_pauses() {
        // SAFETY: it takes nothing and only counts.
        if unsafe { waveOutGetNumDevs() } == 0 {
            println!("NOT TESTED: this computer has no speakers.");
            return;
        }
        prepare();
        let file = std::env::temp_dir().join(format!("openctrl-tone-{}.wav", std::process::id()));
        std::fs::write(&file, tone_with_a_pause()).unwrap();
        let play = "(New-Object Media.SoundPlayer $env:TONE).PlayLooping(); Start-Sleep 20";
        let mut player = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", play])
            .env("TONE", &file)
            .spawn()
            .unwrap();
        let pid = player.id();
        let is_heard = || {
            let mut speakers = active_devices(eRender).into_iter();
            speakers.any(|it| players_at(&it).is_ok_and(|it| it.contains(&pid)))
        };
        let start = Instant::now();
        while !is_heard() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        // As in `computer_plays`, but only for this program: something else may play on this computer.
        let (mut heard, mut looks, mut quiet, mut slowest) = (None, 0, 0, Duration::ZERO);
        let mut went_quiet = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(6) {
            let look = Instant::now();
            let is_loud = is_heard();
            slowest = slowest.max(look.elapsed());
            looks += 1;
            quiet += u32::from(!is_loud);
            // The first tone may be too short to tell it from the sound of a message.
            let known = goes_on(&mut heard, is_loud, Instant::now());
            if start.elapsed() > Duration::from_secs(3) && !known {
                went_quiet = went_quiet.or(Some(start.elapsed()));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = player.kill();
        let _ = player.wait();
        let _ = std::fs::remove_file(&file);
        println!("{looks} looks, {quiet} of them in a pause, the slowest took {slowest:?}");
        assert!(heard.is_some() && quiet > looks / 2, "nothing arrived");
        assert_eq!(went_quiet, None);
    }
}
