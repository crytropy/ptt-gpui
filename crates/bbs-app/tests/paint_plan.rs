use bbs_app::composition::Composition;
use bbs_app::paint_plan::{
    CellMetrics, PaintPlan, PaintedShape, PixelRect, RoundedCorner, Shape, Visible,
    has_blinking_text,
};
use bbs_app::palette::Palette;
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

fn plan_of(model: &ScreenModel, metrics: CellMetrics, visible: Visible) -> PaintPlan {
    PaintPlan::new(Palette::Pcman, model, metrics, visible)
}

#[test]
fn a_blank_screen_paints_nothing() {
    let plan = plan_of(&ScreenModel::new(), METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, TINY_METRICS, Visible::EVERYTHING);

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
fn a_short_line_ends_in_the_middle_of_its_cell() {
    let mut model = ScreenModel::new();
    put_wide_text(&mut model, at(0, 0), "─╴", Style::default());

    let plan = plan_of(&model, TINY_METRICS, Visible::EVERYTHING);

    assert_eq!(
        filled_pixels(&plan, 12, 5),
        [
            "............",
            "............",
            "#########...",
            "............",
            "............",
        ]
    );
}

#[test]
fn heavy_lines_join_without_gaps_across_cells_and_rows() {
    let mut model = ScreenModel::new();
    for (row, text) in ["━━", "┃┃", "┃┃"].into_iter().enumerate() {
        put_wide_text(&mut model, at(row, 0), text, Style::default());
    }

    let plan = plan_of(&model, TINY_METRICS, Visible::EVERYTHING);

    assert_eq!(
        filled_pixels(&plan, 12, 15),
        [
            "............",
            "############",
            "############",
            "############",
            "............",
            ".###...###..",
            ".###...###..",
            ".###...###..",
            ".###...###..",
            ".###...###..",
            ".###...###..",
            ".###...###..",
            ".###...###..",
            ".###...###..",
            ".###...###..",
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

    let plan = plan_of(&model, TINY_METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, TINY_METRICS, Visible::EVERYTHING);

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

    let plan = plan_of(&model, TINY_METRICS, Visible::EVERYTHING);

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

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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
        ('▔', rect(0, 0, 20, 3)),
        ('▀', rect(0, 0, 20, 12)),
        ('▁', rect(0, 21, 20, 4)),
        ('▂', rect(0, 18, 20, 7)),
        ('▃', rect(0, 15, 20, 10)),
        ('▄', rect(0, 12, 20, 13)),
        ('▅', rect(0, 9, 20, 16)),
        ('▆', rect(0, 6, 20, 19)),
        ('▇', rect(0, 3, 20, 22)),
        ('█', rect(0, 0, 20, 25)),
        ('▉', rect(0, 0, 17, 25)),
        ('▊', rect(0, 0, 15, 25)),
        ('▋', rect(0, 0, 12, 25)),
        ('▌', rect(0, 0, 10, 25)),
        ('▍', rect(0, 0, 7, 25)),
        ('▎', rect(0, 0, 5, 25)),
        ('▏', rect(0, 0, 2, 25)),
        ('▐', rect(10, 0, 10, 25)),
        ('▕', rect(17, 0, 3, 25)),
    ];
    for (character, expected) in cases {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

        assert_eq!(plan.shapes.len(), 1, "{character}");
        assert_eq!(plan.shapes[0].shape, Shape::Rect(expected), "{character}");
    }
}

#[test]
fn shade_characters_cover_both_cells() {
    for (character, quarters) in [('░', 1), ('▒', 2), ('▓', 3)] {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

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
fn triangles_reach_the_corners_of_the_cell() {
    let cases = [
        ('◢', [(20, 0), (20, 25), (0, 25)]),
        ('◣', [(0, 0), (20, 25), (0, 25)]),
        ('◤', [(0, 0), (20, 0), (0, 25)]),
        ('◥', [(0, 0), (20, 0), (20, 25)]),
        ('▲', [(10, 0), (20, 25), (0, 25)]),
        ('▼', [(0, 0), (20, 0), (10, 25)]),
    ];
    for (character, expected) in cases {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

        assert_eq!(plan.shapes.len(), 1, "{character}");
        assert_eq!(
            plan.shapes[0].shape,
            Shape::Polygon(expected.to_vec()),
            "{character}"
        );
    }
}

#[test]
fn a_two_colored_triangle_is_painted_once_per_half_and_clipped_to_it() {
    for (character, triangle) in [
        ('▲', [(10, 0), (20, 25), (0, 25)]),
        ('▼', [(0, 0), (20, 0), (10, 25)]),
    ] {
        let mut model = ScreenModel::new();
        model.put_wide(
            at(0, 0),
            character,
            foreground(Color::Red),
            foreground(Color::Green),
        );

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

        let half = |color, clip| PaintedShape {
            shape: Shape::Polygon(triangle.to_vec()),
            color,
            clip: Some(clip),
        };
        assert_eq!(
            plan.shapes,
            [
                half(Color::Red, rect(0, 0, 10, 25)),
                half(Color::Green, rect(10, 0, 10, 25)),
            ],
            "{character}"
        );
    }
}

#[test]
fn border_lines_stay_inside_the_smallest_cells() {
    let smallest = CellMetrics::fitting(None, 0, 0);
    let cell = rect(0, 0, smallest.cell_width * 2, smallest.line_height);
    for character in '\u{2500}'..='\u{256c}' {
        let mut model = ScreenModel::new();
        model.put_wide(at(0, 0), character, Style::default(), Style::default());

        for painted in plan_of(&model, smallest, Visible::EVERYTHING).shapes {
            let Shape::Rect(line) = painted.shape else {
                panic!("{character} is not made of rectangles");
            };
            assert!(
                line.x >= 0 && line.x + line.width <= cell.width,
                "{character}: {line:?}"
            );
            assert!(
                line.y >= 0 && line.y + line.height <= cell.height,
                "{character}: {line:?}"
            );
            assert!(line.width >= 0 && line.height >= 0, "{character}: {line:?}");
        }
    }
}

fn blinking(style: Style) -> Style {
    Style {
        blink: true,
        ..style
    }
}

const BLINKING_TEXT_HIDDEN: Visible = Visible {
    blinking_text: false,
    ..Visible::EVERYTHING
};

#[test]
fn the_cursor_is_a_line_under_its_cell() {
    let mut model = ScreenModel::new();
    model.set_cursor(at(2, 3));

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

    assert_eq!(plan.cursor, [(rect(30, 72, 10, 3), Color::BrightWhite)]);
}

#[test]
fn the_cursor_is_at_least_one_pixel_high_in_the_smallest_cells() {
    let plan = plan_of(&ScreenModel::new(), TINY_METRICS, Visible::EVERYTHING);

    assert_eq!(plan.cursor, [(rect(0, 4, 3, 1), Color::BrightWhite)]);
}

#[test]
fn the_cursor_underlines_a_whole_full_width_character_from_either_half() {
    let mut model = ScreenModel::new();
    model.put_wide(
        at(2, 4),
        '中',
        background(Color::Blue),
        background(Color::BrightYellow),
    );
    for column in [4, 5] {
        model.set_cursor(at(2, column));

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

        assert_eq!(
            plan.cursor,
            [
                (rect(40, 72, 10, 3), Color::BrightWhite),
                (rect(50, 72, 10, 3), Color::Black),
            ],
            "from column {column}"
        );
    }
}

fn luminance(palette: Palette, color: Color) -> f32 {
    let [_, red, green, blue] = palette.rgb(color).to_be_bytes();
    let linear = |channel: u8| (f32::from(channel) / 255.0).powf(2.2);
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

#[test]
fn the_cursor_stands_out_from_every_background() {
    for (palette, readable_contrast) in [
        (Palette::Pcman, 4.5),
        (Palette::Vga, 4.5),
        (Palette::Campbell, 4.0),
    ] {
        for color in Color::ALL {
            let mut model = ScreenModel::new();
            model.put_narrow(at(0, 0), ' ', background(color));

            let plan = PaintPlan::new(palette, &model, METRICS, Visible::EVERYTHING);

            let (one, other) = (
                luminance(palette, plan.cursor[0].1),
                luminance(palette, color),
            );
            let contrast = (one.max(other) + 0.05) / (one.min(other) + 0.05);
            assert!(
                contrast >= readable_contrast,
                "{contrast} on {color:?} of {palette:?}"
            );
        }
    }
}

fn cursor_colors(plan: &PaintPlan) -> Vec<Color> {
    plan.cursor.iter().map(|(_, color)| *color).collect()
}

#[test]
fn the_cursor_stands_out_from_reverse_text() {
    let reverse = Style {
        reverse: true,
        ..Style::default()
    };
    let mut model = ScreenModel::new();
    model.put_narrow(at(0, 0), 'a', reverse);

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

    assert_eq!(cursor_colors(&plan), [Color::Black]);
}

#[test]
fn the_cursor_stands_out_from_a_block_that_fills_the_bottom_of_the_cell() {
    let white = foreground(Color::BrightWhite);
    let on_white = background(Color::BrightWhite);
    let cases = [
        ("█", white, [Color::Black, Color::Black]),
        ("▁", white, [Color::Black, Color::Black]),
        ("▓", white, [Color::Black, Color::Black]),
        ("▒", white, [Color::Black, Color::Black]),
        ("░", white, [Color::BrightWhite, Color::BrightWhite]),
        ("▀", white, [Color::BrightWhite, Color::BrightWhite]),
        ("▌", white, [Color::Black, Color::BrightWhite]),
        ("▐", white, [Color::BrightWhite, Color::Black]),
        ("▲", white, [Color::Black, Color::Black]),
        ("◢", white, [Color::Black, Color::Black]),
        ("◣", white, [Color::Black, Color::Black]),
        ("▼", white, [Color::BrightWhite, Color::BrightWhite]),
        ("◤", white, [Color::BrightWhite, Color::BrightWhite]),
        ("◥", white, [Color::BrightWhite, Color::BrightWhite]),
        ("╳", white, [Color::BrightWhite, Color::BrightWhite]),
        ("█", foreground(Color::Blue), [Color::BrightWhite; 2]),
        (
            "█",
            Style {
                foreground: Color::Blue,
                ..on_white
            },
            [Color::BrightWhite; 2],
        ),
    ];
    for (character, style, expected) in cases {
        let mut model = ScreenModel::new();
        put_wide_text(&mut model, at(0, 0), character, style);

        let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

        assert_eq!(
            cursor_colors(&plan),
            expected,
            "on {character} in {style:?}"
        );
    }
}

#[test]
fn the_cursor_follows_each_color_of_a_two_colored_block() {
    let mut model = ScreenModel::new();
    model.put_wide(
        at(0, 0),
        '█',
        foreground(Color::BrightWhite),
        foreground(Color::Blue),
    );

    let plan = plan_of(&model, METRICS, Visible::EVERYTHING);

    assert_eq!(cursor_colors(&plan), [Color::Black, Color::BrightWhite]);
}

#[test]
fn the_cursor_ignores_the_half_of_a_block_that_is_blinked_out() {
    let mut model = ScreenModel::new();
    model.put_wide(
        at(0, 0),
        '█',
        foreground(Color::BrightWhite),
        blinking(foreground(Color::BrightWhite)),
    );

    let plan = plan_of(&model, METRICS, BLINKING_TEXT_HIDDEN);

    assert_eq!(cursor_colors(&plan), [Color::Black, Color::BrightWhite]);
}

#[test]
fn a_hidden_cursor_leaves_the_rest_of_the_page() {
    let mut model = ScreenModel::new();
    model.put_narrow(at(0, 0), 'a', blinking(Style::default()));

    let plan = plan_of(
        &model,
        METRICS,
        Visible {
            cursor: false,
            ..Visible::EVERYTHING
        },
    );

    assert_eq!(plan.cursor, []);
    assert_eq!(plan.text_runs.len(), 1);
}

#[test]
fn hidden_blinking_text_keeps_its_background_and_leaves_steady_text_alone() {
    let mut model = ScreenModel::new();
    model.put_narrow(at(0, 1), 'a', blinking(background(Color::Blue)));
    put_wide_text(&mut model, at(0, 2), "█", blinking(Style::default()));
    model.put_narrow(at(0, 4), 'b', Style::default());

    let plan = plan_of(&model, METRICS, BLINKING_TEXT_HIDDEN);

    assert_eq!(plan.backgrounds, [(rect(10, 0, 10, 25), Color::Blue)]);
    assert_eq!(plan.shapes, []);
    assert_eq!(
        text_runs(&plan),
        [("b".into(), vec![40], 20, Color::White, None)]
    );
    assert_eq!(plan.cursor.len(), 1);
}

#[test]
fn a_character_that_blinks_in_one_half_keeps_its_other_half() {
    let mut model = ScreenModel::new();
    model.put_wide(at(0, 0), '雙', blinking(Style::default()), Style::default());

    let plan = plan_of(&model, METRICS, BLINKING_TEXT_HIDDEN);

    let right_half = Some(rect(10, 0, 10, 25));
    assert_eq!(
        text_runs(&plan),
        [("雙".into(), vec![0], 20, Color::White, right_half)]
    );
}

#[test]
fn only_characters_with_ink_count_as_blinking_text() {
    let mut model = ScreenModel::new();
    model.put_narrow(at(0, 0), 'a', Style::default());
    model.put_narrow(at(0, 1), ' ', blinking(Style::default()));
    put_wide_text(&mut model, at(0, 2), "\u{3000}", blinking(Style::default()));
    assert!(!has_blinking_text(&model));

    model.put_wide(at(5, 5), '雙', Style::default(), blinking(Style::default()));
    assert!(has_blinking_text(&model));
}

#[test]
fn the_cursor_is_on_the_caret_of_the_text_being_composed() {
    let mut page = ScreenModel::new();
    put_wide_text(&mut page, at(1, 4), "中文字", Style::default());
    let cases = [
        (4, "你好", 0, vec![40, 50]),
        (4, "你好", 1, vec![60, 70]),
        (4, "你好", 2, vec![80, 90]),
        (5, "你", 0, vec![50, 60]),
        (5, "你", 1, vec![70]),
        (5, "a", 1, vec![60, 70]),
        (4, "ㄋㄧˇ", 2, vec![80, 90]),
        (4, "ㄋㄧˇ", 3, vec![100]),
        (4, "𠮷a", 2, vec![60]),
        (4, "𠮷a", 3, vec![70]),
        (79, "你好", 0, vec![760, 770]),
        (79, "你好", 2, vec![780, 790]),
    ];
    for (column, text, caret, expected) in cases {
        page.set_cursor(at(1, column));
        let shown = Composition::new(text, Some(caret)).unwrap().shown_on(&page);

        let plan = plan_of(&shown, METRICS, Visible::EVERYTHING);

        let cells: Vec<i32> = plan.cursor.iter().map(|(line, _)| line.x).collect();
        assert_eq!(
            cells, expected,
            "{text} from column {column}, caret {caret}"
        );
    }
}
