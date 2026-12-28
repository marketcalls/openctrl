//! Loads one file, and goes on where a break left it. Sends no ID, no version and nothing about the person.

use crate::cancel::Cancel;
use crate::part::Part;
use crate::store::Trouble;
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Client, Response, StatusCode};
use std::time::Duration;
use tokio::runtime::Builder;

const TO_CONNECT: Duration = Duration::from_secs(10);
/// Without a single byte. A slow connection may take as long as it needs.
const SILENCE: Duration = Duration::from_secs(30);

/// Loads what is missing. Tells after every part how many bytes are here.
pub fn load(
    address: &str,
    size: u64,
    part: &mut Part,
    cancel: &Cancel,
    so_far: &mut dyn FnMut(u64),
) -> Result<(), Trouble> {
    let client = client(address)?;
    let runtime = Builder::new_current_thread().enable_all().build();
    runtime.map_err(|_| Trouble::Offline)?.block_on(async {
        tokio::select! {
            biased;
            () = cancel.wait() => Err(Trouble::Cancelled),
            result = to_the_end(&client, address, size, part, cancel, so_far) => result,
        }
    })
}

fn client(address: &str) -> Result<Client, Trouble> {
    let client = Client::builder()
        .https_only(address.starts_with("https://"))
        .connect_timeout(TO_CONNECT)
        .read_timeout(SILENCE)
        .user_agent("openctrl")
        .build();
    client.map_err(|_| Trouble::Offline)
}

/// Goes on after a break as long as every new try brings something.
async fn to_the_end(
    client: &Client,
    address: &str,
    size: u64,
    part: &mut Part,
    cancel: &Cancel,
    so_far: &mut dyn FnMut(u64),
) -> Result<(), Trouble> {
    let (mut furthest, mut restarted) = (part.have(), false);
    while part.have() < size {
        let request = client.get(address);
        let request = match part.have() {
            0 => request,
            have => request.header(RANGE, format!("bytes={have}-")),
        };
        if let Ok(answer) = request.send().await {
            match kind(&answer, part.have(), size) {
                Kind::Rest => take(answer, size, part, cancel, so_far).await?,
                Kind::Whole => {
                    part.restart()?;
                    take(answer, size, part, cancel, so_far).await?;
                }
                Kind::CannotGoOn if !restarted => {
                    part.restart()?;
                    (furthest, restarted) = (0, true);
                    continue;
                }
                Kind::CannotGoOn | Kind::Useless => return Err(Trouble::Offline),
            }
        }
        if part.have() <= furthest {
            return Err(Trouble::Offline);
        }
        furthest = part.have();
    }
    Ok(())
}

enum Kind {
    Rest,
    Whole,
    CannotGoOn,
    Useless,
}

fn kind(answer: &Response, have: u64, size: u64) -> Kind {
    match answer.status() {
        // Another length is another file, such as a page that asks for a sign-in. It must not replace what is here.
        StatusCode::OK if answer.content_length().is_none_or(|length| length == size) => {
            Kind::Whole
        }
        StatusCode::PARTIAL_CONTENT if have > 0 && start(answer) == Some(have) => Kind::Rest,
        StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE => Kind::CannotGoOn,
        _ => Kind::Useless,
    }
}

/// Where the part begins that the service sends, by its own words: "bytes 100-199/200".
fn start(answer: &Response) -> Option<u64> {
    let range = answer.headers().get(CONTENT_RANGE)?.to_str().ok()?;
    let (start, _) = range.strip_prefix("bytes ")?.split_once('-')?;
    start.parse().ok()
}

/// Ends without an error when the connection breaks.
async fn take(
    mut answer: Response,
    size: u64,
    part: &mut Part,
    cancel: &Cancel,
    so_far: &mut dyn FnMut(u64),
) -> Result<(), Trouble> {
    while let Ok(Some(bytes)) = answer.chunk().await {
        if part.have() + bytes.len() as u64 > size {
            return Err(Trouble::Damaged);
        }
        part.add(&bytes)?;
        so_far(part.have());
        if cancel.is_set() {
            return Err(Trouble::Cancelled);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Instant;

    /// How the service answers one request.
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Reply {
        Good,
        /// Announces everything and sends only so many bytes.
        CutAfter(usize),
        /// Sends so many bytes, and then nothing without closing.
        StallAfter(usize),
        /// Starts from the beginning, whatever it was asked for.
        Whole,
        /// Says itself that this is another part than the one it was asked for.
        OtherPart,
        /// Does not say how much comes, and does not stop.
        Endless,
        NoRange,
        Missing,
        Detour,
    }

    /// Hands out one file like the hosting service, and notes what it was asked.
    pub(crate) struct Service {
        pub address: String,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Service {
        /// The last reply is given again and again.
        pub(crate) fn new(file: &[u8], replies: &[Reply]) -> Service {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let (note, file, replies) = (asked.clone(), file.to_vec(), replies.to_vec());
            thread::spawn(move || {
                let mut stalled = Vec::new();
                for (count, stream) in listener.incoming().enumerate() {
                    let mut stream = stream.unwrap();
                    let mut request = String::new();
                    let mut lines = BufReader::new(stream.try_clone().unwrap());
                    while lines.read_line(&mut request).is_ok_and(|count| count > 2) {}
                    let from = asked_from(&request);
                    note.lock().unwrap().push(request);
                    let reply = replies[count.min(replies.len() - 1)];
                    answer(&mut stream, &file, from, reply);
                    if matches!(reply, Reply::StallAfter(_)) {
                        stalled.push(stream);
                    }
                }
            });
            Service { address, asked }
        }

        pub(crate) fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }

        /// Where each request wanted to start.
        pub(crate) fn starts(&self) -> Vec<Option<usize>> {
            self.asked().iter().map(|asked| asked_from(asked)).collect()
        }
    }

    fn asked_from(request: &str) -> Option<usize> {
        let request = request.to_lowercase();
        let (_, range) = request.split_once("range: bytes=")?;
        range.split('-').next()?.parse().ok()
    }

    fn answer(stream: &mut TcpStream, file: &[u8], from: Option<usize>, reply: Reply) {
        let from = match reply {
            Reply::Whole | Reply::Endless => None,
            Reply::OtherPart => Some(1),
            _ => from,
        };
        let rest = &file[from.unwrap_or(0).min(file.len())..];
        let status = match (reply, from) {
            (Reply::Missing, _) => "404 Missing",
            (Reply::NoRange, Some(_)) => "416 No",
            (Reply::Detour, _) => "302 Elsewhere",
            (_, Some(_)) => "206 Part",
            _ => "200 OK",
        };
        let mut head = format!("HTTP/1.1 {status}\r\nConnection: close\r\n");
        if let Some(from) = from {
            head += &format!(
                "Content-Range: bytes {from}-{}/{}\r\n",
                file.len() - 1,
                file.len()
            );
        }
        let sent = match (reply, status) {
            (Reply::Missing | Reply::Detour, _) | (_, "416 No") => &[],
            (Reply::CutAfter(count) | Reply::StallAfter(count), _) => {
                &rest[..count.min(rest.len())]
            }
            _ => rest,
        };
        match reply {
            Reply::Endless => {}
            Reply::Detour => head += "Location: /elsewhere\r\nContent-Length: 0\r\n",
            _ if sent.is_empty() => head += "Content-Length: 0\r\n",
            _ => head += &format!("Content-Length: {}\r\n", rest.len()),
        }
        let _ = stream.write_all(format!("{head}\r\n").as_bytes());
        let _ = stream.write_all(sent);
        while matches!(reply, Reply::Endless) && stream.write_all(&[0; 10_000]).is_ok() {}
    }

    fn file() -> Vec<u8> {
        (0..300_000_u32).map(|byte| (byte % 251) as u8).collect()
    }

    /// What is here after the file was loaded, starting with what was there before.
    fn loaded(service: &Service, before: &[u8]) -> (Result<(), Trouble>, Vec<u8>) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("part");
        std::fs::write(&path, before).unwrap();
        let mut part = Part::open(&path, 300_000).unwrap();
        let cancel = Cancel::default();
        let address = format!("{}/file", service.address);
        let result = load(&address, 300_000, &mut part, &cancel, &mut |_| {});
        drop(part);
        (result, std::fs::read(&path).unwrap())
    }

    #[test]
    fn loads_a_file_over_a_detour() {
        let service = Service::new(&file(), &[Reply::Detour, Reply::Good]);
        assert!(loaded(&service, b"") == (Ok(()), file()));
    }

    #[test]
    fn says_nothing_about_the_person_or_this_computer() {
        let service = Service::new(&file(), &[Reply::Good]);
        loaded(&service, b"").0.unwrap();
        let asked = service.asked().join("").to_lowercase();
        let known = ["get ", "accept:", "user-agent: openctrl\r", "host:"];
        for line in asked.lines().filter(|line| !line.is_empty()) {
            let line = format!("{line}\r");
            assert!(known.iter().any(|known| line.starts_with(known)), "{line}");
        }
    }

    #[test]
    fn goes_on_where_the_last_time_ended() {
        let service = Service::new(&file(), &[Reply::Good]);
        assert!(loaded(&service, &file()[..100_000]) == (Ok(()), file()));
        assert_eq!(service.starts(), [Some(100_000)]);
    }

    #[test]
    fn goes_on_by_itself_as_long_as_something_comes() {
        let replies = [
            Reply::CutAfter(50_000),
            Reply::CutAfter(1),
            Reply::CutAfter(120_000),
            Reply::Good,
        ];
        let service = Service::new(&file(), &replies);
        assert!(loaded(&service, b"") == (Ok(()), file()));
        let starts = [None, Some(50_000), Some(50_001), Some(170_001)];
        assert_eq!(service.starts(), starts);
    }

    #[test]
    fn a_break_that_lasts_keeps_what_is_there() {
        let service = Service::new(&file(), &[Reply::CutAfter(70_000), Reply::CutAfter(0)]);
        let (result, part) = loaded(&service, b"");
        assert_eq!(result, Err(Trouble::Offline));
        assert!(part == file()[..70_000]);
        let missing = Service::new(&file(), &[Reply::Missing]);
        assert!(loaded(&missing, &part) == (Err(Trouble::Offline), part));
    }

    #[test]
    fn a_service_that_cannot_go_on_starts_again_without_mixing_the_parts() {
        for reply in [Reply::Whole, Reply::NoRange, Reply::OtherPart] {
            let service = Service::new(&file(), &[reply, Reply::Whole]);
            let result = loaded(&service, &file()[..100_000]);
            assert!(result == (Ok(()), file()), "{reply:?}");
        }
    }

    #[test]
    fn a_service_that_always_starts_again_is_not_asked_forever() {
        let service = Service::new(&file(), &[Reply::CutAfter(9), Reply::Whole]);
        assert!(loaded(&service, b"").0.is_ok());
        let service = Service::new(&file(), &[Reply::OtherPart]);
        let (result, _) = loaded(&service, &file()[..100_000]);
        assert_eq!(result, Err(Trouble::Offline));
        assert!(service.asked().len() < 4);
    }

    #[test]
    fn never_keeps_more_than_was_announced() {
        let service = Service::new(&file(), &[Reply::Endless]);
        let (result, part) = loaded(&service, b"");
        assert_eq!(result, Err(Trouble::Damaged));
        assert!(part.len() <= 300_000);
    }

    #[test]
    fn a_connection_that_stands_still_can_be_cancelled_at_once() {
        let service = Service::new(&file(), &[Reply::StallAfter(70_000)]);
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("part");
        let mut part = Part::open(&path, 300_000).unwrap();
        let cancel = Cancel::default();
        let begin = Instant::now();
        let result = load(
            &service.address,
            300_000,
            &mut part,
            &cancel,
            &mut |bytes| {
                if bytes == 70_000 {
                    cancel.now();
                }
            },
        );
        assert_eq!(result, Err(Trouble::Cancelled));
        assert!(begin.elapsed() < SILENCE / 2);
        assert_eq!(part.have(), 70_000);
    }

    #[test]
    fn a_connection_that_others_can_read_is_refused_for_a_safe_address() {
        let client = client("https://example.org").unwrap();
        let service = Service::new(&file(), &[Reply::Good]);
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        assert!(
            runtime
                .block_on(client.get(&service.address).send())
                .is_err()
        );
        assert!(service.asked().is_empty());
    }
}
