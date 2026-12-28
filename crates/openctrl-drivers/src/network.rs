//! The one place where openctrl talks to the internet. It has its own thread, so nobody else ever waits for it.

use crate::bill::Bill;
use openctrl_core::ai::AiTrouble;
use rig_core::http_client::{
    self, Bytes, HttpClientExt, LazyBody, MultipartForm, Response, StreamingResponse,
};
use rig_reqwest::ReqwestClient;
use rig_reqwest::reqwest::{self, Client, redirect};
use std::error::Error;
use std::iter::successors;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use tokio::runtime::{Builder, Handle};

const TO_CONNECT: Duration = Duration::from_secs(10);
/// A new connection takes three trips to the service and back. Most tasks need the next one long before this.
const KEEP_OPEN: Duration = Duration::from_secs(120);
/// So that a connection which died while the computer slept is noticed before a request gets lost in it.
const STILL_THERE: Duration = Duration::from_secs(30);

pub(crate) struct Network {
    pub(crate) runtime: Handle,
    internet: Client,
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
    pub(crate) fn client(&self, local: bool) -> &Client {
        if local { &self.here } else { &self.internet }
    }

    pub(crate) fn line(&self, local: bool, bill: Bill) -> Line {
        Line {
            client: self.client(local).clone().into(),
            trouble: Arc::default(),
            bill,
        }
    }
}

/// Why no answer came at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LineTrouble {
    Nobody,
    TooSlow,
    /// Somebody answered who could not prove to be the service.
    Unsafe,
}

impl LineTrouble {
    /// Nothing if the line was not the reason.
    pub(crate) fn of(error: &(dyn Error + 'static)) -> Option<LineTrouble> {
        let mut causes = successors(Some(error), |&error| error.source());
        let cause = causes.find_map(|cause| cause.downcast_ref::<reqwest::Error>())?;
        Some(
            if causes.any(|cause| cause.to_string().contains("certificate")) {
                LineTrouble::Unsafe
            } else if cause.is_timeout() {
                LineTrouble::TooSlow
            } else {
                LineTrouble::Nobody
            },
        )
    }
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
    Ok(Network {
        runtime: handle,
        internet: client().build().map_err(|error| error.to_string())?,
        here: client()
            .no_proxy()
            .build()
            .map_err(|error| error.to_string())?,
    })
}
