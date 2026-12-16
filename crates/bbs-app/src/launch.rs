use std::ffi::OsString;

pub const USAGE: &str = "\
usage:
  bbs-app [--steady-cursor]
      Connects to PTT.
  bbs-app --fake-page [--steady-cursor]
      Shows a built-in page and never opens a connection.
  --steady-cursor keeps the cursor from blinking.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Connected,
    FakePage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launch {
    pub mode: LaunchMode,
    pub cursor_blinks: bool,
}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Launch, &'static str> {
    let mut launch = Launch {
        mode: LaunchMode::Connected,
        cursor_blinks: true,
    };
    for argument in arguments {
        match argument.to_str() {
            Some("--fake-page") => launch.mode = LaunchMode::FakePage,
            Some("--steady-cursor") => launch.cursor_blinks = false,
            _ => return Err(USAGE),
        }
    }
    Ok(launch)
}
