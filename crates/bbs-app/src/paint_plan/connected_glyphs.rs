use super::{PixelRect, RoundedCorner, Shape};

type LinePattern = [&'static str; 5];

const CENTER_LANE: usize = 2;

pub(super) fn shapes_for(character: char, cell: PixelRect, stroke: i32) -> Option<Vec<Shape>> {
    if let Some(pattern) = line_pattern(character) {
        return Some(line_shapes(pattern, cell, stroke));
    }
    block(character, cell)
        .map(Shape::Rect)
        .or_else(|| shade(character, cell))
        .or_else(|| rounded_corner(character, cell, stroke))
        .or_else(|| triangle(character, cell))
        .map(|shape| vec![shape])
        .or_else(|| diagonals(character, cell, stroke))
}

fn line_pattern(character: char) -> Option<LinePattern> {
    Some(match character {
        '─' => [".....", ".....", "#####", ".....", "....."],
        '│' => ["..#..", "..#..", "..#..", "..#..", "..#.."],
        '┌' => [".....", ".....", "..###", "..#..", "..#.."],
        '┐' => [".....", ".....", "###..", "..#..", "..#.."],
        '└' => ["..#..", "..#..", "..###", ".....", "....."],
        '┘' => ["..#..", "..#..", "###..", ".....", "....."],
        '├' => ["..#..", "..#..", "..###", "..#..", "..#.."],
        '┤' => ["..#..", "..#..", "###..", "..#..", "..#.."],
        '┬' => [".....", ".....", "#####", "..#..", "..#.."],
        '┴' => ["..#..", "..#..", "#####", ".....", "....."],
        '┼' => ["..#..", "..#..", "#####", "..#..", "..#.."],
        '╴' => [".....", ".....", "###..", ".....", "....."],
        '═' => [".....", "#####", ".....", "#####", "....."],
        '║' => [".#.#.", ".#.#.", ".#.#.", ".#.#.", ".#.#."],
        '╒' => [".....", "..###", "..#..", "..###", "..#.."],
        '╓' => [".....", ".....", ".####", ".#.#.", ".#.#."],
        '╔' => [".....", ".####", ".#...", ".#.##", ".#.#."],
        '╕' => [".....", "###..", "..#..", "###..", "..#.."],
        '╖' => [".....", ".....", "####.", ".#.#.", ".#.#."],
        '╗' => [".....", "####.", "...#.", "##.#.", ".#.#."],
        '╘' => ["..#..", "..###", "..#..", "..###", "....."],
        '╙' => [".#.#.", ".#.#.", ".####", ".....", "....."],
        '╚' => [".#.#.", ".#.##", ".#...", ".####", "....."],
        '╛' => ["..#..", "###..", "..#..", "###..", "....."],
        '╜' => [".#.#.", ".#.#.", "####.", ".....", "....."],
        '╝' => [".#.#.", "##.#.", "...#.", "####.", "....."],
        '╞' => ["..#..", "..###", "..#..", "..###", "..#.."],
        '╟' => [".#.#.", ".#.#.", ".#.##", ".#.#.", ".#.#."],
        '╠' => [".#.#.", ".#.##", ".#...", ".#.##", ".#.#."],
        '╡' => ["..#..", "###..", "..#..", "###..", "..#.."],
        '╢' => [".#.#.", ".#.#.", "##.#.", ".#.#.", ".#.#."],
        '╣' => [".#.#.", "##.#.", "...#.", "##.#.", ".#.#."],
        '╤' => [".....", "#####", ".....", "#####", "..#.."],
        '╥' => [".....", ".....", "#####", ".#.#.", ".#.#."],
        '╦' => [".....", "#####", ".....", "##.##", ".#.#."],
        '╧' => ["..#..", "#####", ".....", "#####", "....."],
        '╨' => [".#.#.", ".#.#.", "#####", ".....", "....."],
        '╩' => [".#.#.", "##.##", ".....", "#####", "....."],
        '╪' => ["..#..", "#####", "..#..", "#####", "..#.."],
        '╫' => [".#.#.", ".#.#.", "#####", ".#.#.", ".#.#."],
        '╬' => [".#.#.", "##.##", ".....", "##.##", ".#.#."],
        _ => return None,
    })
}

fn lane_edges(length: i32, stroke: i32) -> [i32; 6] {
    let first = (length - 3 * stroke) / 2;
    [
        0,
        first,
        first + stroke,
        first + 2 * stroke,
        first + 3 * stroke,
        length,
    ]
    .map(|edge| edge.min(length))
}

fn line_shapes(pattern: LinePattern, cell: PixelRect, stroke: i32) -> Vec<Shape> {
    let columns = lane_edges(cell.width, stroke);
    let rows = lane_edges(cell.height, stroke);
    let mut shapes = Vec::new();
    for (row, lanes) in pattern.iter().enumerate() {
        let filled: Vec<bool> = lanes.chars().map(|lane| lane == '#').collect();
        let mut start = 0;
        while start < filled.len() {
            let length = filled[start..].iter().take_while(|lane| **lane).count();
            if length > 0 {
                shapes.push(Shape::Rect(PixelRect {
                    x: cell.x + columns[start],
                    y: cell.y + rows[row],
                    width: columns[start + length] - columns[start],
                    height: rows[row + 1] - rows[row],
                }));
            }
            start += length.max(1);
        }
    }
    shapes
}

fn block(character: char, cell: PixelRect) -> Option<PixelRect> {
    let from_eighth = |length: i32, eighths: i32| length * eighths / 8;
    let columns = |start: i32, end: i32| PixelRect {
        x: cell.x + from_eighth(cell.width, start),
        width: from_eighth(cell.width, end) - from_eighth(cell.width, start),
        ..cell
    };
    let rows = |start: i32, end: i32| PixelRect {
        y: cell.y + from_eighth(cell.height, start),
        height: from_eighth(cell.height, end) - from_eighth(cell.height, start),
        ..cell
    };
    Some(match character {
        '▔' => rows(0, 1),
        '▀' => rows(0, 4),
        '▁' => rows(7, 8),
        '▂' => rows(6, 8),
        '▃' => rows(5, 8),
        '▄' => rows(4, 8),
        '▅' => rows(3, 8),
        '▆' => rows(2, 8),
        '▇' => rows(1, 8),
        '█' => cell,
        '▉' => columns(0, 7),
        '▊' => columns(0, 6),
        '▋' => columns(0, 5),
        '▌' => columns(0, 4),
        '▍' => columns(0, 3),
        '▎' => columns(0, 2),
        '▏' => columns(0, 1),
        '▐' => columns(4, 8),
        '▕' => columns(7, 8),
        _ => return None,
    })
}

fn shade(character: char, rect: PixelRect) -> Option<Shape> {
    let quarters = match character {
        '░' => 1,
        '▒' => 2,
        '▓' => 3,
        _ => return None,
    };
    Some(Shape::Shade { rect, quarters })
}

fn rounded_corner(character: char, cell: PixelRect, stroke: i32) -> Option<Shape> {
    let corner = match character {
        '╭' => RoundedCorner::TopLeft,
        '╮' => RoundedCorner::TopRight,
        '╰' => RoundedCorner::BottomLeft,
        '╯' => RoundedCorner::BottomRight,
        _ => return None,
    };
    let line_left = lane_edges(cell.width, stroke)[CENTER_LANE];
    let line_top = lane_edges(cell.height, stroke)[CENTER_LANE];
    let (x, width) = if corner.is_right() {
        (cell.x, line_left + stroke)
    } else {
        (cell.x + line_left, cell.width - line_left)
    };
    let (y, height) = if corner.is_bottom() {
        (cell.y, line_top + stroke)
    } else {
        (cell.y + line_top, cell.height - line_top)
    };
    Some(Shape::RoundedCorner {
        rect: PixelRect {
            x,
            y,
            width,
            height,
        },
        corner,
        stroke,
    })
}

fn triangle(character: char, cell: PixelRect) -> Option<Shape> {
    let (left, top) = (cell.x, cell.y);
    let (right, bottom) = (cell.x + cell.width, cell.y + cell.height);
    let middle = cell.x + cell.width / 2;
    let points = match character {
        '▲' if std::env::var_os("PROTOTYPE_OLD_TRIANGLES").is_none() => {
            [(middle, top), (right, bottom), (left, bottom)]
        }
        '▼' if std::env::var_os("PROTOTYPE_OLD_TRIANGLES").is_none() => {
            [(left, top), (right, top), (middle, bottom)]
        }
        '◢' => [(right, top), (right, bottom), (left, bottom)],
        '◣' => [(left, top), (right, bottom), (left, bottom)],
        '◤' => [(left, top), (right, top), (left, bottom)],
        '◥' => [(left, top), (right, top), (right, bottom)],
        _ => return None,
    };
    Some(Shape::Polygon(points.to_vec()))
}

fn diagonals(character: char, cell: PixelRect, stroke: i32) -> Option<Vec<Shape>> {
    let (left, top) = (cell.x, cell.y);
    let (right, bottom) = (cell.x + cell.width, cell.y + cell.height);
    let rising = Shape::Polygon(vec![
        (right - stroke, top),
        (right, top),
        (right, top + stroke),
        (left + stroke, bottom),
        (left, bottom),
        (left, bottom - stroke),
    ]);
    let falling = Shape::Polygon(vec![
        (left, top),
        (left + stroke, top),
        (right, bottom - stroke),
        (right, bottom),
        (right - stroke, bottom),
        (left, top + stroke),
    ]);
    match character {
        '╱' => Some(vec![rising]),
        '╲' => Some(vec![falling]),
        '╳' => Some(vec![rising, falling]),
        _ => None,
    }
}
