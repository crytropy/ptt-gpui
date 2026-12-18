use std::ffi::OsString;

pub const USAGE: &str = "\
usage:
  bbs-app [--steady-cursor]
      Connects to PTT.
  bbs-app --fake-page [--steady-cursor]
      Shows a built-in page and never opens a connection.
  bbs-app --fake-page --try-typing [--steady-cursor]
      Echoes what is typed, shows the bytes a site would get, and has a
      gpui-kit input field. Never opens a connection. Its settings page
      changes the real settings file and the real saved passwords.
  --steady-cursor keeps the cursor from blinking.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Connected,
    FakePage,
    TypingTrial,
}

impl LaunchMode {
    pub fn instance_name(self) -> &'static str {
        match self {
            Self::Connected => "ptt-gpui",
            Self::FakePage => "ptt-gpui-fake-page",
            Self::TypingTrial => "ptt-gpui-try-typing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launch {
    pub mode: LaunchMode,
    pub cursor_blinks: bool,
}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Launch, &'static str> {
    let (mut fake_page, mut try_typing, mut cursor_blinks) = (false, false, true);
    for argument in arguments {
        match argument.to_str() {
            Some("--fake-page") => fake_page = true,
            Some("--try-typing") => try_typing = true,
            Some("--steady-cursor") => cursor_blinks = false,
            _ => return Err(USAGE),
        }
    }
    let mode = match (fake_page, try_typing) {
        (false, false) => LaunchMode::Connected,
        (true, false) => LaunchMode::FakePage,
        (true, true) => LaunchMode::TypingTrial,
        (false, true) => return Err(USAGE),
    };
    Ok(Launch {
        mode,
        cursor_blinks,
    })
}
