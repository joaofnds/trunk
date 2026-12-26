use super::*;

#[test]
fn a_try_is_told_its_grace_ran_out_and_then_given_up_as_the_clock_says() {
    let deadline = Deadline::after(Allowed {
        grace: Duration::from_millis(1),
        time: Duration::from_millis(2),
    });
    let (told, passed) = std::sync::mpsc::channel();
    let given_up = told.clone();

    deadline.begins(Timed {
        out_of_grace: Box::new(move || told.send("out of grace").unwrap()),
        give_up: Box::new(move || given_up.send("given up").unwrap()),
    });

    assert_eq!(passed.recv().unwrap(), "out of grace");
    assert_eq!(passed.recv().unwrap(), "given up");
}

#[test]
fn an_opening_is_given_up_as_the_clock_says() {
    let (given_up, passed) = mpsc::channel();

    give_up_after(
        Duration::from_millis(1),
        Box::new(move || given_up.send(()).unwrap()),
    );

    assert_eq!(passed.recv(), Ok(()));
}

fn after(heard: &[bool]) -> Vec<bool> {
    let mut quiet = Quiet::default();

    heard
        .iter()
        .map(|&heard| quiet.after_a_beat(heard))
        .collect()
}

#[test]
fn a_link_that_carries_nothing_for_its_silent_beats_is_cut() {
    assert_eq!(after(&[false, false, false]), [false, false, true]);
}

#[test]
fn a_link_that_carries_something_starts_its_silence_over() {
    assert_eq!(
        after(&[false, false, true, false, false, false]),
        [false, false, false, false, false, true]
    );
}

fn listened_by_the_clock(over: mpsc::Receiver<Infallible>) -> mpsc::Receiver<()> {
    let (was_cut, cut) = mpsc::channel();

    listen_by_the_clock(Listened {
        beat: Duration::from_millis(1),
        heard: Heard::default(),
        cut: Box::new(move || was_cut.send(()).unwrap()),
        over,
    });

    cut
}

#[test]
fn a_link_that_the_clock_finds_carrying_nothing_is_cut() {
    let (_open, over) = mpsc::channel();

    let cut = listened_by_the_clock(over);

    assert_eq!(cut.recv(), Ok(()));
}

#[test]
fn a_link_that_is_over_is_no_longer_listened_to() {
    let (open, over) = mpsc::channel();
    drop(open);

    let cut = listened_by_the_clock(over);

    assert_eq!(cut.recv(), Err(mpsc::RecvError));
}
