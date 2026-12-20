use std::{ops::RangeInclusive, time::Duration};

use bbs_codec::Decoder;
use bbs_net::{recording::Recording, telnet::TelnetFilter};
use bbs_screen::{COLUMNS, ROWS, ScreenEvent, ScreenModel};

use crate::{
    grid_view::{INITIAL_HEIGHT, INITIAL_WIDTH},
    performance::placement::WindowSizes,
};

const LOGIN_RECORDING: &str = include_str!("../../../../recordings/ptt-login.masked.rec");
const ART_AT: [u64; 2] = [15336, 25788];
const BOARD_LIST_AT: u64 = 14493;
const SMALLEST_NEW_PAGE: usize = 500;
const ENOUGH_FRAMES: usize = 600;
const ROWS_TO_FILL: usize = ROWS - 1;
const WIDE_CHARACTERS_PER_ROW: usize = COLUMNS / 2;
const WIDE_CHARACTERS_PER_PAGE: usize = ROWS_TO_FILL * WIDE_CHARACTERS_PER_ROW;

const ZOOM_STEPS: u16 = 80;
const NARROWEST_ZOOM: f32 = INITIAL_WIDTH * 2.0 / 3.0;
const ZOOM_STEP: f32 = 8.0;

pub struct Step {
    pub bytes: Vec<u8>,
    pub window_size: Option<(f32, f32)>,
}

impl Step {
    fn receiving(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            window_size: None,
        }
    }
}

pub struct Scenario {
    pub name: &'static str,
    pub steps: Vec<Step>,
    pub passes: usize,
}

#[derive(Default)]
pub struct Stage {
    pub page: ScreenModel,
    decoder: Decoder,
}

impl Stage {
    pub fn play(&mut self, step: &Step) {
        for event in self.decoder.decode(&step.bytes) {
            if !matches!(event, ScreenEvent::Unsupported(_)) {
                self.page.apply(event);
            }
        }
    }
}

impl Scenario {
    pub fn all() -> [Self; 6] {
        [
            Self::paging(),
            Self::recorded_art(),
            Self::dense_art(),
            Self::blinking(),
            Self::zooming(),
            Self::new_characters(),
        ]
    }

    pub fn window_sizes(scenarios: &[Self]) -> WindowSizes<f32> {
        let initial = (INITIAL_WIDTH, INITIAL_HEIGHT);
        let sizes = scenarios
            .iter()
            .flat_map(|scenario| &scenario.steps)
            .filter_map(|step| step.window_size);
        let start = WindowSizes {
            smallest: initial,
            largest: initial,
        };
        sizes.fold(start, |sizes, (width, height)| WindowSizes {
            smallest: (sizes.smallest.0.min(width), sizes.smallest.1.min(height)),
            largest: (sizes.largest.0.max(width), sizes.largest.1.max(height)),
        })
    }

    pub fn resizes_the_window(&self) -> bool {
        self.steps.iter().any(|step| step.window_size.is_some())
    }

    fn repeated(name: &'static str, steps: Vec<Step>) -> Self {
        Self {
            name,
            passes: ENOUGH_FRAMES.div_ceil(steps.len()),
            steps,
        }
    }

    pub fn paging() -> Self {
        let mut pages = Vec::new();
        let mut received = Vec::new();
        for (at, bytes) in recorded_packets() {
            let art_goes_on = ART_AT.contains(&at);
            let is_new_page = bytes.len() >= SMALLEST_NEW_PAGE && !art_goes_on;
            received.extend(bytes);
            if is_new_page {
                pages.push(Step::receiving(std::mem::take(&mut received)));
            }
        }
        Self::repeated("paging", pages)
    }

    pub fn recorded_art() -> Self {
        let art = ART_AT.map(|at| Step::receiving(received(at..=at)));
        Self::repeated("recorded ANSI art", art.into())
    }

    pub fn dense_art() -> Self {
        let characters = ['中', '◢', '█', '◣', '文', '▄', '╬', '字'].map(big5);
        let frames = (0..8)
            .map(|frame| {
                full_page(|index| {
                    let character = characters[index % characters.len()];
                    let left = (index + frame) % 8;
                    let right = (left + 3) % 8;
                    let mut bytes = format!("\x1b[0;1;3{left};4{right}m").into_bytes();
                    bytes.push(character[0]);
                    bytes.extend(format!("\x1b[3{right};4{left}m").bytes());
                    bytes.push(character[1]);
                    bytes
                })
            })
            .collect();
        Self::repeated("dense ANSI art, every character in two colors", frames)
    }

    pub fn blinking() -> Self {
        let characters: Vec<_> = "閃爍的文字每一幀都在換位置".chars().map(big5).collect();
        let frames = (0..characters.len())
            .map(|frame| {
                full_page(|index| {
                    let mut bytes = format!("\x1b[0;5;3{}m", 1 + index / 5 % 7).into_bytes();
                    bytes.extend(characters[(index + frame) % characters.len()]);
                    bytes
                })
            })
            .collect();
        Self::repeated("blinking", frames)
    }

    pub fn zooming() -> Self {
        let widths = (0..ZOOM_STEPS).chain((1..=ZOOM_STEPS).rev());
        let steps = widths
            .enumerate()
            .map(|(index, step)| {
                let width = NARROWEST_ZOOM + f32::from(step) * ZOOM_STEP;
                Step {
                    bytes: if index == 0 {
                        received(0..=BOARD_LIST_AT)
                    } else {
                        Vec::new()
                    },
                    window_size: Some((width, width * INITIAL_HEIGHT / INITIAL_WIDTH)),
                }
            })
            .collect();
        Self::repeated("zooming", steps)
    }

    pub fn new_characters() -> Self {
        let common = 0xa4..=0xc5;
        let less_common = 0xc9..=0xf8;
        let trails = || (0x40..=0x7e).chain(0xa1..=0xfe);
        let characters: Vec<[u8; 2]> = common
            .chain(less_common)
            .flat_map(|lead| trails().map(move |trail| [lead, trail]))
            .collect();
        let steps = characters
            .as_chunks::<WIDE_CHARACTERS_PER_PAGE>()
            .0
            .iter()
            .map(|page| full_page(|index| page[index].to_vec()))
            .collect();
        Self {
            name: "new characters only",
            steps,
            passes: 1,
        }
    }
}

fn recorded_packets() -> Vec<(u64, Vec<u8>)> {
    let recording = Recording::parse(LOGIN_RECORDING).expect("the recording is readable");
    let mut filter = TelnetFilter::new();
    recording
        .chunks_until(Duration::MAX)
        .map(|chunk| {
            let bytes = filter.feed(&chunk.bytes).downstream_data;
            (chunk.at.as_millis() as u64, bytes)
        })
        .collect()
}

fn received(times: RangeInclusive<u64>) -> Vec<u8> {
    recorded_packets()
        .into_iter()
        .filter(|(at, _)| times.contains(at))
        .flat_map(|(_, bytes)| bytes)
        .collect()
}

fn big5(character: char) -> [u8; 2] {
    bbs_codec::encode(&character.to_string())
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .expect("a two-byte character")
}

fn full_page(mut bytes_of: impl FnMut(usize) -> Vec<u8>) -> Step {
    let mut bytes = Vec::new();
    for row in 0..ROWS_TO_FILL {
        bytes.extend(format!("\x1b[{};1H", row + 1).bytes());
        for column in 0..WIDE_CHARACTERS_PER_ROW {
            bytes.extend(bytes_of(row * WIDE_CHARACTERS_PER_ROW + column));
        }
    }
    Step::receiving(bytes)
}
