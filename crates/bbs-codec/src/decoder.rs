use bbs_screen::{EraseRange, Position, ROWS, ScreenEvent, Style};

use crate::{big5_uao, style};

const ESCAPE: u8 = 0x1B;
const CANCEL: u8 = 0x18;
const SUBSTITUTE: u8 = 0x1A;
const LONGEST_PARAMETERS: usize = 256;

#[derive(Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Text,
    Escape {
        has_intermediate: bool,
    },
    Control {
        parameters: Vec<u8>,
    },
}

impl State {
    const ESCAPE: State = State::Escape {
        has_intermediate: false,
    };
}

#[derive(Debug)]
struct HeldLead {
    byte: u8,
    style: Style,
}

#[derive(Debug, Default)]
pub struct Decoder {
    state: State,
    style: Style,
    held_lead: Option<HeldLead>,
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
            sequence => self.decode_sequence(sequence, byte, events),
        }
    }

    fn decode_text(&mut self, byte: u8, events: &mut Vec<ScreenEvent>) {
        if byte == ESCAPE {
            self.state = State::ESCAPE;
            return;
        }
        if let Some(lead) = &self.held_lead
            && let Some(character) = big5_uao::decode(lead.byte, byte)
        {
            events.push(ScreenEvent::PrintWide {
                character,
                left_style: lead.style,
                right_style: self.style,
            });
            self.held_lead = None;
            return;
        }
        self.give_up_held_lead(events);
        match byte {
            0x20..=0x7E => events.push(self.narrow(char::from(byte))),
            0x00..=0x1F | 0x7F => events.extend(control_character(byte)),
            lead if big5_uao::is_lead(lead) => {
                self.held_lead = Some(HeldLead {
                    byte: lead,
                    style: self.style,
                });
            }
            _ => events.push(self.narrow(char::REPLACEMENT_CHARACTER)),
        }
    }

    fn decode_sequence(&mut self, sequence: State, byte: u8, events: &mut Vec<ScreenEvent>) {
        match (sequence, byte) {
            (_, ESCAPE) => {
                self.give_up_held_lead(events);
                self.state = State::ESCAPE;
            }
            (_, CANCEL | SUBSTITUTE) => self.give_up_held_lead(events),
            (_, 0x80..) => {
                self.give_up_held_lead(events);
                self.decode_text(byte, events);
            }
            (sequence, 0x00..=0x1F | 0x7F) => {
                self.give_up_held_lead(events);
                events.extend(control_character(byte));
                self.state = sequence;
            }
            (State::ESCAPE, b'[') => {
                self.state = State::Control {
                    parameters: Vec::new(),
                };
            }
            (State::Escape { .. }, 0x20..=0x2F) => {
                self.state = State::Escape {
                    has_intermediate: true,
                };
            }
            (State::ESCAPE, b'M') => {
                self.give_up_held_lead(events);
                events.push(ScreenEvent::ReverseLineFeed);
            }
            (State::Control { mut parameters }, 0x20..=0x3F) => {
                if parameters.len() < LONGEST_PARAMETERS {
                    parameters.push(byte);
                }
                self.state = State::Control { parameters };
            }
            (State::Control { parameters }, _) => match (byte, parse_numbers(&parameters)) {
                (b'm', Some(numbers)) => style::select(&mut self.style, &numbers),
                (_, Some(numbers)) => {
                    self.give_up_held_lead(events);
                    events.extend(control_sequence(byte, &numbers));
                }
                (_, None) => {
                    self.give_up_held_lead(events);
                    events.extend(private_sequence(byte, &parameters));
                }
            },
            _ => self.give_up_held_lead(events),
        }
    }

    fn give_up_held_lead(&mut self, events: &mut Vec<ScreenEvent>) {
        events.extend(self.held_lead.take().map(|lead| ScreenEvent::PrintNarrow {
            character: char::REPLACEMENT_CHARACTER,
            style: lead.style,
        }));
    }

    fn narrow(&self, character: char) -> ScreenEvent {
        ScreenEvent::PrintNarrow {
            character,
            style: self.style,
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
        b'r' => Some(ScreenEvent::SetScrollRegion {
            top: count(0) - 1,
            bottom: match numbers.get(1) {
                None | Some(0) => ROWS - 1,
                Some(bottom) => bottom - 1,
            },
        }),
        b'J' => erase_range(numbers).map(ScreenEvent::EraseInScreen),
        b'K' => erase_range(numbers).map(ScreenEvent::EraseInLine),
        _ => None,
    }
}

fn private_sequence(final_byte: u8, parameters: &[u8]) -> Option<ScreenEvent> {
    match (parameters, final_byte) {
        (b"?7", b'h') => Some(ScreenEvent::SetWrapping(true)),
        (b"?7", b'l') => Some(ScreenEvent::SetWrapping(false)),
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
