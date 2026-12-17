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
        placement.cell_bounds(position),
        bounds(54.4, 43.2, 11.2, 28.8)
    );
}

#[test]
fn a_grid_larger_than_its_space_starts_at_the_top_left() {
    let placement = GridPlacement::within(bounds(10.0, 20.0, 50.0, 50.0), 1.0);
    assert_eq!(placement.grid_bounds(), bounds(10.0, 20.0, 80.0, 72.0));
}

#[test]
fn the_painted_grid_has_the_same_cells_as_the_space_around_it() {
    let position = Position {
        row: 23,
        column: 79,
    };
    for scale_factor in [1.0, 1.25, 1.5, 1.75, 2.0] {
        for width in 80..1500 {
            let available = bounds(0.0, 0.0, width as f32, 700.0);
            let placement = GridPlacement::within(available, scale_factor);
            let painted = GridPlacement::within(placement.grid_bounds(), scale_factor);
            assert_eq!(
                painted.cell_bounds(position),
                placement.cell_bounds(position),
                "{width} wide at {scale_factor}"
            );
        }
    }
}

#[test]
fn every_point_belongs_to_the_nearest_cell() {
    let placement = GridPlacement::within(bounds(10.0, 20.0, 960.0, 720.0), 1.25);
    for position in (0..24).flat_map(|row| (0..80).map(move |column| Position { row, column })) {
        let cell = placement.cell_bounds(position);
        let inside = point(px(0.1), px(0.1));
        assert_eq!(placement.cell_at(cell.center()), position);
        assert_eq!(placement.cell_at(cell.origin + inside), position);
        assert_eq!(placement.cell_at(cell.bottom_right() - inside), position);
    }
    let outside = |x, y| placement.cell_at(point(px(x), px(y)));
    assert_eq!(outside(-500.0, -500.0), Position { row: 0, column: 0 });
    let last = Position {
        row: 23,
        column: 79,
    };
    assert_eq!(outside(5000.0, 5000.0), last);
}

#[test]
fn a_chosen_font_size_grows_with_the_display_scale_and_stays_centered() {
    let available = bounds(0.0, 0.0, 1200.0, 900.0);
    for (scale_factor, expected) in [
        (1.0, bounds(280.0, 198.0, 640.0, 504.0)),
        (2.0, bounds(280.0, 204.0, 640.0, 492.0)),
    ] {
        let placement = GridPlacement::with_font_up_to(Some(16), available, scale_factor);
        assert_eq!(placement.grid_bounds(), expected, "at {scale_factor}");
        let painted = GridPlacement::within(placement.grid_bounds(), scale_factor);
        assert_eq!(painted.metrics, placement.metrics);
    }
}
