use std::ffi::OsString;

pub const USAGE: &str = "\
usage:
  bbs-app
      Connects to PTT.
  bbs-app --fake-page
      Shows a built-in page and never opens a connection.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Connected,
    FakePage,
}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<LaunchMode, &'static str> {
    let arguments: Vec<OsString> = arguments.into_iter().collect();
    match arguments.as_slice() {
        [] => Ok(LaunchMode::Connected),
        [only] if only == "--fake-page" => Ok(LaunchMode::FakePage),
        _ => Err(USAGE),
    }
}
