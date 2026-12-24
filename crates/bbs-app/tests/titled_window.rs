use bbs_app::{
    fake_page::fake_page,
    grid_view::{GRID, GridView, INITIAL_HEIGHT, INITIAL_WIDTH},
    titled_window,
};
use gpui::{AppContext, TestAppContext, VisualTestContext, px, size};

#[gpui::test]
async fn the_window_opens_with_room_for_a_full_size_grid_below_the_title_bar(
    cx: &mut TestAppContext,
) {
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            titled_window::open(titled_window::options(cx), cx, |_, cx| {
                let model = cx.new(|_| fake_page());
                cx.new(|cx| GridView::new(model, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.run_until_parked();

    let grid = cx.debug_bounds(GRID).expect("the window shows the grid");

    assert_eq!(grid.size, size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)));
}
