use std::collections::HashSet;
use std::time::Duration;

use bbs_app::paint_plan::has_blinking_text;
use bbs_app::performance::frame_times::{Frame, FrameTimes};
use bbs_app::performance::placement::{Area, WindowSizes, off_every_screen};
use bbs_app::performance::scenario::{Scenario, Stage};
use bbs_net::replay::{replay, replay_until};
use bbs_net::test_support::{RecordedPage, login_recording};
use bbs_screen::{COLUMNS, Cell, Glyph, Position, ROWS, ScreenModel};

const SPACE_AROUND_SCREENS: i32 = 200;

fn frames(work_and_start: &[(f64, f64)]) -> Vec<Frame> {
    let millis = |value: f64| Duration::from_secs_f64(value / 1000.0);
    work_and_start
        .iter()
        .map(|(work, started)| Frame {
            work: millis(*work),
            started: millis(*started),
        })
        .collect()
}

#[test]
fn frames_on_every_refresh_of_a_60_hz_display_run_at_60_fps() {
    let steady: Vec<_> = (0..61)
        .map(|index| (4.0, f64::from(index) * 16.667))
        .collect();
    let times = FrameTimes::of(&frames(&steady)).unwrap();
    assert_eq!(times.frames_per_second.round(), 60.0);
    assert_eq!((times.dropped, times.over_one_frame), (0, 0));
}

#[test]
fn a_gap_counts_the_frames_missing_from_60_fps() {
    let late = [(4.0, 0.0), (40.0, 50.0), (4.0, 66.7), (4.0, 100.0)];
    let times = FrameTimes::of(&frames(&late)).unwrap();
    assert_eq!(times.dropped, 3);
    assert_eq!(times.over_one_frame, 1);
}

#[test]
fn a_faster_display_may_skip_a_refresh_without_dropping_below_60_fps() {
    let skipping = [(2.0, 0.0), (2.0, 6.9), (2.0, 20.8), (2.0, 27.8)];
    let times = FrameTimes::of(&frames(&skipping)).unwrap();
    assert_eq!(times.dropped, 0);
}

#[test]
fn work_is_summed_up_by_its_median_99th_percentile_and_slowest() {
    let growing: Vec<_> = (1..=101)
        .rev()
        .map(|index| (f64::from(index), f64::from(101 - index) * 16.667))
        .collect();
    let times = FrameTimes::of(&frames(&growing)).unwrap();
    let millis = |time: Duration| time.as_millis();
    assert_eq!(millis(times.median), 51);
    assert_eq!(millis(times.percentile_99), 100);
    assert_eq!(millis(times.slowest), 101);
    assert_eq!(times.over_one_frame, 85);
}

#[test]
fn the_99th_percentile_of_a_few_frames_is_the_slowest() {
    let times = FrameTimes::of(&frames(&[(6.0, 0.0), (19.0, 16.7)])).unwrap();
    assert_eq!(times.percentile_99, times.slowest);
}

#[test]
fn one_frame_has_no_frame_rate() {
    assert!(FrameTimes::of(&frames(&[(4.0, 0.0)])).is_none());
}

fn cells(page: &ScreenModel) -> Vec<Cell> {
    (0..ROWS)
        .flat_map(|row| (0..COLUMNS).map(move |column| Position { row, column }))
        .map(|position| page.cell(position))
        .collect()
}

fn pages_of(scenario: &Scenario) -> Vec<ScreenModel> {
    let mut stage = Stage::default();
    scenario
        .steps
        .iter()
        .chain(&scenario.steps)
        .map(|step| {
            stage.play(step);
            stage.page.clone()
        })
        .collect()
}

fn cells_that_differ(one: &ScreenModel, other: &ScreenModel) -> usize {
    let pairs = cells(one).into_iter().zip(cells(other));
    pairs.filter(|(a, b)| a != b).count()
}

fn fewest_cells_changed_by_a_frame(pages: &[ScreenModel]) -> usize {
    let changes = pages.windows(2);
    let changes = changes.map(|pair| cells_that_differ(&pair[0], &pair[1]));
    changes.min().unwrap()
}

fn shows(pages: &[ScreenModel], page: RecordedPage) -> bool {
    pages
        .iter()
        .any(|shown| shown.snapshot() == page.snapshot())
}

#[test]
fn paging_goes_through_the_recorded_pages() {
    let pages = pages_of(&Scenario::paging());
    assert!(pages.len() >= 2 * 25);
    assert!(fewest_cells_changed_by_a_frame(&pages) > 400);
    for page in [
        RecordedPage::MAIN_MENU,
        RecordedPage::BOARD_LIST,
        RecordedPage::GOSSIPING_ARTICLE,
    ] {
        assert!(shows(&pages, page), "{}", page.name);
    }
    let end = replay(&login_recording()).model.snapshot();
    assert_eq!(pages.last().unwrap().snapshot(), end);
}

#[test]
fn recorded_art_changes_the_whole_page_between_two_recorded_pages() {
    let pages = pages_of(&Scenario::recorded_art());
    assert!(fewest_cells_changed_by_a_frame(&pages) > 1000);
    for (shown, page) in pages.iter().zip([
        RecordedPage::GOSSIPING_ENTRY_ART,
        RecordedPage::C_CHAT_ENTRY_ART,
    ]) {
        let recorded = replay_until(&login_recording(), page.at).model;
        let left_over_from_the_page_before = cells_that_differ(shown, &recorded);
        assert!(left_over_from_the_page_before < 100, "{}", page.name);
    }
}

#[test]
fn dense_art_gives_both_halves_of_every_character_their_own_color_in_every_frame() {
    let pages = pages_of(&Scenario::dense_art());
    assert!(fewest_cells_changed_by_a_frame(&pages) >= COLUMNS * (ROWS - 1));
    for page in &pages {
        for pair in cells(page)[..COLUMNS * (ROWS - 1)].chunks(2) {
            assert!(matches!(pair[0].glyph, Glyph::WideLeft(_)));
            assert_ne!(
                pair[0].style.visible_foreground(),
                pair[1].style.visible_foreground()
            );
        }
    }
}

#[test]
fn blinking_fills_the_page_with_text_that_blinks_and_changes() {
    let pages = pages_of(&Scenario::blinking());
    assert!(pages.iter().all(has_blinking_text));
    assert!(fewest_cells_changed_by_a_frame(&pages) > 1000);
}

#[test]
fn every_step_of_zooming_changes_the_window_size() {
    let sizes: Vec<_> = Scenario::zooming()
        .steps
        .iter()
        .map(|step| step.window_size.unwrap())
        .collect();
    assert!(
        sizes
            .iter()
            .zip(sizes.iter().cycle().skip(1))
            .all(|(a, b)| a != b)
    );
    assert!(
        pages_of(&Scenario::zooming())
            .iter()
            .all(|page| page.snapshot() == RecordedPage::BOARD_LIST.snapshot())
    );
}

#[test]
fn new_characters_never_come_back_in_the_same_run() {
    let scenario = Scenario::new_characters();
    let pages = pages_of(&scenario);
    let mut seen = HashSet::new();
    for page in &pages[..scenario.steps.len()] {
        let characters: Vec<_> = cells(page)
            .into_iter()
            .filter_map(|cell| match cell.glyph {
                Glyph::WideLeft(character) => Some(character),
                _ => None,
            })
            .collect();
        assert_eq!(characters.len(), COLUMNS / 2 * (ROWS - 1));
        assert!(
            characters
                .into_iter()
                .all(|character| seen.insert(character))
        );
    }
    assert_eq!(scenario.passes, 1);
    assert!(seen.len() > 10_000);
}

fn window_at((left, top): (i32, i32), (width, height): (i32, i32)) -> Area {
    Area {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn screen(left: i32, top: i32, width: i32, height: i32) -> Area {
    window_at((left, top), (width, height))
}

fn overlaps(one: Area, other: Area) -> bool {
    one.left < other.right
        && other.left < one.right
        && one.top < other.bottom
        && other.top < one.bottom
}

fn distance(one: Area, other: Area) -> f64 {
    let dx = (other.left - one.right).max(one.left - other.right).max(0);
    let dy = (other.top - one.bottom).max(one.top - other.bottom).max(0);
    f64::from(dx).hypot(f64::from(dy))
}

fn with_space_around(area: Area) -> Area {
    Area {
        left: area.left - SPACE_AROUND_SCREENS,
        top: area.top - SPACE_AROUND_SCREENS,
        right: area.right + SPACE_AROUND_SCREENS,
        bottom: area.bottom + SPACE_AROUND_SCREENS,
    }
}

fn sizes_at(scale: f32) -> WindowSizes<i32> {
    let frame = (16, 39);
    Scenario::window_sizes(&Scenario::all()).map(|(width, height)| {
        (
            (width * scale) as i32 + frame.0,
            (height * scale) as i32 + frame.1,
        )
    })
}

fn assert_placed_off_every_screen_nearest_the_primary(primary: Area, others: &[Area]) {
    for scale in [1.0, 2.0] {
        assert_placed_at_scale(scale, primary, others);
    }
}

fn assert_placed_at_scale(scale: f32, primary: Area, others: &[Area]) {
    let sizes = sizes_at(scale);
    let origin = off_every_screen(primary, others, sizes).expect("a place off the screens");
    for size in [sizes.smallest, sizes.largest] {
        let window = window_at(origin, size);
        for screen in std::iter::once(&primary).chain(others) {
            assert!(
                !overlaps(window, with_space_around(*screen)),
                "{window:?} leaves too little space around {screen:?}"
            );
        }
        for other in others {
            assert!(
                distance(window, primary) < distance(window, *other),
                "{window:?} is nearer {other:?} than the primary screen"
            );
        }
    }
}

#[test]
fn only_zooming_resizes_the_window() {
    let resizing: Vec<_> = Scenario::all()
        .into_iter()
        .filter(Scenario::resizes_the_window)
        .map(|scenario| scenario.name)
        .collect();
    assert_eq!(resizing, ["zooming"]);
}

#[test]
fn the_window_sizes_go_from_the_narrowest_to_the_widest_zoom() {
    let sizes = Scenario::window_sizes(&Scenario::all());
    assert_eq!(sizes.smallest, (640.0, 480.0));
    assert_eq!(sizes.largest, (1280.0, 960.0));
}

#[test]
fn the_window_goes_next_to_a_single_screen_without_covering_it() {
    let primary = screen(0, 0, 3840, 2160);
    assert_placed_off_every_screen_nearest_the_primary(primary, &[]);
    let sizes = sizes_at(2.0);
    let origin = off_every_screen(primary, &[], sizes).unwrap();
    for size in [sizes.smallest, sizes.largest] {
        assert!(distance(window_at(origin, size), primary) < 1000.0);
    }
}

#[test]
fn the_window_stays_off_two_screens_side_by_side_and_nearest_the_primary() {
    let primary = screen(0, 0, 2560, 1440);
    for other in [screen(2560, 0, 1920, 1080), screen(-1920, 0, 1920, 1080)] {
        assert_placed_off_every_screen_nearest_the_primary(primary, &[other]);
    }
}

#[test]
fn the_window_stays_off_two_screens_one_above_the_other_and_nearest_the_primary() {
    let primary = screen(0, 0, 2560, 1440);
    for other in [screen(0, 1440, 2560, 1440), screen(320, -1080, 1920, 1080)] {
        assert_placed_off_every_screen_nearest_the_primary(primary, &[other]);
    }
}

#[test]
fn the_window_leaves_space_around_a_screen_that_sticks_out_past_the_primary() {
    let primary = screen(0, 0, 1920, 1080);
    let just_right_of_aligned = screen(10, 1080, 1920, 1080);
    assert_placed_off_every_screen_nearest_the_primary(primary, &[just_right_of_aligned]);
}

#[test]
fn the_window_stays_off_screens_at_negative_positions_left_of_and_above_the_primary() {
    assert_placed_off_every_screen_nearest_the_primary(
        screen(0, 0, 1920, 1080),
        &[
            screen(-2560, -360, 2560, 1440),
            screen(0, -1080, 1920, 1080),
            screen(-2560, -1800, 2560, 1440),
        ],
    );
}

#[test]
fn the_window_stays_nearest_the_primary_at_its_smallest_too() {
    assert_placed_off_every_screen_nearest_the_primary(
        screen(0, 0, 1920, 1080),
        &[
            screen(2400, 500, 1920, 1080),
            screen(-2700, -1700, 1920, 1080),
        ],
    );
}

#[test]
fn no_place_is_found_when_other_screens_surround_the_primary() {
    let primary = screen(0, 0, 1920, 1080);
    let others = [
        screen(-1920, 0, 1920, 1080),
        screen(1920, 0, 1920, 1080),
        screen(0, -1080, 1920, 1080),
        screen(0, 1080, 1920, 1080),
    ];
    assert_eq!(off_every_screen(primary, &others, sizes_at(2.0)), None);
}
