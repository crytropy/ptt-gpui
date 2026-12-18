mod fake_ssh_server;
mod recorded_page;

use std::net::SocketAddr;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

use crate::endpoint::Endpoint;
use crate::recording::Recording;
use crate::worker::{Frame, spawn_on_own_runtime};

pub use fake_ssh_server::{FakeSshServer, HostKey, LogIn};
pub use recorded_page::{RecordedPage, login_recording, login_recording_path};

pub fn endpoint_at(address: SocketAddr) -> Endpoint {
    Endpoint::insecure_for_tests(&format!("ws://{address}/bbs"), Endpoint::ptt().origin())
}

type Answer = Arc<dyn Fn(&[u8]) -> Vec<u8> + Send + Sync>;

#[derive(Default)]
struct Observed {
    headers: Vec<(String, String)>,
    upstream: Vec<u8>,
    connection_count: usize,
}

pub struct FakeServer {
    address: SocketAddr,
    observed: Arc<(Mutex<Observed>, Condvar)>,
    hang_up: Arc<Notify>,
    _thread: JoinHandle<()>,
}

impl FakeServer {
    pub fn start(script: Recording) -> Self {
        Self::start_with_one_script_per_visit([script])
    }

    pub fn start_with_one_script_per_visit<const VISITS: usize>(
        scripts: [Recording; VISITS],
    ) -> Self {
        const { assert!(VISITS > 0) };
        Self::start_with(scripts.to_vec(), Arc::new(|_| Vec::new()))
    }

    pub fn start_answering(
        script: Recording,
        answer: impl Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        Self::start_with(vec![script], Arc::new(answer))
    }

    fn start_with(scripts: Vec<Recording>, answer: Answer) -> Self {
        let observed = Arc::new((Mutex::new(Observed::default()), Condvar::new()));
        let hang_up = Arc::new(Notify::new());
        let (address_tx, address_rx) = std::sync::mpsc::channel();
        let thread = {
            let observed = observed.clone();
            let hang_up = hang_up.clone();
            spawn_on_own_runtime(
                "fake-server",
                move || serve(scripts, answer, observed, hang_up, address_tx),
                |error| panic!("fake server runtime: {error}"),
            )
        };
        let address = address_rx.recv().expect("fake server address");
        Self {
            address,
            observed,
            hang_up,
            _thread: thread,
        }
    }

    /// An unencrypted endpoint for this server, sending PTT's real Origin.
    pub fn endpoint(&self) -> Endpoint {
        endpoint_at(self.address)
    }

    pub fn request_header(&self, name: &str) -> Option<String> {
        let observed = self.observed.0.lock().unwrap();
        observed
            .headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }

    pub fn connection_count(&self) -> usize {
        self.observed.0.lock().unwrap().connection_count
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
    scripts: Vec<Recording>,
    answer: Answer,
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
    let last = scripts.len() - 1;
    for visit in 0.. {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        let script = scripts[visit.min(last)].clone();
        observed.0.lock().unwrap().connection_count += 1;
        serve_one_connection(stream, script, answer.clone(), observed.clone(), &hang_up).await;
    }
}

async fn serve_one_connection(
    stream: TcpStream,
    script: Recording,
    answer: Answer,
    observed: Arc<(Mutex<Observed>, Condvar)>,
    hang_up: &Notify,
) {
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
    let (answers_tx, mut answers) = unbounded_channel();

    let reader = tokio::spawn(async move {
        while let Some(Ok(message)) = source.next().await {
            let bytes = match Frame::from(message) {
                Frame::Bytes(bytes) => bytes,
                Frame::Closed => break,
                Frame::Ignored => continue,
            };
            let (lock, changed) = &*observed;
            lock.lock().unwrap().upstream.extend_from_slice(&bytes);
            changed.notify_all();
            send_answer(&answer, &bytes, &answers_tx);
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
        loop {
            tokio::select! {
                Some(bytes) = answers.recv() => {
                    if sink.send(Message::Binary(bytes.into())).await.is_err() {
                        return;
                    }
                }
                () = hang_up.notified() => return,
            }
        }
    };

    tokio::select! {
        _ = replay => {}
        _ = reader => {}
    }
    let _ = sink.close().await;
}

fn send_answer(answer: &Answer, upstream: &[u8], answers: &UnboundedSender<Vec<u8>>) {
    let bytes = answer(upstream);
    if !bytes.is_empty() {
        let _ = answers.send(bytes);
    }
}

pub fn receive_until(
    incoming: &mut UnboundedReceiver<Vec<u8>>,
    done: impl Fn(&[u8]) -> bool,
    timeout: Duration,
) -> Vec<u8> {
    let deadline = Instant::now() + timeout;
    let mut collected = Vec::new();
    while !done(&collected) {
        match incoming.try_recv() {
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
