use gpui::{Context, Entity, Focusable, Window};
use gpui_kit::component::WindowExt;

use crate::grid_view::GridView;

pub(crate) fn goes_to_the_grid<V: 'static>(
    grid: &Entity<GridView>,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let grid = grid.focus_handle(cx);
    cx.on_focus_lost(window, move |_, window, cx| {
        if !window.has_active_dialog(cx) {
            window.focus(&grid, cx);
            window.defer(cx, |window, _| window.refresh());
        }
    })
    .detach();
}
