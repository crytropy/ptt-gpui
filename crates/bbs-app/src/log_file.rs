use std::fs::{File, create_dir_all};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing_subscriber::{
    Layer, Registry,
    filter::{LevelFilter, Targets},
    fmt::{self, MakeWriter},
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

const FOLDER: &str = "ptt-gpui";
const FILE: &str = "bbs-app.log";

pub fn start() {
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        subscribe(io::stderr);
        return;
    };
    if let Err(error) = install(&Path::new(&local_app_data).join(FOLDER)) {
        subscribe(io::stderr);
        tracing::error!("could not open the log file: {error}");
    }
}

pub fn install(directory: &Path) -> io::Result<PathBuf> {
    create_dir_all(directory)?;
    let path = directory.join(FILE);
    let file = File::options().create(true).append(true).open(&path)?;
    subscribe(Mutex::new(file));
    Ok(path)
}

fn subscribe<W>(writer: W)
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let lines = fmt::layer::<Registry>()
        .with_ansi(false)
        .with_writer(writer)
        .with_filter(sources_known_to_leave_out_screen_content());
    tracing_subscriber::registry().with(lines).init();
    log_where_panics_happen();
}

fn log_where_panics_happen() {
    let usual_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        usual_hook(panic);
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        match panic.location() {
            Some(location) => tracing::error!("the {name} thread panicked at {location}"),
            None => tracing::error!("the {name} thread panicked"),
        }
    }));
}

fn sources_known_to_leave_out_screen_content() -> Targets {
    Targets::new()
        .with_target("bbs_app", LevelFilter::INFO)
        .with_target("bbs_net", LevelFilter::INFO)
        .with_target("gpui", LevelFilter::ERROR)
}
