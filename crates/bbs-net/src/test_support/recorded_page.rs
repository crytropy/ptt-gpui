use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::recording::Recording;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordedPage {
    pub name: &'static str,
    pub at: Duration,
}

impl RecordedPage {
    pub const LOGIN: Self = Self::new("login", 5316);
    pub const PRESS_ANY_KEY: Self = Self::new("press-any-key", 12618);
    pub const MAIN_MENU: Self = Self::new("main-menu", 13260);
    pub const BOARD_LIST: Self = Self::new("board-list", 14493);
    pub const GOSSIPING_ENTRY_ART: Self = Self::new("gossiping-entry-art", 15336);
    pub const GOSSIPING_ARTICLE_LIST: Self = Self::new("gossiping-article-list", 16200);
    pub const GOSSIPING_ARTICLE: Self = Self::new("gossiping-article", 21369);
    pub const C_CHAT_ENTRY_ART: Self = Self::new("c-chat-entry-art", 25788);
    pub const C_CHAT_ARTICLE: Self = Self::new("c-chat-article", 28861);
    pub const BIRTHDAY_ARTICLE_LAST_PAGE: Self = Self::new("birthday-article-last-page", 42192);

    const fn new(name: &'static str, millis: u64) -> Self {
        Self {
            name,
            at: Duration::from_millis(millis),
        }
    }

    pub fn snapshot_path(&self) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/snapshots/ptt-login")
            .join(format!("{}.txt", self.name))
    }

    pub fn snapshot(&self) -> String {
        read(&self.snapshot_path())
    }
}

pub fn login_recording_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../recordings/ptt-login.masked.rec")
}

pub fn login_recording() -> Recording {
    Recording::parse(&read(&login_recording_path())).unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}
