use std::cell::RefCell;
use std::rc::Rc;

use bbs_app::live_window::LiveWindow;
use bbs_net::recording::Recording;
use bbs_net::test_support::FakeServer;
use gpui::{AppContext, AsyncApp, InputPreference};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::core::w;

use crate::test_window::{TestWindow, connected_session, wait_until};

type Seen = (Option<String>, InputPreference);

pub async fn interceptors_tell_keys_still_becoming_characters(cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let session = connected_session(&site, cx).await;
    let window = TestWindow::open_hidden(cx, |window, cx| {
        cx.new(|cx| LiveWindow::new(session, window, cx))
    })
    .await;
    let seen: Rc<RefCell<Vec<Seen>>> = Rc::default();
    let _sees = cx.update(|cx| {
        let seen = seen.clone();
        cx.intercept_keystrokes(move |event, _, _| {
            seen.borrow_mut()
                .push((event.keystroke.key_char.clone(), event.input_preference));
        })
    });
    let altgr = [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU];
    let pressed: [(VIRTUAL_KEY, &[VIRTUAL_KEY]); 7] = [
        (VK_A, &[]),
        (VK_OEM_5, &[]),
        (VK_SPACE, &[]),
        (VK_OEM_5, &[]),
        (VK_B, &[]),
        (VK_Q, &altgr),
        (VK_7, &altgr),
    ];
    unsafe {
        let usual = GetKeyboardLayout(0);
        let german = LoadKeyboardLayoutW(w!("00000407"), KLF_NOTELLSHELL).unwrap();
        ActivateKeyboardLayout(german, KLF_SETFORPROCESS).unwrap();
        for (index, (key, held)) in pressed.iter().enumerate() {
            window.post(*key, held);
            wait_until(&format!("{key:?} at the interceptor"), cx, |_| {
                seen.borrow().len() > index
            })
            .await;
        }
        ActivateKeyboardLayout(usual, KLF_SETFORPROCESS).unwrap();
        UnloadKeyboardLayout(german).unwrap();
    }

    let seen = seen.borrow().clone();
    println!("the interceptor saw {seen:?}");
    use InputPreference::{CharacterInput, KeyBindings};
    let typed = |text: &str| Some(text.to_owned());
    assert_eq!(
        seen,
        [
            (typed("a"), KeyBindings),
            (typed("^"), CharacterInput),
            (typed("^"), KeyBindings),
            (typed("^"), CharacterInput),
            (typed("^b"), KeyBindings),
            (typed("@"), CharacterInput),
            (typed("{"), CharacterInput),
        ]
    );
    println!("the interceptor tells dead keys and AltGr from plain characters");
}
