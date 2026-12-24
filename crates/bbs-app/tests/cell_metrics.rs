use bbs_app::paint_plan::CellMetrics;

const WIDEST_BORDER_LINES: i32 = 3;
const CELLS_PER_WIDE_CHARACTER: i32 = 2;

#[test]
fn the_cell_is_the_largest_whole_number_of_pixels_that_fits_80_by_24() {
    let cases = [
        ((800, 600), (10, 23, 18, 1)),
        ((960, 720), (12, 27, 21, 1)),
        ((1200, 900), (15, 33, 26, 1)),
        ((1440, 1080), (18, 41, 32, 1)),
        ((1920, 1440), (24, 53, 42, 2)),
        ((3840, 2160), (41, 90, 71, 4)),
        ((160, 144), (2, 5, 4, 1)),
        ((80, 72), (1, 3, 2, 1)),
    ];
    for ((width, height), expected) in cases {
        let metrics = CellMetrics::fitting(None, width, height);
        assert_eq!(
            (
                metrics.cell_width,
                metrics.line_height,
                metrics.baseline,
                metrics.stroke
            ),
            expected,
            "in {width}x{height}"
        );
        assert_eq!(metrics.font_size(), metrics.cell_width * 2);
    }
}

#[test]
fn the_grid_stays_inside_every_window_it_can_fit_in() {
    for width in (80..4000).step_by(37) {
        for height in (72..2400).step_by(29) {
            let metrics = CellMetrics::fitting(None, width, height);
            assert!(metrics.cell_width * 80 <= width, "in {width}x{height}");
            assert!(metrics.line_height * 24 <= height, "in {width}x{height}");
            assert!(
                metrics.stroke * WIDEST_BORDER_LINES
                    <= metrics.cell_width * CELLS_PER_WIDE_CHARACTER
                    || metrics.cell_width == 1,
                "in {width}x{height}"
            );
        }
    }
}

#[test]
fn a_window_too_small_for_any_grid_still_has_cells() {
    for (width, height) in [(0, 0), (1, 1000), (1000, 1), (79, 71)] {
        let metrics = CellMetrics::fitting(None, width, height);
        assert_eq!((metrics.cell_width, metrics.line_height), (1, 3));
    }
}

#[test]
fn a_chosen_font_size_is_used_until_the_window_is_too_small_for_it() {
    let cases = [
        ((960, 720), 16.0, 8),
        ((960, 720), 22.0, 11),
        ((960, 720), 48.0, 12),
        ((3840, 2160), 27.5, 13),
        ((3840, 2160), 0.0, 1),
        ((0, 0), 22.0, 1),
    ];
    for ((width, height), font_size, cell_width) in cases {
        let metrics = CellMetrics::fitting(Some(font_size), width, height);
        assert_eq!(
            metrics.cell_width, cell_width,
            "{font_size} in {width}x{height}"
        );
    }
    assert_eq!(
        CellMetrics::fitting(Some(48.0), 960, 720),
        CellMetrics::fitting(None, 960, 720)
    );
}
