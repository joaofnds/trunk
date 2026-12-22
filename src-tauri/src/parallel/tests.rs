use std::collections::HashSet;
use std::sync::Barrier;

use super::*;

#[test]
fn answers_in_the_order_of_the_items() {
    let items: Vec<usize> = (0..100).collect();

    let answers = map(&items, |item| item * 2);

    assert_eq!(answers, (0..200).step_by(2).collect::<Vec<_>>());
}

#[test]
fn works_on_several_items_at_once() {
    let everyone = Barrier::new(MOST_THREADS);

    let threads = map(&[(); MOST_THREADS], |()| {
        everyone.wait();
        std::thread::current().id()
    });

    assert_eq!(threads.iter().collect::<HashSet<_>>().len(), MOST_THREADS);
}

#[test]
fn keeps_a_single_item_on_the_callers_thread() {
    let threads = map(&[()], |()| std::thread::current().id());

    assert_eq!(threads, [std::thread::current().id()]);
}

#[test]
#[should_panic(expected = "the third item")]
fn a_panic_reaches_the_caller() {
    map(&[1, 2, 3, 4, 5], |item| {
        assert_ne!(*item, 3, "the third item");
    });
}
