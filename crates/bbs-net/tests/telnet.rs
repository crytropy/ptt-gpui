use bbs_net::telnet::{Filtered, TelnetFilter};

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
    assert_eq!(out.downstream_data, b"hello \x1b[1m\xa4\xa4");
    assert!(out.upstream_replies.is_empty());
}

#[test]
fn do_naws_is_answered_with_will_and_80_by_24() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[b'a', IAC, DO, NAWS, b'b']);
    assert_eq!(out.downstream_data, b"ab");
    assert_eq!(
        out.upstream_replies,
        vec![IAC, WILL, NAWS, IAC, SB, NAWS, 0, 80, 0, 24, IAC, SE]
    );
}

#[test]
fn ttype_send_is_answered_with_vt100() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[IAC, DO, TTYPE, IAC, SB, TTYPE, 1, IAC, SE]);
    assert!(out.downstream_data.is_empty());
    let mut expected = vec![IAC, WILL, TTYPE, IAC, SB, TTYPE, 0];
    expected.extend_from_slice(b"VT100");
    expected.extend_from_slice(&[IAC, SE]);
    assert_eq!(out.upstream_replies, expected);
}

#[test]
fn ttype_send_is_answered_every_time() {
    let mut filter = TelnetFilter::new();
    let send = [IAC, SB, TTYPE, 1, IAC, SE];
    let first = filter.feed(&send);
    let second = filter.feed(&send);
    assert!(!first.upstream_replies.is_empty());
    assert_eq!(second, first);
}

#[test]
fn a_ttype_that_is_not_send_gets_no_reply() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[IAC, SB, TTYPE, 0, b'X', IAC, SE]);
    assert_eq!(out, Filtered::default());
}

#[test]
fn other_options_are_refused() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[
        IAC, WILL, ECHO, IAC, DO, SGA, IAC, WONT, ECHO, IAC, DONT, SGA,
    ]);
    assert!(out.downstream_data.is_empty());
    assert_eq!(out.upstream_replies, vec![IAC, DONT, ECHO, IAC, WONT, SGA]);
}

#[test]
fn repeated_requests_are_answered_only_once() {
    let mut filter = TelnetFilter::new();
    let first = filter.feed(&[IAC, DO, NAWS, IAC, DO, TTYPE, IAC, WILL, ECHO, IAC, DO, SGA]);
    assert!(!first.upstream_replies.is_empty());
    let again = filter.feed(&[
        IAC, DO, NAWS, IAC, DO, TTYPE, IAC, WILL, ECHO, IAC, DO, SGA, IAC, WILL, ECHO,
    ]);
    assert_eq!(again.upstream_replies, Vec::<u8>::new());
}

#[test]
fn dont_on_an_agreed_option_is_acknowledged_once() {
    for option in [NAWS, TTYPE] {
        let mut filter = TelnetFilter::new();
        filter.feed(&[IAC, DO, option]);
        let out = filter.feed(&[IAC, DONT, option, IAC, DONT, option]);
        assert_eq!(out.upstream_replies, vec![IAC, WONT, option]);
    }
}

#[test]
fn option_asked_again_after_peer_backs_off_is_answered_again() {
    let mut filter = TelnetFilter::new();
    filter.feed(&[IAC, WILL, ECHO, IAC, DO, SGA, IAC, DO, NAWS]);
    filter.feed(&[IAC, WONT, ECHO, IAC, DONT, SGA, IAC, DONT, NAWS]);
    let out = filter.feed(&[IAC, WILL, ECHO, IAC, DO, SGA, IAC, DO, NAWS]);
    let mut expected = vec![IAC, DONT, ECHO, IAC, WONT, SGA];
    expected.extend_from_slice(&[IAC, WILL, NAWS, IAC, SB, NAWS, 0, 80, 0, 24, IAC, SE]);
    assert_eq!(out.upstream_replies, expected);
}

#[test]
fn unasked_wont_and_dont_get_no_reply() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[IAC, WONT, ECHO, IAC, DONT, SGA, IAC, DONT, NAWS]);
    assert!(out.upstream_replies.is_empty());
}

#[test]
fn escaped_iac_becomes_a_single_data_byte() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[b'x', IAC, IAC, b'y']);
    assert_eq!(out.downstream_data, vec![b'x', 0xff, b'y']);
}

#[test]
fn unknown_subnegotiation_and_commands_are_dropped() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[b'a', IAC, SB, 99, 1, 2, 3, IAC, SE, IAC, 241, b'b']);
    assert_eq!(out.downstream_data, b"ab");
    assert!(out.upstream_replies.is_empty());
}

#[test]
fn an_escaped_iac_inside_a_subnegotiation_does_not_end_it() {
    let mut filter = TelnetFilter::new();
    let out = filter.feed(&[b'a', IAC, SB, 99, IAC, IAC, 5, IAC, SE, b'b']);
    assert_eq!(out.downstream_data, b"ab");
    assert!(out.upstream_replies.is_empty());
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
        let data: Vec<u8> = [first.downstream_data, second.downstream_data].concat();
        let replies: Vec<u8> = [first.upstream_replies, second.upstream_replies].concat();
        assert_eq!(data, whole.downstream_data, "cut at {cut}");
        assert_eq!(replies, whole.upstream_replies, "cut at {cut}");
    }
}

#[test]
fn upstream_iac_is_escaped() {
    assert_eq!(
        bbs_net::telnet::escape_upstream(&[b'a', IAC, b'b']),
        vec![b'a', IAC, IAC, b'b']
    );
}
