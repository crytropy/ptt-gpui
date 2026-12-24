use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use bbs_net::recording::{Chunk, Recording};

fn ptt_record(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_ptt-record"))
        .args(arguments)
        .current_dir(folder)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{arguments:?}: {errors}");
    String::from_utf8(output.stdout).unwrap()
}

fn empty_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn login_as(typed_id: &str, shown_id: &str, address: &str) -> Recording {
    let packets = [
        (0, format!("請輸入代號，或以 guest 參觀: {typed_id}")),
        (40, "\r\n請輸入您的密碼: ".to_owned()),
        (900, format!("\r\n歡迎，您從 {address} 連線\r\n")),
        (1500, format!("12/15 週二 0:31 | {shown_id} | 線上22276人")),
    ];
    Recording {
        chunks: packets
            .iter()
            .map(|(millis, text)| Chunk {
                at: Duration::from_millis(*millis),
                bytes: bbs_codec::encode(text).unwrap(),
            })
            .collect(),
    }
}

#[test]
fn scanning_prints_a_mask_command_that_leaves_nothing_to_mask() {
    let folder = empty_folder("scan-and-mask");
    let raw = login_as("noir3068", "Noir3068", "203.0.113.7");
    std::fs::write(folder.join("login.rec"), raw.to_text()).unwrap();

    let scanned = ptt_record(&folder, &["scan", "login.rec"]);
    let (_, mask) = scanned
        .lines()
        .find_map(|line| line.split_once(" -- "))
        .unwrap_or_else(|| panic!("no mask command in:\n{scanned}"));
    ptt_record(&folder, &Vec::from_iter(mask.split(' ')));

    let masked = std::fs::read_to_string(folder.join("login.masked.rec")).unwrap();
    assert_eq!(
        Recording::parse(&masked),
        Ok(login_as("xxxxxxxx", "xxxxxxxx", "xxxxxxxxxxx"))
    );
    let scanned_again = ptt_record(&folder, &["scan", "login.masked.rec"]);
    assert!(
        scanned_again.contains("Nothing left to mask."),
        "{scanned_again}"
    );
}
