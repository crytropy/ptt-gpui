use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use bbs_net::recording::Recording;
use bbs_net::replay::replay_until;

const USAGE: &str = "\
usage:
  ptt-replay [--at MILLIS] [--out FILE] RECORDING
      Replays RECORDING without a window and prints the screen model as text.
      With --at, stops after the packets of that time (the first number on each line of RECORDING).
      With --out, writes the text to FILE instead.
      Control sequences that had no effect are listed on stderr.";

struct Request {
    recording: PathBuf,
    last: Duration,
    out: Option<PathBuf>,
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Option<Request> {
    let mut recording = None;
    let mut last = Duration::MAX;
    let mut out = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--at" => last = Duration::from_millis(arguments.next()?.parse().ok()?),
            "--out" => out = Some(PathBuf::from(arguments.next()?)),
            flag if flag.starts_with("--") => return None,
            _ if recording.is_some() => return None,
            path => recording = Some(PathBuf::from(path)),
        }
    }
    Some(Request {
        recording: recording?,
        last,
        out,
    })
}

fn run(request: &Request) -> Result<(), String> {
    let in_recording = |error: String| format!("{}: {error}", request.recording.display());
    let text = std::fs::read_to_string(&request.recording)
        .map_err(|error| in_recording(error.to_string()))?;
    let recording = Recording::parse(&text).map_err(|error| in_recording(error.to_string()))?;
    let replayed = replay_until(&recording, request.last);
    if !replayed.unsupported.is_empty() {
        let sequences = Vec::from_iter(replayed.unsupported).join(" ");
        eprintln!("no effect: {sequences}");
    }
    let snapshot = replayed.model.snapshot();
    match &request.out {
        Some(path) => std::fs::write(path, snapshot)
            .map_err(|error| format!("{}: {error}", path.display()))?,
        None => print!("{snapshot}"),
    }
    Ok(())
}

fn main() -> ExitCode {
    let Some(request) = parse(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match run(&request) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
