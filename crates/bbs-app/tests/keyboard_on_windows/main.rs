#[cfg(windows)]
mod posted_keys;

#[cfg(windows)]
fn main() {
    posted_keys::run();
}

#[cfg(not(windows))]
fn main() {
    println!("skipped: real key messages and their latency are tested on Windows only");
}
