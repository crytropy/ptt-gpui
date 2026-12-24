use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

use bbs_app::live_window::{LiveWindow, Paste};
use bbs_app::mouse_selection::CopySelection;
use bbs_net::recording::Recording;
use bbs_net::test_support::FakeServer;
use gpui::{
    Action, AppContext, AsyncApp, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, Window, div,
};
use gpui_kit::component::WindowExt;
use windows::Win32::UI::Input::Ime::ImmGetContext;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_PAINT};

use crate::test_window::{
    ALTGR, GermanLayout, TestWindow, connected_session, wait_until, window_typing_into,
};

const LONG_ENOUGH_TO_HANDLE_A_KEY: Duration = Duration::from_millis(50);

type Press = (VIRTUAL_KEY, Vec<VIRTUAL_KEY>);

async fn assert_sent(
    window: &TestWindow,
    site: &FakeServer,
    keys: &[(Press, &[u8])],
    cx: &mut AsyncApp,
) {
    let mut expected = site.upstream();
    for ((key, held), bytes) in keys {
        window.post(*key, held);
        expected.extend(*bytes);
        wait_until(&format!("{}", bytes.escape_ascii()), cx, |_| {
            site.upstream().len() >= expected.len()
        })
        .await;
        assert_eq!(site.upstream(), expected, "after {key:?} with {held:?}");
    }
}

pub async fn keys_reach_the_site(cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let window = window_typing_into(&site, cx).await;

    let letters = b"abcdefghijklmnopqrstuvwxyz";
    let capitals = letters.to_ascii_uppercase();
    let controls: Vec<u8> = (0x01..=0x1a).collect();
    let digits = b"0123456789";
    let mut keys: Vec<(Press, &[u8])> = vec![
        ((VK_UP, vec![]), b"\x1b[A"),
        ((VK_DOWN, vec![]), b"\x1b[B"),
        ((VK_RIGHT, vec![]), b"\x1b[C"),
        ((VK_LEFT, vec![]), b"\x1b[D"),
        ((VK_HOME, vec![]), b"\x1b[1~"),
        ((VK_END, vec![]), b"\x1b[4~"),
        ((VK_PRIOR, vec![]), b"\x1b[5~"),
        ((VK_NEXT, vec![]), b"\x1b[6~"),
        ((VK_RETURN, vec![]), b"\r"),
        ((VK_RETURN, vec![VK_SHIFT]), b"\r"),
        ((VK_ESCAPE, vec![]), b"\x1b"),
        ((VK_BACK, vec![]), b"\x08"),
        ((VK_TAB, vec![]), b"\t"),
        ((VK_TAB, vec![VK_SHIFT]), b"\x1b[Z"),
        ((VK_SPACE, vec![]), b" "),
        ((VK_SPACE, vec![VK_SHIFT]), b" "),
        ((VK_1, vec![VK_SHIFT]), b"!"),
        ((VK_1, vec![VK_CAPITAL]), b"1"),
        ((VK_DECIMAL, vec![]), b"."),
        ((VK_ADD, vec![]), b"+"),
        ((VK_SUBTRACT, vec![]), b"-"),
        ((VK_MULTIPLY, vec![]), b"*"),
        ((VK_DIVIDE, vec![]), b"/"),
    ];
    for (index, key) in (VK_A.0..=VK_Z.0).map(VIRTUAL_KEY).enumerate() {
        let (letter, capital) = (&letters[index..=index], &capitals[index..=index]);
        keys.extend([
            ((key, vec![]), letter),
            ((key, vec![VK_SHIFT]), capital),
            ((key, vec![VK_CAPITAL]), capital),
            ((key, vec![VK_CAPITAL, VK_SHIFT]), letter),
            ((key, vec![VK_CONTROL]), &controls[index..=index]),
        ]);
    }
    for (index, digit) in digits.chunks(1).enumerate() {
        let offset = index as u16;
        keys.push(((VIRTUAL_KEY(VK_0.0 + offset), vec![]), digit));
        keys.push(((VIRTUAL_KEY(VK_NUMPAD0.0 + offset), vec![]), digit));
    }
    assert_sent(&window, &site, &keys, cx).await;

    unsafe { SendMessageW(window.win32, WM_PAINT, None, None) };
    let input_method = unsafe { ImmGetContext(window.win32) };
    assert!(!input_method.is_invalid(), "the input method is off");

    println!("{} keys sent the right bytes", keys.len());
}

fn reserved_keys() -> Vec<Press> {
    let letters = || (VK_A.0..=VK_Z.0).map(VIRTUAL_KEY);
    let digits = || (VK_0.0..=VK_9.0).map(VIRTUAL_KEY);
    let symbols = [
        VK_OEM_1,
        VK_OEM_2,
        VK_OEM_3,
        VK_OEM_4,
        VK_OEM_5,
        VK_OEM_6,
        VK_OEM_7,
        VK_OEM_PLUS,
        VK_OEM_COMMA,
        VK_OEM_MINUS,
        VK_OEM_PERIOD,
    ];
    let moves = [
        VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_HOME, VK_END, VK_PRIOR, VK_NEXT,
    ];
    let edits = [
        VK_SPACE, VK_RETURN, VK_BACK, VK_TAB, VK_ESCAPE, VK_INSERT, VK_DELETE,
    ];
    let everything = || {
        letters()
            .chain(digits())
            .chain(symbols)
            .chain(moves)
            .chain(edits)
    };
    let mut keys = Vec::new();
    for key in everything() {
        keys.push((key, vec![VK_LWIN]));
        keys.push((key, vec![VK_CONTROL, VK_SHIFT]));
        keys.push((key, vec![VK_CONTROL, VK_MENU]));
        if !letters().any(|letter| letter == key) {
            keys.push((key, vec![VK_CONTROL]));
        }
        if key != VK_SPACE {
            keys.push((key, vec![VK_MENU]));
        }
    }
    for key in moves.into_iter().chain([VK_INSERT, VK_DELETE]) {
        keys.push((key, vec![VK_SHIFT]));
    }
    keys.extend([(VK_INSERT, vec![]), (VK_DELETE, vec![])]);
    for key in (VK_F1.0..=VK_F12.0).map(VIRTUAL_KEY) {
        for held in [vec![], vec![VK_SHIFT], vec![VK_CONTROL], vec![VK_MENU]] {
            if (key, held.as_slice()) != (VK_F4, &[VK_MENU]) {
                keys.push((key, held));
            }
        }
    }
    keys.retain(|key| !paste_shortcuts().contains(key) && !copy_shortcuts().contains(key));
    keys
}

fn paste_shortcuts() -> [Press; 2] {
    [
        (VK_V, vec![VK_CONTROL, VK_SHIFT]),
        (VK_INSERT, vec![VK_SHIFT]),
    ]
}

fn copy_shortcuts() -> [Press; 2] {
    [
        (VK_C, vec![VK_CONTROL, VK_SHIFT]),
        (VK_INSERT, vec![VK_CONTROL]),
    ]
}

struct SeesTheActionInsteadOfTheLiveWindow<A> {
    live: Entity<LiveWindow>,
    seen: Rc<Cell<usize>>,
    action: PhantomData<A>,
}

impl<A: Action> Render for SeesTheActionInsteadOfTheLiveWindow<A> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        div()
            .size_full()
            .capture_action(move |_: &A, _, cx| {
                cx.stop_propagation();
                seen.set(seen.get() + 1);
            })
            .child(self.live.clone())
    }
}

async fn assert_only_dispatch<A: Action>(shortcuts: [Press; 2], cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let session = connected_session(&site, cx).await;
    let seen = Rc::new(Cell::new(0));
    let seeing = seen.clone();
    let window = TestWindow::open_hidden(cx, |window, cx| {
        let live = cx.new(|cx| LiveWindow::new(session, window, cx));
        cx.new(|_| SeesTheActionInsteadOfTheLiveWindow::<A> {
            live,
            seen: seeing,
            action: PhantomData,
        })
    })
    .await;
    for (index, (key, held)) in shortcuts.into_iter().enumerate() {
        window.post(key, &held);
        let what = format!("{} after {key:?} with {held:?}", A::name_for_type());
        wait_until(&what, cx, |_| seen.get() == index + 1).await;
    }
    assert_sent(&window, &site, &[((VK_RETURN, vec![]), b"\r")], cx).await;
}

pub async fn paste_shortcuts_paste_and_send_no_key(cx: &mut AsyncApp) {
    assert_only_dispatch::<Paste>(paste_shortcuts(), cx).await;
    println!("both paste shortcuts paste");
}

pub async fn copy_shortcuts_copy_and_send_no_key(cx: &mut AsyncApp) {
    assert_only_dispatch::<CopySelection>(copy_shortcuts(), cx).await;
    println!("both copy shortcuts copy");
}

pub async fn reserved_keys_send_nothing(cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let window = window_typing_into(&site, cx).await;
    let keys = reserved_keys();
    let mut leaked = Vec::new();
    for (key, held) in &keys {
        let already_sent = site.upstream().len();
        window.post(*key, held);
        cx.background_executor()
            .timer(LONG_ENOUGH_TO_HANDLE_A_KEY)
            .await;
        window.post(VK_RETURN, &[]);
        wait_until("Enter", cx, |_| {
            site.upstream()[already_sent..].ends_with(b"\r")
        })
        .await;
        let sent = &site.upstream()[already_sent..];
        if sent != b"\r" {
            leaked.push(format!("{key:?} with {held:?}: {}", sent.escape_ascii()));
        }
    }
    assert!(
        leaked.is_empty(),
        "reserved keys were sent:\n{}",
        leaked.join("\n")
    );
    println!("{} reserved keys sent nothing", keys.len());
}

pub async fn alt_f4_asks_before_closing_a_connected_window(cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let session = connected_session(&site, cx).await;
    let window = TestWindow::open_in_front(cx, |window, cx| {
        cx.new(|cx| LiveWindow::new(session, window, cx))
    })
    .await;
    let asks = |cx: &mut AsyncApp| {
        cx.update_window(window.gpui, |_, window, cx| window.has_active_dialog(cx))
            .unwrap_or(false)
    };
    window.post(VK_F4, &[VK_MENU]);
    wait_until("question after Alt+F4", cx, asks).await;
    window.post(VK_ESCAPE, &[]);
    wait_until("question closed by Esc", cx, |cx| !asks(cx)).await;
    assert_sent(&window, &site, &[((VK_RETURN, vec![]), b"\r")], cx).await;
    println!("Alt+F4 asked before closing a connected window");
}

pub async fn german_characters_reach_the_site(cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let window = window_typing_into(&site, cx).await;
    let altgr = || ALTGR.to_vec();
    let _german = GermanLayout::switch_to();
    let keys: [(Press, &[u8]); 5] = [
        ((VK_Q, altgr()), b"@"),
        ((VK_7, altgr()), b"{"),
        ((VK_A, vec![]), b"a"),
        ((VK_Q, altgr()), b"@"),
        ((VK_RETURN, vec![]), b"\r"),
    ];
    assert_sent(&window, &site, &keys, cx).await;
    for (after_the_dead_key, bytes) in [(VK_SPACE, b"^" as &[u8]), (VK_B, b"^b")] {
        window.post(VK_OEM_5, &[]);
        assert_sent(&window, &site, &[((after_the_dead_key, vec![]), bytes)], cx).await;
    }
    println!("AltGr and dead keys sent the right bytes");
}
