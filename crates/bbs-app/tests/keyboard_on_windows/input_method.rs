use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use bbs_app::grid_view::GridView;
use bbs_app::live_window::LiveWindow;
use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::FakeServer;
use gpui::{AppContext, AsyncApp, Entity};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr,
    TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_FORPROCESS, TF_PROFILETYPE_INPUTPROCESSOR,
};
use windows::core::GUID;

use crate::test_window::{TestWindow, connected_session, wait_until};

const SETTLE: Duration = Duration::from_millis(400);

const TRADITIONAL_CHINESE: u16 = 0x0404;
const MICROSOFT_INPUT_METHODS: GUID = GUID::from_u128(0xb115690a_ea02_48d5_a231_e3578d2fdf80);
const MICROSOFT_BOPOMOFO: GUID = GUID::from_u128(0xb2f9c502_1742_11d4_9790_0080c882687e);

fn use_microsoft_bopomofo() -> windows::core::Result<()> {
    unsafe {
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profiles.ActivateProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            TRADITIONAL_CHINESE,
            &MICROSOFT_INPUT_METHODS,
            &MICROSOFT_BOPOMOFO,
            HKL::default(),
            TF_IPPMF_FORPROCESS | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
        )
    }
}

pub async fn explore(cx: &mut AsyncApp) {
    println!("layout {:?}", unsafe { GetKeyboardLayout(0) });
    let site = FakeServer::start(Recording {
        chunks: vec![Chunk {
            at: Duration::ZERO,
            bytes: b"\x1b[5;11H".to_vec(),
        }],
    });
    let session = connected_session(&site, cx).await;
    let grid: Rc<RefCell<Option<Entity<GridView>>>> = Rc::default();
    let opened = grid.clone();
    let window = TestWindow::open_in_front(cx, move |window, cx| {
        cx.new(|cx| {
            let live = LiveWindow::new(session, window, cx);
            *opened.borrow_mut() = Some(live.grid().clone());
            live
        })
    })
    .await;
    println!("bopomofo {:?}", use_microsoft_bopomofo());
    let grid = grid.borrow().clone().unwrap();
    cx.background_executor().timer(SETTLE * 3).await;
    println!("mode at start {:?}", window.input_method_mode());
    window.write_chinese(true);
    cx.background_executor().timer(SETTLE).await;
    println!("mode after chinese {:?}", window.input_method_mode());

    type Keys = Vec<(VIRTUAL_KEY, Option<VIRTUAL_KEY>)>;
    let nihao = || -> Keys {
        [VK_S, VK_U, VK_3, VK_C, VK_L, VK_3]
            .map(|key| (key, None))
            .to_vec()
    };
    let mut steps: Vec<(&str, Keys)> = vec![("ni hao", nihao())];
    for (name, key, held) in [
        ("up", VK_UP, None),
        ("left", VK_LEFT, None),
        ("home", VK_HOME, None),
        ("pageup", VK_PRIOR, None),
        ("tab", VK_TAB, None),
        ("f1", VK_F1, None),
        ("ctrl-x", VK_X, Some(VK_CONTROL)),
        ("ctrl-c", VK_C, Some(VK_CONTROL)),
        ("end", VK_END, None),
        ("down", VK_DOWN, None),
        ("escape", VK_ESCAPE, None),
        ("enter", VK_RETURN, None),
        ("enter again", VK_RETURN, None),
    ] {
        steps.push((name, vec![(key, held)]));
    }
    steps.push(("ni hao", nihao()));
    steps.push(("ctrl-x while composing", vec![(VK_X, Some(VK_CONTROL))]));
    steps.push(("escape", vec![(VK_ESCAPE, None)]));
    steps.push(("escape", vec![(VK_ESCAPE, None)]));
    steps.push(("shift", vec![(VK_SHIFT, None)]));
    steps.push(("a b", vec![(VK_A, None), (VK_B, None)]));
    for (name, keys) in steps {
        let sent = site.upstream().len();
        window.type_at_once(&keys);
        cx.background_executor().timer(SETTLE).await;
        let shown = grid.read_with(cx, |grid, cx| grid.shown_page(cx).snapshot());
        println!(
            "{name}: sent {:?}, mode {:?}, candidates at {:?}\n   {}",
            site.upstream()[sent..].escape_ascii().to_string(),
            window.input_method_mode(),
            window.candidate_position(),
            shown.lines().take(2).collect::<Vec<_>>().join(" / ")
        );
        if name == "down" {
            cx.background_executor().timer(Duration::from_secs(8)).await;
        }
    }
    window.write_chinese(true);
    cx.background_executor().timer(SETTLE).await;
    let mut burst = nihao();
    burst.extend([(VK_RETURN, None), (VK_RETURN, None), (VK_UP, None)]);
    for number in 0..20 {
        let already_sent = site.upstream().len();
        for _ in 0..20 {
            cx.spawn(async |_| std::thread::sleep(Duration::from_millis(3)))
                .detach();
        }
        window.type_at_once(&burst);
        cx.background_executor().timer(SETTLE).await;
        println!(
            "burst {number}: {}",
            site.upstream()[already_sent..].escape_ascii()
        );
    }
    window.write_chinese(false);
    wait_until("end", cx, |_| true).await;
}
