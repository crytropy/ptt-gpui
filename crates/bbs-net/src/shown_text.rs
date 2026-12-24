use crate::telnet::TelnetFilter;

const BACKSPACE: u8 = 0x08;
const CANCEL: u8 = 0x18;
const SUBSTITUTE: u8 = 0x1A;
const ESCAPE: u8 = 0x1B;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ShownByte {
    pub at: usize,
    pub byte: u8,
    pub starts_character: bool,
    pub ends_character: bool,
}

impl ShownByte {
    pub fn is_right_before(&self, next: &Self) -> bool {
        self.at + 1 == next.at
    }
}

#[derive(Debug)]
pub(crate) struct Passage {
    pub bytes: Vec<ShownByte>,
    pub in_shown_text: bool,
}

pub(crate) fn passages(stream: &[u8]) -> Vec<Passage> {
    let mut filter = TelnetFilter::new();
    let mut reader = Reader::default();
    for (at, &byte) in stream.iter().enumerate() {
        for byte in filter.feed(&[byte]).downstream_data {
            reader.read(at, byte);
        }
    }
    reader.finish()
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Text,
    Escape,
    EscapeWithIntermediates,
    ControlSequence,
    PrivateControlSequence,
    IgnoredString {
        interrupted: Line,
    },
}

#[derive(Debug, Default)]
struct Line {
    bytes: Vec<ShownByte>,
    cursor: usize,
    typed_since_backspace: bool,
}

#[derive(Debug, Default)]
struct Reader {
    state: State,
    held_lead: Option<(usize, u8)>,
    line: Line,
    passages: Vec<Passage>,
}

impl Reader {
    fn read(&mut self, at: usize, byte: u8) {
        match (&self.state, byte) {
            (State::Text, ESCAPE) => self.state = State::Escape,
            (State::Text, _) | (State::IgnoredString { .. }, 0x20..=0x7E | 0x80..) => {
                self.read_text(at, byte);
            }
            (State::IgnoredString { .. }, _) => {
                self.finish_string();
                self.read(at, byte);
            }
            (_, ESCAPE) => {
                self.give_up_held_lead();
                self.state = State::Escape;
            }
            (_, CANCEL | SUBSTITUTE) => {
                self.give_up_held_lead();
                self.state = State::Text;
            }
            (_, 0x80..) => {
                self.give_up_held_lead();
                self.state = State::Text;
                self.read_text(at, byte);
            }
            (_, 0x00..=0x1F | 0x7F) => self.read_text(at, byte),
            (State::Escape, b'[') => self.state = State::ControlSequence,
            (State::Escape, b']' | b'P' | b'X' | b'^' | b'_') => self.start_string(),
            (State::Escape | State::EscapeWithIntermediates, 0x20..=0x2F) => {
                self.state = State::EscapeWithIntermediates;
            }
            (State::Escape, b'M') => {
                self.give_up_held_lead();
                self.state = State::Text;
                self.end_passage();
            }
            (State::ControlSequence, b'0'..=b'9' | b';') => {}
            (State::ControlSequence | State::PrivateControlSequence, 0x20..=0x3F) => {
                self.state = State::PrivateControlSequence;
            }
            (State::ControlSequence, _) => {
                self.state = State::Text;
                self.finish_control_sequence(byte);
            }
            (State::Escape | State::EscapeWithIntermediates | State::PrivateControlSequence, _) => {
                self.give_up_held_lead();
                self.state = State::Text;
            }
        }
    }

    fn finish(mut self) -> Vec<Passage> {
        if matches!(self.state, State::IgnoredString { .. }) {
            self.finish_string();
        }
        self.end_passage();
        self.passages
    }

    fn start_string(&mut self) {
        self.give_up_held_lead();
        self.state = State::IgnoredString {
            interrupted: std::mem::take(&mut self.line),
        };
    }

    fn finish_string(&mut self) {
        self.give_up_held_lead();
        self.end_passage();
        if let State::IgnoredString { interrupted } = std::mem::take(&mut self.state) {
            self.line = interrupted;
        }
    }

    fn finish_control_sequence(&mut self, final_byte: u8) {
        if final_byte == b'm' {
            return;
        }
        self.give_up_held_lead();
        match final_byte {
            b'A'..=b'D' | b'H' | b'f' | b'r' => self.end_passage(),
            b'J' | b'K' => self.line.bytes.truncate(self.line.cursor),
            _ => {}
        }
    }

    fn read_text(&mut self, at: usize, byte: u8) {
        if let (Some(lead), 0x40..=0x7E | 0xA1..=0xFE) = (self.held_lead, byte) {
            self.held_lead = None;
            self.show(&[lead, (at, byte)]);
            return;
        }
        self.give_up_held_lead();
        match byte {
            0x20..=0x7E => self.show(&[(at, byte)]),
            0x81..=0xFE => self.held_lead = Some((at, byte)),
            BACKSPACE => self.step_back(),
            b'\t' | b'\n' | b'\r' | 0x80 | 0xFF => self.end_passage(),
            _ => {}
        }
    }

    fn show(&mut self, character: &[(usize, u8)]) {
        for (index, &(at, byte)) in character.iter().enumerate() {
            let shown = ShownByte {
                at,
                byte,
                starts_character: index == 0,
                ends_character: index + 1 == character.len(),
            };
            match self.line.bytes.get_mut(self.line.cursor) {
                Some(overwritten) => *overwritten = shown,
                None => self.line.bytes.push(shown),
            }
            self.line.cursor += 1;
        }
        self.line.typed_since_backspace = true;
    }

    fn step_back(&mut self) {
        if self.line.cursor == 0 {
            self.end_passage();
            return;
        }
        if std::mem::take(&mut self.line.typed_since_backspace) {
            self.passages.push(Passage {
                bytes: self.line.bytes.clone(),
                in_shown_text: false,
            });
        }
        self.line.cursor -= 1;
    }

    fn give_up_held_lead(&mut self) {
        if self.held_lead.take().is_some() {
            self.end_passage();
        }
    }

    fn end_passage(&mut self) {
        self.passages.push(Passage {
            bytes: std::mem::take(&mut self.line).bytes,
            in_shown_text: !matches!(self.state, State::IgnoredString { .. }),
        });
    }
}
