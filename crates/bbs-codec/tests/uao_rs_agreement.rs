use bbs_codec::{Decoder, encode};
use bbs_screen::ScreenEvent;

#[test]
fn every_two_byte_code_decodes_the_same_as_uao_rs() {
    let trails = (0x40..=0x7E).chain(0xA1..=0xFE);
    let codes = (0x81..=0xFEu8).flat_map(|lead| trails.clone().map(move |trail| [lead, trail]));

    let mut compared = 0;
    let mut differences = Vec::new();
    for code in codes {
        let ours: String = Decoder::new()
            .decode(&code)
            .into_iter()
            .filter_map(|event| match event {
                ScreenEvent::PrintWide { character, .. } => Some(character),
                _ => None,
            })
            .collect();
        let theirs = uao_rs::decode(&code);
        if ours != theirs {
            differences.push(format!("{code:02x?}: ours {ours:?}, uao-rs {theirs:?}"));
        }
        compared += 1;
    }

    assert_eq!(compared, 19_782);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn every_character_encodes_the_same_as_uao_rs() {
    let nul_and_0xff_is_not_text = '\u{f8f8}';
    let characters = ('\0'..='\u{7f}').chain('\u{81}'..=char::MAX);

    let mut encoded = 0;
    let mut differences = Vec::new();
    for character in characters.filter(|character| *character != nul_and_0xff_is_not_text) {
        let text = character.to_string();
        let ours = encode(&text).unwrap_or_default();
        let theirs = uao_rs::encode(&text);
        if ours != theirs {
            differences.push(format!(
                "{character:?}: ours {ours:02x?}, uao-rs {theirs:02x?}"
            ));
        }
        encoded += usize::from(!ours.is_empty());
    }

    assert_eq!(encoded, 128 + 25_915);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
