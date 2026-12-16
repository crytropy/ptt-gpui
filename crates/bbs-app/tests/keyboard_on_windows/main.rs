#[cfg(windows)]
mod fast_typing;
#[cfg(windows)]
mod input_method;
#[cfg(windows)]
mod latency;
#[cfg(windows)]
mod posted_keys;
#[cfg(windows)]
mod test_window;

#[cfg(windows)]
fn main() {
    use std::process::exit;
    use std::time::Duration;

    const WHOLE_TEST_TIMEOUT: Duration = Duration::from_secs(120);

    std::thread::spawn(|| {
        std::thread::sleep(WHOLE_TEST_TIMEOUT);
        eprintln!("FAILED: still running after {WHOLE_TEST_TIMEOUT:?}");
        exit(1);
    });
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        bbs_app::bundled_font::install(cx).expect("the bundled font loads");
        cx.spawn(async move |cx| {
            input_method::explore(cx).await;
            posted_keys::keys_reach_the_site(cx).await;
            posted_keys::reserved_keys_send_nothing(cx).await;
            posted_keys::german_characters_reach_the_site(cx).await;
            fast_typing::fast_typing_keeps_its_order(cx).await;
            let is_fast_enough = latency::measure_latency(cx).await;
            exit(if is_fast_enough { 0 } else { 1 });
        })
        .detach();
    });
    eprintln!("FAILED: the event loop ended before the test did");
    exit(1);
}

#[cfg(not(windows))]
fn main() {
    println!("skipped: real key messages and their latency are tested on Windows only");
}
