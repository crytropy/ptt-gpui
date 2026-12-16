use bbs_app::paint_plan::CellMetrics;

const WIDEST_BORDER_LINES: i32 = 3;
const CELLS_PER_WIDE_CHARACTER: i32 = 2;

#[test]
fn the_cell_is_the_largest_whole_number_of_pixels_that_fits_80_by_24() {
    let cases = [
        ((800, 600), (9, 24, 18, 1)),
        ((960, 720), (11, 29, 22, 1)),
        ((1200, 900), (14, 36, 28, 1)),
        ((1440, 1080), (17, 43, 33, 1)),
        ((1920, 1440), (23, 59, 45, 2)),
        ((3840, 2160), (35, 88, 68, 3)),
        ((160, 144), (2, 6, 4, 1)),
        ((80, 72), (1, 3, 2, 1)),
    ];
    for ((width, height), expected) in cases {
        let metrics = CellMetrics::fitting(width, height);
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
            let metrics = CellMetrics::fitting(width, height);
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
        let metrics = CellMetrics::fitting(width, height);
        assert_eq!((metrics.cell_width, metrics.line_height), (1, 3));
    }
}
