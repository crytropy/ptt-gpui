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

const TERMINAL_COLUMNS: u16 = 80;
const TERMINAL_ROWS: u16 = 24;
const TERMINAL_TYPE: &[u8] = b"VT100";

/// What one [`TelnetFilter::feed`] call produced.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filtered {
    /// Downstream bytes with every telnet command removed, for the screen.
    pub downstream_data: Vec<u8>,
    /// Negotiation answers that must be sent back up to the site.
    pub upstream_replies: Vec<u8>,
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

/// Where one side of one telnet option stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum OptionState {
    #[default]
    Off,
    On,
    /// We said WONT or DONT and the peer has not backed off yet.
    Refused,
}

/// Strips telnet commands from downstream bytes and answers negotiation.
///
/// Spec rule: NAWS is answered with 80x24, TTYPE with `VT100`, every other
/// option with WONT/DONT. Each option remembers its state, so a request is
/// only answered when it would change that state (RFC 1143 spirit): repeated
/// WILL/DO get no second reply, which rules out negotiation loops.
#[derive(Debug)]
pub struct TelnetFilter {
    state: State,
    subnegotiation: Vec<u8>,
    /// Options we perform (answers to DO/DONT).
    ours: [OptionState; 256],
    /// Options the site performs (answers to WILL/WONT).
    theirs: [OptionState; 256],
}

impl Default for TelnetFilter {
    fn default() -> Self {
        Self {
            state: State::default(),
            subnegotiation: Vec::new(),
            ours: [OptionState::Off; 256],
            theirs: [OptionState::Off; 256],
        }
    }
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
                    out.downstream_data.push(byte);
                    State::Data
                }
                (State::Command, IAC) => {
                    out.downstream_data.push(IAC);
                    State::Data
                }
                (State::Command, DO | DONT | WILL | WONT) => State::Option(byte),
                (State::Command, SB) => {
                    self.subnegotiation.clear();
                    State::Subnegotiation
                }
                (State::Command, _) => State::Data,
                (State::Option(verb), option) => {
                    self.answer_option(verb, option, &mut out.upstream_replies);
                    State::Data
                }
                (State::Subnegotiation, IAC) => State::SubnegotiationCommand,
                (State::Subnegotiation, _) => {
                    self.subnegotiation.push(byte);
                    State::Subnegotiation
                }
                (State::SubnegotiationCommand, SE) => {
                    answer_subnegotiation(&self.subnegotiation, &mut out.upstream_replies);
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

    fn answer_option(&mut self, verb: u8, option: u8, replies: &mut Vec<u8>) {
        let ours = &mut self.ours[usize::from(option)];
        let theirs = &mut self.theirs[usize::from(option)];
        match verb {
            DO if *ours == OptionState::Off => match option {
                NAWS => {
                    *ours = OptionState::On;
                    replies.extend_from_slice(&[IAC, WILL, NAWS, IAC, SB, NAWS]);
                    replies.extend_from_slice(&TERMINAL_COLUMNS.to_be_bytes());
                    replies.extend_from_slice(&TERMINAL_ROWS.to_be_bytes());
                    replies.extend_from_slice(&[IAC, SE]);
                }
                TTYPE => {
                    *ours = OptionState::On;
                    replies.extend_from_slice(&[IAC, WILL, TTYPE]);
                }
                _ => {
                    *ours = OptionState::Refused;
                    replies.extend_from_slice(&[IAC, WONT, option]);
                }
            },
            DONT => {
                if *ours == OptionState::On {
                    replies.extend_from_slice(&[IAC, WONT, option]);
                }
                *ours = OptionState::Off;
            }
            WILL if *theirs == OptionState::Off => {
                *theirs = OptionState::Refused;
                replies.extend_from_slice(&[IAC, DONT, option]);
            }
            WONT => *theirs = OptionState::Off,
            _ => {}
        }
    }
}

fn answer_subnegotiation(body: &[u8], replies: &mut Vec<u8>) {
    if body == [TTYPE, TTYPE_SEND] {
        replies.extend_from_slice(&[IAC, SB, TTYPE, TTYPE_IS]);
        replies.extend_from_slice(TERMINAL_TYPE);
        replies.extend_from_slice(&[IAC, SE]);
    }
}

/// For each byte of a raw downstream stream, whether it is text (`true`) or part
/// of a telnet command (`false`). Both bytes of an escaped `IAC IAC` count as
/// command bytes, so masking never touches them.
pub(crate) fn text_bytes(stream: &[u8]) -> Vec<bool> {
    let mut state = State::Data;
    stream
        .iter()
        .map(|&byte| {
            let (is_text, next) = match (state, byte) {
                (State::Data, IAC) => (false, State::Command),
                (State::Data, _) => (true, State::Data),
                (State::Command, DO | DONT | WILL | WONT) => (false, State::Option(byte)),
                (State::Command, SB) => (false, State::Subnegotiation),
                (State::Command, _) | (State::Option(_), _) => (false, State::Data),
                (State::Subnegotiation, IAC) => (false, State::SubnegotiationCommand),
                (State::Subnegotiation, _) => (false, State::Subnegotiation),
                (State::SubnegotiationCommand, SE) => (false, State::Data),
                (State::SubnegotiationCommand, _) => (false, State::Subnegotiation),
            };
            state = next;
            is_text
        })
        .collect()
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
