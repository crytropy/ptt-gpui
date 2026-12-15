use std::fmt::Write;

use crate::{COLUMNS, Cell, Color, Glyph, Position, ROWS, ScreenModel};

type Layer = (&'static str, fn(&Cell) -> char);

const STYLE_LAYERS: [Layer; 5] = [
    ("fg", |cell| color_letter(cell.style.foreground)),
    ("bg", |cell| color_letter(cell.style.background)),
    ("bold", |cell| flag(cell.style.bold)),
    ("reverse", |cell| flag(cell.style.reverse)),
    ("blink", |cell| flag(cell.style.blink)),
];

pub(crate) fn snapshot(model: &ScreenModel) -> String {
    let cursor = model.cursor();
    let mut output = format!("cursor {},{}\n", cursor.row, cursor.column);
    for row in 0..ROWS {
        let cells: [Cell; COLUMNS] =
            std::array::from_fn(|column| model.cell(Position { row, column }));
        let used = cells
            .iter()
            .rposition(|cell| *cell != Cell::BLANK)
            .map_or(0, |last| last + 1);
        write_row(&mut output, row, &cells[..used]);
    }
    output
}

fn write_row(output: &mut String, row: usize, cells: &[Cell]) {
    if cells.is_empty() {
        return;
    }
    let text = cells.iter().filter_map(|cell| match cell.glyph {
        Glyph::Narrow(character) | Glyph::WideLeft(character) => Some(character),
        Glyph::WideRight(_) => None,
    });
    write_layer(output, row, "text", text.collect());
    for (name, letter) in STYLE_LAYERS {
        let default_letter = letter(&Cell::BLANK);
        if cells.iter().any(|cell| letter(cell) != default_letter) {
            write_layer(output, row, name, cells.iter().map(letter).collect());
        }
    }
}

fn write_layer(output: &mut String, row: usize, name: &str, content: String) {
    writeln!(output, "{row:02} {name:<7} |{content}|").expect("writing to a String never fails");
}

fn flag(is_set: bool) -> char {
    if is_set { 'x' } else { '.' }
}

fn color_letter(color: Color) -> char {
    match color {
        Color::Black => 'k',
        Color::Red => 'r',
        Color::Green => 'g',
        Color::Yellow => 'y',
        Color::Blue => 'b',
        Color::Magenta => 'm',
        Color::Cyan => 'c',
        Color::White => 'w',
        Color::BrightBlack => 'K',
        Color::BrightRed => 'R',
        Color::BrightGreen => 'G',
        Color::BrightYellow => 'Y',
        Color::BrightBlue => 'B',
        Color::BrightMagenta => 'M',
        Color::BrightCyan => 'C',
        Color::BrightWhite => 'W',
    }
}
