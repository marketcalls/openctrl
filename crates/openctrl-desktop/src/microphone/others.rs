//! Which programs use a microphone besides openctrl. Whoever speaks then may be talking to somebody else.

use std::path::{Path, PathBuf};

/// One that records right now.
#[derive(Debug, Default)]
pub struct Program {
    pub pid: u32,
    /// Nothing if the system does not tell.
    pub file: Option<PathBuf>,
    /// What the Mac knows it by.
    pub id: Option<String>,
}

/// The part of the Mac that waits for the word that wakes its assistant. It can record all day long, and that is no talk.
const WAITS_FOR_ITS_WORD: &str = "com.apple.CoreSpeech";

/// These parts of the Mac record a film of the screen together with what the person says to it. That is no talk with others.
const RECORD_THE_SCREEN: [&str; 4] = [
    "com.apple.replayd",
    "com.apple.screencapture",
    "com.apple.screencaptureui",
    "com.apple.QuickTimePlayerX",
];

/// Whether this is a program that the person may be talking to. In doubt it is one. `own` is openctrl.
pub fn is_another(program: &Program, own: &Program) -> bool {
    program.pid != own.pid
        && !is_of_openctrl(program.file.as_deref(), own.file.as_deref())
        && program.id.as_deref() != Some(WAITS_FOR_ITS_WORD)
        && !records_the_screen(program)
}

pub fn records_the_screen(program: &Program) -> bool {
    let id = program.id.as_deref();
    id.is_some_and(|id| RECORD_THE_SCREEN.contains(&id))
}

/// The helpers of openctrl are the same program, or lie next to it.
fn is_of_openctrl(file: Option<&Path>, own: Option<&Path>) -> bool {
    let (Some(file), Some(own)) = (file, own) else {
        return false;
    };
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let is_named = name.to_lowercase().starts_with("openctrl");
    file == own || is_named && file.parent() == own.parent()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(pid: u32, file: &str) -> Program {
        Program {
            pid,
            file: Some(file.into()),
            id: None,
        }
    }

    #[test]
    fn openctrl_and_its_helpers_are_nobody_else() {
        let own = program(7, "/Apps/openctrl.app/Contents/MacOS/openctrl");
        for (pid, file) in [
            (7, "/Apps/openctrl.app/Contents/MacOS/openctrl"),
            (8, "/Apps/openctrl.app/Contents/MacOS/openctrl"),
            (9, "/Apps/openctrl.app/Contents/MacOS/openctrl-agent"),
        ] {
            assert!(!is_another(&program(pid, file), &own), "{file}");
        }
        for file in [
            "/Apps/Chat.app/Contents/MacOS/Chat",
            "/Apps/openctrl.app/Contents/MacOS/recorder",
            "/tmp/openctrl",
        ] {
            assert!(is_another(&program(8, file), &own), "{file}");
        }
    }

    /// A program of somebody else, or one that has more rights.
    #[test]
    fn a_program_that_nobody_knows_is_another_one() {
        let unknown = Program {
            pid: 8,
            ..Program::default()
        };
        assert!(is_another(&unknown, &program(7, "/Apps/openctrl")));
        let own = Program {
            pid: 7,
            ..Program::default()
        };
        assert!(is_another(&unknown, &own));
        assert!(!is_another(&own, &own));
    }

    /// Otherwise openctrl would never listen on a Mac that waits for that word.
    #[test]
    fn the_system_that_waits_for_its_own_word_does_not_count() {
        let mut system = program(8, "/System/Library/corespeechd");
        system.id = Some(WAITS_FOR_ITS_WORD.into());
        assert!(!is_another(&system, &program(7, "/Apps/openctrl")));
        system.id = Some("com.apple.avconferenced".into());
        assert!(is_another(&system, &program(7, "/Apps/openctrl")), "a call");
    }

    /// Whoever films what openctrl does speaks to openctrl, and to nobody else.
    #[test]
    fn a_film_of_the_screen_is_no_talk_with_others() {
        let own = program(7, "/Apps/openctrl");
        for id in [
            "com.apple.replayd",
            "com.apple.screencapture",
            "com.apple.screencaptureui",
            "com.apple.QuickTimePlayerX",
        ] {
            let mut recorder = program(8, "/System/recorder");
            recorder.id = Some(id.into());
            assert!(!is_another(&recorder, &own), "{id}");
        }
    }
}
