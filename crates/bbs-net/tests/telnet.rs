use bbs_net::telnet::TelnetFilter;

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const NAWS: u8 = 31;
const TTYPE: u8 = 24;
const ECHO: u8 = 1;
const SGA: u8 = 3;

#[test]
fn plain_bytes_pass_through_without_replies() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(b"hello \x1b[1m\xa4\xa4");
    assert_eq!(out.data, b"hello \x1b[1m\xa4\xa4");
    assert!(out.replies.is_empty());
}

#[test]
fn do_naws_is_answered_with_will_and_80_by_24() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[b'a', IAC, DO, NAWS, b'b']);
    assert_eq!(out.data, b"ab");
    assert_eq!(
        out.replies,
        vec![IAC, WILL, NAWS, IAC, SB, NAWS, 0, 80, 0, 24, IAC, SE]
    );
}

#[test]
fn ttype_send_is_answered_with_vt100() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[IAC, DO, TTYPE, IAC, SB, TTYPE, 1, IAC, SE]);
    assert!(out.data.is_empty());
    let mut expected = vec![IAC, WILL, TTYPE, IAC, SB, TTYPE, 0];
    expected.extend_from_slice(b"VT100");
    expected.extend_from_slice(&[IAC, SE]);
    assert_eq!(out.replies, expected);
}

#[test]
fn other_options_are_refused() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[
        IAC, WILL, ECHO, IAC, DO, SGA, IAC, WONT, ECHO, IAC, DONT, SGA,
    ]);
    assert!(out.data.is_empty());
    assert_eq!(out.replies, vec![IAC, DONT, ECHO, IAC, WONT, SGA]);
}

#[test]
fn escaped_iac_becomes_a_single_data_byte() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[b'x', IAC, IAC, b'y']);
    assert_eq!(out.data, vec![b'x', 0xff, b'y']);
}

#[test]
fn unknown_subnegotiation_and_commands_are_dropped() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[b'a', IAC, SB, 99, 1, 2, 3, IAC, SE, IAC, 241, b'b']);
    assert_eq!(out.data, b"ab");
    assert!(out.replies.is_empty());
}

#[test]
fn negotiation_split_at_every_position_gives_same_result() {
    let mut stream = b"hi".to_vec();
    stream.extend_from_slice(&[IAC, DO, NAWS, IAC, DO, TTYPE, IAC, SB, TTYPE, 1, IAC, SE]);
    stream.extend_from_slice(&[IAC, IAC, IAC, WILL, ECHO, b'!']);
    let whole = TelnetFilter::new().feed(&stream);
    for cut in 0..=stream.len() {
        let mut filter = TelnetFilter::new();
        let first = filter.feed(&stream[..cut]);
        let second = filter.feed(&stream[cut..]);
        let data: Vec<u8> = [first.data, second.data].concat();
        let replies: Vec<u8> = [first.replies, second.replies].concat();
        assert_eq!(data, whole.data, "cut at {cut}");
        assert_eq!(replies, whole.replies, "cut at {cut}");
    }
}

#[test]
fn upstream_iac_is_escaped() {
    assert_eq!(
        bbs_net::telnet::escape_upstream(&[b'a', IAC, b'b']),
        vec![b'a', IAC, IAC, b'b']
    );
}
