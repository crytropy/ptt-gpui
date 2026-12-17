use bbs_app::titled_window::TITLE_BAR_HEIGHT;
use gpui::AsyncApp;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTCLOSE, HTLEFT, HTMAXBUTTON,
    HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
};

use crate::test_window::{Dialog, TestWindow};

fn parts_along(
    window: &TestWindow,
    points: impl Iterator<Item = (i32, i32)>,
) -> Vec<(u32, (i32, i32))> {
    let mut parts: Vec<(u32, (i32, i32))> = Vec::new();
    for (x, y) in points {
        let part = window.part_under_the_mouse(window.on_screen(x, y));
        if parts.last().is_none_or(|(last, _)| *last != part) {
            parts.push((part, (x, y)));
        }
    }
    parts
}

fn names(parts: &[(u32, (i32, i32))]) -> Vec<u32> {
    parts.iter().map(|(part, _)| *part).collect()
}

pub async fn windows_knows_every_part_of_the_title_bar(cx: &mut AsyncApp) {
    let window = TestWindow::open_hidden(cx).await;
    let (width, height) = window.client_size();
    let middle = window.scaled(TITLE_BAR_HEIGHT / 2.0);

    let across = parts_along(&window, (0..width).map(|x| (x, middle)));
    assert_eq!(
        names(&across),
        [HTCAPTION, HTMINBUTTON, HTMAXBUTTON, HTCLOSE],
        "from left to right: {across:?}"
    );

    let down = parts_along(&window, (0..height).map(|y| (width / 2, y)));
    assert_eq!(names(&down), [HTTOP, HTCAPTION, HTCLIENT], "{down:?}");
    assert_eq!(
        down[2].1.1,
        window.scaled(TITLE_BAR_HEIGHT),
        "the page starts right below the title bar"
    );
    println!("title bar from left to right {across:?}, from top to bottom {down:?}");
}

pub async fn the_buttons_stay_above_every_dialog(cx: &mut AsyncApp) {
    for dialog in Dialog::ALL {
        let window = TestWindow::open_hidden(cx).await;
        window.open_dialog(dialog, cx).await;
        let middle = window.scaled(TITLE_BAR_HEIGHT / 2.0);
        let width = window.client_size().0;
        let across = parts_along(&window, (0..width).map(|x| (x, middle)));
        assert_eq!(
            names(&across),
            [HTCAPTION, HTMINBUTTON, HTMAXBUTTON, HTCLOSE],
            "with {dialog:?} open: {across:?}"
        );
        println!("with {dialog:?} open, the title bar is {across:?}");
    }
}

pub async fn the_window_resizes_at_every_edge(cx: &mut AsyncApp) {
    let window = TestWindow::open_hidden(cx).await;
    let outer = window.outer();
    let (left, right) = (outer.left + 1, outer.right - 2);
    let (top, bottom) = (outer.top + 1, outer.bottom - 2);
    let (across, down) = ((left + right) / 2, (top + bottom) / 2);
    for (x, y, edge) in [
        (left, top, HTTOPLEFT),
        (across, top, HTTOP),
        (right, top, HTTOPRIGHT),
        (left, down, HTLEFT),
        (right, down, HTRIGHT),
        (left, bottom, HTBOTTOMLEFT),
        (across, bottom, HTBOTTOM),
        (right, bottom, HTBOTTOMRIGHT),
    ] {
        assert_eq!(window.part_under_the_mouse(POINT { x, y }), edge);
    }
    println!("the window resizes at every edge and corner");
}
