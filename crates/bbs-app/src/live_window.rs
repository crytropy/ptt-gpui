use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Window, div, prelude::FluentBuilder,
};
use gpui_kit::component::{
    Sizable,
    button::{Button, ButtonVariants},
};

use crate::{
    grid_view::GridView,
    session::{ConnectionStatus, Session},
    settings_page::settings_button,
    settings_store::SettingsStore,
    status_bar::status_bar,
};

pub const RECONNECT_BUTTON: &str = "reconnect";
pub const NOT_SENT_NOTICE: &str = "not-sent";

pub struct LiveWindow {
    session: Entity<Session>,
    grid: Entity<GridView>,
    settings: Option<Entity<SettingsStore>>,
}

impl LiveWindow {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let model = session.read(cx).model().clone();
        let grid = cx.new(|cx| {
            let session = session.clone();
            GridView::new(model, cx)
                .on_typed(move |bytes, cx| session.update(cx, |session, _| session.send(bytes)))
        });
        cx.observe(&grid, |_, _, cx| cx.notify()).detach();
        window.focus(&grid.focus_handle(cx), cx);
        Self {
            session,
            grid,
            settings: None,
        }
    }

    pub fn with_settings(mut self, store: Entity<SettingsStore>) -> Self {
        self.settings = Some(store);
        self
    }

    pub fn grid(&self) -> &Entity<GridView> {
        &self.grid
    }

    pub fn reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.grid.update(cx, |grid, cx| grid.start_over(window, cx));
        self.session.update(cx, |session, cx| session.reconnect(cx));
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let status = self.session.read(cx).status();
        let notice = self.grid.read(cx).not_sent_notice();
        status_bar(status_text(status))
            .when_some(notice, |bar, notice| {
                bar.left(
                    div()
                        .debug_selector(|| NOT_SENT_NOTICE.to_owned())
                        .child(notice),
                )
            })
            .when(status.can_reconnect(), |bar| {
                bar.right(
                    Button::new(RECONNECT_BUTTON)
                        .when(status.is_over(), |button| button.primary())
                        .small()
                        .label("重新連線")
                        .debug_selector(|| RECONNECT_BUTTON.to_owned())
                        .on_click(cx.listener(|this, _, window, cx| this.reconnect(window, cx))),
                )
            })
            .when_some(self.settings.as_ref(), |bar, store| {
                bar.right(settings_button(store))
            })
    }
}

impl Render for LiveWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(self.status_bar(cx))
    }
}

fn status_text(status: ConnectionStatus) -> &'static str {
    match status {
        ConnectionStatus::Connecting => "連線中…",
        ConnectionStatus::Connected => "已連線",
        ConnectionStatus::Unreachable => "連不上站台",
        ConnectionStatus::Disconnected => "已斷線",
    }
}
