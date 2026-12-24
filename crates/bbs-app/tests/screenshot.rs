use std::ops::Range;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

use bbs_net::recording::{Chunk, Recording};
use bbs_net::test_support::{RecordedPage, login_recording_path};
use image::RgbaImage;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const BRIGHT_MAGENTA: [u8; 4] = [255, 0, 255, 255];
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

struct WindowSize {
    scale: &'static str,
    size: Option<&'static str>,
    cell_width: u32,
    line_height: u32,
}

const fn first_window(scale: &'static str, cell_width: u32, line_height: u32) -> WindowSize {
    WindowSize {
        scale,
        size: None,
        cell_width,
        line_height,
    }
}

const fn resized(
    size: &'static str,
    scale: &'static str,
    cell_width: u32,
    line_height: u32,
) -> WindowSize {
    WindowSize {
        scale,
        size: Some(size),
        cell_width,
        line_height,
    }
}

const WINDOWS: [WindowSize; 7] = [
    first_window("1", 12, 27),
    first_window("1.25", 15, 33),
    first_window("1.5", 18, 41),
    first_window("2", 24, 53),
    resized("640x400", "1", 6, 14),
    resized("1003x1400", "1.25", 12, 27),
    resized("1601x903", "1.5", 16, 36),
];
const TINY_WINDOW: WindowSize = resized("240x160", "1", 2, 5);

struct Screenshot {
    window: String,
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

    fn pixels(&self, row: u32, column: u32) -> impl Iterator<Item = [u8; 4]> {
        let columns = self.columns(column..column + 1);
        self.lines(row..row + 1)
            .flat_map(move |y| columns.clone().map(move |x| self.image.get_pixel(x, y).0))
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

fn fake_page_in_every_window(test: &str) -> Vec<Screenshot> {
    in_every_window(test, &[])
}

fn in_every_window(test: &str, page: &[&str]) -> Vec<Screenshot> {
    WINDOWS
        .iter()
        .map(|window| take_screenshot(test, window, page))
        .collect()
}

fn file_for_the_test(name: &str, content: &str) -> String {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, content).unwrap();
    path.to_str().unwrap().to_owned()
}

fn take_screenshot(test: &str, window: &WindowSize, page: &[&str]) -> Screenshot {
    let mut arguments = [page, &["--scale", window.scale]].concat();
    let mut name = format!("{test}-{}", window.scale);
    if let Some(size) = window.size {
        arguments.extend(["--size", size]);
        name = format!("{name}-{size}");
    }
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
    let _ = std::fs::remove_file(&path);
    arguments.push(path.to_str().unwrap());
    let output = screenshot_command(&arguments);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Screenshot {
        window: name,
        image: image::open(&path).unwrap().into_rgba8(),
        cell_width: window.cell_width,
        line_height: window.line_height,
    }
}

#[test]
fn the_png_is_as_large_as_the_window() {
    let sizes: Vec<_> = fake_page_in_every_window("size")
        .iter()
        .map(|page| page.image.dimensions())
        .collect();
    assert_eq!(
        sizes,
        [
            (960, 720),
            (1200, 900),
            (1440, 1080),
            (1920, 1440),
            (640, 400),
            (1003, 1400),
            (1601, 903),
        ]
    );
}

#[test]
fn a_png_with_the_title_bar_is_as_large_as_the_whole_first_window() {
    let sizes: Vec<_> = WINDOWS
        .iter()
        .filter(|window| window.size.is_none())
        .map(|window| take_screenshot("size-with-title-bar", window, &["--title-bar"]))
        .map(|page| page.image.dimensions())
        .collect();
    assert_eq!(sizes, [(960, 752), (1200, 940), (1440, 1128), (1920, 1504)]);
}

type Table = (u32, &'static [u32], &'static [u32]);

const TABLES: [Table; 5] = [
    (0, &[0, 4, 8], &[5, 7, 9]),
    (14, &[0, 4, 8], &[5, 7, 9]),
    (28, &[0, 4, 8], &[5, 7, 9]),
    (42, &[0, 4, 8], &[5, 7, 9]),
    (56, &[0, 8], &[5, 9]),
];
const TABLE_WITH_SINGLE_LINES: Table = TABLES[0];

#[track_caller]
fn assert_border_lines_continue(page: &Screenshot, tables: &[Table]) {
    let inked = |x: u32, y: u32| page.image.get_pixel(x, y).0[1] >= HALF_INTENSITY;
    for (first, vertical_borders, horizontal_borders) in tables.iter().copied() {
        for border in vertical_borders {
            for row in 6..10 {
                let columns = page.columns(first + border..first + border + 2);
                let below = page.lines(row..row + 1).start;
                let ink_at = |y| -> Vec<u32> { columns.clone().filter(|x| inked(*x, y)).collect() };
                assert!(!ink_at(below).is_empty());
                assert_eq!(
                    ink_at(below - 1),
                    ink_at(below),
                    "above row {row}, column {}, {}",
                    first + border,
                    page.window
                );
            }
        }
        for row in horizontal_borders {
            for column in (first + 2..first + 10).step_by(2) {
                let lines = page.lines(*row..row + 1);
                let right = page.columns(column..column + 1).start;
                let ink_at = |x| -> Vec<u32> { lines.clone().filter(|y| inked(x, *y)).collect() };
                assert!(!ink_at(right).is_empty());
                assert_eq!(
                    ink_at(right - 1),
                    ink_at(right),
                    "left of column {column}, row {row}, {}",
                    page.window
                );
            }
        }
    }
}

#[test]
fn border_lines_continue_across_every_cell_boundary() {
    for page in fake_page_in_every_window("borders") {
        assert_border_lines_continue(&page, &TABLES);
    }
}

#[test]
fn single_border_lines_continue_even_when_the_window_is_tiny() {
    let page = take_screenshot("borders", &TINY_WINDOW, &[]);
    assert_border_lines_continue(&page, &[TABLE_WITH_SINGLE_LINES]);
}

#[test]
fn shades_are_painted_in_their_share_of_the_color() {
    for page in fake_page_in_every_window("shades") {
        for (cells, share) in [(51..53, 64), (53..55, 128), (55..57, 191), (57..59, 255)] {
            for column in cells {
                let expected = std::iter::repeat([share, 0, share, 255]);
                assert!(
                    look_the_same(page.pixels(19, column), expected),
                    "column {column} in {}",
                    page.window
                );
            }
        }
    }
}

#[test]
fn triangles_and_diagonals_are_painted() {
    for page in fake_page_in_every_window("triangles") {
        let (columns, lines) = (page.columns(4..6), page.lines(18..19));
        let outside = page.image.get_pixel(columns.start, lines.start).0;
        let inside = page.image.get_pixel(columns.end - 1, lines.end - 1).0;
        assert_eq!(
            (outside, inside),
            (BLACK, BRIGHT_MAGENTA),
            "{}",
            page.window
        );
        for column in 59..63 {
            assert!(
                page.has_ink(7, column..column + 1),
                "no diagonal in column {column} in {}",
                page.window
            );
        }
    }
}

#[test]
fn colored_cells_start_and_end_exactly_on_the_grid() {
    for page in fake_page_in_every_window("backgrounds") {
        let y = page.lines(12..13).end - 1;
        for (index, color) in (1..).zip(BACKGROUNDS_AFTER_BLACK) {
            let first = 5 + index * 4;
            for x in page.columns(first..first + 4) {
                assert_eq!(
                    page.image.get_pixel(x, y).0,
                    color,
                    "x {x} in {}",
                    page.window
                );
            }
        }
    }
}

#[test]
fn a_full_width_character_leaves_the_blank_cell_after_it_empty() {
    for page in fake_page_in_every_window("blank-after-wide") {
        for row in ROWS_STARTING_WITH_TWO_WIDE_CHARACTERS_AND_A_BLANK {
            assert!(page.has_ink(row, 2..3), "left half in row {row}");
            assert!(page.has_ink(row, 3..4), "right half in row {row}");
            assert!(
                !page.has_ink(row, 4..5),
                "ink spills into the blank cell of row {row} in {}",
                page.window
            );
        }
    }
}

#[test]
fn a_full_width_character_and_the_letter_after_it_fill_their_own_cells() {
    for page in fake_page_in_every_window("text") {
        for first in (9..69).step_by(4) {
            assert!(page.has_ink(11, first..first + 1), "left half at {first}");
            assert!(
                page.has_ink(11, first + 1..first + 2),
                "right half at {first}"
            );
            assert!(page.has_ink(11, first + 2..first + 3), "letter at {first}");
            assert!(
                !page.has_ink(11, first + 3..first + 4),
                "ink spills into column {} in {}",
                first + 3,
                page.window
            );
        }
    }
}

#[test]
fn characters_next_to_each_other_look_the_same_as_alone() {
    let together = "-> != == <=";
    let mut bytes = together.as_bytes().to_vec();
    for (index, character) in together.chars().enumerate() {
        let (row, column) = (index + 2, index + 1);
        bytes.extend(format!("\x1b[{row};{column}H{character}").bytes());
    }
    bytes.extend(b"\x1b[24;80H");
    let recording = Recording {
        chunks: vec![Chunk {
            at: Duration::ZERO,
            bytes,
        }],
    };
    let path = file_for_the_test("side-by-side.rec", &recording.to_text());
    let window = resized("960x720", "1", 12, 27);
    let page = take_screenshot("side-by-side", &window, &["--replay", &path]);
    for (column, character) in (0..).zip(together.chars()) {
        assert_eq!(page.has_ink(0, column..column + 1), character != ' ');
        assert!(
            page.pixels(0, column).eq(page.pixels(column + 1, column)),
            "{character:?} in column {column}"
        );
    }
}

const ROUNDING: u8 = 1;

#[derive(Clone, Copy)]
struct SnapshotCell {
    character: char,
    foreground: [u8; 4],
    background: [u8; 4],
}

impl SnapshotCell {
    fn allows(&self, pixel: [u8; 4]) -> bool {
        if self.character == ' ' {
            return pixel == self.background;
        }
        pixel
            .into_iter()
            .zip(self.foreground.into_iter().zip(self.background))
            .all(|(channel, (one, other))| {
                let darkest = one.min(other).saturating_sub(ROUNDING);
                let brightest = one.max(other).saturating_add(ROUNDING);
                (darkest..=brightest).contains(&channel)
            })
    }
}

fn pcman_color(letter: char, bold: bool) -> [u8; 4] {
    let [red, green, blue] = match if bold {
        letter.to_ascii_uppercase()
    } else {
        letter
    } {
        'k' => [0, 0, 0],
        'r' => [0x80, 0, 0],
        'g' => [0, 0x80, 0],
        'y' => [0x80, 0x80, 0],
        'b' => [0, 0, 0x80],
        'm' => [0x80, 0, 0x80],
        'c' => [0, 0x80, 0x80],
        'w' => [0xc0, 0xc0, 0xc0],
        'K' => [0x80, 0x80, 0x80],
        'R' => [0xff, 0, 0],
        'G' => [0, 0xff, 0],
        'Y' => [0xff, 0xff, 0],
        'B' => [0, 0, 0xff],
        'M' => [0xff, 0, 0xff],
        'C' => [0, 0xff, 0xff],
        'W' => [0xff, 0xff, 0xff],
        other => panic!("{other:?} is not a color letter"),
    };
    [red, green, blue, 255]
}

fn snapshot_cells(page: RecordedPage) -> Vec<Vec<SnapshotCell>> {
    let snapshot = page.snapshot();
    let layer = |row: usize, name: &str| {
        let content = snapshot
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{row:02} {name:<7} |")))?;
        Some(
            content
                .strip_suffix('|')
                .unwrap()
                .chars()
                .collect::<Vec<_>>(),
        )
    };
    (0..24)
        .map(|row| {
            let text: Vec<char> = layer(row, "text")
                .unwrap_or_default()
                .into_iter()
                .flat_map(|character| vec![character; if character.is_ascii() { 1 } else { 2 }])
                .collect();
            let [foreground, background, bold, reverse] =
                ["fg", "bg", "bold", "reverse"].map(|name| layer(row, name).unwrap_or_default());
            (0..80)
                .map(|column| {
                    let letter = |layer: &[char], unset| *layer.get(column).unwrap_or(&unset);
                    let is_bold = letter(&bold, '.') == 'x';
                    let written = SnapshotCell {
                        character: letter(&text, ' '),
                        foreground: pcman_color(letter(&foreground, 'w'), is_bold),
                        background: pcman_color(letter(&background, 'k'), false),
                    };
                    if letter(&reverse, '.') == 'x' {
                        SnapshotCell {
                            foreground: written.background,
                            background: written.foreground,
                            ..written
                        }
                    } else {
                        written
                    }
                })
                .collect()
        })
        .collect()
}

fn snapshot_cursor(page: RecordedPage) -> (u32, u32) {
    let snapshot = page.snapshot();
    let (row, column) = snapshot
        .lines()
        .find_map(|line| line.strip_prefix("cursor ")?.split_once(','))
        .unwrap();
    (row.parse().unwrap(), column.parse().unwrap())
}

fn replaying(page: RecordedPage) -> [String; 4] {
    let recording = login_recording_path().to_str().unwrap().to_owned();
    let millis = page.at.as_millis().to_string();
    ["--replay".into(), recording, "--at".into(), millis]
}

fn recorded_page_in_every_window(test: &str, page: RecordedPage) -> Vec<Screenshot> {
    in_every_window(test, &replaying(page).each_ref().map(String::as_str))
}

#[track_caller]
fn assert_every_cell_shows_only_the_colors_in_its_snapshot(recorded: RecordedPage) {
    let name = recorded.name;
    let cells = snapshot_cells(recorded);
    let (cursor_row, cursor_column) = snapshot_cursor(recorded);
    let mut wrong = Vec::new();
    for page in recorded_page_in_every_window(name, recorded) {
        for (row, column) in (0..24).flat_map(|row| (0..80).map(move |column| (row, column))) {
            if row == cursor_row && u32::abs_diff(column, cursor_column) <= 1 {
                continue;
            }
            let cell = cells[row as usize][column as usize];
            if let Some(stray) = page.pixels(row, column).find(|pixel| !cell.allows(*pixel)) {
                wrong.push(format!(
                    "{}, row {row}, column {column}: {:?} has {stray:?}, not {:?} on {:?}",
                    page.window, cell.character, cell.foreground, cell.background
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
}

#[test]
fn the_replayed_login_page_has_the_colors_in_its_snapshot() {
    assert_every_cell_shows_only_the_colors_in_its_snapshot(RecordedPage::LOGIN);
}

#[test]
fn the_replayed_board_list_has_the_colors_in_its_snapshot() {
    assert_every_cell_shows_only_the_colors_in_its_snapshot(RecordedPage::BOARD_LIST);
}

#[test]
fn the_replayed_pages_with_two_colored_characters_have_the_colors_in_their_snapshots() {
    assert_every_cell_shows_only_the_colors_in_its_snapshot(RecordedPage::MAIN_MENU);
    assert_every_cell_shows_only_the_colors_in_its_snapshot(RecordedPage::GOSSIPING_ENTRY_ART);
    assert_every_cell_shows_only_the_colors_in_its_snapshot(RecordedPage::C_CHAT_ENTRY_ART);
}

#[test]
fn both_halves_of_a_replayed_two_colored_chinese_character_have_ink() {
    let cells = snapshot_cells(RecordedPage::MAIN_MENU);
    let two_colored: Vec<(u32, u32)> = (0..24)
        .flat_map(|row| (0..79).map(move |column| (row, column)))
        .filter(|(row, column)| {
            let [left, right] = [0, 1].map(|half| cells[*row as usize][(column + half) as usize]);
            ('\u{4e00}'..='\u{9fff}').contains(&left.character)
                && left.character == right.character
                && left.foreground != right.foreground
        })
        .collect();
    let characters: String = two_colored
        .iter()
        .map(|(row, column)| cells[*row as usize][*column as usize].character)
        .collect();
    assert_eq!(characters, "寂寞");
    for page in recorded_page_in_every_window("two-colored-characters", RecordedPage::MAIN_MENU) {
        for (row, column) in &two_colored {
            assert!(page.has_ink(*row, *column..column + 1), "left half");
            assert!(page.has_ink(*row, column + 1..column + 2), "right half");
        }
    }
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const CURSOR_ON_THE_RIGHT_HALF_OF_A_CIRCLE: (u32, Range<u32>) = (3, 0..2);

#[test]
fn the_cursor_is_a_line_under_the_whole_character_it_is_on() {
    let (row, cells) = CURSOR_ON_THE_RIGHT_HALF_OF_A_CIRCLE;
    assert_eq!(snapshot_cursor(RecordedPage::BOARD_LIST), (3, 1));
    for page in recorded_page_in_every_window("cursor", RecordedPage::BOARD_LIST) {
        let bottom = page.lines(row..row + 1).end - 1;
        let white: Vec<u32> = (0..page.image.width())
            .filter(|x| page.image.get_pixel(*x, bottom).0 == WHITE)
            .collect();
        let expected: Vec<u32> = page.columns(cells.clone()).collect();
        assert_eq!(white, expected, "{}", page.window);
    }
}

const BLINKING_CELLS_OF_THE_MAIN_MENU: [(u32, Range<u32>); 4] =
    [(7, 52..54), (8, 15..17), (9, 16..18), (9, 46..48)];

fn look_the_same(one: impl Iterator<Item = [u8; 4]>, other: impl Iterator<Item = [u8; 4]>) -> bool {
    one.flatten()
        .zip(other.flatten())
        .all(|(one, other)| one.abs_diff(other) <= ROUNDING)
}

#[test]
fn only_the_cursor_and_blinking_text_go_away() {
    let replay = replaying(RecordedPage::MAIN_MENU);
    let shown: Vec<&str> = replay.iter().map(String::as_str).collect();
    let hidden = [&shown[..], &["--blinked-out"]].concat();
    let cells = snapshot_cells(RecordedPage::MAIN_MENU);
    let (cursor_row, cursor_column) = snapshot_cursor(RecordedPage::MAIN_MENU);
    let pairs = in_every_window("shown", &shown)
        .into_iter()
        .zip(in_every_window("hidden", &hidden));
    for (shown, hidden) in pairs {
        let mut changed: Vec<(u32, u32)> = (0..24)
            .flat_map(|row| (0..80).map(move |column| (row, column)))
            .filter(|(row, column)| {
                !look_the_same(shown.pixels(*row, *column), hidden.pixels(*row, *column))
            })
            .collect();
        for (row, columns) in BLINKING_CELLS_OF_THE_MAIN_MENU {
            for column in columns.clone() {
                let background = cells[row as usize][column as usize].background;
                assert!(
                    hidden.pixels(row, column).all(|pixel| pixel == background),
                    "row {row}, column {column} in {}",
                    hidden.window
                );
            }
            let before = changed.len();
            changed.retain(|cell| cell.0 != row || !columns.contains(&cell.1));
            assert!(changed.len() < before, "row {row} in {}", shown.window);
        }
        let cursor = [(cursor_row, cursor_column - 1), (cursor_row, cursor_column)];
        assert_eq!(changed, cursor, "{}", shown.window);
    }
}

#[test]
fn every_selected_cell_and_no_other_looks_different() {
    let plain = fake_page_in_every_window("not-selected");
    let selected = in_every_window("selected", &["--select", "11,66-14,5"]);
    for (plain, selected) in plain.into_iter().zip(selected) {
        for (row, column) in (0..24).flat_map(|row| (0..80).map(move |column| (row, column))) {
            let is_selected = match row {
                11 => column >= 65,
                12 | 13 => true,
                14 => column <= 6,
                _ => false,
            };
            let mut pixels = plain
                .pixels(row, column)
                .zip(selected.pixels(row, column))
                .map(|(before, after)| before != after);
            let as_expected = if is_selected {
                pixels.all(|differs| differs)
            } else {
                !pixels.any(|differs| differs)
            };
            assert!(
                as_expected,
                "row {row}, column {column} in {}",
                selected.window
            );
        }
    }
}

#[test]
fn a_recording_that_cannot_be_read_is_named_in_the_error() {
    let output = screenshot_command(&["--replay", "no-such.rec", "out.png"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no-such.rec"));
}

#[test]
fn a_bad_request_prints_the_usage_and_fails() {
    let recording = login_recording_path();
    for arguments in [
        &[][..],
        &["--scale", "big", "out.png"],
        &["--unknown"],
        &["--size", "640", "out.png"],
        &["--size", "0x400", "out.png"],
        &["--size", "640x9999", "out.png"],
        &["--at", "5316", "out.png"],
        &["--select", "1,2", "out.png"],
        &["--select", "1,2-24,0", "out.png"],
        &["--select", "1,80-2,0", "out.png"],
        &[
            "--replay",
            recording.to_str().unwrap(),
            "--at",
            "later",
            "out.png",
        ],
    ] {
        let output = screenshot_command(arguments);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
    }
}

#[test]
fn the_grid_is_drawn_with_the_chosen_palette_and_font_size() {
    const CAMPBELL_BLACK: [u8; 4] = [0x0c, 0x0c, 0x0c, 255];
    const CAMPBELL_BLUE: [u8; 4] = [0, 0x37, 0xda, 255];
    const CAMPBELL_GREEN: [u8; 4] = [0x13, 0xa1, 0x0e, 255];
    const CAMPBELL_BRIGHT_MAGENTA: [u8; 4] = [0xb4, 0, 0x9e, 255];
    let settings = file_for_the_test(
        "chosen-look.toml",
        "palette = \"campbell\"\n[font]\nsize = 16\n",
    );
    let window = resized("960x720", "1", 8, 18);
    let page = take_screenshot("chosen-look", &window, &["--settings", &settings]);
    let (left, top) = (page.columns(0..1).start, page.lines(0..1).start);
    assert_eq!((left, top), (160, 144));
    assert_eq!(page.image.get_pixel(left - 1, top).0, CAMPBELL_BLACK);
    assert_eq!(page.image.get_pixel(left, top - 1).0, CAMPBELL_BLACK);
    assert_eq!(page.image.get_pixel(left, top).0, CAMPBELL_BLUE);

    let green_text = SnapshotCell {
        character: '字',
        foreground: CAMPBELL_GREEN,
        background: CAMPBELL_BLACK,
    };
    assert!(page.pixels(11, 13).any(|pixel| pixel != CAMPBELL_BLACK));
    assert!(page.pixels(11, 13).all(|pixel| green_text.allows(pixel)));
    let mut block = page.pixels(20, 16);
    assert!(block.all(|pixel| pixel == CAMPBELL_BRIGHT_MAGENTA));
    let cursor = (page.columns(79..80).start, page.lines(23..24).end - 1);
    assert_eq!(page.image.get_pixel(cursor.0, cursor.1).0, CAMPBELL_BLACK);
}

fn fake_page_in_font(test: &str, family: &str) -> Screenshot {
    let name = format!("{test}-{}", family.replace(' ', "-"));
    let settings = file_for_the_test(
        &format!("{name}.toml"),
        &format!("[font]\nfamily = \"{family}\"\n"),
    );
    let window = resized("960x720", "1", 12, 27);
    take_screenshot(&name, &window, &["--settings", &settings])
}

#[test]
fn a_chosen_font_is_drawn_in_the_same_cells() {
    let (row, letter, blank_after_it) = (11, 11, 12);
    let bundled = fake_page_in_font("chosen-font", "Sarasa Mono TC");
    let chosen = fake_page_in_font("chosen-font", "Arial");
    assert!(chosen.has_ink(row, letter..letter + 1));
    assert!(!chosen.pixels(row, letter).eq(bundled.pixels(row, letter)));
    assert!(!chosen.has_ink(row, blank_after_it..blank_after_it + 1));
    for column in 0..10 {
        assert!(
            chosen.pixels(5, column).eq(bundled.pixels(5, column)),
            "border in column {column}"
        );
    }
}

#[test]
fn a_font_that_is_not_installed_is_replaced_by_the_bundled_one() {
    let bundled = fake_page_in_font("missing-font", "Sarasa Mono TC");
    let missing = fake_page_in_font("missing-font", "No Such Font");
    assert!(bundled.image == missing.image);
}

#[test]
fn the_settings_page_covers_the_middle_of_the_grid() {
    let window = resized("960x720", "1", 12, 27);
    let closed = take_screenshot("settings-page-closed", &window, &[]);
    let open = take_screenshot("settings-page-open", &window, &["--settings-page"]);
    let differs = |x, y| closed.image.get_pixel(x, y) != open.image.get_pixel(x, y);
    let changed = (200..760)
        .flat_map(|x| (150..550).map(move |y| (x, y)))
        .filter(|(x, y)| differs(*x, *y))
        .count();
    assert!(changed > 20_000, "only {changed} pixels changed");
}
