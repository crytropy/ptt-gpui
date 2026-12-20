use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

thread_local! {
    static SPENT: RefCell<Vec<(&'static str, Instant, Duration)>> = const { RefCell::new(Vec::new()) };
}

pub fn add(name: &'static str, began: Instant) {
    let took = began.elapsed();
    SPENT.with_borrow_mut(|spent| {
        if spent.len() < 1_000_000 {
            spent.push((name, began, took));
        }
    });
}

pub fn take() -> Vec<(&'static str, Instant, Duration)> {
    SPENT.take()
}
