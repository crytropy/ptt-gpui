#![cfg(windows)]

use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bbs_app::single_instance::{Claim, claim};

const LONG_ENOUGH_TO_HEAR_A_RING: Duration = Duration::from_secs(10);
const LONG_ENOUGH_FOR_AN_UNWANTED_RING: Duration = Duration::from_millis(500);

fn unused_name(test: &str) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    format!(
        "ptt-gpui-test-{test}-{}-{}",
        std::process::id(),
        now.as_nanos()
    )
}

fn first(name: &str) -> bbs_app::single_instance::Doorbell {
    match claim(name).unwrap() {
        Claim::First(doorbell) => doorbell,
        Claim::AlreadyRunning => panic!("{name} was already claimed"),
    }
}

fn rings_of(doorbell: bbs_app::single_instance::Doorbell) -> mpsc::Receiver<()> {
    let (rang, rings) = mpsc::channel();
    std::thread::spawn(move || {
        while doorbell.wait_for_ring().is_ok() {
            if rang.send(()).is_err() {
                return;
            }
        }
    });
    rings
}

#[test]
fn the_first_claim_is_first() {
    first(&unused_name("first"));
}

#[test]
fn a_second_claim_rings_the_first() {
    let name = unused_name("second");
    let rings = rings_of(first(&name));

    assert!(matches!(claim(&name).unwrap(), Claim::AlreadyRunning));

    rings
        .recv_timeout(LONG_ENOUGH_TO_HEAR_A_RING)
        .expect("the first heard the second");
}

#[test]
fn every_later_claim_rings_again() {
    let name = unused_name("again");
    let rings = rings_of(first(&name));

    for _ in 0..3 {
        assert!(matches!(claim(&name).unwrap(), Claim::AlreadyRunning));
        rings.recv_timeout(LONG_ENOUGH_TO_HEAR_A_RING).unwrap();
    }
}

#[test]
fn a_claim_under_another_name_rings_nobody() {
    let rings = rings_of(first(&unused_name("one")));

    first(&unused_name("other"));

    assert!(
        rings
            .recv_timeout(LONG_ENOUGH_FOR_AN_UNWANTED_RING)
            .is_err()
    );
}

#[test]
fn a_name_is_free_again_once_the_first_lets_go() {
    let name = unused_name("free");
    drop(first(&name));

    first(&name);
}
