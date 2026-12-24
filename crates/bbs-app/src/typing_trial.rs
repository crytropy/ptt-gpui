use bbs_codec::Decoder;
use bbs_screen::{Position, ScreenModel};
use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, Styled, Window,
    div, prelude::FluentBuilder,
};
use gpui_kit::component::input::{Input, InputState};

use crate::{
    fake_page::fake_page, grid_view::GridView, lost_keyboard, passwords::Passwords,
    settings_page::SettingsAccess, settings_store::SettingsStore, status_bar::status_bar,
};

const EMPTY_ROW_OF_THE_FAKE_PAGE: usize = 22;
const BYTES_SHOWN: usize = 24;

pub struct TypingTrial {
    page: Entity<ScreenModel>,
    grid: Entity<GridView>,
    field: Entity<InputState>,
    echo: Decoder,
    sent: Vec<u8>,
    settings: Option<SettingsAccess>,
}

impl TypingTrial {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page = cx.new(|_| {
            let mut page = fake_page();
            page.set_cursor(Position {
                row: EMPTY_ROW_OF_THE_FAKE_PAGE,
                column: 0,
            });
            page
        });
        let this = cx.weak_entity();
        let grid = cx.new(|cx| {
            GridView::new(page.clone(), cx).on_typed(move |bytes, cx| {
                let _ = this.update(cx, |this, cx| this.send(&bytes, cx));
            })
        });
        cx.observe(&grid, |_, _, cx| cx.notify()).detach();
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("gpui-kit 的輸入框"));
        window.focus(&grid.focus_handle(cx), cx);
        lost_keyboard::goes_to_the_grid(&grid, window, cx);
        Self {
            page,
            grid,
            field,
            echo: Decoder::new(),
            sent: Vec::new(),
            settings: None,
        }
    }

    pub fn with_settings(
        mut self,
        store: Entity<SettingsStore>,
        passwords: Entity<Passwords>,
    ) -> Self {
        self.settings = Some(SettingsAccess {
            store,
            passwords,
            connect_to: None,
        });
        self
    }

    pub fn grid(&self) -> &Entity<GridView> {
        &self.grid
    }

    pub fn field(&self) -> &Entity<InputState> {
        &self.field
    }

    pub fn sent_in_hex(&self) -> String {
        let latest = &self.sent[self.sent.len().saturating_sub(BYTES_SHOWN)..];
        let left_out = (latest.len() < self.sent.len()).then(|| "…".to_owned());
        left_out
            .into_iter()
            .chain(latest.iter().map(|byte| format!("{byte:02x}")))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn send(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        self.sent.extend(bytes);
        self.page.update(cx, |page, cx| {
            for event in self.echo.decode(bytes) {
                page.apply(event);
            }
            cx.notify();
        });
        cx.notify();
    }
}

impl Render for TypingTrial {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let notice = self.grid.read(cx).not_sent_notice();
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.grid.clone()),
            )
            .child(div().p_2().child(Input::new(&self.field)))
            .child(
                status_bar(format!("會送給站台：{}", self.sent_in_hex()))
                    .when_some(notice, |bar, notice| bar.right(notice))
                    .when_some(self.settings.as_ref(), |bar, settings| {
                        settings.add_buttons_to(bar)
                    }),
            )
    }
}
