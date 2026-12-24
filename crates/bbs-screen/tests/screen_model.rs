use bbs_screen::{COLUMNS, Color, Glyph, Position, ROWS, ScreenEvent, ScreenModel, Style};

fn at(row: usize, column: usize) -> Position {
    Position { row, column }
}

fn foreground(color: Color) -> Style {
    Style {
        foreground: color,
        ..Style::default()
    }
}

#[test]
fn a_new_model_is_80_by_24_blank_cells_with_the_cursor_at_the_top_left() {
    let model = ScreenModel::new();

    assert_eq!((COLUMNS, ROWS), (80, 24));
    assert_eq!(model.cursor(), at(0, 0));
    for row in 0..24 {
        for column in 0..80 {
            let cell = model.cell(at(row, column));
            assert_eq!(cell.glyph, Glyph::Narrow(' '));
            assert_eq!(cell.style.foreground, Color::White);
            assert_eq!(cell.style.background, Color::Black);
        }
    }
}

#[test]
fn a_narrow_character_takes_one_cell() {
    let mut model = ScreenModel::new();

    model.put_narrow(at(2, 5), 'A', foreground(Color::Red));

    assert_eq!(model.cell(at(2, 5)).glyph, Glyph::Narrow('A'));
    assert_eq!(model.cell(at(2, 5)).style.foreground, Color::Red);
    assert_eq!(model.cell(at(2, 6)).glyph, Glyph::Narrow(' '));
}

#[test]
fn a_wide_character_takes_two_cells_and_each_half_keeps_its_own_style() {
    let mut model = ScreenModel::new();

    model.put_wide(
        at(0, 10),
        '中',
        foreground(Color::Red),
        foreground(Color::Green),
    );

    let left = model.cell(at(0, 10));
    let right = model.cell(at(0, 11));
    assert_eq!(left.glyph, Glyph::WideLeft('中'));
    assert_eq!(left.style.foreground, Color::Red);
    assert_eq!(right.glyph, Glyph::WideRight('中'));
    assert_eq!(right.style.foreground, Color::Green);
}

#[test]
fn overwriting_one_half_of_a_wide_character_blanks_the_other_half() {
    let style = Style::default();
    let mut model = ScreenModel::new();
    model.put_wide(at(0, 0), '左', style, style);
    model.put_wide(at(0, 2), '右', style, style);

    model.put_narrow(at(0, 0), 'a', style);
    model.put_narrow(at(0, 3), 'b', style);

    let glyphs: Vec<_> = (0..4)
        .map(|column| model.cell(at(0, column)).glyph)
        .collect();
    assert_eq!(
        glyphs,
        [
            Glyph::Narrow('a'),
            Glyph::Narrow(' '),
            Glyph::Narrow(' '),
            Glyph::Narrow('b'),
        ]
    );
}

#[test]
fn a_wide_character_between_two_others_blanks_both_leftover_halves() {
    let style = Style::default();
    let mut model = ScreenModel::new();
    model.put_wide(at(0, 0), '左', style, style);
    model.put_wide(at(0, 2), '右', style, style);

    model.put_wide(at(0, 1), '中', style, style);

    let glyphs: Vec<_> = (0..4)
        .map(|column| model.cell(at(0, column)).glyph)
        .collect();
    assert_eq!(
        glyphs,
        [
            Glyph::Narrow(' '),
            Glyph::WideLeft('中'),
            Glyph::WideRight('中'),
            Glyph::Narrow(' '),
        ]
    );
}

#[test]
#[should_panic(expected = "a wide character does not fit in the last column")]
fn a_wide_character_in_the_last_column_is_rejected() {
    ScreenModel::new().put_wide(at(0, 79), '中', Style::default(), Style::default());
}

#[test]
#[should_panic(expected = "the cursor is outside the grid")]
fn a_cursor_below_the_last_row_is_rejected() {
    ScreenModel::new().set_cursor(at(24, 0));
}

#[test]
#[should_panic(expected = "the cursor is outside the grid")]
fn a_cursor_right_of_the_last_column_is_rejected() {
    ScreenModel::new().set_cursor(at(0, 80));
}

#[test]
fn the_cursor_stays_where_it_is_put() {
    let mut model = ScreenModel::new();
    model.set_cursor(at(23, 79));
    assert_eq!(model.cursor(), at(23, 79));
}

#[test]
fn bold_brightens_the_foreground_and_leaves_the_background_alone() {
    let style = Style {
        foreground: Color::Red,
        background: Color::Blue,
        bold: true,
        ..Style::default()
    };
    assert_eq!(style.visible_foreground(), Color::BrightRed);
    assert_eq!(style.visible_background(), Color::Blue);
}

#[test]
fn bold_turns_each_of_the_eight_dark_colors_into_its_bright_one() {
    let (dark, bright) = Color::ALL.split_at(8);
    for (&dark, &bright) in dark.iter().zip(bright) {
        for color in [dark, bright] {
            let style = Style {
                bold: true,
                ..foreground(color)
            };
            assert_eq!(style.visible_foreground(), bright, "bold {color:?}");
        }
    }
}

#[test]
fn reverse_swaps_the_colors_after_bold_brightens_the_foreground() {
    let style = Style {
        foreground: Color::Red,
        background: Color::Blue,
        bold: true,
        reverse: true,
        ..Style::default()
    };
    assert_eq!(style.visible_foreground(), Color::Blue);
    assert_eq!(style.visible_background(), Color::BrightRed);
}

#[test]
fn reverse_without_bold_swaps_the_colors_as_they_are() {
    let style = Style {
        foreground: Color::Red,
        background: Color::Blue,
        reverse: true,
        ..Style::default()
    };
    assert_eq!(style.visible_foreground(), Color::Blue);
    assert_eq!(style.visible_background(), Color::Red);
}

#[test]
fn a_snapshot_shows_each_half_of_a_wide_character_in_its_own_color() {
    let mut model = ScreenModel::new();

    model.apply(ScreenEvent::PrintNarrow {
        character: 'a',
        style: Style::default(),
    });
    model.apply(ScreenEvent::PrintWide {
        character: '中',
        left_style: foreground(Color::Red),
        right_style: Style {
            background: Color::BrightBlue,
            ..foreground(Color::Green)
        },
    });

    assert_eq!(
        model.snapshot(),
        "cursor 0,3\n00 text    |a中|\n00 fg      |wrg|\n00 bg      |kkB|\n"
    );
}
