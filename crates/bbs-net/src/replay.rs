use std::collections::BTreeSet;
use std::time::Duration;

use bbs_codec::Decoder;
use bbs_screen::{ScreenEvent, ScreenModel};

use crate::recording::Recording;
use crate::telnet::TelnetFilter;

#[derive(Debug, Default)]
pub struct Replayed {
    pub model: ScreenModel,
    pub unsupported: BTreeSet<String>,
}

pub fn replay(recording: &Recording) -> Replayed {
    replay_until(recording, Duration::MAX)
}

pub fn replay_until(recording: &Recording, until: Duration) -> Replayed {
    let mut filter = TelnetFilter::new();
    let mut decoder = Decoder::new();
    let mut replayed = Replayed::default();
    for chunk in recording
        .chunks
        .iter()
        .take_while(|chunk| chunk.at <= until)
    {
        for event in decoder.decode(&filter.feed(&chunk.bytes).downstream_data) {
            match event {
                ScreenEvent::Unsupported(sequence) => {
                    replayed.unsupported.insert(sequence);
                }
                event => replayed.model.apply(event),
            }
        }
    }
    replayed
}
