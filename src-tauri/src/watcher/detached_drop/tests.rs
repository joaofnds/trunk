use std::sync::mpsc::{self, Sender};
use std::thread::ThreadId;

use super::*;

struct RecordsItsDroppingThread(Sender<ThreadId>);

impl Drop for RecordsItsDroppingThread {
    fn drop(&mut self) {
        self.0.send(std::thread::current().id()).unwrap();
    }
}

#[test]
fn its_value_drops_on_a_thread_other_than_the_owners() {
    let (dropping_thread, dropped_on) = mpsc::channel();

    drop(DetachedDrop::new(RecordsItsDroppingThread(dropping_thread)));

    assert_ne!(dropped_on.recv().unwrap(), std::thread::current().id());
}
