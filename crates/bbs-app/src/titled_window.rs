use gpui::{
    AnyView, AnyWindowHandle, App, AppContext, Bounds, Context, Entity, InteractiveElement,
    IntoElement, ParentElement, Render, Styled, Task, TitlebarOptions, Window, WindowBounds,
    WindowOptions, deferred, div, prelude::FluentBuilder, px, size,
};
use gpui_kit::component::{Root, TitleBar};

use crate::grid_view::{INITIAL_HEIGHT, INITIAL_WIDTH};

pub const TITLE: &str = "ptt-gpui";
pub const TITLE_BAR_HEIGHT: f32 = 32.0;
const ABOVE_EVERY_DIALOG: usize = usize::MAX;

pub struct TitledWindow {
    content: AnyView,
}

pub fn options(cx: &App) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..TitleBar::title_bar_options()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT + TITLE_BAR_HEIGHT)),
            cx,
        ))),
        ..TitleBar::window_options()
    }
}

pub fn open<V: Render>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<gpui::Result<AnyWindowHandle>> {
    let opening = cx.open_window(options, |window, cx| {
        let content = build(window, cx);
        root(content, window, cx)
    });
    cx.spawn(async move |_| Ok(opening.await?.into()))
}

pub fn root<V: Render>(content: Entity<V>, window: &mut Window, cx: &mut App) -> Entity<Root> {
    let titled = cx.new(|_| TitledWindow {
        content: content.into(),
    });
    cx.new(|cx| Root::new(titled, window, cx))
}

#[cfg(windows)]
fn with_the_system_menu(bar: TitleBar) -> TitleBar {
    bar.child(
        div()
            .absolute()
            .size_full()
            .on_mouse_up(gpui::MouseButton::Right, |_, window, cx| {
                crate::system_menu::show_where_the_mouse_was_released(window, cx)
            }),
    )
}

#[cfg(not(windows))]
fn with_the_system_menu(bar: TitleBar) -> TitleBar {
    bar
}

impl Render for TitledWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                deferred(
                    div().occlude().child(
                        TitleBar::new()
                            .h(px(TITLE_BAR_HEIGHT))
                            .border_b_0()
                            .when(cfg!(windows), |bar| bar.pl_0())
                            .child(div().pl_3().child(TITLE))
                            .map(with_the_system_menu),
                    ),
                )
                .with_priority(ABOVE_EVERY_DIALOG),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.content.clone()),
            )
    }
}
