use std::ffi::OsString;

pub const USAGE: &str = "\
usage:
  bbs-app
      Connects to PTT.
  bbs-app --fake-page
      Shows a built-in page and never opens a connection.
  bbs-app --fake-page --try-typing
      Echoes what is typed, shows the bytes a site would get, and has a
      gpui-kit input field. Never opens a connection.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Connected,
    FakePage,
    TypingTrial,
}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<LaunchMode, &'static str> {
    let arguments: Vec<OsString> = arguments.into_iter().collect();
    match arguments.as_slice() {
        [] => Ok(LaunchMode::Connected),
        [only] if only == "--fake-page" => Ok(LaunchMode::FakePage),
        [page, typing] if page == "--fake-page" && typing == "--try-typing" => {
            Ok(LaunchMode::TypingTrial)
        }
        _ => Err(USAGE),
    }
}
