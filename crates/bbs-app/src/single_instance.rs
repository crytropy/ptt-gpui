#[cfg(not(windows))]
mod elsewhere;
#[cfg(windows)]
mod named_pipe;

#[cfg(not(windows))]
pub use elsewhere::{Doorbell, claim};
#[cfg(windows)]
pub use named_pipe::{Doorbell, claim};

pub enum Claim {
    First(Doorbell),
    AlreadyRunning,
}
