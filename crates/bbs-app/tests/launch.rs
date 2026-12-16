use bbs_app::launch::{Launch, LaunchMode, USAGE, parse};

fn parsed(arguments: &[&str]) -> Result<Launch, &'static str> {
    parse(arguments.iter().map(|argument| (*argument).into()))
}

#[test]
fn a_plain_start_connects_and_the_rest_is_asked_for_by_name() {
    let cases = [
        (&[][..], LaunchMode::Connected, true),
        (&["--fake-page"], LaunchMode::FakePage, true),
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
        &["--url", "ws://example.invalid/bbs"],
        &["ws://127.0.0.1:1/bbs"],
    ] {
        assert_eq!(parsed(arguments), Err(USAGE), "{arguments:?}");
    }
}
