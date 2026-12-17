use bbs_screen::{Position, ScreenModel, Selection, Style};

const ENDS_ON_THE_LAST_CELL: usize = 79;

fn at(row: usize, column: usize) -> Position {
    Position { row, column }
}

fn page(lines: &[&str]) -> ScreenModel {
    let mut model = ScreenModel::new();
    let style = Style::default();
    for (row, line) in lines.iter().enumerate() {
        let mut column = 0;
        for character in line.chars() {
            if character.is_ascii() {
                model.put_narrow(at(row, column), character, style);
                column += 1;
            } else {
                model.put_wide(at(row, column), character, style, style);
                column += 2;
            }
        }
    }
    model
}

#[track_caller]
fn assert_text(lines: &[&str], (start, end): (Position, Position), expected: &str) {
    let model = page(lines);
    assert_eq!(Selection::between(start, end).text(&model), expected);
    assert_eq!(Selection::between(end, start).text(&model), expected);
}

#[test]
fn the_text_runs_from_the_first_cell_to_the_last_in_either_direction() {
    assert_text(&["hello world"], (at(0, 6), at(0, 8)), "wor");
    assert_text(&["hello"], (at(0, 1), at(0, 1)), "e");
}

#[test]
fn either_half_of_a_wide_character_selects_all_of_it() {
    let line = &["a中文b"];
    assert_text(line, (at(0, 1), at(0, 1)), "中");
    assert_text(line, (at(0, 2), at(0, 2)), "中");
    assert_text(line, (at(0, 2), at(0, 3)), "中文");
    assert_text(line, (at(0, 0), at(0, 5)), "a中文b");
}

#[test]
fn rows_are_joined_with_line_breaks_and_lose_the_blanks_at_their_end() {
    let lines = &["first 第一  ", "  第二\u{3000} ", "", "fourth"];
    assert_text(lines, (at(0, 7), at(3, 2)), "第一\n  第二\n\nfou");
    assert_text(
        lines,
        (at(0, 0), at(0, ENDS_ON_THE_LAST_CELL)),
        "first 第一",
    );
}

#[test]
fn a_selection_of_nothing_but_blanks_in_one_row_has_no_text() {
    assert_text(&["a"], (at(0, 3), at(0, 9)), "");
}

#[test]
fn the_selected_columns_of_each_row_take_in_whole_characters() {
    let model = page(&["中文中文", "中文", "中文中文"]);
    let selection = Selection::between(at(0, 3), at(2, 4));
    let columns: Vec<_> = (0..4).map(|row| selection.columns(&model, row)).collect();
    assert_eq!(columns, [2..80, 0..80, 0..6, 0..0]);
}
