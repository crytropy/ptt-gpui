use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use bbs_app::{
    fake_page::fake_page,
    paint_plan::Visible,
    screenshot::{self, Shot, SiteDialog},
    settings::Settings,
    settings_store::SettingsFile,
};
use bbs_net::{recording::Recording, replay::replay_until};
use bbs_screen::{COLUMNS, Position, ROWS, ScreenModel, Selection};

const USAGE: &str = "\
usage:
  ptt-screenshot [--scale FACTOR] [--size WIDTHxHEIGHT] [--blinked-out]
                 [--select ROW,COLUMN-ROW,COLUMN]
                 [--settings SETTINGS.toml] [--settings-page] [--title-bar]
                 [--site-list | --site-form | --site-removal]
                 [--replay RECORDING [--at MILLIS]] OUT.png
      Draws a page in the background and saves it as a PNG.
      Without --replay, it is the fake page.
      With --replay, it is the page RECORDING ends on. With --at, the replay stops after the
      packets of that time (the first number on each line of RECORDING).
      FACTOR is the display scale: 1 (default), 1.25, 1.5, 2...
      WIDTHxHEIGHT is the size of the picture in pixels. Without --size, it is what the first
      window of bbs-app measures at that scale.
      The cursor and blinking text are shown. With --blinked-out, they are hidden.
      With --select, the cells from the first to the last are selected. Rows and columns count
      from 0.
      With --settings, the font, font size and palette are the ones in SETTINGS.toml.
      With --settings-page, the settings page is open.
      With --site-list, it is open at the sites. With --site-form or --site-removal, the
      dialog that changes or removes the first site is open over it.
      With --title-bar, the picture is the whole window with its title bar.";

const LARGEST_SIDE: u32 = 8192;

struct Request {
    scale_factor: f32,
    size: Option<(u32, u32)>,
    visible: Visible,
    selection: Option<Selection>,
    settings: Option<PathBuf>,
    with_settings_page: bool,
    site_dialog: Option<SiteDialog>,
    title_bar: bool,
    recording: Option<PathBuf>,
    until: Option<Duration>,
    path: PathBuf,
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Option<Request> {
    let mut scale_factor = 1.0;
    let mut size = None;
    let mut visible = Visible::EVERYTHING;
    let mut selection = None;
    let mut settings = None;
    let mut with_settings_page = false;
    let mut site_dialog = None;
    let mut title_bar = false;
    let mut recording = None;
    let mut until = None;
    let mut path = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--scale" => scale_factor = arguments.next()?.parse().ok()?,
            "--size" => size = Some(parse_size(&arguments.next()?)?),
            "--blinked-out" => {
                visible = Visible {
                    cursor: false,
                    blinking_text: false,
                };
            }
            "--select" => selection = Some(parse_selection(&arguments.next()?)?),
            "--settings" => settings = Some(PathBuf::from(arguments.next()?)),
            "--settings-page" => with_settings_page = true,
            "--site-list" => site_dialog = Some(SiteDialog::List),
            "--site-form" => site_dialog = Some(SiteDialog::Form),
            "--site-removal" => site_dialog = Some(SiteDialog::Removal),
            "--title-bar" => title_bar = true,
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
        size,
        visible,
        selection,
        settings,
        with_settings_page: with_settings_page || site_dialog.is_some(),
        site_dialog,
        title_bar,
        recording,
        until,
        path: path?,
    })
}

fn parse_size(text: &str) -> Option<(u32, u32)> {
    let side = |text: &str| {
        let side = text.parse().ok()?;
        (1..=LARGEST_SIDE).contains(&side).then_some(side)
    };
    let (width, height) = text.split_once('x')?;
    Some((side(width)?, side(height)?))
}

fn parse_selection(text: &str) -> Option<Selection> {
    let position = |text: &str| {
        let (row, column) = text.split_once(',')?;
        let (row, column) = (row.parse().ok()?, column.parse().ok()?);
        (row < ROWS && column < COLUMNS).then_some(Position { row, column })
    };
    let (one, other) = text.split_once('-')?;
    Some(Selection::between(position(one)?, position(other)?))
}

fn replayed_page(path: &Path, until: Duration) -> Result<ScreenModel> {
    let in_recording = || path.display().to_string();
    let text = std::fs::read_to_string(path).with_context(in_recording)?;
    let recording = Recording::parse(&text).with_context(in_recording)?;
    Ok(replay_until(&recording, until).model)
}

fn settings_in(path: &Path) -> Result<Settings> {
    let (settings, problem) = SettingsFile::at(path.to_owned()).load();
    match problem {
        None => Ok(settings),
        Some(problem) => bail!("{}: {problem:?}", path.display()),
    }
}

fn run(request: &Request) -> Result<()> {
    let page = match &request.recording {
        Some(path) => replayed_page(path, request.until.unwrap_or(Duration::MAX))?,
        None => fake_page(),
    };
    let shot = Shot {
        model: page,
        visible: request.visible,
        selection: request.selection,
        settings: match &request.settings {
            Some(path) => settings_in(path)?,
            None => Settings::default(),
        },
        with_settings_page: request.with_settings_page,
        site_dialog: request.site_dialog,
        title_bar: request.title_bar,
        scale_factor: request.scale_factor,
        size: request.size.unwrap_or_else(|| {
            screenshot::first_window_size(request.scale_factor, request.title_bar)
        }),
    };
    screenshot::capture(shot)?.save(&request.path)?;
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
