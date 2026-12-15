use bbs_app::{bundled_font, fake_page::fake_page, main_window::MainWindow};
use gpui::{
    App, AppContext, Bounds, KeyBinding, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};

gpui_kit::actions!(bbs_app, [Quit]);

const APP_TITLE: &str = "ptt-gpui";
const INITIAL_WINDOW_WIDTH: f32 = 960.0;
const INITIAL_WINDOW_HEIGHT: f32 = 640.0;

fn main_window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(APP_TITLE.into()),
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(INITIAL_WINDOW_WIDTH), px(INITIAL_WINDOW_HEIGHT)),
            cx,
        ))),
        ..Default::default()
    }
}

fn quit_when_last_window_closes(cx: &mut App) {
    cx.on_window_closed(|cx, _window_id| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            bundled_font::install(cx).expect("the bundled font loads");
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
            quit_when_last_window_closes(cx);
            let options = main_window_options(cx);
            gpui_kit::open_window(options, cx, |_, cx| {
                let page = cx.new(|_| fake_page());
                cx.new(|_| MainWindow::new(page))
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod action_macros_resolve_with_both_gpui_and_gpui_kit {
    use gpui::Action;

    #[derive(Clone, Default, PartialEq, gpui::Action)]
    #[action(namespace = bbs_app)]
    struct DerivedThroughGpui;

    #[derive(Clone, Default, PartialEq, gpui_kit::Action)]
    #[action(namespace = bbs_app)]
    struct DerivedThroughGpuiKit;

    #[test]
    fn gpui_derive_uses_the_given_namespace() {
        assert_eq!(
            DerivedThroughGpui::name_for_type(),
            "bbs_app::DerivedThroughGpui"
        );
    }

    #[test]
    fn gpui_kit_derive_uses_the_given_namespace() {
        assert_eq!(
            DerivedThroughGpuiKit::name_for_type(),
            "bbs_app::DerivedThroughGpuiKit"
        );
    }

    #[test]
    fn gpui_kit_actions_macro_uses_the_given_namespace() {
        assert_eq!(super::Quit::name_for_type(), "bbs_app::Quit");
    }

    #[test]
    fn actions_from_both_macros_are_the_same_gpui_action_trait() {
        let actions: [Box<dyn Action>; 3] = [
            Box::new(DerivedThroughGpui),
            Box::new(DerivedThroughGpuiKit),
            Box::new(super::Quit),
        ];
        let names: Vec<_> = actions.iter().map(|action| action.name()).collect();
        assert_eq!(
            names,
            [
                DerivedThroughGpui::name_for_type(),
                DerivedThroughGpuiKit::name_for_type(),
                super::Quit::name_for_type(),
            ]
        );
    }
}
