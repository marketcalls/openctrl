//! How the app and its helper talk over the standard input and output of the helper. None of this can be printed, so it
//! cannot end up in a log: there is no `Debug` here on purpose.

use crate::engine::one_line;
use std::io::{self, ErrorKind, Read, Write};

/// Longer than anything that is ever sent. Whatever claims to be longer is no message of ours.
const LONGEST: usize = 1024 * 1024;
/// What one message of sound holds at most: half a second.
pub const MOST_SAMPLES: usize = crate::SAMPLES_A_SECOND / 2;

/// The number says which recording a message belongs to.
#[derive(PartialEq)]
pub enum Request {
    Start {
        number: u32,
        language: String,
        /// What the person may well say, each in one line.
        names: Vec<String>,
    },
    /// Answered with [`Answer::SoFar`].
    Sound {
        number: u32,
        samples: Vec<i16>,
    },
    /// Answered with [`Answer::Final`].
    Finish {
        number: u32,
    },
    Forget {
        number: u32,
    },
}

#[derive(PartialEq)]
pub enum Answer {
    /// The model is loaded. Comes once.
    Ready,
    CannotLoad,
    /// Comes before [`Answer::SoFar`] for the same sound, and does not count as an answer.
    Pause {
        number: u32,
        finished: bool,
    },
    SoFar {
        number: u32,
        text: String,
    },
    Final {
        number: u32,
        text: String,
    },
}

impl Request {
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Request::Start {
                number,
                language,
                names,
            } => {
                let names = names.iter().map(|name| one_line(name));
                let lines: Vec<String> = [language.clone()].into_iter().chain(names).collect();
                message(1, *number, lines.join("\n").as_bytes())
            }
            Request::Sound { number, samples } => {
                let sound: Vec<u8> = samples.iter().flat_map(|one| one.to_le_bytes()).collect();
                message(2, *number, &sound)
            }
            Request::Finish { number } => message(3, *number, &[]),
            Request::Forget { number } => message(4, *number, &[]),
        }
    }

    pub fn read(from: &mut impl Read) -> io::Result<Request> {
        let (kind, number, body) = read(from)?;
        match kind {
            1 => {
                let text = text(body)?;
                let mut lines = text.split('\n').map(String::from);
                Ok(Request::Start {
                    number,
                    language: lines.next().unwrap_or_default(),
                    names: lines.filter(|name| !name.is_empty()).collect(),
                })
            }
            2 => match body.as_chunks() {
                (samples, []) => Ok(Request::Sound {
                    number,
                    samples: samples.iter().map(|two| i16::from_le_bytes(*two)).collect(),
                }),
                _ => Err(ErrorKind::InvalidData.into()),
            },
            3 => Ok(Request::Finish { number }),
            4 => Ok(Request::Forget { number }),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }
}

impl Answer {
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Answer::Ready => message(1, 0, &[]),
            Answer::CannotLoad => message(2, 0, &[]),
            Answer::Pause { number, finished } => message(5, *number, &[u8::from(*finished)]),
            Answer::SoFar { number, text } => message(3, *number, text.as_bytes()),
            Answer::Final { number, text } => message(4, *number, text.as_bytes()),
        }
    }

    pub fn read(from: &mut impl Read) -> io::Result<Answer> {
        let (kind, number, body) = read(from)?;
        if kind == 5 {
            return match body[..] {
                [finished @ (0 | 1)] => Ok(Answer::Pause {
                    number,
                    finished: finished == 1,
                }),
                _ => Err(ErrorKind::InvalidData.into()),
            };
        }
        let text = text(body)?;
        match kind {
            1 => Ok(Answer::Ready),
            2 => Ok(Answer::CannotLoad),
            3 => Ok(Answer::SoFar { number, text }),
            4 => Ok(Answer::Final { number, text }),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }
}

/// The length of the rest, the kind, the number, and what belongs to this kind.
fn message(kind: u8, number: u32, body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(body.len() + 5).unwrap_or(u32::MAX);
    let mut message = Vec::with_capacity(body.len() + 9);
    message.extend(length.to_le_bytes());
    message.push(kind);
    message.extend(number.to_le_bytes());
    message.extend(body);
    message
}

fn read(from: &mut impl Read) -> io::Result<(u8, u32, Vec<u8>)> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if !(5..=LONGEST).contains(&length) {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut head = [0; 5];
    from.read_exact(&mut head)?;
    let [kind, number @ ..] = head;
    let mut body = vec![0; length - 5];
    from.read_exact(&mut body)?;
    Ok((kind, u32::from_le_bytes(number), body))
}

fn text(body: Vec<u8>) -> io::Result<String> {
    String::from_utf8(body).map_err(|_| ErrorKind::InvalidData.into())
}

pub fn send(to: &mut impl Write, message: &[u8]) -> io::Result<()> {
    to.write_all(message)?;
    to.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requests() -> Vec<Request> {
        vec![
            Request::Start {
                number: 1,
                language: "hi-IN".into(),
                names: Vec::new(),
            },
            Request::Start {
                number: 2,
                language: "en-IN".into(),
                names: vec!["Photo Studio".into(), "रसोई".into()],
            },
            Request::Sound {
                number: u32::MAX,
                samples: vec![0, -1, i16::MIN, i16::MAX, 0x0d0a, 0x1a1a],
            },
            Request::Sound {
                number: 1,
                samples: vec![-7; MOST_SAMPLES],
            },
            Request::Finish { number: 1 },
            Request::Forget { number: 2 },
        ]
    }

    fn answers() -> Vec<Answer> {
        vec![
            Answer::Ready,
            Answer::CannotLoad,
            Answer::Pause {
                number: 3,
                finished: true,
            },
            Answer::Pause {
                number: 3,
                finished: false,
            },
            Answer::SoFar {
                number: 3,
                text: "नमस्ते\r\n\u{1a}".into(),
            },
            Answer::Final {
                number: 3,
                text: String::new(),
            },
        ]
    }

    #[test]
    fn everything_arrives_as_it_was_sent() {
        let sent: Vec<u8> = requests().iter().flat_map(Request::to_bytes).collect();
        let mut from = &sent[..];
        for request in requests() {
            assert!(Request::read(&mut from).is_ok_and(|read| read == request));
        }
        assert!(from.is_empty());
        let sent: Vec<u8> = answers().iter().flat_map(Answer::to_bytes).collect();
        let mut from = &sent[..];
        for answer in answers() {
            assert!(Answer::read(&mut from).is_ok_and(|read| read == answer));
        }
        assert!(from.is_empty());
    }

    #[test]
    fn a_name_with_a_line_break_is_one_name() {
        let names = vec!["Photo\r\nStudio".into(), "\n".into(), "Notes".into()];
        let sent = Request::Start {
            number: 1,
            language: "en-IN".into(),
            names,
        };
        let Ok(Request::Start {
            language, names, ..
        }) = Request::read(&mut &sent.to_bytes()[..])
        else {
            panic!("it was not read")
        };
        assert_eq!(language, "en-IN");
        assert_eq!(names, ["Photo Studio", "Notes"]);
    }

    #[test]
    fn a_message_that_was_cut_off_is_an_error() {
        for message in answers().iter().map(Answer::to_bytes) {
            for end in 0..message.len() {
                assert!(Answer::read(&mut &message[..end]).is_err());
            }
        }
        for message in requests().iter().map(Request::to_bytes) {
            for end in 0..message.len().min(200) {
                assert!(Request::read(&mut &message[..end]).is_err());
            }
        }
    }

    #[test]
    fn nonsense_is_an_error_and_does_not_take_all_the_memory() {
        let mut wrong_kind = Answer::Ready.to_bytes();
        wrong_kind[4] = 99;
        let no_text = Answer::Final {
            number: 1,
            text: "ab".into(),
        };
        let mut no_text = no_text.to_bytes();
        *no_text.last_mut().unwrap() = 0xff;
        let odd = [6, 0, 0, 0, 2, 1, 0, 0, 0, 5];
        for nonsense in [
            &wrong_kind[..],
            &no_text,
            &[6, 0, 0, 0, 5, 1, 0, 0, 0, 2],
            &[0; 40],
            &[0xff; 40],
            b"warning: x",
        ] {
            assert!(Answer::read(&mut &nonsense[..]).is_err());
        }
        for nonsense in [&odd[..], &[0; 40], &[0xff; 40], b"warning: x"] {
            assert!(Request::read(&mut &nonsense[..]).is_err());
        }
    }
}
