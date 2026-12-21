#![cfg(windows)]

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows::Win32::System::Pipes::{CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

use bbs_app::single_instance::{Claim, Doorbell, claim, names_of};

const LONG_ENOUGH_TO_HEAR_A_RING: Duration = Duration::from_secs(10);
const LONG_ENOUGH_FOR_AN_UNWANTED_RING: Duration = Duration::from_millis(500);
const LONG_ENOUGH_TO_FINISH: Duration = Duration::from_secs(10);
const LONG_ENOUGH_FOR_A_SLOW_FIRST: Duration = Duration::from_secs(4);
const LONG_ENOUGH_TO_BE_WAITING: Duration = Duration::from_millis(500);
const WELL_BEFORE_GIVING_UP: Duration = Duration::from_secs(3);
const RING: &[u8] = b"\x07";

fn unused_name(test: &str) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    format!(
        "ptt-gpui-test-{test}-{}-{}",
        std::process::id(),
        now.as_nanos()
    )
}

fn first(name: &str) -> Doorbell {
    match claim(name).unwrap() {
        Claim::First(doorbell) => doorbell,
        Claim::AlreadyRunning => panic!("{name} was already claimed"),
    }
}

fn rings_of(doorbell: Doorbell) -> mpsc::Receiver<()> {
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

fn claim_in_the_background(name: &str) -> mpsc::Receiver<io::Result<Claim>> {
    let (claimed, claims) = mpsc::channel();
    let name = name.to_owned();
    std::thread::spawn(move || claimed.send(claim(&name)));
    claims
}

fn assert_a_later_claim_is_heard(name: &str, rings: &mpsc::Receiver<()>) {
    let later = claim_in_the_background(name)
        .recv_timeout(LONG_ENOUGH_TO_FINISH)
        .expect("the later claim ended");
    assert!(matches!(later.unwrap(), Claim::AlreadyRunning));
    rings
        .recv_timeout(LONG_ENOUGH_TO_HEAR_A_RING)
        .expect("the first heard the later claim");
}

fn knock(name: &str) -> File {
    File::options()
        .read(true)
        .write(true)
        .open(names_of(name).unwrap().pipe)
        .unwrap()
}

fn hold_the_mutex(name: &str) -> OwnedHandle {
    let mutex = HSTRING::from(names_of(name).unwrap().mutex);
    let mutex = unsafe { CreateMutexW(None, false, &mutex) }.unwrap();
    unsafe { OwnedHandle::from_raw_handle(mutex.0) }
}

fn hold_the_pipe(name: &str) -> OwnedHandle {
    let pipe = HSTRING::from(names_of(name).unwrap().pipe);
    let pipe = unsafe {
        CreateNamedPipeW(
            &pipe,
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            0,
            0,
            0,
            None,
        )
    };
    assert_ne!(pipe, INVALID_HANDLE_VALUE);
    unsafe { OwnedHandle::from_raw_handle(pipe.0) }
}

fn assert_takes_over_as_soon_as_it_can(name: &str, held: OwnedHandle) {
    let second = claim_in_the_background(name);
    sleep(LONG_ENOUGH_TO_BE_WAITING);
    drop(held);

    let second = second
        .recv_timeout(WELL_BEFORE_GIVING_UP)
        .expect("the second took over without waiting any longer");
    let Claim::First(doorbell) = second.unwrap() else {
        panic!("{name} was already claimed");
    };
    assert_a_later_claim_is_heard(name, &rings_of(doorbell));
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
fn a_first_that_ends_before_it_listens_hands_over_at_once() {
    let name = unused_name("never-listened");
    let ending = hold_the_mutex(&name);

    assert_takes_over_as_soon_as_it_can(&name, ending);
}

#[test]
fn a_pipe_that_outlives_the_first_is_waited_for() {
    let name = unused_name("old-pipe");
    let old_pipe = hold_the_pipe(&name);

    assert_takes_over_as_soon_as_it_can(&name, old_pipe);
}

#[test]
fn a_first_that_hears_nothing_at_all_lets_every_later_start_open() {
    let name = unused_name("frozen");
    let _frozen = first(&name);

    for _ in 0..2 {
        let started = Instant::now();
        let later = claim_in_the_background(&name)
            .recv_timeout(LONG_ENOUGH_TO_FINISH)
            .expect("the later claim gave up");
        assert_eq!(later.err().unwrap().kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() > LONG_ENOUGH_FOR_A_SLOW_FIRST);
    }
}

#[test]
fn a_caller_that_left_before_the_first_listened_does_not_silence_the_door() {
    let name = unused_name("left");
    let slow = first(&name);
    drop(knock(&name));

    assert_a_later_claim_is_heard(&name, &rings_of(slow));
}

#[test]
fn a_caller_that_rang_and_left_before_the_first_listened_does_not_silence_the_door() {
    let name = unused_name("rang-and-left");
    let slow = first(&name);
    let mut caller = knock(&name);
    let (left, leaving) = mpsc::channel();
    std::thread::spawn(move || {
        caller.write_all(RING).unwrap();
        drop(caller);
        left.send(()).unwrap();
    });
    leaving
        .recv_timeout(LONG_ENOUGH_TO_FINISH)
        .expect("the caller could ring and leave");

    assert_a_later_claim_is_heard(&name, &rings_of(slow));
}

#[test]
fn a_caller_that_never_takes_its_answer_does_not_silence_the_door() {
    let name = unused_name("answer-not-taken");
    let rings = rings_of(first(&name));
    let mut caller = knock(&name);
    caller.write_all(RING).unwrap();
    rings
        .recv_timeout(LONG_ENOUGH_TO_HEAR_A_RING)
        .expect("the first finished answering");

    assert_a_later_claim_is_heard(&name, &rings);
}

#[test]
fn a_caller_that_says_nothing_does_not_block_the_next_ring() {
    let name = unused_name("silent");
    let rings = rings_of(first(&name));
    let _silent = knock(&name);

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

fn assert_gives_up_at_once(name: &str) {
    let started = Instant::now();
    assert_eq!(
        claim(name).err().unwrap().kind(),
        io::ErrorKind::PermissionDenied
    );
    assert!(started.elapsed() < WELL_BEFORE_GIVING_UP);
}

#[test]
fn a_door_held_by_another_program_is_not_rung() {
    let name = unused_name("squatted");
    let _squatter = squat(&name, true);

    assert_gives_up_at_once(&name);
}

#[test]
fn a_pipe_taken_by_another_program_cannot_be_claimed() {
    let name = unused_name("pipe-taken");
    let _squatter = squat(&name, false);

    assert_gives_up_at_once(&name);
}
