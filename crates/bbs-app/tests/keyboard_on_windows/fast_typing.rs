use std::time::Duration;

use bbs_app::live_window::LiveWindow;
use bbs_net::recording::Recording;
use bbs_net::test_support::{FakeServer, RecordedPage, login_recording};
use gpui::{AppContext, AsyncApp};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_A, VK_B, VK_C, VK_CONTROL, VK_DOWN, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
    VK_UP, VK_X,
};

use crate::test_window::{TestWindow, connected_session, wait_until};

const BURSTS: usize = 40;
const TASKS_QUEUED_PER_BURST: usize = 20;
const ONE_TASK: Duration = Duration::from_millis(3);

const TYPED: &[(VIRTUAL_KEY, Option<VIRTUAL_KEY>)] = &[
    (VK_A, None),
    (VK_RETURN, None),
    (VK_B, Some(VK_SHIFT)),
    (VK_UP, None),
    (VK_C, None),
    (VK_X, Some(VK_CONTROL)),
    (VK_A, None),
    (VK_B, None),
    (VK_DOWN, None),
    (VK_SPACE, None),
    (VK_TAB, None),
    (VK_C, Some(VK_CONTROL)),
    (VK_X, None),
    (VK_RETURN, None),
];
const SENT: &[u8] = b"a\rB\x1b[Ac\x18ab\x1b[B \t\x03x\r";

pub async fn fast_typing_keeps_its_order(cx: &mut AsyncApp) {
    let (site, window) = window_on_a_busy_site(cx).await;
    type_bursts(&site, &window, cx).await;
}

pub async fn english_typing_keeps_its_order_with_bopomofo(cx: &mut AsyncApp) {
    let (site, window) = window_on_a_busy_site(cx).await;
    window.write_chinese(false, cx).await;
    type_bursts(&site, &window, cx).await;
}

async fn window_on_a_busy_site(cx: &mut AsyncApp) -> (FakeServer, TestWindow) {
    let page: Vec<u8> = login_recording()
        .chunks_until(RecordedPage::MAIN_MENU.at)
        .filter(|chunk| chunk.at > RecordedPage::LOGIN.at)
        .flat_map(|chunk| chunk.bytes.clone())
        .collect();
    let site = FakeServer::start_answering(Recording::default(), move |_| page.clone());
    let session = connected_session(&site, cx).await;
    let window = TestWindow::open_in_front(cx, |window, cx| {
        cx.new(|cx| LiveWindow::new(session, window, cx))
    })
    .await;
    (site, window)
}

async fn type_bursts(site: &FakeServer, window: &TestWindow, cx: &mut AsyncApp) {
    let mut out_of_order = Vec::new();
    for burst in 1..=BURSTS {
        let already_sent = site.upstream().len();
        for _ in 0..TASKS_QUEUED_PER_BURST {
            cx.spawn(async |_| std::thread::sleep(ONE_TASK)).detach();
        }
        window.type_at_once(TYPED);
        wait_until("end of a burst", cx, |_| {
            site.upstream().len() >= already_sent + SENT.len()
        })
        .await;
        let sent = site.upstream()[already_sent..].to_vec();
        if sent != SENT {
            out_of_order.push(format!("burst {burst}: {}", sent.escape_ascii()));
        }
    }
    assert!(
        out_of_order.is_empty(),
        "{} of {BURSTS} bursts were not sent as {}:\n{}",
        out_of_order.len(),
        SENT.escape_ascii(),
        out_of_order.join("\n")
    );
    println!("{BURSTS} bursts of {} keys kept their order", TYPED.len());
}
