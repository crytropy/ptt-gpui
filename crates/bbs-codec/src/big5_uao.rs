use std::ops::RangeInclusive;

use crate::encoding::Assembled;

const LEADS: RangeInclusive<u8> = 0x81..=0xFE;
const LOW_TRAILS: RangeInclusive<u8> = 0x40..=0x7E;
const HIGH_TRAILS: RangeInclusive<u8> = 0xA1..=0xFE;

static B2U: [[char; count(LOW_TRAILS) + count(HIGH_TRAILS)]; count(LEADS)] =
    include!("../data/pyuao/b2u.rs");

const fn count(range: RangeInclusive<u8>) -> usize {
    (*range.end() - *range.start()) as usize + 1
}

fn position(range: RangeInclusive<u8>, byte: u8) -> Option<usize> {
    range
        .contains(&byte)
        .then(|| usize::from(byte - range.start()))
}

pub(crate) fn is_lead(byte: u8) -> bool {
    LEADS.contains(&byte)
}

pub(crate) fn assemble(lead: u8, trail: u8) -> Assembled {
    match decode(lead, trail) {
        Some(character) => Assembled::Character(character),
        None => Assembled::NotPart,
    }
}

fn decode(lead: u8, trail: u8) -> Option<char> {
    let row = position(LEADS, lead)?;
    let column = position(LOW_TRAILS, trail)
        .or_else(|| position(HIGH_TRAILS, trail).map(|high| count(LOW_TRAILS) + high))?;
    Some(B2U[row][column])
}

static U2B: &[(char, [u8; 2])] = &include!("../data/pyuao/u2b.rs");

pub(crate) fn encode(character: char) -> Option<[u8; 2]> {
    let index = U2B.binary_search_by_key(&character, |entry| entry.0).ok()?;
    Some(U2B[index].1)
}
