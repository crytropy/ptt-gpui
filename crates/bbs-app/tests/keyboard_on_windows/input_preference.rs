use std::cell::RefCell;
use std::rc::Rc;

use bbs_net::recording::Recording;
use bbs_net::test_support::FakeServer;
use gpui::AsyncApp;
use gpui::InputPreference::{self, CharacterInput, KeyBindings};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_7, VK_A, VK_B, VK_OEM_5, VK_Q, VK_SPACE,
};

use crate::test_window::{ALTGR, GermanLayout, wait_until, window_typing_into};

#[derive(Debug, PartialEq)]
struct Seen {
    key_char: Option<String>,
    input_preference: InputPreference,
}

pub async fn interceptors_tell_keys_still_becoming_characters(cx: &mut AsyncApp) {
    let site = FakeServer::start(Recording::default());
    let window = window_typing_into(&site, cx).await;
    let seen: Rc<RefCell<Vec<Seen>>> = Rc::default();
    let _records_what_the_interceptor_sees = cx.update(|cx| {
        let seen = seen.clone();
        cx.intercept_keystrokes(move |event, _, _| {
            seen.borrow_mut().push(Seen {
                key_char: event.keystroke.key_char.clone(),
                input_preference: event.input_preference,
            });
        })
    });
    let pressed: [(VIRTUAL_KEY, &[VIRTUAL_KEY]); 7] = [
        (VK_A, &[]),
        (VK_OEM_5, &[]),
        (VK_SPACE, &[]),
        (VK_OEM_5, &[]),
        (VK_B, &[]),
        (VK_Q, &ALTGR),
        (VK_7, &ALTGR),
    ];
    let german = GermanLayout::switch_to();
    for (index, (key, held)) in pressed.iter().enumerate() {
        window.post(*key, held);
        wait_until(&format!("{key:?} at the interceptor"), cx, |_| {
            seen.borrow().len() > index
        })
        .await;
    }
    drop(german);

    let seen = seen.take();
    println!("the interceptor saw {seen:?}");
    let expected = [
        ("a", KeyBindings),
        ("^", CharacterInput),
        ("^", KeyBindings),
        ("^", CharacterInput),
        ("^b", KeyBindings),
        ("@", CharacterInput),
        ("{", CharacterInput),
    ]
    .map(|(text, input_preference)| Seen {
        key_char: Some(text.to_owned()),
        input_preference,
    });
    assert_eq!(seen, expected);
    println!("the interceptor tells dead keys and AltGr from plain characters");
}
