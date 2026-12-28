//! The one place where openctrl talks to the internet. It has its own thread, so nobody else ever waits for it.

use crate::bill::Bill;
use openctrl_core::ai::AiTrouble;
use rig_core::http_client::{
    self, Bytes, HttpClientExt, LazyBody, MultipartForm, Response, StreamingResponse,
};
use rig_reqwest::ReqwestClient;
use rig_reqwest::reqwest::{self, Client, redirect};
use std::error::Error;
use std::io::{self, ErrorKind};
use std::iter::successors;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use tokio::runtime::{Builder, Handle};

const TO_CONNECT: Duration = Duration::from_secs(10);
/// A new connection takes three trips to the service and back. Most tasks need the next one long before this.
const KEEP_OPEN: Duration = Duration::from_secs(120);
/// So that a connection which died while the computer slept is noticed before a request gets lost in it.
const STILL_THERE: Duration = Duration::from_secs(30);
/// Longer than any correction of the clock. After so much sleep, no connection can be trusted.
const A_NAP: Duration = Duration::from_secs(10);

pub(crate) struct Network {
    pub(crate) runtime: Handle,
    internet: Mutex<Renewed>,
    here: Client,
}

impl Network {
    /// Starts with the first use. An error if the system gives openctrl no thread or no certificates.
    pub(crate) fn get() -> Result<&'static Network, AiTrouble> {
        static NETWORK: OnceLock<Result<Network, String>> = OnceLock::new();
        NETWORK
            .get_or_init(start)
            .as_ref()
            .map_err(|why| AiTrouble::Other(format!("openctrl cannot use the network: {why}")))
    }

    /// What stays on this computer goes past every proxy, because a proxy is another computer.
    pub(crate) fn client(&self, local: bool) -> Client {
        match local {
            true => self.here.clone(),
            false => self.internet().client((Instant::now(), SystemTime::now())),
        }
    }

    pub(crate) fn line(&self, local: bool, bill: Bill) -> Line {
        Line {
            client: self.client(local).into(),
            trouble: Arc::default(),
            bill,
        }
    }

    /// Nobody was reached, so the next request looks for its way anew.
    pub(crate) fn lost(&self) {
        self.internet().lost = true;
    }

    fn internet(&self) -> MutexGuard<'_, Renewed> {
        self.internet.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The steady clock, and the one on the wall.
type Clocks = (Instant, SystemTime);
type Make = Box<dyn Fn() -> Result<Client, String> + Send>;

/// A client reads the proxy of the system only when it is made, and keeps its connections although the computer slept in between.
/// So a new one is made if something may have changed.
struct Renewed {
    make: Make,
    client: Client,
    lost: bool,
    used: Clocks,
}

impl Renewed {
    fn new(make: Make) -> Result<Renewed, String> {
        Ok(Renewed {
            client: make()?,
            make,
            lost: false,
            used: (Instant::now(), SystemTime::now()),
        })
    }

    fn client(&mut self, now: Clocks) -> Client {
        let changed = self.lost || slept(self.used, now);
        // If there is no new one, the old one is still better than none.
        if changed && let Ok(client) = (self.make)() {
            self.client = client;
            self.lost = false;
        }
        self.used = now;
        self.client.clone()
    }
}

/// While a computer sleeps, the steady clock of most systems stands still.
fn slept(before: Clocks, now: Clocks) -> bool {
    let steady = now.0.saturating_duration_since(before.0);
    let wall = now.1.duration_since(before.1).unwrap_or_default();
    wall > steady + A_NAP
}

/// Why no answer came at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LineTrouble {
    /// Nothing gets out of this computer, or nobody knows the name.
    Offline,
    /// The name is known, but nobody there takes the call.
    Nobody,
    /// There was a connection, and it broke or went dead. The next one can be fine at once.
    Cut,
    /// Somebody answered who could not prove to be the service.
    Unsafe,
}

impl LineTrouble {
    /// Nothing if the line was not the reason.
    pub(crate) fn of(error: &(dyn Error + 'static)) -> Option<LineTrouble> {
        let mut causes = successors(Some(error), |&error| error.source());
        let cause = causes.find_map(|cause| cause.downcast_ref::<reqwest::Error>())?;
        let rest: Vec<_> = causes.collect();
        let is_unsafe = rest
            .iter()
            .any(|cause| cause.to_string().contains("certificate"));
        Some(match cause {
            _ if is_unsafe => LineTrouble::Unsafe,
            _ if !cause.is_connect() => LineTrouble::Cut,
            _ if cause.is_dns() || rest.iter().any(|cause| has_no_way(*cause)) => {
                LineTrouble::Offline
            }
            _ => LineTrouble::Nobody,
        })
    }
}

fn has_no_way(cause: &(dyn Error + 'static)) -> bool {
    let kind = cause.downcast_ref::<io::Error>().map(io::Error::kind);
    matches!(
        kind,
        Some(ErrorKind::NetworkUnreachable | ErrorKind::NetworkDown | ErrorKind::HostUnreachable)
    )
}

/// Carries one request. The provider library keeps only the text of what goes wrong here, so this keeps the reason.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    client: ReqwestClient,
    trouble: Arc<Mutex<Option<LineTrouble>>>,
    bill: Bill,
}

impl Line {
    pub(crate) fn trouble(&self) -> Option<LineTrouble> {
        *self.trouble.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn note(&self, error: &http_client::Error) {
        if let Some(trouble) = error.source().and_then(LineTrouble::of) {
            *self.trouble.lock().unwrap_or_else(PoisonError::into_inner) = Some(trouble);
        }
        if error.non_success_status().is_some() || never_left(error) {
            self.bill.nothing();
        }
    }
}

/// Only if this is certain. A service that heard everything may work on it although no answer ever comes.
fn never_left(error: &http_client::Error) -> bool {
    let mut causes = successors(error.source(), |&error| error.source());
    let cause = causes.find_map(|cause| cause.downcast_ref::<reqwest::Error>());
    cause.is_some_and(|cause| cause.is_connect() || cause.is_builder())
}

impl HttpClientExt for Line {
    fn send(
        &self,
        request: http_client::Request<Bytes>,
    ) -> impl Future<Output = http_client::Result<Response<LazyBody>>> + Send + 'static {
        self.client.send(request)
    }

    fn send_multipart(
        &self,
        request: http_client::Request<MultipartForm>,
    ) -> impl Future<Output = http_client::Result<Response<LazyBody>>> + Send + 'static {
        self.client.send_multipart(request)
    }

    async fn send_streaming(
        &self,
        request: http_client::Request<Bytes>,
    ) -> http_client::Result<StreamingResponse> {
        self.bill.sent(request.body().len());
        let answer = self.client.send_streaming(request).await;
        if let Err(error) = &answer {
            self.note(error);
        }
        answer
    }
}

fn start() -> Result<Network, String> {
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let handle = runtime.handle().clone();
    std::thread::Builder::new()
        .name("network".into())
        .spawn(move || runtime.block_on(std::future::pending::<()>()))
        .map_err(|error| error.to_string())?;
    let client = || {
        Client::builder()
            .user_agent(concat!("openctrl/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(TO_CONNECT)
            .pool_idle_timeout(KEEP_OPEN)
            .http2_keep_alive_interval(STILL_THERE)
            .http2_keep_alive_timeout(TO_CONNECT)
            .http2_keep_alive_while_idle(true)
            // The key and the words are for the address that the person chose, and for no other.
            .redirect(redirect::Policy::none())
    };
    let internet = move || client().build().map_err(|error| error.to_string());
    Ok(Network {
        runtime: handle,
        internet: Mutex::new(Renewed::new(Box::new(internet))?),
        here: client()
            .no_proxy()
            .build()
            .map_err(|error| error.to_string())?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::server::{Answer, Server};
    use rig_reqwest::reqwest::Proxy;
    use rig_reqwest::reqwest::dns::{Name, Resolve, Resolving};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;

    /// Nobody listens there any more.
    fn free_address() -> String {
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", free.local_addr().unwrap())
    }

    /// The way of a request through this client, and where it led.
    fn go(client: &Client, address: &str) -> Result<u16, LineTrouble> {
        let (send, answer) = channel();
        let request = client.get(address).send();
        Network::get().unwrap().runtime.spawn(async move {
            let _ = send.send(request.await);
        });
        let answer = answer.recv().unwrap();
        answer
            .map(|answer| answer.status().as_u16())
            .map_err(|error| LineTrouble::of(&error).unwrap())
    }

    struct NobodyKnows;

    impl Resolve for NobodyKnows {
        fn resolve(&self, _: Name) -> Resolving {
            Box::pin(async { Err("no such name".into()) })
        }
    }

    #[test]
    fn no_way_out_is_told_apart_from_nobody_there() {
        let plain = Client::builder().no_proxy().build().unwrap();
        assert_eq!(go(&plain, &free_address()), Err(LineTrouble::Nobody));
        let nameless = Client::builder().no_proxy().dns_resolver(NobodyKnows);
        let nameless = nameless.build().unwrap();
        let answer = go(&nameless, "http://ai.example/");
        assert_eq!(answer, Err(LineTrouble::Offline));
        let deaf = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", deaf.local_addr().unwrap());
        std::thread::spawn(move || drop(deaf.accept()));
        assert_eq!(go(&plain, &address), Err(LineTrouble::Cut));
        for (kind, no_way) in [
            (ErrorKind::NetworkUnreachable, true),
            (ErrorKind::ConnectionRefused, false),
        ] {
            assert_eq!(has_no_way(&io::Error::from(kind)), no_way);
        }
    }

    /// What the system says about the proxy is read again as soon as the old way leads nowhere.
    #[test]
    fn a_new_proxy_is_found_without_a_new_start() {
        let proxy = Server::new([Answer::refusal(200, "{}")]);
        let ways = [free_address(), proxy.address.clone()];
        let made = AtomicUsize::new(0);
        let make = move || {
            let way = &ways[made.fetch_add(1, Ordering::Relaxed).min(1)];
            let proxy = Proxy::all(way).unwrap();
            Ok(Client::builder().proxy(proxy).build().unwrap())
        };
        let mut internet = Renewed::new(Box::new(make)).unwrap();
        let now = || (Instant::now(), SystemTime::now());
        let service = "http://ai.example/v1/models";
        assert!(go(&internet.client(now()), service).is_err());
        assert!(go(&internet.client(now()), service).is_err());
        internet.lost = true;
        assert_eq!(go(&internet.client(now()), service), Ok(200));
        assert_eq!(proxy.seen()[0].path, service);
    }

    #[test]
    fn after_a_sleep_no_old_connection_is_used() {
        let made = Arc::new(AtomicUsize::new(0));
        let counted = made.clone();
        let make = move || {
            counted.fetch_add(1, Ordering::Relaxed);
            Ok(Client::new())
        };
        let mut internet = Renewed::new(Box::new(make)).unwrap();
        let (mut steady, mut wall) = internet.used;
        let seconds = Duration::from_secs;
        for (awake, passed, clients) in [
            (seconds(1), seconds(1), 1),
            (seconds(3600), seconds(3600), 1),
            // The clock was set right.
            (seconds(5), seconds(8), 1),
            (seconds(5), seconds(600), 2),
            (seconds(1), seconds(1), 2),
        ] {
            steady += awake;
            wall += passed;
            internet.client((steady, wall));
            assert_eq!(made.load(Ordering::Relaxed), clients, "{passed:?}");
        }
        // The clock went back.
        internet.client((steady, wall - seconds(3600)));
        assert_eq!(made.load(Ordering::Relaxed), 2);
    }
}
