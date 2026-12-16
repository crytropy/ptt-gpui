use bbs_app::launch::{LaunchMode, USAGE, parse};

fn parsed(arguments: &[&str]) -> Result<LaunchMode, &'static str> {
    parse(arguments.iter().map(|argument| (*argument).into()))
}

#[test]
fn a_plain_start_connects_and_the_fake_page_is_asked_for_by_name() {
    assert_eq!(parsed(&[]), Ok(LaunchMode::Connected));
    assert_eq!(parsed(&["--fake-page"]), Ok(LaunchMode::FakePage));
    assert_eq!(
        parsed(&["--fake-page", "--try-typing"]),
        Ok(LaunchMode::TypingTrial)
    );
}

#[test]
fn a_misspelled_or_unknown_argument_never_falls_back_to_connecting() {
    for arguments in [
        &["--fakepage"][..],
        &["--Fake-Page"],
        &[""],
        &["--fake-page", "extra"],
        &["--try-typing"],
        &["--try-typing", "--fake-page"],
        &["--url", "ws://example.invalid/bbs"],
        &["ws://127.0.0.1:1/bbs"],
    ] {
        assert_eq!(parsed(arguments), Err(USAGE), "{arguments:?}");
    }
}
