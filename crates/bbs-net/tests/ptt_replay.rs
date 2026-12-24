use std::path::PathBuf;
use std::process::{Command, Output};

use bbs_net::test_support::{RecordedPage, login_recording_path};

fn ptt_replay(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ptt-replay"))
        .args(arguments)
        .output()
        .unwrap()
}

fn scratch_file(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&path);
    path
}

#[track_caller]
fn assert_replayed(output: &Output) {
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
}

#[test]
fn ptt_replay_prints_the_page_at_the_time_it_is_given() {
    let page = RecordedPage::LOGIN;
    let millis = page.at.as_millis().to_string();
    let recording = login_recording_path();
    let output = ptt_replay(&["--at", &millis, recording.to_str().unwrap()]);
    assert_replayed(&output);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), page.snapshot());
}

#[test]
fn ptt_replay_writes_the_page_to_a_file_instead_with_out() {
    let page = RecordedPage::LOGIN;
    let millis = page.at.as_millis().to_string();
    let recording = login_recording_path();
    let out = scratch_file("login-page.txt");
    let output = ptt_replay(&[
        "--at",
        &millis,
        "--out",
        out.to_str().unwrap(),
        recording.to_str().unwrap(),
    ]);
    assert_replayed(&output);
    assert!(output.stdout.is_empty());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), page.snapshot());
}

#[test]
fn ptt_replay_lists_only_unsupported_sequences_on_stderr() {
    for (name, hex, errors) in [
        ("bell.rec", "4107", "unsupported: ^G\n"),
        ("no-bell.rec", "41", ""),
    ] {
        let recording = scratch_file(name);
        std::fs::write(&recording, format!("ptt-gpui-recording 1\n0 {hex}\n")).unwrap();
        let output = ptt_replay(&[recording.to_str().unwrap()]);
        assert_replayed(&output);
        assert_eq!(String::from_utf8(output.stderr).unwrap(), errors);
    }
}

#[test]
fn ptt_replay_shows_its_usage_for_arguments_it_does_not_know() {
    for arguments in [
        &[][..],
        &["one.rec", "two.rec"],
        &["--until", "one.rec"],
        &["one.rec", "--at"],
        &["--at", "soon", "one.rec"],
        &["one.rec", "--out"],
    ] {
        let output = ptt_replay(arguments);
        let errors = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success(), "{arguments:?}");
        assert!(errors.starts_with("usage:"), "{arguments:?}: {errors}");
    }
}
