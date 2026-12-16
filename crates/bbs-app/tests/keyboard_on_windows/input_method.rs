use std::time::Duration;

use bbs_app::grid_view::GridView;
use bbs_app::live_window::LiveWindow;
use bbs_app::paint_plan::CellMetrics;
use bbs_app::typing_trial::TypingTrial;
use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::FakeServer;
use bbs_screen::{COLUMNS, ROWS};
use gpui::{AppContext, AsyncApp, Entity, Focusable};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr,
    TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_FORPROCESS, TF_PROFILETYPE_INPUTPROCESSOR,
};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_IME_STARTCOMPOSITION};
use windows::core::GUID;

use crate::test_window::{TestWindow, connected_session, wait_until};

const TRADITIONAL_CHINESE: u16 = 0x0404;
const MICROSOFT_INPUT_METHODS: GUID = GUID::from_u128(0xb115690a_ea02_48d5_a231_e3578d2fdf80);
const MICROSOFT_BOPOMOFO: GUID = GUID::from_u128(0xb2f9c502_1742_11d4_9790_0080c882687e);
const LONG_ENOUGH_FOR_THE_INPUT_METHOD: Duration = Duration::from_millis(300);
const BURSTS: usize = 40;
const TASKS_QUEUED_PER_BURST: usize = 20;
const ONE_TASK: Duration = Duration::from_millis(3);
const NI_HAO: [VIRTUAL_KEY; 6] = [VK_S, VK_U, VK_3, VK_C, VK_L, VK_3];
const NI_HAO_SENT: &[u8] = b"\xa7\x41\xa6\x6e";

struct TypingInto {
    site: FakeServer,
    window: TestWindow,
    grid: Entity<GridView>,
}

impl TypingInto {
    async fn open(is_in_front: bool, page: &[u8], cx: &mut AsyncApp) -> Self {
        let site = FakeServer::start(Recording {
            chunks: vec![Chunk {
                at: Duration::ZERO,
                bytes: page.to_vec(),
            }],
        });
        let session = connected_session(&site, cx).await;
        let live = cx.new(|_| None);
        let opened = live.clone();
        let build = move |window: &mut gpui::Window, cx: &mut gpui::App| {
            let built = cx.new(|cx| LiveWindow::new(session, window, cx));
            let grid = built.read(cx).grid().clone();
            opened.write(cx, Some(grid));
            built
        };
        let window = if is_in_front {
            TestWindow::open_in_front(cx, build).await
        } else {
            TestWindow::open_hidden(cx, build).await
        };
        let grid = live.read_with(cx, |grid, _| grid.clone()).unwrap();
        Self { site, window, grid }
    }

    fn page(&self, cx: &mut AsyncApp) -> String {
        self.grid
            .read_with(cx, |grid, cx| grid.shown_page(cx).snapshot())
    }

    async fn wait_for_page_with(&self, text: &str, cx: &mut AsyncApp) {
        wait_until(text, cx, |cx| self.page(cx).contains(text)).await;
    }

    async fn press(
        &self,
        key: VIRTUAL_KEY,
        held: Option<VIRTUAL_KEY>,
        cx: &mut AsyncApp,
    ) -> Vec<u8> {
        let already_sent = self.site.upstream().len();
        self.window.type_at_once(&[(key, held)]);
        cx.background_executor()
            .timer(LONG_ENOUGH_FOR_THE_INPUT_METHOD)
            .await;
        self.site.upstream()[already_sent..].to_vec()
    }
}

fn keys(keys: &[VIRTUAL_KEY]) -> Vec<(VIRTUAL_KEY, Option<VIRTUAL_KEY>)> {
    keys.iter().map(|key| (*key, None)).collect()
}

pub async fn candidates_belong_next_to_the_cursor(cx: &mut AsyncApp) {
    let mut positions = Vec::new();
    for page in [&b"\x1b[1;1Hx\x1b[1;1H"[..], b"\x1b[24;80Hx\x1b[24;80H"] {
        let typing = TypingInto::open(false, page, cx).await;
        typing.wait_for_page_with("x|", cx).await;
        unsafe { SendMessageW(typing.window.0, WM_IME_STARTCOMPOSITION, None, None) };
        let scale_factor = unsafe { GetDpiForWindow(typing.window.0) } as f32 / 96.0;
        positions.push((typing.window.candidate_position(), scale_factor));
    }
    let (first, scale_factor) = positions[0];
    let (last, _) = positions[1];
    let metrics = CellMetrics::for_scale_factor(scale_factor);
    assert_eq!(last.x - first.x, (COLUMNS as i32 - 1) * metrics.cell_width);
    assert_eq!(last.y - first.y, (ROWS as i32 - 1) * metrics.line_height);
    println!("candidates belong at {first:?} for the first cell and {last:?} for the last");
}

pub fn use_microsoft_bopomofo() -> bool {
    let activated = unsafe {
        CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).and_then(
            |profiles: ITfInputProcessorProfileMgr| {
                profiles.ActivateProfile(
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    TRADITIONAL_CHINESE,
                    &MICROSOFT_INPUT_METHODS,
                    &MICROSOFT_BOPOMOFO,
                    HKL::default(),
                    TF_IPPMF_FORPROCESS | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
                )
            },
        )
    };
    if let Err(error) = &activated {
        println!("skipped: Microsoft Bopomofo is not installed here ({error})");
    }
    activated.is_ok()
}

pub async fn bopomofo_writes_chinese_on_the_grid(cx: &mut AsyncApp) {
    let typing = TypingInto::open(true, b"\x1b[5;11H", cx).await;
    typing.window.write_chinese(true, cx).await;

    typing.window.type_at_once(&keys(&NI_HAO[..2]));
    typing
        .wait_for_page_with("04 text    |          ㄋㄧ|", cx)
        .await;
    typing.window.type_at_once(&keys(&NI_HAO[2..]));
    typing
        .wait_for_page_with("04 text    |          你好|", cx)
        .await;
    cx.background_executor().timer(Duration::from_secs(5)).await;
    typing.window.type_at_once(&keys(&[VK_DOWN]));
    cx.background_executor().timer(Duration::from_secs(5)).await;
    typing.window.type_at_once(&keys(&[VK_ESCAPE]));
    for key in [
        VK_LEFT, VK_HOME, VK_RIGHT, VK_END, VK_PRIOR, VK_NEXT, VK_DOWN, VK_ESCAPE, VK_TAB,
    ] {
        let sent = typing.press(key, None, cx).await;
        assert_eq!(
            sent.escape_ascii().to_string(),
            "",
            "{key:?} while composing"
        );
        assert!(
            typing.page(cx).contains("你"),
            "{key:?} ended the composition"
        );
    }
    typing.window.type_at_once(&keys(&[VK_RETURN]));
    wait_until("confirmed text", cx, |_| !typing.site.upstream().is_empty()).await;
    cx.background_executor()
        .timer(LONG_ENOUGH_FOR_THE_INPUT_METHOD)
        .await;
    assert_eq!(
        typing.site.upstream().escape_ascii().to_string(),
        NI_HAO_SENT.escape_ascii().to_string()
    );
    assert!(typing.page(cx).starts_with("cursor 4,10\n"));

    for (key, held, bytes) in [
        (VK_RETURN, None, &b"\r"[..]),
        (VK_UP, None, b"\x1b[A"),
        (VK_ESCAPE, None, b"\x1b"),
        (VK_BACK, None, b"\x08"),
        (VK_X, Some(VK_CONTROL), b"\x18"),
    ] {
        assert_eq!(
            typing.press(key, held, cx).await,
            bytes,
            "{key:?} with nothing to confirm"
        );
    }

    typing.window.type_at_once(&keys(&NI_HAO));
    typing.wait_for_page_with("你好", cx).await;
    let sent = typing.press(VK_X, Some(VK_CONTROL), cx).await;
    assert_eq!(
        sent,
        [NI_HAO_SENT, b"\x18"].concat(),
        "Ctrl+X while composing"
    );

    assert_eq!(typing.press(VK_SHIFT, None, cx).await, b"");
    assert_eq!(typing.press(VK_A, None, cx).await, b"a", "after Shift");
    println!("Microsoft Bopomofo wrote Chinese on the grid");
}

pub async fn bopomofo_keeps_the_order_of_fast_typing(cx: &mut AsyncApp) {
    let typing = TypingInto::open(true, b"", cx).await;
    typing.window.write_chinese(true, cx).await;
    let mut typed = keys(&NI_HAO);
    typed.extend([(VK_RETURN, None), (VK_RETURN, None), (VK_UP, None)]);
    typed.extend([(VK_X, Some(VK_CONTROL))]);
    let expected = [NI_HAO_SENT, b"\r\x1b[A\x18"].concat();
    let mut out_of_order = Vec::new();
    for burst in 1..=BURSTS {
        let already_sent = typing.site.upstream().len();
        for _ in 0..TASKS_QUEUED_PER_BURST {
            cx.spawn(async |_| std::thread::sleep(ONE_TASK)).detach();
        }
        typing.window.type_at_once(&typed);
        wait_until("end of a burst", cx, |_| {
            typing.site.upstream().len() >= already_sent + expected.len()
        })
        .await;
        let sent = typing.site.upstream()[already_sent..].to_vec();
        if sent != expected {
            out_of_order.push(format!("burst {burst}: {}", sent.escape_ascii()));
        }
    }
    assert!(out_of_order.is_empty(), "{}", out_of_order.join("\n"));
    println!("{BURSTS} bursts of Chinese and keys kept their order");
}

pub async fn bopomofo_writes_chinese_in_a_component_library_field(cx: &mut AsyncApp) {
    let trial = cx.new(|_| None);
    let opened = trial.clone();
    let window = TestWindow::open_in_front(cx, move |window, cx| {
        let built = cx.new(|cx| TypingTrial::new(window, cx));
        let focus = built.read(cx).field().focus_handle(cx);
        window.focus(&focus, cx);
        opened.write(cx, Some(built.clone()));
        built
    })
    .await;
    let trial = trial.read_with(cx, |trial, _| trial.clone()).unwrap();
    let field = trial.read_with(cx, |trial, _| trial.field().clone());
    window.write_chinese(true, cx).await;
    window.type_at_once(&keys(&NI_HAO));
    wait_until("composition in the field", cx, |cx| {
        field.read_with(cx, |field, _| field.value().as_ref() == "你好")
    })
    .await;
    cx.background_executor().timer(Duration::from_secs(5)).await;
    window.type_at_once(&keys(&[VK_DOWN]));
    cx.background_executor().timer(Duration::from_secs(5)).await;
    window.type_at_once(&keys(&[VK_ESCAPE]));
    window.type_at_once(&keys(&[VK_LEFT, VK_RETURN, VK_LEFT, VK_BACK]));
    wait_until("confirmed text in the field", cx, |cx| {
        field.read_with(cx, |field, _| field.value().as_ref() == "好")
    })
    .await;
    assert_eq!(trial.read_with(cx, |trial, _| trial.sent_in_hex()), "");
    println!("Microsoft Bopomofo wrote Chinese in a gpui-kit field");
}
