use bbs_codec::{Encoding, encode, encode_in};

#[test]
fn text_becomes_big5_uao_bytes() {
    let cases: &[(&str, &[u8])] = &[
        ("", b""),
        ("Hello, PTT~", b"Hello, PTT~"),
        ("a\r\n\x1b[m\x7f", b"a\r\n\x1b[m\x7f"),
        ("a中文b", b"a\xa4\xa4\xa4\xe5b"),
        (
            "中国の短いテスト♥",
            b"\xa4\xa4\x83\xf6\xc7\x55\xb5\x75\xc6\xea\xc7\xc2\xc7\xb5\xc7\xc4\x9d\xde",
        ),
        ("测试", b"\x84\xf2\x86\x49"),
        ("★☆─", b"\xa1\xb9\xa1\xb8\xa2\x77"),
        ("功許蓋", b"\xa5\x5c\xb3\x5c\xbb\x5c"),
    ];
    for (text, bytes) in cases {
        assert_eq!(encode(text).as_deref(), Ok(*bytes), "{text:?}");
    }
}

#[test]
fn characters_without_a_code_are_reported_once_each_in_order() {
    let cases: &[(&str, &[char])] = &[
        ("😀", &['😀']),
        ("中😀文𠮷a😀", &['😀', '𠮷']),
        ("a\u{80}\u{a0}\u{fffd}", &['\u{80}', '\u{a0}', '\u{fffd}']),
        ("\u{f8f8}", &['\u{f8f8}']),
    ];
    for (text, characters) in cases {
        let error = encode(text).expect_err(text);
        assert_eq!(error.characters(), *characters, "{text:?}");
    }
}

#[test]
fn text_becomes_utf8_bytes_and_every_character_has_a_code() {
    for text in ["", "a中文b", "😀𠮷★", "a\r\n\x1b[m"] {
        assert_eq!(
            encode_in(Encoding::Utf8, text).as_deref(),
            Ok(text.as_bytes()),
            "{text:?}"
        );
    }
}

#[test]
fn encoding_in_big5_uao_is_the_same_as_encode() {
    for text in ["a中文b", "中😀"] {
        assert_eq!(encode_in(Encoding::Big5Uao, text), encode(text), "{text:?}");
    }
}
