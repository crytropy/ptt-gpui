use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use gpui::Context;

use crate::settings::Settings;

const BROKEN_FILE: &str = "settings.broken.toml";
const UNFINISHED_FILE: &str = "settings.toml.new";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Unreadable { line: Option<usize> },
    NotSaved,
    NowhereToSave,
}

pub struct SettingsFile {
    path: PathBuf,
    is_broken: bool,
}

impl SettingsFile {
    pub fn at(path: PathBuf) -> Self {
        Self {
            path,
            is_broken: false,
        }
    }

    pub fn load(&mut self) -> (Settings, Option<Problem>) {
        let problem = match fs::read_to_string(&self.path) {
            Ok(text) => match toml::from_str(&text) {
                Ok(settings) => return (settings, None),
                Err(error) => Problem::Unreadable {
                    line: error.span().map(|span| line_at(&text, span.start)),
                },
            },
            Err(error) if error.kind() == ErrorKind::NotFound => return Default::default(),
            Err(error) => {
                tracing::error!("could not read the settings file: {error}");
                Problem::Unreadable { line: None }
            }
        };
        tracing::error!("the settings are the defaults: {problem:?}");
        self.is_broken = true;
        (Settings::default(), Some(problem))
    }

    pub fn save(&mut self, settings: &Settings) -> io::Result<()> {
        let text = toml::to_string(settings).map_err(io::Error::other)?;
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let unfinished = self.path.with_file_name(UNFINISHED_FILE);
        fs::write(&unfinished, text)?;
        if self.is_broken {
            fs::rename(&self.path, self.path.with_file_name(BROKEN_FILE))?;
            self.is_broken = false;
        }
        fs::rename(&unfinished, &self.path)
    }
}

fn line_at(text: &str, offset: usize) -> usize {
    let before = text.as_bytes().iter().take(offset);
    before.filter(|byte| **byte == b'\n').count() + 1
}

pub struct SettingsStore {
    settings: Settings,
    file: Option<SettingsFile>,
    problem: Option<Problem>,
}

impl SettingsStore {
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut file = path.map(SettingsFile::at);
        let (settings, problem) = match &mut file {
            Some(file) => file.load(),
            None => (Settings::default(), Some(Problem::NowhereToSave)),
        };
        Self {
            settings,
            file,
            problem,
        }
    }

    pub fn unsaved(settings: Settings) -> Self {
        Self {
            settings,
            file: None,
            problem: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    pub fn change(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        let before = self.settings.clone();
        change(&mut self.settings);
        if self.settings == before {
            return;
        }
        if let Some(file) = &mut self.file {
            self.problem = file.save(&self.settings).err().map(|error| {
                tracing::error!("could not save the settings: {error}");
                Problem::NotSaved
            });
        }
        cx.notify();
    }
}
