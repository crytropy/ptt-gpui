#[cfg(windows)]
mod hit_test;
#[cfg(windows)]
mod test_window;

#[cfg(windows)]
fn main() {
    use std::process::exit;
    use std::time::Duration;

    const WHOLE_TEST_TIMEOUT: Duration = Duration::from_secs(180);

    std::thread::spawn(|| {
        std::thread::sleep(WHOLE_TEST_TIMEOUT);
        eprintln!("FAILED: still running after {WHOLE_TEST_TIMEOUT:?}");
        exit(1);
    });
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        bbs_app::bundled_font::install(cx).expect("the bundled font loads");
        cx.spawn(async move |cx| {
            hit_test::windows_knows_every_part_of_the_title_bar(cx).await;
            hit_test::the_window_resizes_at_every_edge(cx).await;
            exit(0);
        })
        .detach();
    });
    eprintln!("FAILED: the event loop ended before the test did");
    exit(1);
}

#[cfg(not(windows))]
fn main() {
    println!("skipped: the title bar is tested on Windows only");
}
