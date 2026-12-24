use std::borrow::Cow;
use std::net::SocketAddr;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use russh::keys::{PrivateKey, decode_secret_key};
use russh::server::{self, Auth, ChannelOpenHandle, Msg, Response, Server as _, Session};
use russh::{Channel, ChannelId, Pty};
use tokio::net::TcpListener;

use super::Answer;
use crate::connection::SshStep;
use crate::ssh_endpoint::SshEndpoint;
use crate::worker::spawn_on_own_runtime;

const FIRST_KEY: &str = "-----BEGIN OPENSSH PRIVATE KEY-----
b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW
QyNTUxOQAAACDFkpZS2YCv+4967NNgaxF2xvF4ZTeuMzuta1v+cJF4RgAAAJiILrmJiC65
iQAAAAtzc2gtZWQyNTUxOQAAACDFkpZS2YCv+4967NNgaxF2xvF4ZTeuMzuta1v+cJF4Rg
AAAECSIs1P6YU9vP28OynZQXLCamxb8d896DonseeNyS1l9sWSllLZgK/7j3rs02BrEXbG
8XhlN64zO61rW/5wkXhGAAAAD2Zha2Utc3NoLXNlcnZlcgECAwQFBg==
-----END OPENSSH PRIVATE KEY-----
";

const SECOND_KEY: &str = "-----BEGIN OPENSSH PRIVATE KEY-----
b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW
QyNTUxOQAAACCOFLFVW6lwcMXqtI5Lu76mMxgu0MjRUij0Z3WObAb1VwAAAJhoY86caGPO
nAAAAAtzc2gtZWQyNTUxOQAAACCOFLFVW6lwcMXqtI5Lu76mMxgu0MjRUij0Z3WObAb1Vw
AAAECu0719ZobDrnrGwHuTzCP1bOHxaBhS9zHELuaj69rgwo4UsVVbqXBwxeq0jku7vqYz
GC7QyNFSKPRndY5sBvVXAAAAD2Zha2Utc3NoLXNlcnZlcgECAwQFBg==
-----END OPENSSH PRIVATE KEY-----
";

#[derive(Clone, Copy, Debug)]
pub enum HostKey {
    First,
    Second,
}

impl HostKey {
    fn private_key(self) -> PrivateKey {
        let text = match self {
            Self::First => FIRST_KEY,
            Self::Second => SECOND_KEY,
        };
        decode_secret_key(text, None).expect("the fake server key decodes")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogIn {
    WithNone,
    AfterRounds(&'static [usize]),
}

#[derive(Default)]
struct Observed {
    requests: Vec<String>,
    upstream: Vec<u8>,
    shell: Option<(ChannelId, server::Handle)>,
}

type Shared = Arc<(Mutex<Observed>, Condvar)>;

pub struct FakeSshServer {
    address: SocketAddr,
    observed: Shared,
    _thread: JoinHandle<()>,
}

impl FakeSshServer {
    pub fn start(key: HostKey, log_in: LogIn, greeting: &[u8]) -> Self {
        Self::start_answering(key, log_in, greeting, |_| Vec::new())
    }

    pub fn start_answering(
        key: HostKey,
        log_in: LogIn,
        greeting: &[u8],
        answer: impl Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        Self::start_with(key, FakeHandler::new(log_in, greeting, answer))
    }

    pub fn start_refusing(step: SshStep) -> Self {
        let mut fake = FakeHandler::new(LogIn::WithNone, b"", |_| Vec::new());
        fake.refused = Some(step);
        Self::start_with(HostKey::First, fake)
    }

    pub fn start_greeting_before_the_shell_is_confirmed(
        greeting: &[u8],
        answer: impl Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        let mut fake = FakeHandler::new(LogIn::WithNone, greeting, answer);
        fake.greets_early = true;
        Self::start_with(HostKey::First, fake)
    }

    fn start_with(key: HostKey, fake: FakeHandler) -> Self {
        let observed = fake.observed.clone();
        let (address_tx, address_rx) = std::sync::mpsc::channel();
        let thread = spawn_on_own_runtime(
            "fake-ssh-server",
            move || serve(key, fake, address_tx),
            |error| panic!("fake SSH server runtime: {error}"),
        );
        let address = address_rx.recv().expect("fake SSH server address");
        Self {
            address,
            observed,
            _thread: thread,
        }
    }

    pub fn endpoint(&self, user: &str) -> SshEndpoint {
        SshEndpoint::new(&self.address.ip().to_string(), self.address.port(), user)
    }

    pub fn port(&self) -> u16 {
        self.address.port()
    }

    pub fn requests(&self) -> Vec<String> {
        self.observed.0.lock().unwrap().requests.clone()
    }

    pub fn wait_for_upstream(&self, done: impl Fn(&[u8]) -> bool, timeout: Duration) -> Vec<u8> {
        let (lock, changed) = &*self.observed;
        let guard = lock.lock().unwrap();
        let (guard, result) = changed
            .wait_timeout_while(guard, timeout, |observed| !done(&observed.upstream))
            .unwrap();
        assert!(
            !result.timed_out(),
            "fake SSH server did not get expected upstream bytes, got {:?}",
            guard.upstream
        );
        guard.upstream.clone()
    }

    pub fn wait_for_request(&self, request: &str, timeout: Duration) {
        let (lock, changed) = &*self.observed;
        let guard = lock.lock().unwrap();
        let (guard, result) = changed
            .wait_timeout_while(guard, timeout, |observed| {
                !observed.requests.iter().any(|seen| seen == request)
            })
            .unwrap();
        assert!(
            !result.timed_out(),
            "fake SSH server did not see {request:?}, saw {:?}",
            guard.requests
        );
    }

    pub fn hang_up(&self) {
        let shell = self.observed.0.lock().unwrap().shell.take();
        if let Some((channel, handle)) = shell {
            let ran = std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .expect("a runtime to hang up on")
                    .block_on(handle.close(channel))
            });
            let _ = ran.join();
        }
    }
}

async fn serve(
    key: HostKey,
    mut fake: FakeHandler,
    address_tx: std::sync::mpsc::Sender<SocketAddr>,
) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fake SSH server");
    address_tx
        .send(listener.local_addr().expect("fake SSH server address"))
        .expect("send fake SSH server address");
    let config = Arc::new(server::Config {
        keys: vec![key.private_key()],
        auth_rejection_time: Duration::ZERO,
        auth_rejection_time_initial: Some(Duration::ZERO),
        ..server::Config::default()
    });
    let _ = fake.run_on_socket(config, &listener).await;
}

#[derive(Clone)]
struct FakeHandler {
    observed: Shared,
    log_in: LogIn,
    refused: Option<SshStep>,
    answers: Vec<Vec<String>>,
    greeting: Vec<u8>,
    greets_early: bool,
    answer: Answer,
}

impl FakeHandler {
    fn new(
        log_in: LogIn,
        greeting: &[u8],
        answer: impl Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static,
    ) -> Self {
        Self {
            observed: Shared::default(),
            log_in,
            refused: None,
            answers: Vec::new(),
            greeting: greeting.to_vec(),
            greets_early: false,
            answer: Arc::new(answer),
        }
    }

    fn note(&self, request: String) {
        let (lock, changed) = &*self.observed;
        lock.lock().unwrap().requests.push(request);
        changed.notify_all();
    }

    fn reply_to(
        &self,
        step: SshStep,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), russh::Error> {
        if self.refused == Some(step) {
            session.channel_failure(channel)
        } else {
            session.channel_success(channel)
        }
    }
}

impl server::Server for FakeHandler {
    type Handler = Self;

    fn new_client(&mut self, _: Option<SocketAddr>) -> Self {
        self.clone()
    }
}

impl server::Handler for FakeHandler {
    type Error = russh::Error;

    async fn auth_none(&mut self, user: &str) -> Result<Auth, Self::Error> {
        if self.log_in == LogIn::WithNone && self.refused != Some(SshStep::LogIn) {
            self.note(format!("log in {user} with none"));
            Ok(Auth::Accept)
        } else {
            Ok(Auth::reject())
        }
    }

    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        user: &str,
        _: &str,
        response: Option<Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        let LogIn::AfterRounds(rounds) = self.log_in else {
            return Ok(Auth::reject());
        };
        if let Some(answers) = response {
            let answers = answers.map(|answer| String::from_utf8_lossy(&answer).into_owned());
            self.answers.push(answers.collect());
        }
        if let Some(&questions) = rounds.get(self.answers.len()) {
            return Ok(Auth::Partial {
                name: Cow::Borrowed(""),
                instructions: Cow::Borrowed(""),
                prompts: Cow::Owned(vec![(Cow::Borrowed("Password: "), false); questions]),
            });
        }
        self.note(format!(
            "log in {user} with keyboard-interactive {:?}",
            self.answers
        ));
        Ok(Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        _: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.note("open session".to_owned());
        reply.accept().await;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        term: &str,
        columns: u32,
        rows: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.note(format!("pty {term} {columns}x{rows}"));
        self.reply_to(SshStep::Pty, channel, session)
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.note("shell".to_owned());
        self.observed.0.lock().unwrap().shell = Some((channel, session.handle()));
        if self.greets_early {
            session.data(channel, self.greeting.clone())?;
            return self.reply_to(SshStep::Shell, channel, session);
        }
        self.reply_to(SshStep::Shell, channel, session)?;
        session.data(channel, self.greeting.clone())
    }

    async fn channel_close(&mut self, _: ChannelId, _: &mut Session) -> Result<(), Self::Error> {
        self.note("close".to_owned());
        Ok(())
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let (lock, changed) = &*self.observed;
        lock.lock().unwrap().upstream.extend_from_slice(data);
        changed.notify_all();
        let answer = (self.answer)(data);
        if answer.is_empty() {
            return Ok(());
        }
        session.data(channel, answer)
    }
}
