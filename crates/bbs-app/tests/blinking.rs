use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use bbs_app::blinking::BLINK_INTERVAL;
use bbs_app::grid_view::GridView;
use bbs_app::paint_plan::Visible;
use bbs_screen::{Position, ScreenModel, Style};
use gpui::{
    AppContext, Context, Entity, EntityInputHandler, Focusable, IntoElement, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div,
};

const EVERYTHING: Visible = Visible::EVERYTHING;
const NOTHING_THAT_BLINKS: Visible = Visible {
    cursor: false,
    blinking_text: false,
};
const CURSOR_ONLY: Visible = Visible {
    cursor: true,
    blinking_text: false,
};

struct CountsRenders {
    grid: Entity<GridView>,
    renders: Rc<Cell<usize>>,
}

impl Render for CountsRenders {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div().size_full().child(self.grid.clone())
    }
}

struct Grid<'a> {
    model: Entity<ScreenModel>,
    view: Entity<GridView>,
    renders: Rc<Cell<usize>>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Grid<'a> {
    fn open(page: ScreenModel, cx: &'a mut TestAppContext) -> Self {
        let model = cx.new(|_| page);
        let view = cx.new(|cx| GridView::new(model.clone(), cx));
        let renders = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let (grid, renders) = (view.clone(), renders.clone());
            move |_, _| CountsRenders { grid, renders }
        });
        cx.run_until_parked();
        Self {
            model,
            view,
            renders,
            cx,
        }
    }

    fn visible(&self) -> Visible {
        self.view.read_with(self.cx, |view, _| view.visible())
    }

    fn pass(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.cx.run_until_parked();
    }

    fn change_page(&mut self, change: impl FnOnce(&mut ScreenModel)) {
        self.model.update(self.cx, |model, cx| {
            change(model);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn let_the_cursor_blink(&mut self, blinks: bool) {
        self.view
            .update(self.cx, |view, cx| view.set_cursor_blinks(blinks, cx));
        self.cx.run_until_parked();
    }

    fn renders_during(&mut self, time: Duration) -> usize {
        let before = self.renders.get();
        self.pass(time);
        self.renders.get() - before
    }
}

fn put_blinking_text(page: &mut ScreenModel) {
    let blinking = Style {
        blink: true,
        ..Style::default()
    };
    page.put_narrow(Position { row: 3, column: 3 }, 'a', blinking);
}

fn page_with_blinking_text() -> ScreenModel {
    let mut page = ScreenModel::new();
    put_blinking_text(&mut page);
    page
}

#[gpui::test]
fn the_cursor_and_blinking_text_go_away_and_come_back(cx: &mut TestAppContext) {
    let mut grid = Grid::open(page_with_blinking_text(), cx);
    for expected in [NOTHING_THAT_BLINKS, EVERYTHING, NOTHING_THAT_BLINKS] {
        let renders = grid.renders_during(BLINK_INTERVAL);
        assert_eq!(grid.visible(), expected);
        assert_eq!(renders, 1);
    }
}

#[gpui::test]
fn a_steady_cursor_stays_while_text_blinks(cx: &mut TestAppContext) {
    let mut grid = Grid::open(page_with_blinking_text(), cx);
    grid.let_the_cursor_blink(false);
    for expected in [CURSOR_ONLY, EVERYTHING, CURSOR_ONLY] {
        grid.pass(BLINK_INTERVAL);
        assert_eq!(grid.visible(), expected);
    }
}

#[gpui::test]
fn turning_cursor_blinking_off_shows_a_hidden_cursor_and_stops_redrawing(cx: &mut TestAppContext) {
    let mut grid = Grid::open(ScreenModel::new(), cx);
    grid.pass(BLINK_INTERVAL);
    assert!(!grid.visible().cursor);

    let before = grid.renders.get();
    grid.let_the_cursor_blink(false);
    assert!(grid.visible().cursor);
    assert!(grid.renders.get() > before);
    assert_eq!(grid.renders_during(BLINK_INTERVAL * 20), 0);

    grid.let_the_cursor_blink(true);
    grid.pass(BLINK_INTERVAL);
    assert!(!grid.visible().cursor);
}

#[gpui::test]
fn blinking_starts_and_stops_with_the_text_that_blinks(cx: &mut TestAppContext) {
    let mut grid = Grid::open(ScreenModel::new(), cx);
    grid.let_the_cursor_blink(false);
    assert_eq!(grid.renders_during(BLINK_INTERVAL * 20), 0);

    grid.change_page(put_blinking_text);
    grid.pass(BLINK_INTERVAL);
    assert_eq!(grid.visible(), CURSOR_ONLY);

    grid.change_page(|page| *page = ScreenModel::new());
    assert_eq!(grid.visible(), EVERYTHING);
    assert_eq!(grid.renders_during(BLINK_INTERVAL * 20), 0);
}

#[gpui::test]
fn a_cursor_that_moves_is_shown_for_a_whole_interval(cx: &mut TestAppContext) {
    let mut grid = Grid::open(ScreenModel::new(), cx);
    grid.pass(BLINK_INTERVAL * 3 / 2);
    assert!(!grid.visible().cursor);

    grid.change_page(|page| page.set_cursor(Position { row: 1, column: 1 }));
    assert!(grid.visible().cursor);
    grid.pass(BLINK_INTERVAL * 3 / 4);
    assert!(grid.visible().cursor);
    grid.pass(BLINK_INTERVAL / 2);
    assert!(!grid.visible().cursor);
}

#[gpui::test]
fn a_page_that_keeps_changing_does_not_hold_up_the_blinking(cx: &mut TestAppContext) {
    let mut grid = Grid::open(page_with_blinking_text(), cx);
    let mut seen_hidden = false;
    for _ in 0..8 {
        grid.change_page(put_blinking_text);
        grid.pass(BLINK_INTERVAL / 4);
        seen_hidden |= grid.visible() == NOTHING_THAT_BLINKS;
    }
    assert!(seen_hidden);
}

#[gpui::test]
fn a_steady_cursor_that_keeps_moving_does_not_hold_up_blinking_text(cx: &mut TestAppContext) {
    let mut grid = Grid::open(page_with_blinking_text(), cx);
    grid.let_the_cursor_blink(false);
    let mut seen_without_text = false;
    for column in 0..8 {
        grid.change_page(|page| page.set_cursor(Position { row: 1, column }));
        grid.pass(BLINK_INTERVAL / 4);
        seen_without_text |= grid.visible() == CURSOR_ONLY;
    }
    assert!(seen_without_text);
}

#[gpui::test]
fn a_still_grid_never_changes(cx: &mut TestAppContext) {
    for shown in [EVERYTHING, NOTHING_THAT_BLINKS] {
        let model = cx.new(|_| page_with_blinking_text());
        let view = cx.new(|cx| GridView::new(model.clone(), cx).still(shown));
        cx.run_until_parked();
        model.update(cx, |model, cx| {
            model.set_cursor(Position { row: 2, column: 2 });
            cx.notify();
        });
        cx.executor().advance_clock(BLINK_INTERVAL * 3);
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |view, _| view.visible()), shown);
    }
}

#[gpui::test]
fn composing_text_shows_the_cursor_at_its_caret(cx: &mut TestAppContext) {
    let grid = Grid::open(ScreenModel::new(), cx);
    let view = grid.view.clone();
    grid.cx.update(|window, cx| {
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
    });
    for (text, column) in [("你", 2), ("你好", 4)] {
        grid.cx.executor().advance_clock(BLINK_INTERVAL * 5 / 4);
        grid.cx.run_until_parked();
        assert!(!grid.visible().cursor);
        grid.cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.replace_and_mark_text_in_range(None, text, None, window, cx);
            });
        });
        grid.cx.run_until_parked();
        assert!(grid.visible().cursor);
        let cursor = view.read_with(grid.cx, |view, cx| view.shown_page(cx).cursor());
        assert_eq!(cursor, Position { row: 0, column });
    }
}

#[gpui::test]
fn a_composition_that_ends_with_the_focus_shows_the_cursor_back_at_its_place(
    cx: &mut TestAppContext,
) {
    let grid = Grid::open(ScreenModel::new(), cx);
    let view = grid.view.clone();
    grid.cx.update(|window, cx| {
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view.update(cx, |view, cx| {
            view.replace_and_mark_text_in_range(None, "你", None, window, cx);
        });
    });
    grid.cx.run_until_parked();
    grid.cx.executor().advance_clock(BLINK_INTERVAL * 5 / 4);
    grid.cx.run_until_parked();
    assert!(!grid.visible().cursor);

    grid.cx.update(|window, cx| window.blur(cx));
    grid.cx.run_until_parked();
    assert!(grid.visible().cursor);
    let cursor = view.read_with(grid.cx, |view, cx| view.shown_page(cx).cursor());
    assert_eq!(cursor, Position { row: 0, column: 0 });
}
