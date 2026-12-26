use super::*;
use crate::updates::fixture::{
    PersistenceFixture, prepared_app, tamper_with_the_prepared_download,
};
use crate::updates::{Phase, allow_exit, status};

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
fn a_changed_download_never_reaches_the_installer() {
    let app = prepared_app();
    let permit = prepare(app.handle(), "2.0.0").unwrap();
    tamper_with_the_prepared_download(&app);
    let mut ran = false;

    let refused = install_with(app.handle(), "2.0.0", &permit, |_, _| {
        ran = true;
        Ok(())
    });

    assert_eq!(
        refused.map_err(|error| error.code),
        Err(Code::UpdateUntrusted)
    );
    assert!(!ran);
    assert_eq!(status(app.handle()).phase, Phase::Ready);
    assert!(
        app.state::<crate::activity::ActivityState>()
            .acquire()
            .is_ok()
    );
}

#[test]
fn the_version_is_on_record_while_its_installer_runs() {
    let fixture = PersistenceFixture::with_download();
    let permit = prepare(fixture.app.handle(), "2.0.0").unwrap();
    let mut recorded = None;

    install_with(fixture.app.handle(), "2.0.0", &permit, |_, _| {
        recorded = fixture.installing();
        Ok(())
    })
    .unwrap();

    assert_eq!(recorded.as_deref(), Some("2.0.0"));
}

#[test]
fn an_installed_update_lets_trunk_quit() {
    let fixture = PersistenceFixture::with_download();
    let app = fixture.app.handle();
    let permit = prepare(app, "2.0.0").unwrap();

    install_with(app, "2.0.0", &permit, |_, _| Ok(())).unwrap();

    assert!(allow_exit(app));
}

#[test]
fn giving_a_preparation_up_leaves_the_download_ready() {
    let app = prepared_app();
    let permit = prepare(app.handle(), "2.0.0").unwrap();

    let kept = abort(app.handle(), &permit).unwrap();

    assert_eq!(kept.phase, Phase::Ready);
    assert_eq!(kept.version.as_deref(), Some("2.0.0"));
    assert!(prepare(app.handle(), "2.0.0").is_ok());
}

#[test]
fn an_installation_under_way_shows_as_one_and_cannot_be_given_up() {
    let fixture = PersistenceFixture::with_download();
    let app = fixture.app.handle();
    let permit = prepare(app, "2.0.0").unwrap();
    let mut shown = None;
    let mut given_up = None;

    install_with(app, "2.0.0", &permit, |_, _| {
        shown = Some(status(app).phase);
        given_up = Some(abort(app, &permit).is_ok());
        Ok(())
    })
    .unwrap();

    assert_eq!(shown, Some(Phase::Installing));
    assert_eq!(given_up, Some(false));
}

mod an_installation_that_is_not_the_one_prepared {
    use super::*;

    fn refused_for(version: &str, permit: Option<UpdatePermit>) {
        let app = prepared_app();
        let prepared = prepare(app.handle(), "2.0.0").unwrap();
        let mut ran = false;

        let refused = install_with(
            app.handle(),
            version,
            &permit.unwrap_or(prepared),
            |_, _| {
                ran = true;
                Ok(())
            },
        );

        assert!(refused.is_err());
        assert!(!ran);
        assert_eq!(status(app.handle()).phase, Phase::Preparing);
    }

    #[test]
    fn never_runs_with_another_permit() {
        refused_for("2.0.0", Some(UpdatePermit::from("stale")));
    }

    #[test]
    fn never_runs_for_another_version() {
        refused_for("3.0.0", None);
    }
}

mod when_the_installer_fails {
    use std::path::PathBuf;

    use tauri_plugin_updater::Error;

    use super::*;

    fn fail_with(error: Error) -> (PersistenceFixture, TrunkError) {
        let fixture = PersistenceFixture::with_download();
        let permit = prepare(fixture.app.handle(), "2.0.0").unwrap();

        let refused = install_with(fixture.app.handle(), "2.0.0", &permit, |_, _| Err(error));

        (fixture, refused.unwrap_err())
    }

    #[test]
    fn says_why() {
        let (_, refused) = fail_with(Error::AuthenticationFailed);

        assert_eq!(
            refused.message,
            "The update was not installed: Authentication failed or was cancelled"
        );
    }

    #[test]
    fn work_goes_on_with_the_download_still_ready() {
        let (fixture, refused) = fail_with(Error::AuthenticationFailed);

        let status = status(fixture.app.handle());
        assert_eq!(status.phase, Phase::Ready);
        assert_eq!(status.message, Some(refused.message));
        assert!(fixture.ordinary_work_is_allowed());
        assert_eq!(fixture.installing(), None);
    }

    #[test]
    fn says_where_the_old_app_is_when_it_could_not_be_put_back() {
        let kept = PathBuf::from("/Users/ada/Trunk.app");

        let (_, refused) = fail_with(Error::PreviousAppNotRestored(kept));

        assert_eq!(
            refused.message,
            "The update was not installed, and this copy of Trunk is now at /Users/ada/Trunk.app. Move it back or install Trunk again before you quit."
        );
    }
}
