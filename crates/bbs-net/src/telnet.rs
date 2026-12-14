const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const NAWS: u8 = 31;
const TTYPE: u8 = 24;
const TTYPE_IS: u8 = 0;
const TTYPE_SEND: u8 = 1;

pub const TERMINAL_COLUMNS: u16 = 80;
pub const TERMINAL_ROWS: u16 = 24;
pub const TERMINAL_TYPE: &[u8] = b"VT100";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filtered {
    pub data: Vec<u8>,
    pub replies: Vec<u8>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    #[default]
    Data,
    Command,
    Option(u8),
    Subnegotiation,
    SubnegotiationCommand,
}

#[derive(Debug, Default)]
pub struct TelnetFilter {
    state: State,
    subnegotiation: Vec<u8>,
}

impl TelnetFilter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Filtered {
        let mut out = Filtered::default();
        for &byte in bytes {
            self.state = match (self.state, byte) {
                (State::Data, IAC) => State::Command,
                (State::Data, _) => {
                    out.data.push(byte);
                    State::Data
                }
                (State::Command, IAC) => {
                    out.data.push(IAC);
                    State::Data
                }
                (State::Command, DO | DONT | WILL | WONT) => State::Option(byte),
                (State::Command, SB) => {
                    self.subnegotiation.clear();
                    State::Subnegotiation
                }
                (State::Command, _) => State::Data,
                (State::Option(verb), option) => {
                    answer_option(verb, option, &mut out.replies);
                    State::Data
                }
                (State::Subnegotiation, IAC) => State::SubnegotiationCommand,
                (State::Subnegotiation, _) => {
                    self.subnegotiation.push(byte);
                    State::Subnegotiation
                }
                (State::SubnegotiationCommand, SE) => {
                    answer_subnegotiation(&self.subnegotiation, &mut out.replies);
                    self.subnegotiation.clear();
                    State::Data
                }
                (State::SubnegotiationCommand, _) => {
                    self.subnegotiation.push(byte);
                    State::Subnegotiation
                }
            };
        }
        out
    }
}

fn answer_option(verb: u8, option: u8, replies: &mut Vec<u8>) {
    match (verb, option) {
        (DO, NAWS) => {
            replies.extend_from_slice(&[IAC, WILL, NAWS, IAC, SB, NAWS]);
            replies.extend_from_slice(&TERMINAL_COLUMNS.to_be_bytes());
            replies.extend_from_slice(&TERMINAL_ROWS.to_be_bytes());
            replies.extend_from_slice(&[IAC, SE]);
        }
        (DO, TTYPE) => replies.extend_from_slice(&[IAC, WILL, TTYPE]),
        (DO, _) => replies.extend_from_slice(&[IAC, WONT, option]),
        (WILL, _) => replies.extend_from_slice(&[IAC, DONT, option]),
        _ => {}
    }
}

fn answer_subnegotiation(body: &[u8], replies: &mut Vec<u8>) {
    if body == [TTYPE, TTYPE_SEND] {
        replies.extend_from_slice(&[IAC, SB, TTYPE, TTYPE_IS]);
        replies.extend_from_slice(TERMINAL_TYPE);
        replies.extend_from_slice(&[IAC, SE]);
    }
}

pub fn escape_upstream(bytes: &[u8]) -> Vec<u8> {
    let mut escaped = Vec::with_capacity(bytes.len());
    for &byte in bytes {
        escaped.push(byte);
        if byte == IAC {
            escaped.push(IAC);
        }
    }
    escaped
}
