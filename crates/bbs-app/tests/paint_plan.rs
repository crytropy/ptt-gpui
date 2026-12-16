use bbs_app::main_window::{INITIAL_HEIGHT, INITIAL_WIDTH};
use bbs_app::paint_plan::{CellMetrics, PaintPlan, PixelRect, RoundedCorner, Shape};
use bbs_screen::{Color, Position, ScreenModel, Style};

const METRICS: CellMetrics = CellMetrics {
    cell_width: 10,
    line_height: 25,
    baseline: 20,
    stroke: 1,
};

const TINY_METRICS: CellMetrics = CellMetrics {
    cell_width: 3,
    line_height: 5,
    baseline: 4,
    stroke: 1,
};

fn at(row: usize, column: usize) -> Position {
    Position { row, column }
}

fn foreground(color: Color) -> Style {
    Style {
        foreground: color,
        ..Style::default()
    }
}

fn background(color: Color) -> Style {
    Style {
        background: color,
        ..Style::default()
    }
}

fn rect(x: i32, y: i32, width: i32, height: i32) -> PixelRect {
    PixelRect {
        x,
        y,
        width,
        height,
    }
}

fn put_wide_text(model: &mut ScreenModel, start: Position, text: &str, style: Style) {
    for (index, character) in text.chars().enumerate() {
        let position = at(start.row, start.column + index * 2);
        model.put_wide(position, character, style, style);
    }
}

type RunSummary = (String, Vec<i32>, i32, Color, Option<PixelRect>);

fn text_runs(plan: &PaintPlan) -> Vec<RunSummary> {
    plan.text_runs
        .iter()
        .map(|run| {
            (
                run.characters
                    .iter()
                    .map(|placed| placed.character)
                    .collect(),
                run.characters.iter().map(|placed| placed.cells.x).collect(),
                run.baseline_y,
                run.color,
                run.clip,
            )
        })
        .collect()
}

fn filled_pixels(plan: &PaintPlan, width: i32, height: i32) -> Vec<String> {
    let fills: Vec<PixelRect> = plan
        .shapes
        .iter()
        .map(|painted| match painted.shape {
            Shape::Rect(rect) => rect,
            ref other => panic!("expected only rectangles, got {other:?}"),
        })
        .collect();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| {
                    let covered = fills.iter().any(|fill| {
                        (fill.x..fill.x + fill.width).contains(&x)
                            && (fill.y..fill.y + fill.height).contains(&y)
                    });
                    if covered { '#' } else { '.' }
                })
                .collect()
        })
        .collect()
}

#[test]
fn a_blank_screen_paints_nothing() {
    let plan = PaintPlan::new(&ScreenModel::new(), METRICS);

    assert_eq!(plan.backgrounds, []);
    assert_eq!(plan.shapes, []);
    assert_eq!(plan.text_runs, []);
}

#[test]
fn neighbours_with_the_same_background_share_one_rectangle() {
    let mut model = ScreenModel::new();
    model.put_narrow(at(1, 2), 'a', background(Color::Blue));
    put_wide_text(&mut model, at(1, 3), "中", background(Color::Blue));
    model.put_narrow(at(1, 5), 'b', background(Color::BrightRed));

    let plan = PaintPlan::new(&model, METRICS);

    assert_eq!(
        plan.backgrounds,
        [
            (rect(20, 25, 30, 25), Color::Blue),
            (rect(50, 25, 10, 25), Color::BrightRed),
        ]
    );
}

#[test]
fn same_colored_text_is_one_run_with_every_character_on_its_own_cell() {
    let mut model = ScreenModel::new();
    model.put_narrow(at(2, 0), 'A', Style::default());
    put_wide_text(&mut model, at(2, 1), "中★", Style::default());
    model.put_narrow(at(2, 7), 'B', Style::default());
    model.put_narrow(at(2, 8), 'C', foreground(Color::Green));

    let plan = PaintPlan::new(&model, METRICS);

    assert_eq!(
        text_runs(&plan),
        [
            ("A中★B".into(), vec![0, 10, 30, 70], 70, Color::White, None),
            ("C".into(), vec![80], 70, Color::Green, None),
        ]
    );
    let widths: Vec<_> = plan.text_runs[0]
        .characters
        .iter()
        .map(|placed| placed.cells.width)
        .collect();
    assert_eq!(widths, [10, 20, 20, 10]);
}

#[test]
fn bold_and_reverse_decide_the_painted_colors() {
    let mut model = ScreenModel::new();
    let bold_reverse = Style {
        foreground: Color::Red,
        background: Color::Cyan,
        bold: true,
        reverse: true,
        ..Style::default()
    };
    model.put_narrow(at(0, 0), 'x', bold_reverse);

    let plan = PaintPlan::new(&model, METRICS);

    assert_eq!(plan.backgrounds, [(rect(0, 0, 10, 25), Color::BrightRed)]);
    assert_eq!(plan.text_runs[0].color, Color::Cyan);
}

#[test]
fn a_two_colored_character_is_painted_once_per_half_and_clipped_to_it() {
    let mut model = ScreenModel::new();
    model.put_wide(
        at(1, 4),
        '雙',
        foreground(Color::Red),
        foreground(Color::Green),
    );

    let plan = PaintPlan::new(&model, METRICS);

    let left_half = Some(rect(40, 25, 10, 25));
    let right_half = Some(rect(50, 25, 10, 25));
    assert_eq!(
        text_runs(&plan),
        [
            ("雙".into(), vec![40], 45, Color::Red, left_half),
            ("雙".into(), vec![40], 45, Color::Green, right_half),
        ]
    );
}

#[test]
fn a_two_colored_line_character_is_painted_once_per_half_and_clipped_to_it() {
    let mut model = ScreenModel::new();
    model.put_wide(
        at(0, 0),
        '█',
        foreground(Color::Red),
        foreground(Color::Green),
    );

    let plan = PaintPlan::new(&model, METRICS);

    let painted: Vec<_> = plan
        .shapes
        .iter()
        .map(|painted| (painted.color, painted.clip))
        .collect();
    assert_eq!(
        painted,
        [
            (Color::Red, Some(rect(0, 0, 10, 25))),
            (Color::Green, Some(rect(10, 0, 10, 25))),
        ]
    );
}

#[test]
fn single_lines_join_without_gaps_across_cells_and_rows() {
    let mut model = ScreenModel::new();
    for (row, text) in ["┌┬┐", "├┼┤", "└┴┘"].into_iter().enumerate() {
        put_wide_text(&mut model, at(row, 0), text, Style::default());
    }

    let plan = PaintPlan::new(&model, TINY_METRICS);

    assert_eq!(
        filled_pixels(&plan, 18, 15),
        [
            "..................",
            "..................",
            "..#############...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#############...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#############...",
            "..................",
            "..................",
        ]
    );
    assert_eq!(plan.text_runs, []);
}

#[test]
fn double_lines_join_without_gaps_and_keep_their_hollow_middle() {
    let mut model = ScreenModel::new();
    for (row, text) in ["╔╦╗", "╠╬╣", "╚╩╝"].into_iter().enumerate() {
        put_wide_text(&mut model, at(row, 0), text, Style::default());
    }

    let plan = PaintPlan::new(&model, TINY_METRICS);

    assert_eq!(
        filled_pixels(&plan, 18, 15),
        [
            "..................",
            ".###############..",
            ".#.............#..",
            ".#.#####.#####.#..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".#.#####.#####.#..",
            ".#.............#..",
            ".#.#####.#####.#..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".#.#####.#####.#..",
            ".#.............#..",
            ".###############..",
            "..................",
        ]
    );
}

#[test]
fn single_and_double_lines_meet() {
    let mut model = ScreenModel::new();
    for (row, text) in ["╒╤╕", "╞╪╡", "╘╧╛"].into_iter().enumerate() {
        put_wide_text(&mut model, at(row, 0), text, Style::default());
    }

    let plan = PaintPlan::new(&model, TINY_METRICS);

    assert_eq!(
        filled_pixels(&plan, 18, 15),
        [
            "..................",
            "..#############...",
            "..#...........#...",
            "..#############...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#############...",
            "..#.....#.....#...",
            "..#############...",
            "..#.....#.....#...",
            "..#.....#.....#...",
            "..#############...",
            "..#...........#...",
            "..#############...",
            "..................",
        ]
    );
}

#[test]
fn double_verticals_meet_single_horizontals() {
    let mut model = ScreenModel::new();
    for (row, text) in ["╓╥╖", "╟╫╢", "╙╨╜"].into_iter().enumerate() {
        put_wide_text(&mut model, at(row, 0), text, Style::default());
    }

    let plan = PaintPlan::new(&model, TINY_METRICS);

    assert_eq!(
        filled_pixels(&plan, 18, 15),
        [
            "..................",
            "..................",
            ".###############..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".#.###########.#..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".#.#...#.#...#.#..",
            ".###############..",
            "..................",
            "..................",
        ]
    );
}

#[test]
fn rounded_corners_end_on_the_same_pixels_as_straight_lines() {
    let cases = [
        ('╭', RoundedCorner::TopLeft, rect(9, 12, 11, 13)),
        ('╮', RoundedCorner::TopRight, rect(0, 12, 10, 13)),
        ('╰', RoundedCorner::BottomLeft, rect(9, 0, 11, 13)),
        ('╯', RoundedCorner::BottomRight, rect(0, 0, 10, 13)),
    ];
    for (character, corner, expected) in cases {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = PaintPlan::new(&model, METRICS);

        assert_eq!(plan.shapes.len(), 1, "{character}");
        assert_eq!(
            plan.shapes[0].shape,
            Shape::RoundedCorner {
                rect: expected,
                corner,
                stroke: 1
            },
            "{character}"
        );
    }
}

#[test]
fn diagonals_run_from_corner_to_corner() {
    let rising = Shape::Polygon(vec![(19, 0), (20, 0), (20, 1), (1, 25), (0, 25), (0, 24)]);
    let falling = Shape::Polygon(vec![(0, 0), (1, 0), (20, 24), (20, 25), (19, 25), (0, 1)]);
    let cases = [
        ('╱', vec![rising.clone()]),
        ('╲', vec![falling.clone()]),
        ('╳', vec![rising, falling]),
    ];
    for (character, expected) in cases {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = PaintPlan::new(&model, METRICS);

        let shapes: Vec<_> = plan
            .shapes
            .into_iter()
            .map(|painted| painted.shape)
            .collect();
        assert_eq!(shapes, expected, "{character}");
    }
}

#[test]
fn block_characters_fill_their_share_of_the_cell() {
    let cases = [
        ('█', rect(0, 0, 20, 25)),
        ('▄', rect(0, 12, 20, 13)),
        ('▔', rect(0, 0, 20, 3)),
        ('▌', rect(0, 0, 10, 25)),
        ('▎', rect(0, 0, 5, 25)),
        ('▕', rect(17, 0, 3, 25)),
    ];
    for (character, expected) in cases {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = PaintPlan::new(&model, METRICS);

        assert_eq!(plan.shapes.len(), 1, "{character}");
        assert_eq!(plan.shapes[0].shape, Shape::Rect(expected), "{character}");
    }
}

#[test]
fn shade_characters_cover_both_cells() {
    for (character, quarters) in [('░', 1), ('▒', 2), ('▓', 3)] {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = PaintPlan::new(&model, METRICS);

        assert_eq!(plan.shapes.len(), 1, "{character}");
        assert_eq!(
            plan.shapes[0].shape,
            Shape::Shade {
                rect: rect(0, 0, 20, 25),
                quarters
            },
            "{character}"
        );
    }
}

#[test]
fn the_grid_fits_the_first_window_with_room_for_a_title_bar() {
    const TITLE_BAR_AND_BORDERS: f32 = 48.0;
    for scale_factor in [1.0, 1.25, 1.5, 1.75, 2.0] {
        let metrics = CellMetrics::for_scale_factor(scale_factor);
        let width = metrics.grid_width() as f32 / scale_factor;
        let height = metrics.grid_height() as f32 / scale_factor;
        assert!(width <= INITIAL_WIDTH, "{width} at {scale_factor}");
        assert!(
            height + TITLE_BAR_AND_BORDERS <= INITIAL_HEIGHT,
            "{height} at {scale_factor}"
        );
    }
}

#[test]
fn triangles_reach_the_corners_of_the_cell() {
    let cases = [
        ('◢', [(20, 0), (20, 25), (0, 25)]),
        ('◣', [(0, 0), (20, 25), (0, 25)]),
        ('◤', [(0, 0), (20, 0), (0, 25)]),
        ('◥', [(0, 0), (20, 0), (20, 25)]),
    ];
    for (character, expected) in cases {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = PaintPlan::new(&model, METRICS);

        assert_eq!(plan.shapes.len(), 1, "{character}");
        assert_eq!(
            plan.shapes[0].shape,
            Shape::Polygon(expected.to_vec()),
            "{character}"
        );
    }
}

#[test]
fn the_cell_is_a_whole_number_of_device_pixels_at_every_windows_scale() {
    let cases = [
        (1.0, 10, 26, 20, 1),
        (1.25, 13, 34, 26, 1),
        (1.5, 15, 38, 29, 1),
        (2.0, 20, 51, 39, 2),
    ];
    for (scale_factor, cell_width, line_height, baseline, stroke) in cases {
        let metrics = CellMetrics::for_scale_factor(scale_factor);

        assert_eq!(
            (
                metrics.cell_width,
                metrics.line_height,
                metrics.baseline,
                metrics.stroke
            ),
            (cell_width, line_height, baseline, stroke),
            "at {scale_factor}"
        );
        assert_eq!(metrics.font_size(), cell_width * 2, "at {scale_factor}");
    }
}
