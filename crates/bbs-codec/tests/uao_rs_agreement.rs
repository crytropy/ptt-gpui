use bbs_codec::Decoder;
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
