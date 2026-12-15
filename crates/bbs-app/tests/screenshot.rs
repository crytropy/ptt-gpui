use std::ops::Range;
use std::path::PathBuf;
use std::process::{Command, Output};

use image::RgbaImage;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const HALF_INTENSITY: u8 = 128;
const BACKGROUNDS_AFTER_BLACK: [[u8; 4]; 7] = [
    [0x80, 0, 0, 255],
    [0, 0x80, 0, 255],
    [0x80, 0x80, 0, 255],
    [0, 0, 0x80, 255],
    [0x80, 0, 0x80, 255],
    [0, 0x80, 0x80, 255],
    [0xc0, 0xc0, 0xc0, 255],
];
const ROWS_STARTING_WITH_TWO_WIDE_CHARACTERS_AND_A_BLANK: [u32; 5] = [11, 12, 13, 14, 16];

struct Screenshot {
    scale: &'static str,
    image: RgbaImage,
    cell_width: u32,
    line_height: u32,
}

impl Screenshot {
    fn columns(&self, cells: Range<u32>) -> Range<u32> {
        let left = (self.image.width() - 80 * self.cell_width) / 2;
        left + cells.start * self.cell_width..left + cells.end * self.cell_width
    }

    fn lines(&self, rows: Range<u32>) -> Range<u32> {
        let top = (self.image.height() - 24 * self.line_height) / 2;
        top + rows.start * self.line_height..top + rows.end * self.line_height
    }

    fn has_ink(&self, row: u32, cells: Range<u32>) -> bool {
        self.lines(row..row + 1).any(|y| {
            self.columns(cells.clone())
                .any(|x| self.image.get_pixel(x, y).0 != BLACK)
        })
    }
}

fn screenshot_command(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ptt-screenshot"))
        .args(arguments)
        .output()
        .unwrap()
}

fn fake_page_at_every_scale(test: &str) -> Vec<Screenshot> {
    [
        ("1", 10, 26),
        ("1.25", 13, 34),
        ("1.5", 15, 38),
        ("2", 20, 51),
    ]
    .map(|(scale, cell_width, line_height)| {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}-{scale}.png"));
        let _ = std::fs::remove_file(&path);
        let output = screenshot_command(&["--scale", scale, path.to_str().unwrap()]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Screenshot {
            scale,
            image: image::open(&path).unwrap().into_rgba8(),
            cell_width,
            line_height,
        }
    })
    .into()
}

#[test]
fn the_png_is_as_large_as_the_window_at_that_scale() {
    let sizes: Vec<_> = fake_page_at_every_scale("size")
        .iter()
        .map(|page| page.image.dimensions())
        .collect();
    assert_eq!(sizes, [(960, 720), (1200, 900), (1440, 1080), (1920, 1440)]);
}

#[test]
fn border_lines_continue_across_every_cell_boundary() {
    let tables = [
        (0, &[0, 4, 8][..], &[5, 7, 9][..]),
        (14, &[0, 4, 8], &[5, 7, 9]),
        (28, &[0, 4, 8], &[5, 7, 9]),
        (42, &[0, 4, 8], &[5, 7, 9]),
        (56, &[0, 8], &[5, 9]),
    ];
    for page in fake_page_at_every_scale("borders") {
        let inked = |x: u32, y: u32| page.image.get_pixel(x, y).0[1] >= HALF_INTENSITY;
        for (first, vertical_borders, horizontal_borders) in tables {
            for border in vertical_borders {
                for row in 6..10 {
                    let columns = page.columns(first + border..first + border + 2);
                    let below = page.lines(row..row + 1).start;
                    let ink_at =
                        |y| -> Vec<u32> { columns.clone().filter(|x| inked(*x, y)).collect() };
                    assert!(!ink_at(below).is_empty());
                    assert_eq!(
                        ink_at(below - 1),
                        ink_at(below),
                        "above row {row}, column {}, scale {}",
                        first + border,
                        page.scale
                    );
                }
            }
            for row in horizontal_borders {
                for column in (first + 2..first + 10).step_by(2) {
                    let lines = page.lines(*row..row + 1);
                    let right = page.columns(column..column + 1).start;
                    let ink_at =
                        |x| -> Vec<u32> { lines.clone().filter(|y| inked(x, *y)).collect() };
                    assert!(!ink_at(right).is_empty());
                    assert_eq!(
                        ink_at(right - 1),
                        ink_at(right),
                        "left of column {column}, row {row}, scale {}",
                        page.scale
                    );
                }
            }
        }
    }
}

#[test]
fn colored_cells_start_and_end_exactly_on_the_grid() {
    for page in fake_page_at_every_scale("backgrounds") {
        let y = page.lines(12..13).start;
        for (index, color) in (1..).zip(BACKGROUNDS_AFTER_BLACK) {
            let first = 5 + index * 4;
            for x in page.columns(first..first + 4) {
                assert_eq!(
                    page.image.get_pixel(x, y).0,
                    color,
                    "x {x} at scale {}",
                    page.scale
                );
            }
        }
    }
}

#[test]
fn a_full_width_character_leaves_the_blank_cell_after_it_empty() {
    for page in fake_page_at_every_scale("blank-after-wide") {
        for row in ROWS_STARTING_WITH_TWO_WIDE_CHARACTERS_AND_A_BLANK {
            assert!(page.has_ink(row, 2..3), "left half in row {row}");
            assert!(page.has_ink(row, 3..4), "right half in row {row}");
            assert!(
                !page.has_ink(row, 4..5),
                "ink spills into the blank cell of row {row} at scale {}",
                page.scale
            );
        }
    }
}

#[test]
fn a_full_width_character_and_the_letter_after_it_fill_their_own_cells() {
    for page in fake_page_at_every_scale("text") {
        for first in (9..69).step_by(4) {
            assert!(page.has_ink(11, first..first + 1), "left half at {first}");
            assert!(
                page.has_ink(11, first + 1..first + 2),
                "right half at {first}"
            );
            assert!(page.has_ink(11, first + 2..first + 3), "letter at {first}");
            assert!(
                !page.has_ink(11, first + 3..first + 4),
                "ink spills into column {} at scale {}",
                first + 3,
                page.scale
            );
        }
    }
}

#[test]
fn a_bad_request_prints_the_usage_and_fails() {
    for arguments in [&[][..], &["--scale", "big", "out.png"], &["--unknown"]] {
        let output = screenshot_command(arguments);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
    }
}
