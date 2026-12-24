use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use gpui::Context;
use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::{
    palette::Palette,
    settings::{FontSettings, Settings},
    site::Site,
};

pub(crate) const BROKEN_FILE: &str = "settings.broken.toml";
const UNFINISHED_FILE: &str = "settings.toml.new";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Unreadable { line: Option<usize> },
    UnusableSites { first_line: usize, count: usize },
    NotSaved,
    NowhereToSave,
}

#[derive(Deserialize)]
struct ListedSites {
    #[serde(default)]
    sites: Vec<Spanned<toml::Value>>,
}

#[derive(Serialize)]
struct Written<'a> {
    cursor_blinks: bool,
    palette: Palette,
    font: &'a FontSettings,
    sites: Vec<WrittenSite<'a>>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum WrittenSite<'a> {
    Usable(&'a Site),
    Unusable(&'a toml::Value),
}

pub struct SettingsFile {
    path: PathBuf,
    is_broken: bool,
    unusable_sites: Vec<toml::Value>,
}

impl SettingsFile {
    pub fn at(path: PathBuf) -> Self {
        Self {
            path,
            is_broken: false,
            unusable_sites: Vec::new(),
        }
    }

    pub fn load(&mut self) -> (Settings, Option<Problem>) {
        let problem = match fs::read_to_string(&self.path) {
            Ok(text) => match self.parse(&text) {
                Ok(loaded) => return loaded,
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

    fn parse(&mut self, text: &str) -> Result<(Settings, Option<Problem>), toml::de::Error> {
        let settings = toml::from_str(text)?;
        let mut unusable = toml::from_str::<ListedSites>(text)?.sites;
        unusable.retain(|site| site.get_ref().clone().try_into::<Site>().is_err());
        let problem = unusable.first().map(|site| Problem::UnusableSites {
            first_line: line_at(text, site.span().start),
            count: unusable.len(),
        });
        if let Some(problem) = problem {
            tracing::error!("some sites are left out of the list: {problem:?}");
        }
        self.unusable_sites = unusable.into_iter().map(Spanned::into_inner).collect();
        Ok((settings, problem))
    }

    pub fn save(&mut self, settings: &Settings) -> io::Result<Option<Problem>> {
        let Settings {
            cursor_blinks,
            palette,
            font,
            sites,
        } = settings;
        let usable = sites.iter().map(WrittenSite::Usable);
        let unusable = self.unusable_sites.iter().map(WrittenSite::Unusable);
        let text = toml::to_string(&Written {
            cursor_blinks: *cursor_blinks,
            palette: *palette,
            font,
            sites: usable.chain(unusable).collect(),
        })
        .map_err(io::Error::other)?;
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let unfinished = self.path.with_file_name(UNFINISHED_FILE);
        fs::write(&unfinished, &text)?;
        if self.is_broken {
            self.keep_the_broken_file()?;
            self.is_broken = false;
        }
        fs::rename(&unfinished, &self.path)?;
        let (_, problem) = self.parse(&text).map_err(io::Error::other)?;
        Ok(problem)
    }

    fn keep_the_broken_file(&self) -> io::Result<()> {
        match fs::rename(&self.path, self.path.with_file_name(BROKEN_FILE)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            result => result,
        }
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
            self.problem = file.save(&self.settings).unwrap_or_else(|error| {
                tracing::error!("could not save the settings: {error}");
                Some(Problem::NotSaved)
            });
        }
        cx.notify();
    }
}
