use std::process::Command;

use bbs_app::launch::{Launch, LaunchMode, USAGE, parse};

fn parsed(arguments: &[&str]) -> Result<Launch, &'static str> {
    parse(arguments.iter().map(|argument| (*argument).into()))
}

#[test]
fn a_plain_start_connects_and_the_rest_is_asked_for_by_name() {
    let cases = [
        (&[][..], LaunchMode::Connected, true),
        (&["--fake-page"], LaunchMode::FakePage, true),
        (
            &["--fake-page", "--try-typing"],
            LaunchMode::TypingTrial,
            true,
        ),
        (
            &["--fake-page", "--steady-cursor", "--try-typing"],
            LaunchMode::TypingTrial,
            false,
        ),
        (&["--steady-cursor"], LaunchMode::Connected, false),
        (
            &["--fake-page", "--steady-cursor"],
            LaunchMode::FakePage,
            false,
        ),
        (
            &["--steady-cursor", "--fake-page"],
            LaunchMode::FakePage,
            false,
        ),
    ];
    for (arguments, mode, cursor_blinks) in cases {
        let expected = Launch {
            mode,
            cursor_blinks,
        };
        assert_eq!(parsed(arguments), Ok(expected), "{arguments:?}");
    }
}

#[test]
fn a_misspelled_or_unknown_argument_never_falls_back_to_connecting() {
    for arguments in [
        &["--fakepage"][..],
        &["--Fake-Page"],
        &[""],
        &["--fake-page", "extra"],
        &["--steady-cursor", "--fakepage"],
        &["--try-typing"],
        &["--try-typing", "--steady-cursor"],
        &["--url", "ws://example.invalid/bbs"],
        &["ws://127.0.0.1:1/bbs"],
    ] {
        assert_eq!(parsed(arguments), Err(USAGE), "{arguments:?}");
    }
}

#[test]
fn each_way_of_starting_has_its_own_single_window() {
    let names = [
        LaunchMode::Connected,
        LaunchMode::FakePage,
        LaunchMode::TypingTrial,
    ]
    .map(LaunchMode::instance_name);

    assert_eq!(names[0], "ptt-gpui");
    assert!(names[0] != names[1] && names[1] != names[2] && names[0] != names[2]);
}

#[test]
fn an_unknown_option_shows_the_usage_and_fails() {
    let ended = Command::new(env!("CARGO_BIN_EXE_bbs-app"))
        .arg("--unknown")
        .output()
        .unwrap();
    assert_eq!(ended.status.code(), Some(1));
    let shown = String::from_utf8(ended.stderr).unwrap();
    assert_eq!(shown.trim_end(), USAGE);
}
