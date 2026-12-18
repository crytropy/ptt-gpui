use bbs_screen::{EraseRange, Position, ROWS, ScreenEvent, Style};

use crate::{Encoding, big5_uao, style, utf8};

const ESCAPE_BYTE: u8 = 0x1B;
const CANCEL_BYTE: u8 = 0x18;
const SUBSTITUTE_BYTE: u8 = 0x1A;
const LONGEST_SEQUENCE: usize = 256;

#[derive(Debug, Default)]
enum State {
    #[default]
    Text,
    InSequence(Sequence),
}

#[derive(Debug)]
enum Sequence {
    Escape { intermediates: Vec<u8> },
    Control { parameters: Vec<u8> },
}

impl Sequence {
    fn start() -> Self {
        Self::Escape {
            intermediates: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct HeldLead {
    bytes: Vec<u8>,
    style: Style,
}

enum Continued {
    Printed(ScreenEvent),
    Waiting,
    NotPart,
}

#[derive(Debug, Default)]
pub struct Decoder {
    encoding: Encoding,
    state: State,
    style: Style,
    held_lead: Option<HeldLead>,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_encoding(encoding: Encoding) -> Self {
        Self {
            encoding,
            ..Self::default()
        }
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
            State::InSequence(sequence) => self.decode_sequence(sequence, byte, events),
        }
    }

    fn decode_text(&mut self, byte: u8, events: &mut Vec<ScreenEvent>) {
        if byte == ESCAPE_BYTE {
            self.state = State::InSequence(Sequence::start());
            return;
        }
        match self.continue_held_lead(byte) {
            Continued::Printed(event) => {
                events.push(event);
                return;
            }
            Continued::Waiting => return,
            Continued::NotPart => self.give_up_held_lead(events),
        }
        match byte {
            0x20..=0x7E => events.push(self.narrow(char::from(byte))),
            0x00..=0x1F | 0x7F => events.push(control_character(byte)),
            lead if self.is_lead(lead) => {
                self.held_lead = Some(HeldLead {
                    bytes: vec![lead],
                    style: self.style,
                });
            }
            _ => events.push(self.narrow(char::REPLACEMENT_CHARACTER)),
        }
    }

    fn is_lead(&self, byte: u8) -> bool {
        match self.encoding {
            Encoding::Big5Uao => big5_uao::is_lead(byte),
            Encoding::Utf8 => utf8::length_from_lead(byte).is_some(),
        }
    }

    fn continue_held_lead(&mut self, byte: u8) -> Continued {
        let Some(lead) = self.held_lead.as_mut() else {
            return Continued::NotPart;
        };
        let character = match self.encoding {
            Encoding::Big5Uao => match big5_uao::decode(lead.bytes[0], byte) {
                Some(character) => Ok(character),
                None => return Continued::NotPart,
            },
            Encoding::Utf8 => {
                if !utf8::is_continuation(byte) {
                    return Continued::NotPart;
                }
                lead.bytes.push(byte);
                if Some(lead.bytes.len()) != utf8::length_from_lead(lead.bytes[0]) {
                    return Continued::Waiting;
                }
                utf8::decode(&lead.bytes).ok_or(char::REPLACEMENT_CHARACTER)
            }
        };
        let lead = self.held_lead.take().expect("a lead byte is held");
        Continued::Printed(match (character, self.encoding) {
            (Ok(character), Encoding::Big5Uao) => ScreenEvent::PrintWide {
                character,
                left_style: lead.style,
                right_style: self.style,
            },
            (Ok(character), Encoding::Utf8) => match utf8::cells(character) {
                Some(2) => ScreenEvent::PrintWide {
                    character,
                    left_style: lead.style,
                    right_style: self.style,
                },
                Some(_) => ScreenEvent::PrintNarrow {
                    character,
                    style: lead.style,
                },
                None => ScreenEvent::Unsupported(format!("U+{:04X}", u32::from(character))),
            },
            (Err(replacement), _) => ScreenEvent::PrintNarrow {
                character: replacement,
                style: lead.style,
            },
        })
    }

    fn decode_sequence(&mut self, sequence: Sequence, byte: u8, events: &mut Vec<ScreenEvent>) {
        match (sequence, byte) {
            (_, ESCAPE_BYTE) => {
                self.give_up_held_lead(events);
                self.state = State::InSequence(Sequence::start());
            }
            (_, CANCEL_BYTE | SUBSTITUTE_BYTE) => self.give_up_held_lead(events),
            (_, 0x80..) => {
                self.give_up_held_lead(events);
                self.decode_text(byte, events);
            }
            (sequence, 0x00..=0x1F | 0x7F) => {
                self.give_up_held_lead(events);
                events.push(control_character(byte));
                self.state = State::InSequence(sequence);
            }
            (Sequence::Escape { intermediates }, b'[') if intermediates.is_empty() => {
                self.state = State::InSequence(Sequence::Control {
                    parameters: Vec::new(),
                });
            }
            (Sequence::Escape { mut intermediates }, 0x20..=0x2F) => {
                collect(&mut intermediates, byte);
                self.state = State::InSequence(Sequence::Escape { intermediates });
            }
            (Sequence::Escape { intermediates }, _) => {
                self.give_up_held_lead(events);
                events.push(match (intermediates.as_slice(), byte) {
                    ([], b'M') => ScreenEvent::ReverseLineFeed,
                    _ => unsupported("ESC", &intermediates, byte),
                });
            }
            (Sequence::Control { mut parameters }, 0x20..=0x3F) => {
                collect(&mut parameters, byte);
                self.state = State::InSequence(Sequence::Control { parameters });
            }
            (Sequence::Control { parameters }, _) => match (byte, parse_numbers(&parameters)) {
                (b'm', Some(numbers)) => {
                    let unsupported_codes = style::select(&mut self.style, &numbers);
                    events.extend(
                        unsupported_codes
                            .iter()
                            .map(|code| unsupported("ESC[", code.to_string().as_bytes(), byte)),
                    );
                }
                (_, numbers) => {
                    self.give_up_held_lead(events);
                    let event = match numbers {
                        Some(numbers) => control_sequence(byte, &numbers),
                        None => private_sequence(byte, &parameters),
                    };
                    events.push(event.unwrap_or_else(|| unsupported("ESC[", &parameters, byte)));
                }
            },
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

fn collect(sequence: &mut Vec<u8>, byte: u8) {
    if sequence.len() < LONGEST_SEQUENCE {
        sequence.push(byte);
    }
}

fn unsupported(introducer: &str, middle: &[u8], final_byte: u8) -> ScreenEvent {
    let middle = String::from_utf8_lossy(middle);
    let final_character = char::from(final_byte);
    ScreenEvent::Unsupported(format!("{introducer}{middle}{final_character}"))
}

fn control_character(byte: u8) -> ScreenEvent {
    match byte {
        0x08 => ScreenEvent::MoveLeft(1),
        b'\t' => ScreenEvent::Tab,
        b'\n' => ScreenEvent::LineFeed,
        b'\r' => ScreenEvent::CarriageReturn,
        _ => ScreenEvent::Unsupported(format!("^{}", char::from(byte ^ 0x40))),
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
