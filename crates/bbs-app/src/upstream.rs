use std::{collections::VecDeque, time::Duration};

use bbs_net::Outgoing;
use gpui::{Context, Task};

use crate::{pasted_text::pieces, session::Session, site::Encoding};

pub const PAUSE_BETWEEN_PIECES: Duration = Duration::from_millis(50);

enum Waiting {
    Pasted(Vec<u8>),
    Typed(Vec<u8>),
}

pub(crate) struct Upstream {
    outgoing: Outgoing,
    waiting: VecDeque<Waiting>,
    pacing: Option<Task<()>>,
}

impl Upstream {
    pub fn new(outgoing: Outgoing) -> Self {
        Self {
            outgoing,
            waiting: VecDeque::new(),
            pacing: None,
        }
    }

    pub fn has_bytes_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub fn send_typed(&mut self, bytes: Vec<u8>) {
        if self.pacing.is_none() {
            self.send_now(bytes);
        } else if let Some(Waiting::Typed(typed)) = self.waiting.back_mut() {
            typed.extend(bytes);
        } else {
            self.waiting.push_back(Waiting::Typed(bytes));
        }
    }

    pub fn paste(&mut self, bytes: &[u8], encoding: Encoding, cx: &mut Context<Session>) {
        self.waiting
            .extend(pieces(bytes, encoding).into_iter().map(Waiting::Pasted));
        if self.pacing.is_none() && self.send_next() {
            self.pacing = Some(send_the_rest_slowly(cx));
        }
    }

    pub fn drop_waiting(&mut self) {
        self.waiting.clear();
    }

    fn send_next(&mut self) -> bool {
        let Some(next) = self.waiting.pop_front() else {
            return false;
        };
        let (Waiting::Pasted(bytes) | Waiting::Typed(bytes)) = next;
        self.send_now(bytes);
        true
    }

    fn send_now(&mut self, bytes: Vec<u8>) {
        if self.outgoing.send(bytes).is_err() {
            self.drop_waiting();
            tracing::error!("could not send keys: the connection is already closed");
        }
    }
}

fn send_the_rest_slowly(cx: &mut Context<Session>) -> Task<()> {
    cx.spawn(async move |session, cx| {
        loop {
            cx.background_executor().timer(PAUSE_BETWEEN_PIECES).await;
            let sent = session.update(cx, |session, cx| {
                let upstream = session.upstream();
                let sent = upstream.send_next();
                if !sent {
                    upstream.pacing = None;
                }
                cx.notify();
                sent
            });
            if !matches!(sent, Ok(true)) {
                return;
            }
        }
    })
}
