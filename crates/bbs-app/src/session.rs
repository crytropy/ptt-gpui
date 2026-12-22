use bbs_codec::Decoder;
use bbs_net::{Connection, NetError, connect};
use bbs_screen::ScreenModel;
use gpui::{AppContext, AsyncApp, Context, Entity, Task, WeakEntity};

use crate::{
    destination::Destination,
    passwords::Password,
    site::{Encoding, Site},
    upstream::Upstream,
};

const BYTES_PER_TURN: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionStatus {
    Connecting,
    Connected,
    Unreachable,
    Disconnected,
}

impl ConnectionStatus {
    pub fn is_over(self) -> bool {
        matches!(self, Self::Unreachable | Self::Disconnected)
    }

    pub fn can_reconnect(self) -> bool {
        self != Self::Connecting
    }
}

pub struct Session {
    destination: Destination,
    model: Entity<ScreenModel>,
    status: ConnectionStatus,
    line: LineThatHangsUpOnDrop,
}

struct LineThatHangsUpOnDrop {
    site: Site,
    upstream: Upstream,
    password_was_sent: bool,
    person_has_sent: bool,
    _incoming: Task<()>,
}

impl LineThatHangsUpOnDrop {
    fn open(
        destination: &Destination,
        model: &Entity<ScreenModel>,
        cx: &mut Context<Session>,
    ) -> Self {
        let connection = connect(destination.options.clone());
        Self {
            site: destination.site.clone(),
            upstream: Upstream::new(connection.outgoing.clone()),
            password_was_sent: false,
            person_has_sent: false,
            _incoming: follow(connection, destination.site.encoding(), model.clone(), cx),
        }
    }
}

impl Session {
    pub fn start(destination: impl Into<Destination>, cx: &mut Context<Self>) -> Self {
        let destination = destination.into();
        let model = cx.new(|_| ScreenModel::new());
        Self {
            line: LineThatHangsUpOnDrop::open(&destination, &model, cx),
            destination,
            model,
            status: ConnectionStatus::Connecting,
        }
    }

    pub fn model(&self) -> &Entity<ScreenModel> {
        &self.model
    }

    pub fn status(&self) -> ConnectionStatus {
        self.status
    }

    pub fn send(&mut self, bytes: Vec<u8>) {
        if self.status == ConnectionStatus::Connected {
            self.line.person_has_sent = true;
            self.line.upstream.send_typed(bytes);
        }
    }

    pub fn send_password(&mut self, password: &Password, cx: &mut Context<Self>) {
        let bytes = password.reveal().as_bytes().to_vec();
        if self.send_the_only_password(bytes, cx) {
            self.line.person_has_sent = true;
        }
    }

    pub fn log_in_as(&mut self, account: &str) {
        if self.status == ConnectionStatus::Connected {
            self.line.upstream.send_typed(with_enter(account));
        }
    }

    pub fn log_in_with(&mut self, password: &Password, cx: &mut Context<Self>) {
        self.send_the_only_password(with_enter(password.reveal()), cx);
    }

    fn send_the_only_password(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) -> bool {
        let may_send = self.status == ConnectionStatus::Connected
            && !self.is_pasting()
            && !self.line.password_was_sent;
        if may_send {
            self.line.password_was_sent = true;
            self.line.upstream.send_typed(bytes);
            cx.notify();
        }
        may_send
    }

    pub fn person_has_sent(&self) -> bool {
        self.line.person_has_sent
    }

    pub fn password_was_sent(&self) -> bool {
        self.line.password_was_sent
    }

    pub fn site(&self) -> &Site {
        &self.line.site
    }

    pub fn connect_next_with(&mut self, destination: impl Into<Destination>) {
        self.destination = destination.into();
    }

    pub fn connect_to(&mut self, destination: impl Into<Destination>, cx: &mut Context<Self>) {
        self.connect_next_with(destination);
        self.open_a_new_line(cx);
    }

    pub fn paste(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        if self.status == ConnectionStatus::Connected {
            let encoding = self.line.site.encoding();
            self.line.person_has_sent |= !bytes.is_empty();
            self.line.upstream.paste(bytes, encoding, cx);
            cx.notify();
        }
    }

    pub fn is_pasting(&self) -> bool {
        self.line.upstream.has_bytes_waiting()
    }

    pub fn stop_pasting(&mut self, cx: &mut Context<Self>) {
        self.line.upstream.drop_waiting();
        cx.notify();
    }

    pub(crate) fn upstream(&mut self) -> &mut Upstream {
        &mut self.line.upstream
    }

    pub fn reconnect(&mut self, cx: &mut Context<Self>) {
        if !self.status.can_reconnect() {
            return;
        }
        self.open_a_new_line(cx);
    }

    fn open_a_new_line(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            *model = ScreenModel::new();
            cx.notify();
        });
        self.line = LineThatHangsUpOnDrop::open(&self.destination, &self.model, cx);
        self.set_status(ConnectionStatus::Connecting, cx);
    }

    fn set_status(&mut self, status: ConnectionStatus, cx: &mut Context<Self>) {
        tracing::info!("connection: {status:?}");
        self.status = status;
        if status.is_over() {
            self.line.upstream.drop_waiting();
        }
        cx.notify();
    }
}

fn with_enter(text: &str) -> Vec<u8> {
    format!("{text}\r").into_bytes()
}

fn follow(
    connection: Connection,
    encoding: Encoding,
    model: Entity<ScreenModel>,
    cx: &mut Context<Session>,
) -> Task<()> {
    cx.spawn(async move |session, cx| {
        let last_status = show_until_closed(connection, encoding, &session, &model, cx).await;
        set_status(&session, last_status, cx);
    })
}

async fn show_until_closed(
    mut connection: Connection,
    encoding: Encoding,
    session: &WeakEntity<Session>,
    model: &Entity<ScreenModel>,
    cx: &mut AsyncApp,
) -> ConnectionStatus {
    let is_established = connection.established.await.is_ok();
    if is_established {
        set_status(session, ConnectionStatus::Connected, cx);
    }
    let mut decoder = Decoder::for_encoding(encoding.into());
    while let Some(bytes) = connection.incoming.recv().await {
        for bytes in bytes.chunks(BYTES_PER_TURN) {
            model.update(cx, |model, cx| {
                for event in decoder.decode(bytes) {
                    model.apply(event);
                }
                cx.notify();
            });
            give_the_event_loop_a_turn(cx).await;
        }
    }
    let worker = connection.worker;
    let outcome = cx.background_spawn(async move { worker.join() }).await;
    log_outcome(outcome);
    if is_established {
        ConnectionStatus::Disconnected
    } else {
        ConnectionStatus::Unreachable
    }
}

async fn give_the_event_loop_a_turn(cx: &AsyncApp) {
    cx.background_spawn(async {}).await;
}

fn log_outcome(outcome: std::thread::Result<Result<(), NetError>>) {
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::error!("the connection failed: {error}"),
        Err(_) => tracing::error!("the connection thread panicked"),
    }
}

fn set_status(session: &WeakEntity<Session>, status: ConnectionStatus, cx: &mut AsyncApp) {
    let _ = session.update(cx, |session, cx| session.set_status(status, cx));
}
