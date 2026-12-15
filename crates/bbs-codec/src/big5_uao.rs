const FIRST_LEAD: u8 = 0x81;
const LAST_LEAD: u8 = 0xFE;
const LEADS: usize = (LAST_LEAD - FIRST_LEAD) as usize + 1;
const LOW_TRAILS: usize = 0x7E - 0x40 + 1;
const HIGH_TRAILS: usize = 0xFE - 0xA1 + 1;

static B2U: [[char; LOW_TRAILS + HIGH_TRAILS]; LEADS] = include!("../data/pyuao/b2u.rs");

pub(crate) fn is_lead(byte: u8) -> bool {
    (FIRST_LEAD..=LAST_LEAD).contains(&byte)
}

pub(crate) fn decode(lead: u8, trail: u8) -> Option<char> {
    let column = match trail {
        0x40..=0x7E => usize::from(trail - 0x40),
        0xA1..=0xFE => LOW_TRAILS + usize::from(trail - 0xA1),
        _ => return None,
    };
    let row = usize::from(lead.checked_sub(FIRST_LEAD)?);
    B2U.get(row).map(|characters| characters[column])
}
