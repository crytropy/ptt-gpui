use bbs_app::grid_placement::GridPlacement;
use bbs_screen::Position;
use gpui::{Bounds, Pixels, point, px, size};

fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(x), px(y)),
        size: size(px(width), px(height)),
    }
}

#[test]
fn the_grid_is_centered_on_whole_device_pixels() {
    let cases = [
        (
            bounds(0.0, 0.0, 960.0, 688.0),
            1.0,
            bounds(80.0, 32.0, 800.0, 624.0),
        ),
        (
            bounds(0.0, 0.0, 961.0, 721.0),
            1.0,
            bounds(40.0, 12.0, 880.0, 696.0),
        ),
        (
            bounds(0.0, 0.0, 960.0, 720.0),
            1.25,
            bounds(32.0, 14.4, 896.0, 691.2),
        ),
        (
            bounds(8.0, 40.0, 960.0, 720.0),
            2.0,
            bounds(28.0, 46.0, 920.0, 708.0),
        ),
    ];
    for (available, scale_factor, expected) in cases {
        let placement = GridPlacement::within(available, scale_factor);
        assert_eq!(placement.grid_bounds(), expected, "at {scale_factor}");
    }
}

#[test]
fn a_cell_is_found_from_the_space_the_grid_is_given() {
    let placement = GridPlacement::within(bounds(0.0, 0.0, 960.0, 720.0), 1.25);
    let position = Position { row: 1, column: 2 };
    assert_eq!(
        placement.cell_bounds(position, 2),
        bounds(54.4, 43.2, 22.4, 28.8)
    );
}

#[test]
fn a_grid_larger_than_its_space_starts_at_the_top_left() {
    let placement = GridPlacement::within(bounds(10.0, 20.0, 50.0, 50.0), 1.0);
    assert_eq!(placement.grid_bounds(), bounds(10.0, 20.0, 80.0, 72.0));
}
