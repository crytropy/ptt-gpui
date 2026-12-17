use std::collections::HashSet;
use std::time::Duration;

use bbs_app::paint_plan::has_blinking_text;
use bbs_app::performance::frame_times::{Frame, FrameTimes};
use bbs_app::performance::scenario::{Scenario, Stage};
use bbs_net::replay::{replay, replay_until};
use bbs_net::test_support::{RecordedPage, login_recording};
use bbs_screen::{COLUMNS, Cell, Glyph, Position, ROWS, ScreenModel};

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
