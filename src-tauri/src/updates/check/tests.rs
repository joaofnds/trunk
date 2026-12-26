use super::*;
use crate::updates::fixture::{
    PersistenceFixture, downloaded, offering_app, prepared_app, updating_app,
};
use crate::updates::{Phase, abort, cancel, download, initialize, prepare, ready, status};
use serde_json::json;

fn offline() -> TrunkError {
    TrunkError::new(Code::UpdateUndelivered, "offline")
}

#[test]
fn failed_refresh_preserves_the_verified_download() {
    let app = prepared_app();

    let result = tauri::async_runtime::block_on(check_with_discovery(
        app.handle().clone(),
        |_, target, _| async move {
            assert_eq!(target, Target::MacAppleSilicon);
            Err(offline())
        },
    ));

    assert_eq!(result.err(), Some(offline()));
    let refreshed = status(app.handle());
    assert_eq!(refreshed.phase, Phase::Ready);
    assert_eq!(refreshed.version.as_deref(), Some("2.0.0"));
    assert_eq!(refreshed.message.as_deref(), Some("offline"));
    let kept = downloaded(&app);
    kept.update.verify(&kept.bytes).unwrap();
    let token = prepare(app.handle(), "2.0.0").unwrap();
    assert_eq!(status(app.handle()).phase, Phase::Preparing);
    abort(app.handle(), &token).unwrap();
}

#[test]
fn no_update_refresh_clears_an_undownloaded_candidate() {
    let app = offering_app();

    let refreshed = tauri::async_runtime::block_on(check_with_discovery(
        app.handle().clone(),
        |_, _, _| async { Ok(None) },
    ))
    .unwrap();

    assert_eq!(refreshed.phase, Phase::Idle);
    assert!(refreshed.version.is_none());
    assert!(refreshed.notes.is_none());
    assert_eq!(refreshed.downloaded, 0);
    assert!(refreshed.total.is_none());
    assert_eq!(refreshed.message.as_deref(), Some("Trunk is up to date"));
    assert!(tauri::async_runtime::block_on(download(app.handle().clone(), "2.0.0")).is_err());
}

#[test]
fn no_update_refresh_preserves_a_download_ready_to_install() {
    let app = prepared_app();

    let refreshed = tauri::async_runtime::block_on(check_with_discovery(
        app.handle().clone(),
        |_, _, _| async { Ok(None) },
    ))
    .unwrap();

    assert_eq!(refreshed.phase, Phase::Ready);
    assert_eq!(refreshed.version.as_deref(), Some("2.0.0"));
    assert_eq!(
        refreshed.message.as_deref(),
        Some("The downloaded update is ready to install")
    );
    let token = prepare(app.handle(), "2.0.0").unwrap();
    abort(app.handle(), &token).unwrap();
}

#[test]
fn a_copy_that_cannot_install_updates_still_finds_newer_versions() {
    let fixture = PersistenceFixture::new();
    initialize(fixture.app.handle());

    let result = tauri::async_runtime::block_on(check_with_sources(
        fixture.app.handle().clone(),
        |_| async {
            Ok(br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false,"body":null}"#.to_vec())
        },
        |_, _, _| async { panic!("Unsigned discovery must not request an installer feed") },
    ))
    .unwrap();

    assert_eq!(result.phase, Phase::Available);
    assert_eq!(result.version.as_deref(), Some("999.0.0"));
    assert!(!result.eligible);
    assert!(
        tauri::async_runtime::block_on(download(fixture.app.handle().clone(), "999.0.0")).is_err()
    );
    assert!(prepare(fixture.app.handle(), "999.0.0").is_err());
}

#[test]
fn a_copy_that_installs_updates_asks_only_for_a_signed_one() {
    let app = prepared_app();

    let result = tauri::async_runtime::block_on(check_with_sources(
        app.handle().clone(),
        |_| async { panic!("an installable copy must not request the unsigned release") },
        |_, _, _| async { Ok(None) },
    ))
    .unwrap();

    assert_eq!(result.phase, Phase::Ready);
    assert_eq!(result.version.as_deref(), Some("2.0.0"));
}

#[test]
fn release_check_failure_preserves_a_previous_notice_and_allows_retry() {
    let fixture = PersistenceFixture::new();
    tauri::async_runtime::block_on(check_release_with_fetch(
        fixture.app.handle().clone(),
        |_| async { Ok(br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false}"#.to_vec()) },
    ))
    .unwrap();

    let result = tauri::async_runtime::block_on(check_release_with_fetch(
        fixture.app.handle().clone(),
        |_| async { Err(offline()) },
    ));

    assert_eq!(result.err(), Some(offline()));
    let snapshot = status(fixture.app.handle());
    assert_eq!(snapshot.phase, Phase::Available);
    assert_eq!(snapshot.version.as_deref(), Some("999.0.0"));
    assert_eq!(snapshot.message.as_deref(), Some("offline"));
    assert!(
        tauri::async_runtime::block_on(check_release_with_fetch(
            fixture.app.handle().clone(),
            |_| async {
                Ok(br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false}"#.to_vec())
            },
        ))
        .is_ok()
    );
}

#[test]
fn current_release_clears_a_previous_notice() {
    let fixture = PersistenceFixture::new();
    tauri::async_runtime::block_on(check_release_with_fetch(
        fixture.app.handle().clone(),
        |_| async { Ok(br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false}"#.to_vec()) },
    ))
    .unwrap();
    let current = status(fixture.app.handle()).current_version;

    let snapshot = tauri::async_runtime::block_on(check_release_with_fetch(
        fixture.app.handle().clone(),
        |_| async move {
            Ok(serde_json::to_vec(
                &json!({"tag_name":format!("v{current}"),"draft":false,"prerelease":false}),
            )
            .unwrap())
        },
    ))
    .unwrap();

    assert_eq!(snapshot.phase, Phase::Manual);
    assert!(snapshot.version.is_none());
    assert_eq!(snapshot.message.as_deref(), Some("Trunk is up to date"));
}

#[test]
fn release_checks_cannot_replace_recovery_state() {
    let fixture = PersistenceFixture::after_installing("0.1.0");
    std::fs::write(fixture.path("trunk-prefs.json"), "{broken").unwrap();
    initialize(fixture.app.handle());

    let result = tauri::async_runtime::block_on(check_release_with_fetch(
        fixture.app.handle().clone(),
        |_| async { panic!("recovery must not start a request") },
    ));

    assert!(result.is_err());
    assert_eq!(status(fixture.app.handle()).phase, Phase::Recovery);
}

#[test]
fn a_check_that_ends_once_saved_data_failed_to_open_leaves_recovery_in_place() {
    let fixture = PersistenceFixture::after_installing("0.1.0");
    let app = fixture.app.handle();
    initialize(app);

    let checked =
        tauri::async_runtime::block_on(check_release_with_fetch(app.clone(), |_| async {
            std::fs::write(fixture.path("trunk-prefs.json"), "{broken").unwrap();
            assert!(ready(app).is_err());

            Ok(br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false}"#.to_vec())
        }))
        .unwrap();

    assert_eq!(checked.phase, Phase::Recovery);
    assert!(checked.message.unwrap().contains("Quit Trunk"));
}

mod when_the_feed_cannot_serve_a_copy_that_installs_updates {
    use super::*;
    use crate::updates::fixture::offered_update;

    const NEWER: &[u8] = br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false}"#;

    fn copy_without_an_offer() -> tauri::App<tauri::test::MockRuntime> {
        let app = updating_app();
        UpdateState::of(app.handle()).target = Some(Target::MacAppleSilicon);

        app
    }

    fn check_after(
        app: &tauri::App<tauri::test::MockRuntime>,
        refusal: TrunkError,
    ) -> Result<UpdateStatus, TrunkError> {
        tauri::async_runtime::block_on(check_with_sources(
            app.handle().clone(),
            |_| async { Ok(NEWER.to_vec()) },
            |_, _, _| async { Err(refusal) },
        ))
    }

    #[test]
    fn it_hears_of_the_release_and_installs_it_by_hand() {
        let app = copy_without_an_offer();

        let status = check_after(&app, network::untrusted("no feed for this target")).unwrap();

        assert_eq!(status.phase, Phase::Available);
        assert_eq!(status.version.as_deref(), Some("999.0.0"));
        assert!(!status.eligible);
    }

    #[test]
    fn a_feed_that_answers_offers_its_update_to_download() {
        let app = copy_without_an_offer();
        let update = offered_update(&app);

        let status = tauri::async_runtime::block_on(check_with_discovery(
            app.handle().clone(),
            |_, _, _| async { Ok(Some(update)) },
        ))
        .unwrap();

        assert_eq!(status.phase, Phase::Available);
        assert_eq!(status.version.as_deref(), Some("2.0.0"));
        assert_eq!(status.message, None);
        assert!(status.eligible);
    }

    #[test]
    fn a_later_feed_brings_the_installable_offer_back() {
        let app = copy_without_an_offer();
        check_after(&app, offline()).unwrap();
        let update = offered_update(&app);

        let status = tauri::async_runtime::block_on(check_with_sources(
            app.handle().clone(),
            |_| async { panic!("the feed answered") },
            |_, _, _| async { Ok(Some(update)) },
        ))
        .unwrap();

        assert_eq!(status.version.as_deref(), Some("2.0.0"));
        assert!(status.eligible);
    }

    #[test]
    fn the_installable_offer_it_already_has_stays() {
        let app = offering_app();

        let checked = check_after(&app, offline());

        assert_eq!(checked.err(), Some(offline()));
        assert_eq!(status(app.handle()).version.as_deref(), Some("2.0.0"));
        assert!(status(app.handle()).eligible);
    }

    #[test]
    fn a_release_this_machine_cannot_run_is_not_offered_by_hand() {
        let app = copy_without_an_offer();
        let refusal = TrunkError::new(Code::UpdateUnsupported, "needs a newer macOS");

        let checked = check_after(&app, refusal.clone());

        assert_eq!(checked.err(), Some(refusal));
        assert_eq!(status(app.handle()).version, None);
    }
}

#[tokio::test]
async fn release_checks_hold_request_ownership_until_completion() {
    let fixture = PersistenceFixture::new();
    let (started, observed) = tokio::sync::oneshot::channel();
    let (complete, response) = tokio::sync::oneshot::channel();
    let first = tokio::spawn(check_release_with_fetch(
        fixture.app.handle().clone(),
        |_| async {
            started.send(()).unwrap();
            response.await.unwrap()
        },
    ));
    observed.await.unwrap();

    let second = check_release_with_fetch(fixture.app.handle().clone(), |_| async {
        panic!("a second request must not start")
    })
    .await;

    assert!(second.is_err());
    assert_eq!(status(fixture.app.handle()).phase, Phase::Checking);
    complete
        .send(Ok(
            br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false}"#.to_vec(),
        ))
        .unwrap();
    assert_eq!(first.await.unwrap().unwrap().phase, Phase::Available);
}

#[test]
fn a_copy_that_cannot_install_updates_asks_for_no_signed_one() {
    let app = updating_app();

    let refused = tauri::async_runtime::block_on(check_with_discovery(
        app.handle().clone(),
        |_, _, _| async { panic!("nothing here could install what the feed offers") },
    ));

    assert_eq!(
        refused.err().map(|error| error.code),
        Some(Code::UpdateUnsupported)
    );
    assert_eq!(status(app.handle()).phase, Phase::Manual);
}

#[test]
fn a_cancelled_check_keeps_its_place_until_it_ends() {
    let app = prepared_app();
    let mut second = None;

    let first = check_with_discovery(app.handle().clone(), |_, _, _| async {
        cancel(app.handle());
        let refused = check_with_discovery(app.handle().clone(), |_, _, _| async {
            panic!("a second check must not start")
        });
        second = refused.await.err();

        Ok(None)
    });
    tauri::async_runtime::block_on(first).unwrap();

    assert_eq!(second.map(|error| error.code), Some(Code::UpdateActive));
}

#[test]
fn cancelling_reaches_the_check_on_its_way() {
    let app = prepared_app();

    let stopped = tauri::async_runtime::block_on(check_with_discovery(
        app.handle().clone(),
        |handle, _, cancellation| async move {
            assert_eq!(cancel(&handle).phase, Phase::Checking);
            cancellation.cancelled().await;

            Err(offline())
        },
    ));

    assert_eq!(stopped.err(), Some(offline()));
    assert_eq!(status(app.handle()).phase, Phase::Ready);
}

#[test]
fn a_download_is_not_prepared_while_a_check_runs() {
    let app = prepared_app();
    let mut refused = None;

    tauri::async_runtime::block_on(check_with_discovery(
        app.handle().clone(),
        |_, _, _| async {
            refused = prepare(app.handle(), "2.0.0").err();

            Ok(None)
        },
    ))
    .unwrap();

    assert_eq!(refused.map(|error| error.code), Some(Code::UpdateStale));
}

#[test]
fn no_check_starts_while_an_update_is_prepared() {
    let app = prepared_app();
    prepare(app.handle(), "2.0.0").unwrap();

    let refused = tauri::async_runtime::block_on(check_with_discovery(
        app.handle().clone(),
        |_, _, _| async { panic!("preparation must not start a request") },
    ));

    assert_eq!(
        refused.err().map(|error| error.code),
        Some(Code::UpdateActive)
    );
    assert_eq!(status(app.handle()).phase, Phase::Preparing);
}
