use super::*;
use crate::updates::fixture::prepared_app;
use crate::updates::{allow_exit, status};

#[test]
fn preparation_waits_for_work_admitted_before_it() {
    let app = prepared_app();
    let activity = app.state::<crate::activity::ActivityState>();
    let work = activity.acquire().unwrap();

    let permit = prepare(app.handle(), "2.0.0").unwrap();
    let waiter = {
        let handle = app.handle().clone();
        std::thread::spawn(move || drained(&handle, &permit))
    };
    activity.wait_until_parked();

    assert!(activity.acquire().is_err());
    drop(work);
    assert_eq!(waiter.join().unwrap(), Ok(()));
}

#[test]
fn preparation_with_nothing_running_begins_at_once() {
    let app = prepared_app();

    let permit = prepare(app.handle(), "2.0.0").unwrap();

    assert_eq!(drained(app.handle(), &permit), Ok(()));
    assert!(!allow_exit(app.handle()));
}

#[test]
fn quitting_while_preparation_waits_on_earlier_work_exits() {
    let app = prepared_app();
    let activity = app.state::<crate::activity::ActivityState>();
    let _work = activity.acquire().unwrap();
    let permit = prepare(app.handle(), "2.0.0").unwrap();

    assert!(allow_exit(app.handle()));
    assert!(drained(app.handle(), &permit).is_err());
}

#[test]
fn preparation_checks_the_exact_downloaded_version() {
    let app = prepared_app();
    let activity = app.state::<crate::activity::ActivityState>();
    assert!(prepare(app.handle(), "3.0.0").is_err());
    let permit = prepare(app.handle(), "2.0.0").unwrap();
    assert!(activity.acquire().is_err());
    assert!(!allow_exit(app.handle()));
    assert!(abort(app.handle(), &UpdatePermit::from("stale")).is_err());
    abort(app.handle(), &permit).unwrap();
    assert!(activity.acquire().is_ok());
}

#[test]
fn changed_download_is_rejected_before_any_install_and_reopens_work() {
    let app = prepared_app();
    let permit = prepare(app.handle(), "2.0.0").unwrap();
    UpdateState::of(app.handle()).bytes = Some(Arc::new(b"tampered".to_vec()));
    assert!(install(app.handle(), "2.0.0", &permit).is_err());
    assert_eq!(status(app.handle()).phase, Phase::Ready);
    assert!(
        app.state::<crate::activity::ActivityState>()
            .acquire()
            .is_ok()
    );
    assert!(UpdateState::of(app.handle()).record.intent.is_none());
}
