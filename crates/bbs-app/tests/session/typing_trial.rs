use bbs_app::typing_trial::TypingTrial;
use gpui::{
    AppContext, Entity, EntityInputHandler, Focusable, TestAppContext, VisualTestContext, Window,
};
use gpui_kit::base::Root;

struct Trial<'a> {
    trial: Entity<TypingTrial>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Trial<'a> {
    fn open(cx: &'a mut TestAppContext) -> Self {
        cx.update(gpui_kit::init);
        let mut trial = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let opened = cx.new(|cx| TypingTrial::new(window, cx));
            trial = Some(opened.clone());
            Root::new(opened, window, cx)
        });
        cx.run_until_parked();
        Self {
            trial: trial.unwrap(),
            cx,
        }
    }

    fn confirm_in<V: EntityInputHandler>(&mut self, typed_into: Entity<V>, text: &str) {
        self.cx.update(|window: &mut Window, cx| {
            typed_into.update(cx, |view, cx| {
                view.replace_and_mark_text_in_range(None, text, None, window, cx);
                view.replace_text_in_range(None, text, window, cx);
            });
        });
        self.cx.run_until_parked();
    }

    fn sent(&self) -> String {
        self.trial
            .read_with(self.cx, |trial, _| trial.sent_in_hex())
    }

    fn page(&self) -> String {
        self.trial.read_with(self.cx, |trial, cx| {
            trial.grid().read(cx).shown_page(cx).snapshot()
        })
    }
}

#[gpui::test]
fn the_bytes_that_would_be_sent_are_shown_and_echoed_on_the_grid(cx: &mut TestAppContext) {
    let mut trial = Trial::open(cx);
    assert!(trial.page().starts_with("cursor 22,0\n"));
    let grid = trial
        .trial
        .read_with(trial.cx, |trial, _| trial.grid().clone());
    trial.confirm_in(grid.clone(), "你好");
    trial.cx.simulate_input("a");
    assert_eq!(trial.sent(), "a7 41 a6 6e 61");
    assert!(
        trial.page().contains("22 text    |你好a|"),
        "{}",
        trial.page()
    );

    trial.cx.simulate_keystrokes("up left");
    assert_eq!(trial.sent(), "a7 41 a6 6e 61 1b 5b 41 1b 5b 44");
    assert!(trial.page().starts_with("cursor 21,4\n"));

    trial.confirm_in(grid, "😀");
    assert_eq!(trial.sent(), "a7 41 a6 6e 61 1b 5b 41 1b 5b 44");
}

#[gpui::test]
fn only_the_latest_bytes_are_shown(cx: &mut TestAppContext) {
    let trial = Trial::open(cx);
    trial.cx.simulate_input(&"x".repeat(50));
    trial.cx.simulate_input("y");
    assert_eq!(trial.sent(), format!("… {}79", "78 ".repeat(23)));
}

#[gpui::test]
fn the_field_of_the_component_library_keeps_its_text_to_itself(cx: &mut TestAppContext) {
    let mut trial = Trial::open(cx);
    let field = trial
        .trial
        .read_with(trial.cx, |trial, _| trial.field().clone());
    trial.cx.update(|window, cx| {
        let focus = field.focus_handle(cx);
        window.focus(&focus, cx);
    });
    trial.confirm_in(field.clone(), "中文");
    trial.cx.simulate_input("a");
    let typed = field.read_with(trial.cx, |field, _| field.value());
    assert_eq!(typed.as_ref(), "中文a");
    assert_eq!(trial.sent(), "");
}
