//! Plumbing shared by the connection and the test fake server.

use std::future::Future;
use std::io;
use std::thread::JoinHandle;

use tokio_tungstenite::tungstenite::Message;

/// Runs the future made by `make_future` on a new named thread that owns a
/// current-thread tokio runtime. If the runtime cannot be built, the thread
/// returns `on_runtime_error(error)` instead.
pub(crate) fn spawn_on_own_runtime<T, Fut>(
    name: &str,
    make_future: impl FnOnce() -> Fut + Send + 'static,
    on_runtime_error: impl FnOnce(io::Error) -> T + Send + 'static,
) -> JoinHandle<T>
where
    Fut: Future<Output = T>,
    T: Send + 'static,
{
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => {
                    let outcome = runtime.block_on(make_future());
                    runtime.shutdown_background();
                    outcome
                }
                Err(error) => on_runtime_error(error),
            }
        })
        .unwrap_or_else(|error| panic!("spawn {name} thread: {error}"))
}

/// What a received WebSocket message means for a byte stream.
pub(crate) enum Frame {
    Bytes(Vec<u8>),
    Closed,
    Ignored,
}

impl From<Message> for Frame {
    fn from(message: Message) -> Self {
        match message {
            Message::Binary(bytes) => Self::Bytes(bytes.to_vec()),
            Message::Text(text) => Self::Bytes(text.as_bytes().to_vec()),
            Message::Close(_) => Self::Closed,
            _ => Self::Ignored,
        }
    }
}
