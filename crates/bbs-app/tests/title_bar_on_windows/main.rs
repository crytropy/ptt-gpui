#[cfg(windows)]
mod changing_scale;
#[cfg(windows)]
mod hit_test;
#[cfg(windows)]
mod mouse_and_keys;
#[cfg(windows)]
mod real_input;
#[cfg(windows)]
mod test_window;
#[cfg(windows)]
mod trace;

#[cfg(windows)]
fn main() {
    use std::process::exit;
    use std::time::Duration;

    use test_window::Dialog;

    const WHOLE_TEST_TIMEOUT: Duration = Duration::from_secs(3600);

    std::thread::spawn(|| {
        std::thread::sleep(WHOLE_TEST_TIMEOUT);
        eprintln!("FAILED: still running after {WHOLE_TEST_TIMEOUT:?}");
        exit(1);
    });
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        bbs_app::bundled_font::install(cx).expect("the bundled font loads");
        cx.spawn(async move |cx| {
            let _keeps_the_program_open = test_window::TestWindow::open_hidden(cx).await;
            if std::env::var_os("DIAGNOSE_THE_WINDOWS_KEY").is_some() {
                mouse_and_keys::diagnose_the_windows_key_and_arrows(cx).await;
                exit(0);
            }
            if std::env::var_os("DIAGNOSE_THE_KEYBOARD_MOVE").is_some() {
                mouse_and_keys::diagnose_the_keyboard_move(cx).await;
                exit(0);
            }
            hit_test::windows_knows_every_part_of_the_title_bar(cx).await;
            hit_test::the_buttons_stay_above_every_dialog(cx).await;
            hit_test::the_window_resizes_at_every_edge(cx).await;
            changing_scale::the_grid_is_the_same_after_moving_between_screens(cx).await;
            mouse_and_keys::dragging_the_title_bar_moves_the_window(cx).await;
            mouse_and_keys::double_clicking_the_title_bar_maximizes_and_restores(cx).await;
            for dialog in [None, Some(Dialog::Settings), Some(Dialog::SiteRemoval)] {
                mouse_and_keys::the_buttons_minimize_maximize_restore_and_close(dialog, cx).await;
            }
            for dialog in [None, Some(Dialog::Settings)] {
                mouse_and_keys::right_clicking_the_title_bar_shows_the_system_menu(dialog, cx)
                    .await;
            }
            mouse_and_keys::the_system_menu_maximizes_restores_moves_and_closes(cx).await;
            mouse_and_keys::windows_key_and_arrows_work_as_with_a_system_title_bar(cx).await;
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
