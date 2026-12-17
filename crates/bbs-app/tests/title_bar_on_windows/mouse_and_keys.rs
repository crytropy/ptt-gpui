use std::time::Duration;

use bbs_app::titled_window::{self, TITLE_BAR_HEIGHT};
use gpui::{AsyncApp, TitlebarOptions, WindowOptions};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HTCAPTION, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, IsIconic, IsWindow, IsZoomed, SW_RESTORE,
    ShowWindow,
};

use crate::real_input::{click, double_click, drag, press, press_with_the_windows_key};
use crate::test_window::{Dialog, TestWindow, wait_until};

const LONG_ENOUGH_TO_SNAP: Duration = Duration::from_millis(1200);

async fn open_in_front(cx: &mut AsyncApp) -> TestWindow {
    let options = cx.update(|cx| titled_window::options(cx));
    TestWindow::open_in_front(options, cx).await
}

fn is_maximized(window: &TestWindow) -> bool {
    unsafe { IsZoomed(window.win32) }.as_bool()
}

fn is_minimized(window: &TestWindow) -> bool {
    unsafe { IsIconic(window.win32) }.as_bool()
}

fn middle_of(window: &TestWindow, part: u32) -> POINT {
    let y = window.scaled(TITLE_BAR_HEIGHT / 2.0);
    let columns: Vec<i32> = (0..window.client_size().0)
        .filter(|x| window.part_under_the_mouse(window.on_screen(*x, y)) == part)
        .collect();
    window.on_screen(columns[columns.len() / 2], y)
}

pub async fn dragging_the_title_bar_moves_the_window(cx: &mut AsyncApp) {
    let window = open_in_front(cx).await;
    let before = window.outer();
    let (across, down) = (70, 30);
    drag(middle_of(&window, HTCAPTION), (across, down), cx).await;
    wait_until("move of the window", cx, || {
        let after = window.outer();
        (after.left, after.top) == (before.left + across, before.top + down)
    })
    .await;
    let after = window.outer();
    assert_eq!(after.right - after.left, before.right - before.left);
    assert_eq!(after.bottom - after.top, before.bottom - before.top);

    press(VK_ESCAPE);
    wait_until("Esc pressed after the drag", cx, || {
        *window.typed.borrow() == b"\x1b"
    })
    .await;
    window.close(cx);
    println!("dragging the title bar moved the window and the grid kept the keyboard");
}

pub async fn double_clicking_the_title_bar_maximizes_and_restores(cx: &mut AsyncApp) {
    let window = open_in_front(cx).await;
    let before = window.outer();
    double_click(middle_of(&window, HTCAPTION), cx).await;
    wait_until("maximized window", cx, || is_maximized(&window)).await;

    let work_area = window.work_area();
    let (width, height) = window.client_size();
    let corner = window.on_screen(0, 0);
    assert_eq!((corner.x, corner.y), (work_area.left, work_area.top));
    assert_eq!(
        (width, height),
        (
            work_area.right - work_area.left,
            work_area.bottom - work_area.top
        )
    );
    let top = work_area.top;
    for (x, part) in [
        (work_area.left, HTCAPTION),
        (work_area.left + width / 2, HTCAPTION),
        (work_area.right - 1, HTCLOSE),
    ] {
        assert_eq!(window.part_under_the_mouse(POINT { x, y: top }), part);
    }

    double_click(middle_of(&window, HTCAPTION), cx).await;
    wait_until("restored window", cx, || {
        !is_maximized(&window) && window.outer() == before
    })
    .await;
    window.close(cx);
    println!("double clicking the title bar maximized and restored the window");
}

pub async fn the_buttons_minimize_maximize_restore_and_close(
    dialog: Option<Dialog>,
    cx: &mut AsyncApp,
) {
    let window = open_in_front(cx).await;
    if let Some(dialog) = dialog {
        window.open_dialog(dialog, cx).await;
    }
    let before = window.outer();
    click(middle_of(&window, HTMINBUTTON), cx).await;
    wait_until("minimized window", cx, || is_minimized(&window)).await;
    let _ = unsafe { ShowWindow(window.win32, SW_RESTORE) };
    wait_until("window back from the taskbar", cx, || {
        !is_minimized(&window) && window.outer() == before
    })
    .await;
    window.bring_to_front(cx).await;

    click(middle_of(&window, HTMAXBUTTON), cx).await;
    wait_until("maximized window", cx, || is_maximized(&window)).await;
    click(middle_of(&window, HTMAXBUTTON), cx).await;
    wait_until("restored window", cx, || {
        !is_maximized(&window) && window.outer() == before
    })
    .await;

    click(middle_of(&window, HTCLOSE), cx).await;
    wait_until("closed window", cx, || {
        !unsafe { IsWindow(Some(window.win32)) }.as_bool()
    })
    .await;
    println!(
        "the buttons minimized, maximized, restored and closed the window, dialog: {dialog:?}"
    );
}

async fn placements_after(
    arrows: &[VIRTUAL_KEY],
    options: WindowOptions,
    cx: &mut AsyncApp,
) -> Vec<String> {
    let window = TestWindow::open_in_front(options, cx).await;
    window.place_at((100, 60), (800, 560));
    let mut placements = vec![window.placement()];
    for arrow in arrows {
        press_with_the_windows_key(*arrow);
        cx.background_executor().timer(LONG_ENOUGH_TO_SNAP).await;
        placements.push(window.placement());
        if !window.is_in_front() && !is_minimized(&window) {
            press(VK_ESCAPE);
            window.bring_to_front(cx).await;
        }
    }
    window.close(cx);
    placements
}

pub async fn windows_key_and_arrows_work_as_with_a_system_title_bar(cx: &mut AsyncApp) {
    let mut moved = 0;
    for arrows in [
        &[VK_LEFT, VK_UP, VK_DOWN][..],
        &[VK_LEFT, VK_RIGHT, VK_RIGHT],
        &[VK_RIGHT, VK_DOWN],
        &[VK_UP, VK_DOWN, VK_DOWN],
        &[VK_UP, VK_LEFT],
    ] {
        let own = cx.update(|cx| titled_window::options(cx));
        let system = cx.update(|cx| WindowOptions {
            titlebar: Some(TitlebarOptions::default()),
            window_bounds: titled_window::options(cx).window_bounds,
            ..Default::default()
        });
        let with_own_title_bar = placements_after(arrows, own, cx).await;
        let with_system_title_bar = placements_after(arrows, system, cx).await;
        assert_eq!(
            with_own_title_bar, with_system_title_bar,
            "Win with {arrows:?}"
        );
        moved += with_own_title_bar
            .windows(2)
            .filter(|pair| pair[0] != pair[1])
            .count();
        println!("Win with {arrows:?}: {with_own_title_bar:?}");
    }
    if moved == 0 {
        println!("::warning::skipped: Win+arrow moves no window on this machine");
    }
}
