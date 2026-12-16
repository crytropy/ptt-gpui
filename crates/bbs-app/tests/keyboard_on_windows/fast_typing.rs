use bbs_app::live_window::LiveWindow;
use bbs_net::recording::Recording;
use bbs_net::test_support::{FakeServer, RecordedPage, login_recording};
use gpui::{AppContext, AsyncApp};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_B, VK_C, VK_CONTROL, VK_DOWN, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP, VK_X,
};

use crate::test_window::{
    BURSTS, KeyWithHeld, TestWindow, assert_bursts_keep_their_order, connected_session,
};

const TYPED: &[KeyWithHeld] = &[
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

pub async fn english_typed_fast_keeps_its_order(layout: &str, cx: &mut AsyncApp) {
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
    window.write_english(cx).await;

    assert_bursts_keep_their_order(&window, &site, TYPED, SENT, cx).await;
    println!(
        "{BURSTS} bursts of {} keys kept their order {layout}",
        TYPED.len()
    );
}
