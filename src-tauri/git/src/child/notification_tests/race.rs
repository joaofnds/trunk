use std::process::ExitStatus;
use std::sync::Barrier;
use std::{env, thread};

use crate::child::command;

unsafe extern "C" {
    safe fn notify_is_valid_token(token: libc::c_int) -> bool;
}

pub(super) fn count_failures(race: &str) -> usize {
    let tests = env::current_exe().expect("a running test has a path");

    (0..24)
        .filter(|_| {
            let raced = command(&tests)
                .args(["--exact", race, "--ignored"])
                .output()
                .expect("the tests run again");

            !raced.status.success()
        })
        .count()
}

pub(super) fn start_a_child_during_the_first_use() -> ExitStatus {
    let delay_unlike_the_last_process = std::process::id() % 24 * 500;
    let mut child = command("/usr/bin/true");
    let together = Barrier::new(2);

    thread::scope(|scope| {
        scope.spawn(|| {
            together.wait();
            for _ in 0..delay_unlike_the_last_process {
                std::hint::spin_loop();
            }
            notify_is_valid_token(0);
        });

        together.wait();

        child.status().expect("true starts")
    })
}
