#[cfg(windows)]
mod frame_clock;
#[cfg(windows)]
mod machine;
#[cfg(windows)]
mod measurement;

#[cfg(windows)]
const USAGE: &str = "\
usage:
  ptt-performance [--show]
      Measures how fast the grid is drawn and prints the figures for V-04.
      Nothing connects to a site.
      The window is drawn at the pace of the display, but it is cloaked: nobody sees it, and it
      takes neither the focus nor a place on the taskbar.
      With --show, the window is on the screen. It still does not take the focus.";

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing::Level::WARN)
        .init();
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let is_shown = match arguments.as_slice() {
        [] => false,
        ["--show"] => true,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match measurement::measure_everything(is_shown) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("could not finish measuring: {error:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() {
    println!("skipped: the frame rate is measured on Windows only");
}
