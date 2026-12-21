use std::time::Duration;

use bbs_app::titled_window::{self, TITLE_BAR_HEIGHT};
use gpui::{AsyncApp, TitlebarOptions, WindowOptions};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GUI_INMOVESIZE, GUITHREADINFO, GetGUIThreadInfo, HTCAPTION, HTCLOSE,
    HTMAXBUTTON, HTMINBUTTON, IsIconic, IsWindow, IsWindowVisible, IsZoomed, SW_RESTORE,
    ShowWindow,
};
use windows::core::{PCWSTR, w};

use crate::real_input::{
    click, double_click, drag, press, press_with_the_windows_key, right_click,
};
use crate::test_window::{Dialog, TestWindow, wait_until};

const LONG_ENOUGH_TO_SNAP: Duration = Duration::from_millis(1200);
const LEFT_PADDING_OF_THE_TITLE: f32 = 12.0;
const MAXIMIZE_IN_THE_SYSTEM_MENU: VIRTUAL_KEY = VIRTUAL_KEY(b'X' as u16);
const RESTORE_IN_THE_SYSTEM_MENU: VIRTUAL_KEY = VIRTUAL_KEY(b'R' as u16);
const MOVE_IN_THE_SYSTEM_MENU: VIRTUAL_KEY = VIRTUAL_KEY(b'M' as u16);
const CLOSE_IN_THE_SYSTEM_MENU: VIRTUAL_KEY = VIRTUAL_KEY(b'C' as u16);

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

fn a_window_is_moving() -> bool {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetGUIThreadInfo(0, &mut info) }.is_ok() && info.flags.contains(GUI_INMOVESIZE)
}

fn a_menu_is_open() -> bool {
    let mut after = None;
    while let Ok(menu) = unsafe { FindWindowExW(None, after, w!("#32768"), PCWSTR::null()) } {
        if unsafe { IsWindowVisible(menu) }.as_bool() {
            return true;
        }
        after = Some(menu);
    }
    false
}

async fn open_the_system_menu(at: POINT, cx: &mut AsyncApp) {
    right_click(at, cx).await;
    wait_until("system menu", cx, a_menu_is_open).await;
}

async fn choose_from_the_system_menu(window: &TestWindow, item: VIRTUAL_KEY, cx: &mut AsyncApp) {
    open_the_system_menu(middle_of(window, HTCAPTION), cx).await;
    press(item);
    wait_until("system menu closed", cx, || !a_menu_is_open()).await;
}

fn over_the_title(window: &TestWindow) -> POINT {
    let x = window.scaled(LEFT_PADDING_OF_THE_TITLE * 2.0);
    let at = window.on_screen(x, window.scaled(TITLE_BAR_HEIGHT / 2.0));
    assert_eq!(window.part_under_the_mouse(at), HTCAPTION);
    at
}

pub async fn right_clicking_the_title_bar_shows_the_system_menu(
    dialog: Option<Dialog>,
    cx: &mut AsyncApp,
) {
    let window = open_in_front(cx).await;
    if let Some(dialog) = dialog {
        window.open_dialog(dialog, cx).await;
    }
    let before = window.outer();
    for at in [middle_of(&window, HTCAPTION), over_the_title(&window)] {
        open_the_system_menu(at, cx).await;
        press(VK_ESCAPE);
        wait_until("system menu closed by Esc", cx, || !a_menu_is_open()).await;
        assert_eq!(window.outer(), before);
        assert!(!is_maximized(&window) && !is_minimized(&window));
    }

    if dialog.is_none() {
        press(VK_ESCAPE);
        wait_until("Esc pressed after the system menu", cx, || {
            *window.typed.borrow() == b"\x1b"
        })
        .await;
    }
    window.close(cx);
    println!("right clicking the title bar showed the system menu, dialog: {dialog:?}");
}

pub async fn the_system_menu_maximizes_restores_moves_and_closes(cx: &mut AsyncApp) {
    let window = open_in_front(cx).await;
    let before = window.outer();
    choose_from_the_system_menu(&window, MAXIMIZE_IN_THE_SYSTEM_MENU, cx).await;
    wait_until("window maximized from the system menu", cx, || {
        is_maximized(&window)
    })
    .await;

    choose_from_the_system_menu(&window, RESTORE_IN_THE_SYSTEM_MENU, cx).await;
    wait_until("window restored from the system menu", cx, || {
        !is_maximized(&window) && window.outer() == before
    })
    .await;

    choose_from_the_system_menu(&window, MOVE_IN_THE_SYSTEM_MENU, cx).await;
    wait_until("keyboard move started", cx, a_window_is_moving).await;
    press(VK_RIGHT);
    press(VK_RETURN);
    wait_until("keyboard move ended", cx, || !a_window_is_moving()).await;
    let after = window.outer();
    assert!(
        after.left > before.left
            && after.right - after.left == before.right - before.left
            && after.bottom - after.top == before.bottom - before.top,
        "moved from {before:?} to {after:?}"
    );

    choose_from_the_system_menu(&window, CLOSE_IN_THE_SYSTEM_MENU, cx).await;
    wait_until("window closed from the system menu", cx, || {
        !unsafe { IsWindow(Some(window.win32)) }.as_bool()
    })
    .await;
    println!("the system menu maximized, restored, moved and closed the window");
}

fn cursor() -> POINT {
    let mut at = POINT::default();
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut at).unwrap() };
    at
}

pub async fn diagnose_the_keyboard_move(cx: &mut AsyncApp) {
    let mut shown = Vec::new();
    let mut stayed = [0, 0];
    for round in 0..100 {
        let mouse_stays = round % 2 == 1;
        let window = open_in_front(cx).await;
        let before = window.outer();
        let mut click_at = middle_of(&window, HTCAPTION);
        let mut cancelled = String::new();
        if mouse_stays {
            choose_from_the_system_menu(&window, MOVE_IN_THE_SYSTEM_MENU, cx).await;
            wait_until("keyboard move started", cx, a_window_is_moving).await;
            click_at = cursor();
            press(VK_ESCAPE);
            wait_until("keyboard move cancelled", cx, || !a_window_is_moving()).await;
            cancelled = format!(
                ", cancelled at {:?} part {}, mouse was put at {click_at:?}",
                window.outer(),
                window.part_under_the_mouse(click_at)
            );
        }

        let trace = crate::trace::Trace::start(window.win32);
        open_the_system_menu(click_at, cx).await;
        press(MOVE_IN_THE_SYSTEM_MENU);
        wait_until("system menu closed", cx, || !a_menu_is_open()).await;
        wait_until("keyboard move started", cx, a_window_is_moving).await;
        crate::trace::note("the test sees the move".to_owned());
        press(VK_RIGHT);
        crate::trace::note("the test pressed Right".to_owned());
        press(VK_RETURN);
        crate::trace::note("the test pressed Enter".to_owned());
        wait_until("keyboard move ended", cx, || !a_window_is_moving()).await;
        crate::trace::note("the test sees the end".to_owned());
        cx.background_executor()
            .timer(Duration::from_millis(300))
            .await;
        let lines = trace.finish();
        let after = window.outer();
        let moved = after.left > before.left;
        stayed[usize::from(mouse_stays)] += usize::from(!moved);
        println!(
            "{round} mouse stays {mouse_stays}: {} from {before:?} to {after:?}, cursor {:?}, typed {:?}{cancelled}",
            if moved { "MOVED" } else { "STAYED" },
            cursor(),
            window.typed.borrow()
        );
        if !shown.contains(&(mouse_stays, moved)) {
            shown.push((mouse_stays, moved));
            for line in lines {
                println!("    {line}");
            }
        }
        window.close(cx);
    }
    println!("stayed as it is now, with the mouse staying: {stayed:?} of 50 each");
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

fn window_in_front(own: &TestWindow) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowTextW,
    };
    let front = unsafe { GetForegroundWindow() };
    if front == own.win32 {
        return "own".to_owned();
    }
    let mut class = [0u16; 128];
    let mut title = [0u16; 128];
    let class_length = unsafe { GetClassNameW(front, &mut class) } as usize;
    let title_length = unsafe { GetWindowTextW(front, &mut title) } as usize;
    format!(
        "{:?} {:?}",
        String::from_utf16_lossy(&class[..class_length]),
        String::from_utf16_lossy(&title[..title_length])
    )
}

async fn watch_the_shell(window: &TestWindow, why: &str, cx: &mut AsyncApp) {
    let started = std::time::Instant::now();
    let mut last = window_in_front(window);
    while started.elapsed() < Duration::from_millis(1500) {
        cx.background_executor()
            .timer(Duration::from_millis(5))
            .await;
        let now = window_in_front(window);
        if now != last {
            println!("    {why} +{:?}: {now}", started.elapsed());
            last = now;
        }
    }
}

async fn traced_placements_after(
    arrows: &[VIRTUAL_KEY],
    options: WindowOptions,
    calm: bool,
    dropped: &mut Vec<String>,
    cx: &mut AsyncApp,
) -> Vec<String> {
    let opening = std::time::Instant::now();
    let window = TestWindow::open_in_front(options, cx).await;
    window.place_at((100, 60), (800, 560));
    let opened = std::time::Instant::now();
    let mut dismissed: Option<std::time::Instant> = None;
    let mut placements = vec![window.placement()];
    println!("  opened in {:?}", opening.elapsed());
    if calm {
        watch_the_shell(&window, "after opening", cx).await;
    }
    for arrow in arrows {
        let started = std::time::Instant::now();
        let mut last = (window.placement(), window_in_front(&window));
        let context = format!(
            "{arrow:?} calm {calm}, {:?} after opening, {:?} after Esc, from {last:?}",
            opened.elapsed(),
            dismissed.map(|dismissed| dismissed.elapsed())
        );
        println!("  {context}");
        press_with_the_windows_key(*arrow);
        while started.elapsed() < LONG_ENOUGH_TO_SNAP {
            cx.background_executor()
                .timer(Duration::from_millis(5))
                .await;
            let now = (window.placement(), window_in_front(&window));
            if now != last {
                println!("    +{:?}: {now:?}", started.elapsed());
                last = now;
            }
        }
        if window.placement() == placements[placements.len() - 1] {
            println!("  DROPPED {context}");
            dropped.push(context);
        }
        placements.push(window.placement());
        if !window.is_in_front() && !is_minimized(&window) {
            println!("  not in front: Esc");
            press(VK_ESCAPE);
            window.bring_to_front(cx).await;
            dismissed = Some(std::time::Instant::now());
            if calm {
                watch_the_shell(&window, "after Esc", cx).await;
            }
        }
    }
    window.close(cx);
    placements
}

pub async fn diagnose_the_windows_key_and_arrows(cx: &mut AsyncApp) {
    let mut dropped = Vec::new();
    for round in 0..28 {
        let calm = round % 2 == 1;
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
            println!("round {round} {arrows:?} own");
            let with_own_title_bar =
                traced_placements_after(arrows, own, calm, &mut dropped, cx).await;
            println!("round {round} {arrows:?} system");
            let with_system_title_bar =
                traced_placements_after(arrows, system, calm, &mut dropped, cx).await;
            println!(
                "round {round} {arrows:?}: {} {with_own_title_bar:?} {with_system_title_bar:?}",
                if with_own_title_bar == with_system_title_bar {
                    "SAME"
                } else {
                    "DIFFERENT"
                }
            );
        }
    }
    println!("dropped {}: {dropped:#?}", dropped.len());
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
    assert!(moved > 0, "Win+arrow moves no window on this machine");
}
