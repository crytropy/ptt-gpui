use std::time::Duration;

pub const ONE_FRAME_AT_60_FPS: Duration = Duration::from_nanos(16_666_667);

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub work: Duration,
    pub submitted: Duration,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameTimes {
    pub frames_per_second: f64,
    pub dropped: usize,
    pub median: Duration,
    pub percentile_99: Duration,
    pub slowest: Duration,
    pub over_one_frame: usize,
}

impl FrameTimes {
    pub fn of(frames: &[Frame]) -> Option<Self> {
        let (first, last) = (frames.first()?, frames.last()?);
        let shown_for = last.submitted.checked_sub(first.submitted)?;
        if shown_for.is_zero() {
            return None;
        }
        let mut work: Vec<_> = frames.iter().map(|frame| frame.work).collect();
        work.sort();
        let percentile = |percent: usize| work[(work.len() - 1) * percent / 100];
        Some(Self {
            frames_per_second: (frames.len() - 1) as f64 / shown_for.as_secs_f64(),
            dropped: frames
                .windows(2)
                .map(|pair| frames_missing_between(pair[0].submitted, pair[1].submitted))
                .sum(),
            median: percentile(50),
            percentile_99: percentile(99),
            slowest: percentile(100),
            over_one_frame: work
                .iter()
                .filter(|work| **work > ONE_FRAME_AT_60_FPS)
                .count(),
        })
    }
}

fn frames_missing_between(earlier: Duration, later: Duration) -> usize {
    let frames = later
        .saturating_sub(earlier)
        .div_duration_f64(ONE_FRAME_AT_60_FPS);
    (frames.round() as usize).saturating_sub(1)
}
