use std::path::PathBuf;

const FOLDER_NAME: &str = "ptt-gpui";

pub fn file(name: &str) -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|folder| !folder.is_empty())?;
    Some(PathBuf::from(app_data).join(FOLDER_NAME).join(name))
}
