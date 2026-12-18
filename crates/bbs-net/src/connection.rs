use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{self, Message};

use crate::endpoint::Endpoint;
use crate::person_only::{is_this_machine, started_by_agent_or_ci};
use crate::recording::Recorder;
use crate::ssh;
use crate::ssh_endpoint::SshEndpoint;
use crate::telnet::{TelnetFilter, escape_upstream};
use crate::worker::{Frame, spawn_on_own_runtime};

const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    WebSocket(Endpoint),
    Ssh(SshEndpoint),
}

impl From<Endpoint> for Target {
    fn from(endpoint: Endpoint) -> Self {
        Self::WebSocket(endpoint)
    }
}

impl From<SshEndpoint> for Target {
    fn from(endpoint: SshEndpoint) -> Self {
        Self::Ssh(endpoint)
    }
}

#[derive(Debug, Clone)]
pub struct ConnectOptions {
    target: Target,
    pub(crate) record_to: Option<PathBuf>,
    pub(crate) known_hosts: Option<PathBuf>,
    pub(crate) connect_timeout: Duration,
}

impl ConnectOptions {
    pub fn new(target: impl Into<Target>) -> Self {
        Self {
            target: target.into(),
            record_to: None,
            known_hosts: None,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
        }
    }

    pub fn known_hosts(mut self, path: impl AsRef<Path>) -> Self {
        self.known_hosts = Some(path.as_ref().to_owned());
        self
    }

    #[cfg(feature = "test-support")]
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    pub fn record_to(mut self, path: impl AsRef<Path>) -> Self {
        self.record_to = Some(path.as_ref().to_owned());
        self
    }
}

pub type Outgoing = UnboundedSender<Vec<u8>>;

/// A running connection on its own thread.
pub struct Connection {
    /// 收: downstream bytes from the site, telnet commands already removed.
    pub incoming: UnboundedReceiver<Vec<u8>>,
    /// 送: bytes to send up to the site (keys). Drop it to hang up.
    pub outgoing: Outgoing,
    pub established: oneshot::Receiver<()>,
    pub worker: JoinHandle<Result<(), NetError>>,
}

pub fn connect(options: ConnectOptions) -> Connection {
    let (incoming_tx, incoming) = unbounded_channel();
    let (outgoing, outgoing_rx) = unbounded_channel();
    let (established_tx, established) = oneshot::channel();
    let worker = spawn_on_own_runtime(
        "bbs-net",
        move || run(options, established_tx, incoming_tx, outgoing_rx),
        |error| Err(NetError::Io(error)),
    );
    Connection {
        incoming,
        outgoing,
        established,
        worker,
    }
}

async fn run(
    options: ConnectOptions,
    established_tx: oneshot::Sender<()>,
    incoming_tx: UnboundedSender<Vec<u8>>,
    outgoing_rx: UnboundedReceiver<Vec<u8>>,
) -> Result<(), NetError> {
    let lines = Lines {
        established_tx,
        incoming_tx,
        outgoing_rx,
    };
    match &options.target {
        Target::WebSocket(endpoint) => run_websocket(endpoint, &options, lines).await,
        Target::Ssh(endpoint) => ssh::run(endpoint, &options, lines).await,
    }
}

pub(crate) struct Lines {
    pub established_tx: oneshot::Sender<()>,
    pub incoming_tx: UnboundedSender<Vec<u8>>,
    pub outgoing_rx: UnboundedReceiver<Vec<u8>>,
}

pub(crate) fn start_recording(
    record_to: Option<&Path>,
) -> Result<Option<Recorder<BufWriter<File>>>, NetError> {
    record_to
        .map(|path| {
            Recorder::start(BufWriter::new(File::create(path).map_err(NetError::Io)?))
                .map_err(NetError::Io)
        })
        .transpose()
}

async fn run_websocket(
    endpoint: &Endpoint,
    options: &ConnectOptions,
    lines: Lines,
) -> Result<(), NetError> {
    let Lines {
        established_tx,
        incoming_tx,
        mut outgoing_rx,
    } = lines;
    let mut request = endpoint
        .url()
        .into_client_request()
        .map_err(NetError::WebSocket)?;
    let origin = HeaderValue::from_str(endpoint.origin()).map_err(|_| NetError::BadOrigin)?;
    request.headers_mut().insert("Origin", origin);
    if started_by_agent_or_ci() && !request.uri().host().is_some_and(is_this_machine) {
        return Err(NetError::OnlyAPersonMayConnect);
    }

    let connecting = tokio_tungstenite::connect_async(request);
    let mut sent_early = Vec::new();
    let connected = tokio::select! {
        connected = tokio::time::timeout(options.connect_timeout, connecting) => connected,
        () = collect_until_hang_up(&mut outgoing_rx, &mut sent_early) => return Ok(()),
    };
    let (socket, _) = connected
        .map_err(|_| NetError::ConnectTimedOut)?
        .map_err(NetError::WebSocket)?;
    let _ = established_tx.send(());
    let mut recorder = start_recording(options.record_to.as_deref())?;
    let (mut sink, mut source) = socket.split();
    let mut filter = TelnetFilter::new();
    if !sent_early.is_empty() {
        sink.send(Message::Binary(escape_upstream(&sent_early).into()))
            .await
            .map_err(NetError::WebSocket)?;
    }

    loop {
        tokio::select! {
            message = source.next() => {
                let bytes = match message {
                    Some(Ok(message)) => match Frame::from(message) {
                        Frame::Bytes(bytes) => bytes,
                        Frame::Closed => return Ok(()),
                        Frame::Ignored => continue,
                    },
                    None => return Ok(()),
                    Some(Err(error)) => return Err(NetError::WebSocket(error)),
                };
                if let Some(recorder) = recorder.as_mut() {
                    recorder.record_downstream(&bytes).map_err(NetError::Io)?;
                }
                let filtered = filter.feed(&bytes);
                if !filtered.upstream_replies.is_empty() {
                    sink.send(Message::Binary(filtered.upstream_replies.into()))
                        .await
                        .map_err(NetError::WebSocket)?;
                }
                if !filtered.downstream_data.is_empty()
                    && incoming_tx.send(filtered.downstream_data).is_err()
                {
                    let _ = sink.close().await;
                    return Ok(());
                }
            }
            keys = outgoing_rx.recv() => {
                match keys {
                    Some(bytes) => sink.send(Message::Binary(escape_upstream(&bytes).into()))
                        .await
                        .map_err(NetError::WebSocket)?,
                    None => {
                        let _ = sink.close().await;
                        return Ok(());
                    }
                }
            }
        }
    }
}

pub(crate) async fn collect_until_hang_up(
    outgoing_rx: &mut UnboundedReceiver<Vec<u8>>,
    sent_early: &mut Vec<u8>,
) {
    while let Some(bytes) = outgoing_rx.recv().await {
        sent_early.extend(bytes);
    }
}

#[derive(Debug)]
pub enum NetError {
    Io(io::Error),
    WebSocket(tungstenite::Error),
    Ssh(russh::Error),
    KnownHosts(russh::keys::Error),
    NoKnownHostsFile,
    HostKeyChanged { fingerprint: String },
    SshRefused(SshStep),
    BadOrigin,
    ConnectTimedOut,
    OnlyAPersonMayConnect,
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::WebSocket(error) => write!(f, "WebSocket error: {error}"),
            Self::Ssh(error) => write!(f, "SSH error: {error}"),
            Self::KnownHosts(error) => write!(f, "could not use the known hosts file: {error}"),
            Self::NoKnownHostsFile => write!(
                f,
                "there is no file to remember SSH host keys in, so no SSH site can be trusted"
            ),
            Self::HostKeyChanged { fingerprint } => write!(
                f,
                "the site's SSH host key is now {fingerprint}, not the one seen before; someone may be in the middle, so the connection was refused"
            ),
            Self::SshRefused(step) => write!(f, "the site refused {}", step.name()),
            Self::BadOrigin => write!(f, "Origin header value is not valid"),
            Self::ConnectTimedOut => write!(f, "the site did not answer in time"),
            Self::OnlyAPersonMayConnect => write!(
                f,
                "agents and CI may not connect to a real site; start this from your own terminal"
            ),
        }
    }
}

impl std::error::Error for NetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshStep {
    LogIn,
    Pty,
    Shell,
}

impl SshStep {
    fn name(self) -> &'static str {
        match self {
            Self::LogIn => "the login",
            Self::Pty => "the pty",
            Self::Shell => "the shell",
        }
    }
}

impl From<russh::Error> for NetError {
    fn from(error: russh::Error) -> Self {
        Self::Ssh(error)
    }
}
