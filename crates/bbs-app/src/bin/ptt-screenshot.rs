use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use bbs_app::{fake_page::fake_page, screenshot};
use bbs_net::{recording::Recording, replay::replay_until};
use bbs_screen::ScreenModel;

const USAGE: &str = "\
usage:
  ptt-screenshot [--scale FACTOR] [--replay RECORDING [--at MILLIS]] OUT.png
      Draws a page in the background and saves it as a PNG.
      Without --replay, it is the fake page.
      With --replay, it is the page RECORDING ends on. With --at, the replay stops after the
      packets of that time (the first number on each line of RECORDING).
      FACTOR is the display scale: 1 (default), 1.25, 1.5, 2...";

struct Request {
    scale_factor: f32,
    recording: Option<PathBuf>,
    until: Option<Duration>,
    path: PathBuf,
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Option<Request> {
    let mut scale_factor = 1.0;
    let mut recording = None;
    let mut until = None;
    let mut path = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--scale" => scale_factor = arguments.next()?.parse().ok()?,
            "--replay" => recording = Some(PathBuf::from(arguments.next()?)),
            "--at" => until = Some(Duration::from_millis(arguments.next()?.parse().ok()?)),
            flag if flag.starts_with("--") => return None,
            _ if path.is_some() => return None,
            out => path = Some(PathBuf::from(out)),
        }
    }
    let stops_without_a_recording = until.is_some() && recording.is_none();
    if stops_without_a_recording || !(0.5..=4.0).contains(&scale_factor) {
        return None;
    }
    Some(Request {
        scale_factor,
        recording,
        until,
        path: path?,
    })
}

fn replayed_page(path: &Path, until: Duration) -> Result<ScreenModel> {
    let in_recording = || path.display().to_string();
    let text = std::fs::read_to_string(path).with_context(in_recording)?;
    let recording = Recording::parse(&text).with_context(in_recording)?;
    Ok(replay_until(&recording, until).model)
}

fn run(request: &Request) -> Result<()> {
    let page = match &request.recording {
        Some(path) => replayed_page(path, request.until.unwrap_or(Duration::MAX))?,
        None => fake_page(),
    };
    screenshot::capture(page, request.scale_factor)?.save(&request.path)?;
    Ok(())
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let Some(request) = parse(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match run(&request) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("could not take the screenshot: {error:#}");
            ExitCode::FAILURE
        }
    }
}
