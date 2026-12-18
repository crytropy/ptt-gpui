#[cfg(not(windows))]
mod elsewhere;
#[cfg(windows)]
mod named_pipe;

#[cfg(not(windows))]
pub use elsewhere::{Doorbell, claim};
#[cfg(windows)]
pub use named_pipe::{Doorbell, Names, claim, names_of};

pub enum Claim {
    First(Doorbell),
    AlreadyRunning,
}
