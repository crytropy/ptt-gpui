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
      The window is drawn at the pace of the display, but it is off every screen, so nobody sees it.
      With --show, the window is on the screen. It does not ask for the focus either way.";

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing::Level::WARN)
        .init();
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let mut options = measurement::Options {
        placement: measurement::Placement::OffEveryScreen,
        only: None,
        is_traced: false,
        resizing: measurement::Resizing::AsWindowsDoes,
    };
    let mut rest = arguments.as_slice();
    loop {
        rest = match rest {
            [] => break,
            ["--show", rest @ ..] => {
                options.placement = measurement::Placement::OnTheScreen;
                rest
            }
            ["--cloak", rest @ ..] => {
                options.placement = measurement::Placement::Cloaked;
                rest
            }
            ["--redraw-after-resize", rest @ ..] => {
                options.resizing = measurement::Resizing::RedrawnAfterwards;
                rest
            }
            ["--no-redraw-on-resize", rest @ ..] => {
                options.resizing = measurement::Resizing::NeverRedrawn;
                rest
            }
            ["--full-speed", rest @ ..] => {
                measurement::run_at_full_speed();
                rest
            }
            ["--trace", rest @ ..] => {
                options.is_traced = true;
                rest
            }
            ["--only", name, rest @ ..] => {
                options.only = Some((*name).to_owned());
                rest
            }
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::FAILURE;
            }
        };
    }
    match measurement::measure_everything(options) {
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
