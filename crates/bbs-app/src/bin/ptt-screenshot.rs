use std::path::PathBuf;
use std::process::ExitCode;

use bbs_app::{fake_page::fake_page, screenshot};

const USAGE: &str = "\
usage:
  ptt-screenshot [--scale FACTOR] OUT.png
      Draws the fake page in the background and saves it as a PNG.
      FACTOR is the display scale: 1 (default), 1.25, 1.5, 2...";

struct Request {
    scale_factor: f32,
    path: PathBuf,
}

fn parse(arguments: impl Iterator<Item = String>) -> Option<Request> {
    let mut scale_factor = 1.0;
    let mut path = None;
    let mut rest = arguments;
    while let Some(argument) = rest.next() {
        if argument == "--scale" {
            scale_factor = rest.next()?.parse().ok()?;
        } else if argument.starts_with("--") || path.is_some() {
            return None;
        } else {
            path = Some(PathBuf::from(argument));
        }
    }
    (0.5..=4.0).contains(&scale_factor).then_some(Request {
        scale_factor,
        path: path?,
    })
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let Some(request) = parse(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let saved = screenshot::capture(fake_page(), request.scale_factor)
        .and_then(|image| Ok(image.save(&request.path)?));
    match saved {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("could not take the screenshot: {error:#}");
            ExitCode::FAILURE
        }
    }
}
