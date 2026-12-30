//! Loads the list and the file of a new version. Sends no ID, no version and nothing about the person.

use crate::list::LARGEST_LIST;
use crate::{Genuine, News, Trouble, Version, read};
use reqwest::Client;
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};

const RELEASES: &str = "https://github.com/marketcalls/openctrl/releases";
/// Only set while building, to try an update from one version to the next on one's own computer.
const TRY: Option<&str> = option_env!("OPENCTRL_TRY_RELEASES");
/// The same name in every release, so the newest one can be asked for without knowing its version.
const LIST: &str = "openctrl-latest";
const TO_CONNECT: Duration = Duration::from_secs(10);
/// Without a single byte. A slow connection may take as long as it needs.
const SILENCE: Duration = Duration::from_secs(30);

/// Blocks, so it belongs on a thread of its own.
pub struct Web {
    client: Client,
    runtime: Runtime,
    releases: String,
}

impl Web {
    pub fn new() -> Result<Web, Trouble> {
        match TRY {
            Some(releases) => Web::at(releases, false),
            None => Web::at(RELEASES, true),
        }
    }

    fn at(releases: &str, only_safe: bool) -> Result<Web, Trouble> {
        let client = Client::builder()
            .https_only(only_safe)
            .connect_timeout(TO_CONNECT)
            .read_timeout(SILENCE)
            .user_agent("openctrl")
            .build();
        let runtime = Builder::new_current_thread().enable_all().build();
        Ok(Web {
            client: client.map_err(|_| Trouble::Offline)?,
            runtime: runtime.map_err(|_| Trouble::Offline)?,
            releases: releases.into(),
        })
    }

    /// Looks for a newer version.
    pub fn look(
        &self,
        key: &[u8; 32],
        system: &str,
        installed: Version,
    ) -> Result<Option<News>, Trouble> {
        let list = format!("latest/download/{LIST}");
        read(
            &self.get(&list, LARGEST_LIST, &mut |_| {})?,
            key,
            system,
            installed,
        )
    }

    /// Loads a new version. Tells after every part how many bytes are here.
    pub fn load(&self, news: &News, so_far: &mut dyn FnMut(u64)) -> Result<Genuine, Trouble> {
        let file = format!("download/v{}/{}", news.version, news.file);
        news.check(self.get(&file, news.size, so_far)?)
    }

    fn get(&self, path: &str, most: u64, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, Trouble> {
        let address = format!("{}/{path}", self.releases);
        self.runtime.block_on(async {
            let answer = self.client.get(address).send().await;
            let answer = answer.map_err(|_| Trouble::Offline)?;
            let mut answer = answer.error_for_status().map_err(|_| Trouble::Refused)?;
            let mut file = Vec::new();
            while let Some(part) = answer.chunk().await.map_err(|_| Trouble::Offline)? {
                if (file.len() + part.len()) as u64 > most {
                    return Err(Trouble::NotOurs);
                }
                file.extend_from_slice(&part);
                so_far(file.len() as u64);
            }
            Ok(file)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::tests::{list, sign, test_key};
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    /// Hands out files like the hosting service, and notes what it was asked.
    struct Service {
        address: String,
        asked: Arc<Mutex<Vec<String>>>,
    }

    /// The answer to a path: its status, and the text or the address to go on to.
    type Answers = HashMap<&'static str, (u16, Vec<u8>)>;

    impl Service {
        fn new(answers: Answers) -> Service {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let note = asked.clone();
            thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let mut request = String::new();
                    let mut lines = BufReader::new(stream.try_clone().unwrap());
                    while lines.read_line(&mut request).is_ok_and(|count| count > 2) {}
                    let path = request.split(' ').nth(1).unwrap_or_default().to_string();
                    note.lock().unwrap().push(request);
                    let (status, text) = answers
                        .get(path.as_str())
                        .cloned()
                        .unwrap_or((404, Vec::new()));
                    let (more, text) = if status == 302 {
                        (
                            format!("Location: {}\r\n", String::from_utf8(text).unwrap()),
                            Vec::new(),
                        )
                    } else {
                        (String::new(), text)
                    };
                    let head = format!(
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{more}\r\n",
                        text.len()
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(&text);
                }
            });
            Service { address, asked }
        }

        fn web(&self) -> Web {
            Web::at(&self.address, false).unwrap()
        }
    }

    const NEWEST: &str = "/latest/download/openctrl-latest";
    const FILE: &str = "/download/v0.2.0/openctrl-update-0.2.0-macos-arm64.tar.gz";

    fn look(web: &Web) -> Result<Option<News>, Trouble> {
        let key = test_key().verifying_key().to_bytes();
        web.look(&key, "macos-arm64", "0.1.0".parse().unwrap())
    }

    fn signed(file: &[u8]) -> Vec<u8> {
        sign(&test_key(), &list(file))
    }

    #[test]
    fn finds_and_loads_a_new_version_over_a_detour() {
        let app = vec![5; 300_000];
        let service = Service::new(HashMap::from([
            (NEWEST, (302, b"/elsewhere".to_vec())),
            ("/elsewhere", (200, signed(&app))),
            (FILE, (200, app.clone())),
        ]));
        let web = service.web();
        let news = look(&web).unwrap().unwrap();
        assert_eq!(news.version.to_string(), "0.2.0");
        let mut parts = Vec::new();
        let file = web.load(&news, &mut |so_far| parts.push(so_far)).unwrap();
        assert_eq!(file.bytes(), app);
        assert_eq!(parts.last(), Some(&300_000));
        assert!(parts.is_sorted());
    }

    #[test]
    fn says_nothing_about_the_person_or_this_computer() {
        let service = Service::new(HashMap::from([(NEWEST, (200, signed(b"app")))]));
        look(&service.web()).unwrap();
        let asked = service.asked.lock().unwrap().join("").to_lowercase();
        let known = ["get ", "accept:", "user-agent: openctrl\r", "host:"];
        for line in asked.lines().filter(|line| !line.is_empty()) {
            let line = format!("{line}\r");
            assert!(known.iter().any(|known| line.starts_with(known)), "{line}");
        }
    }

    #[test]
    fn no_answer_is_offline_and_a_missing_file_is_not() {
        let web = Web::at("http://127.0.0.1:1", false).unwrap();
        assert_eq!(look(&web), Err(Trouble::Offline));
        let service = Service::new(HashMap::from([(NEWEST, (200, signed(b"app")))]));
        let web = service.web();
        let news = look(&web).unwrap().unwrap();
        assert_eq!(web.load(&news, &mut |_| {}).err(), Some(Trouble::Refused));
        let service = Service::new(HashMap::from([(NEWEST, (503, b"busy".to_vec()))]));
        assert_eq!(look(&service.web()), Err(Trouble::Refused));
    }

    #[test]
    fn refuses_more_than_was_announced() {
        let service = Service::new(HashMap::from([
            (NEWEST, (200, signed(b"app"))),
            (FILE, (200, vec![0; 5_000_000])),
        ]));
        let web = service.web();
        let news = look(&web).unwrap().unwrap();
        let mut most = 0;
        let loaded = web.load(&news, &mut |so_far| most = so_far);
        assert_eq!(loaded.err(), Some(Trouble::NotOurs));
        assert!(most <= 3, "kept {most} bytes");

        let service = Service::new(HashMap::from([(NEWEST, (200, vec![b' '; 5_000_000]))]));
        assert_eq!(look(&service.web()), Err(Trouble::NotOurs));
    }

    #[test]
    fn a_connection_that_others_can_read_is_refused() {
        let service = Service::new(HashMap::from([(NEWEST, (200, signed(b"app")))]));
        let web = Web::at(&service.address, true).unwrap();
        assert_eq!(look(&web), Err(Trouble::Offline));
        assert!(service.asked.lock().unwrap().is_empty());
    }
}
