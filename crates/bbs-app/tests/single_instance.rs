#![cfg(windows)]

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bbs_app::single_instance::{Claim, claim, names_of};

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
        while doorbell.wait_for_ring(|| true).is_ok() {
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
fn a_first_that_no_longer_comes_forward_hands_over_once_it_ends() {
    let name = unused_name("closing");
    let closing = first(&name);
    std::thread::spawn(move || {
        closing.wait_for_ring(|| false).unwrap();
        drop(closing);
    });

    assert!(matches!(claim(&name).unwrap(), Claim::First(_)));
}

#[test]
fn a_first_that_never_comes_forward_lets_the_second_start_anyway() {
    let name = unused_name("stuck");
    let stuck = first(&name);
    std::thread::spawn(move || while stuck.wait_for_ring(|| false).is_ok() {});

    assert!(claim(&name).is_err());
}

#[test]
fn a_caller_that_says_nothing_does_not_block_the_next_ring() {
    let name = unused_name("silent");
    let rings = rings_of(first(&name));
    let _silent = File::options()
        .read(true)
        .write(true)
        .open(names_of(&name).unwrap().pipe)
        .unwrap();

    assert!(matches!(claim(&name).unwrap(), Claim::AlreadyRunning));
    rings.recv_timeout(LONG_ENOUGH_TO_HEAR_A_RING).unwrap();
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

struct Squatter(Child);

impl Drop for Squatter {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn squat(name: &str, takes_the_mutex: bool) -> Squatter {
    let names = names_of(name).unwrap();
    let pipe = names.pipe.strip_prefix(r"\\.\pipe\").unwrap();
    let mutex = if takes_the_mutex {
        format!(
            "$m = New-Object System.Threading.Mutex($false, '{}')\n",
            names.mutex
        )
    } else {
        String::new()
    };
    let script = format!(
        "{mutex}$p = New-Object System.IO.Pipes.NamedPipeServerStream('{pipe}', 'InOut', 1)\n\
         'ready'\n\
         $p.WaitForConnection()\n\
         Start-Sleep 60"
    );
    let mut squatter = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = String::new();
    BufReader::new(squatter.stdout.as_mut().unwrap())
        .read_line(&mut said)
        .unwrap();
    assert_eq!(said.trim(), "ready");
    Squatter(squatter)
}

#[test]
fn a_door_held_by_another_program_is_not_rung() {
    let name = unused_name("squatted");
    let _squatter = squat(&name, true);

    assert!(claim(&name).is_err());
}

#[test]
fn a_pipe_taken_by_another_program_cannot_be_claimed() {
    let name = unused_name("pipe-taken");
    let _squatter = squat(&name, false);

    assert!(claim(&name).is_err());
}
