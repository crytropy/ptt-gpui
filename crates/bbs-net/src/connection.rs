use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{self, Message};

use crate::endpoint::Endpoint;
use crate::recording::Recorder;
use crate::telnet::{TelnetFilter, escape_upstream};
use crate::worker::{Frame, spawn_on_own_runtime};

#[derive(Debug, Clone)]
pub struct ConnectOptions {
    endpoint: Endpoint,
    record_to: Option<PathBuf>,
}

impl ConnectOptions {
    pub fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            record_to: None,
        }
    }

    pub fn record_to(mut self, path: impl AsRef<Path>) -> Self {
        self.record_to = Some(path.as_ref().to_owned());
        self
    }
}

/// A running connection on its own thread.
pub struct Connection {
    /// 收: downstream bytes from the site, telnet commands already removed.
    pub incoming: UnboundedReceiver<Vec<u8>>,
    /// 送: bytes to send up to the site (keys). Drop it to hang up.
    pub outgoing: UnboundedSender<Vec<u8>>,
    pub worker: JoinHandle<Result<(), NetError>>,
}

pub fn connect(options: ConnectOptions) -> Connection {
    let (incoming_tx, incoming) = unbounded_channel();
    let (outgoing, outgoing_rx) = unbounded_channel();
    let worker = spawn_on_own_runtime(
        "bbs-net",
        move || run(options, incoming_tx, outgoing_rx),
        |error| Err(NetError::Io(error)),
    );
    Connection {
        incoming,
        outgoing,
        worker,
    }
}

async fn run(
    options: ConnectOptions,
    incoming_tx: UnboundedSender<Vec<u8>>,
    mut outgoing_rx: UnboundedReceiver<Vec<u8>>,
) -> Result<(), NetError> {
    let mut request = options
        .endpoint
        .url()
        .into_client_request()
        .map_err(NetError::WebSocket)?;
    let origin =
        HeaderValue::from_str(options.endpoint.origin()).map_err(|_| NetError::BadOrigin)?;
    request.headers_mut().insert("Origin", origin);

    let (socket, _) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(NetError::WebSocket)?;
    let mut recorder = match &options.record_to {
        Some(path) => Some(
            Recorder::start(BufWriter::new(File::create(path).map_err(NetError::Io)?))
                .map_err(NetError::Io)?,
        ),
        None => None,
    };
    let (mut sink, mut source) = socket.split();
    let mut filter = TelnetFilter::new();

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

#[derive(Debug)]
pub enum NetError {
    Io(io::Error),
    WebSocket(tungstenite::Error),
    BadOrigin,
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::WebSocket(error) => write!(f, "WebSocket error: {error}"),
            Self::BadOrigin => write!(f, "Origin header value is not valid"),
        }
    }
}

impl std::error::Error for NetError {}
