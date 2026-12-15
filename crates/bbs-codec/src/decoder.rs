use bbs_screen::{EraseRange, Position, ScreenEvent, Style};

use crate::{big5_uao, style};

const ESCAPE: u8 = 0x1B;
const CANCEL: u8 = 0x18;
const SUBSTITUTE: u8 = 0x1A;
const LONGEST_PARAMETERS: usize = 256;

#[derive(Debug, Default)]
enum State {
    #[default]
    Text,
    Trail {
        lead: u8,
    },
    Escape,
    Control {
        parameters: Vec<u8>,
    },
}

#[derive(Debug, Default)]
pub struct Decoder {
    state: State,
    style: Style,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn decode(&mut self, bytes: &[u8]) -> Vec<ScreenEvent> {
        let mut events = Vec::new();
        for byte in bytes {
            self.decode_byte(*byte, &mut events);
        }
        events
    }

    fn decode_byte(&mut self, byte: u8, events: &mut Vec<ScreenEvent>) {
        match std::mem::take(&mut self.state) {
            State::Text => self.decode_text(byte, events),
            State::Trail { lead } => match big5_uao::decode(lead, byte) {
                Some(character) => events.push(self.wide(character)),
                None => {
                    events.push(self.narrow(char::REPLACEMENT_CHARACTER));
                    self.decode_text(byte, events);
                }
            },
            sequence => self.decode_sequence(sequence, byte, events),
        }
    }

    fn decode_text(&mut self, byte: u8, events: &mut Vec<ScreenEvent>) {
        match byte {
            ESCAPE => self.state = State::Escape,
            0x20..=0x7E => events.push(self.narrow(char::from(byte))),
            0x00..=0x1F | 0x7F => events.extend(control_character(byte)),
            lead if big5_uao::is_lead(lead) => self.state = State::Trail { lead },
            _ => events.push(self.narrow(char::REPLACEMENT_CHARACTER)),
        }
    }

    fn decode_sequence(&mut self, sequence: State, byte: u8, events: &mut Vec<ScreenEvent>) {
        match (sequence, byte) {
            (_, ESCAPE) => self.state = State::Escape,
            (_, CANCEL | SUBSTITUTE) => {}
            (_, 0x80..) => self.decode_text(byte, events),
            (sequence, 0x00..=0x1F | 0x7F) => {
                events.extend(control_character(byte));
                self.state = sequence;
            }
            (State::Escape, b'[') => {
                self.state = State::Control {
                    parameters: Vec::new(),
                };
            }
            (State::Escape, 0x20..=0x2F) => self.state = State::Escape,
            (State::Control { mut parameters }, 0x20..=0x3F) => {
                if parameters.len() < LONGEST_PARAMETERS {
                    parameters.push(byte);
                }
                self.state = State::Control { parameters };
            }
            (State::Control { parameters }, _) => {
                if let Some(numbers) = parse_numbers(&parameters) {
                    if byte == b'm' {
                        style::select(&mut self.style, &numbers);
                    } else {
                        events.extend(control_sequence(byte, &numbers));
                    }
                }
            }
            _ => {}
        }
    }

    fn narrow(&self, character: char) -> ScreenEvent {
        ScreenEvent::PrintNarrow {
            character,
            style: self.style,
        }
    }

    fn wide(&self, character: char) -> ScreenEvent {
        ScreenEvent::PrintWide {
            character,
            left_style: self.style,
            right_style: self.style,
        }
    }
}

fn control_character(byte: u8) -> Option<ScreenEvent> {
    match byte {
        0x08 => Some(ScreenEvent::MoveLeft(1)),
        b'\t' => Some(ScreenEvent::Tab),
        b'\n' => Some(ScreenEvent::LineFeed),
        b'\r' => Some(ScreenEvent::CarriageReturn),
        _ => None,
    }
}

fn parse_numbers(parameters: &[u8]) -> Option<Vec<usize>> {
    parameters
        .split(|byte| *byte == b';')
        .map(|digits| {
            digits.iter().try_fold(0usize, |number, byte| {
                let digit = byte.is_ascii_digit().then(|| usize::from(byte - b'0'))?;
                Some(number.saturating_mul(10).saturating_add(digit))
            })
        })
        .collect()
}

fn control_sequence(final_byte: u8, numbers: &[usize]) -> Option<ScreenEvent> {
    let count = |index: usize| numbers.get(index).copied().unwrap_or(0).max(1);
    match final_byte {
        b'A' => Some(ScreenEvent::MoveUp(count(0))),
        b'B' => Some(ScreenEvent::MoveDown(count(0))),
        b'C' => Some(ScreenEvent::MoveRight(count(0))),
        b'D' => Some(ScreenEvent::MoveLeft(count(0))),
        b'H' | b'f' => Some(ScreenEvent::MoveTo(Position {
            row: count(0) - 1,
            column: count(1) - 1,
        })),
        b'J' => erase_range(numbers).map(ScreenEvent::EraseInScreen),
        b'K' => erase_range(numbers).map(ScreenEvent::EraseInLine),
        _ => None,
    }
}

fn erase_range(numbers: &[usize]) -> Option<EraseRange> {
    match numbers {
        [0, ..] => Some(EraseRange::CursorToEnd),
        [1, ..] => Some(EraseRange::StartToCursor),
        [2, ..] => Some(EraseRange::Everything),
        _ => None,
    }
}
