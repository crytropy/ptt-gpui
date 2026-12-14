use std::net::SocketAddr;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::error::TryRecvError;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

use crate::endpoint::{Endpoint, PTT_ORIGIN};
use crate::recording::Recording;

#[derive(Default)]
struct Observed {
    headers: Vec<(String, String)>,
    upstream: Vec<u8>,
}

pub struct FakeServer {
    address: SocketAddr,
    observed: Arc<(Mutex<Observed>, Condvar)>,
    hang_up: Arc<Notify>,
    _thread: JoinHandle<()>,
}

impl FakeServer {
    pub fn start(script: Recording) -> Self {
        let observed = Arc::new((Mutex::new(Observed::default()), Condvar::new()));
        let hang_up = Arc::new(Notify::new());
        let (address_tx, address_rx) = std::sync::mpsc::channel();
        let thread = {
            let observed = observed.clone();
            let hang_up = hang_up.clone();
            std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("fake server runtime");
                runtime.block_on(serve(script, observed, hang_up, address_tx));
            })
        };
        let address = address_rx.recv().expect("fake server address");
        Self {
            address,
            observed,
            hang_up,
            _thread: thread,
        }
    }

    pub fn url(&self) -> String {
        format!("ws://{}/bbs", self.address)
    }

    pub fn endpoint(&self) -> Endpoint {
        Endpoint::insecure_for_tests(&self.url(), PTT_ORIGIN)
    }

    pub fn request_header(&self, name: &str) -> Option<String> {
        let observed = self.observed.0.lock().unwrap();
        observed
            .headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }

    pub fn upstream(&self) -> Vec<u8> {
        self.observed.0.lock().unwrap().upstream.clone()
    }

    pub fn wait_for_upstream(&self, done: impl Fn(&[u8]) -> bool, timeout: Duration) -> Vec<u8> {
        let (lock, changed) = &*self.observed;
        let guard = lock.lock().unwrap();
        let (guard, result) = changed
            .wait_timeout_while(guard, timeout, |observed| !done(&observed.upstream))
            .unwrap();
        assert!(
            !result.timed_out(),
            "fake server did not get expected upstream bytes, got {:?}",
            guard.upstream
        );
        guard.upstream.clone()
    }

    pub fn hang_up(&self) {
        self.hang_up.notify_one();
    }
}

async fn serve(
    script: Recording,
    observed: Arc<(Mutex<Observed>, Condvar)>,
    hang_up: Arc<Notify>,
    address_tx: std::sync::mpsc::Sender<SocketAddr>,
) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake server");
    address_tx
        .send(listener.local_addr().expect("fake server address"))
        .expect("send fake server address");
    let Ok((stream, _)) = listener.accept().await else {
        return;
    };
    let header_sink = observed.clone();
    let capture_headers = move |request: &Request, response: Response| {
        let headers = request
            .headers()
            .iter()
            .map(|(key, value)| {
                (
                    key.as_str().to_owned(),
                    value.to_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        header_sink.0.lock().unwrap().headers = headers;
        Ok(response)
    };
    let Ok(socket) = tokio_tungstenite::accept_hdr_async(stream, capture_headers).await else {
        return;
    };
    let (mut sink, mut source) = socket.split();

    let reader = tokio::spawn(async move {
        while let Some(Ok(message)) = source.next().await {
            let bytes = match message {
                Message::Binary(bytes) => bytes.to_vec(),
                Message::Text(text) => text.as_bytes().to_vec(),
                Message::Close(_) => break,
                _ => continue,
            };
            let (lock, changed) = &*observed;
            lock.lock().unwrap().upstream.extend_from_slice(&bytes);
            changed.notify_all();
        }
    });

    let replay = async {
        let start = tokio::time::Instant::now();
        for chunk in script.chunks {
            tokio::time::sleep_until(start + chunk.at).await;
            if sink
                .send(Message::Binary(chunk.bytes.into()))
                .await
                .is_err()
            {
                return;
            }
        }
        std::future::pending::<()>().await;
    };

    tokio::select! {
        _ = replay => {}
        _ = hang_up.notified() => {}
        _ = reader => {}
    }
    let _ = sink.close().await;
}

pub fn receive_until(
    received: &mut UnboundedReceiver<Vec<u8>>,
    done: impl Fn(&[u8]) -> bool,
    timeout: Duration,
) -> Vec<u8> {
    let deadline = Instant::now() + timeout;
    let mut collected = Vec::new();
    while !done(&collected) {
        match received.try_recv() {
            Ok(bytes) => collected.extend_from_slice(&bytes),
            Err(TryRecvError::Disconnected) => {
                panic!("connection closed before expected bytes, got {collected:?}")
            }
            Err(TryRecvError::Empty) => {
                assert!(
                    Instant::now() < deadline,
                    "timed out waiting for bytes, got {collected:?}"
                );
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
    collected
}
