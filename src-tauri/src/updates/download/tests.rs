use tauri::App;
use tauri::test::MockRuntime;

use super::*;
use crate::updates::fixture::{PACKAGE, offering_app, prepared_app};
use crate::updates::{Phase, cancel, prepare, status};

#[test]
fn download_progress_reaches_the_panel_once_for_each_percent_it_shows() {
    const CHUNK: u64 = 16 * 1024;
    let total = 40 * 1024 * 1024;
    let gate = ProgressGate::default();

    let shown: Vec<u64> = (0..=total / CHUNK)
        .filter_map(|chunks| {
            gate.admit(Progress {
                downloaded: chunks * CHUNK,
                total: Some(total),
            })
        })
        .collect();

    assert_eq!(shown, (0..=100).collect::<Vec<_>>());
}

#[test]
fn download_progress_rounds_half_a_percent_up_as_the_panel_does() {
    let gate = ProgressGate::default();
    let shown = |downloaded| {
        gate.admit(Progress {
            downloaded,
            total: Some(200),
        })
    };

    assert_eq!(shown(0), Some(0));
    assert_eq!(shown(1), Some(1));
    assert_eq!(shown(2), None);
}

fn offline() -> TrunkError {
    TrunkError::new(Code::UpdateUndelivered, "offline")
}

fn download_answering(app: &App<MockRuntime>, answer: Result<Vec<u8>, TrunkError>) -> UpdateStatus {
    let download = download_with(app.handle().clone(), "2.0.0", |_, _| async { answer });

    tauri::async_runtime::block_on(download).unwrap()
}

fn refusal_of(app: &App<MockRuntime>, version: &str) -> TrunkError {
    let download = download_with(app.handle().clone(), version, |_, _| async {
        panic!("a refused download asks for nothing")
    });

    tauri::async_runtime::block_on(download).err().unwrap()
}

#[test]
fn a_finished_download_is_ready_to_install() {
    let app = offering_app();

    let finished = download_answering(&app, Ok(PACKAGE.to_vec()));

    assert_eq!(finished.phase, Phase::Ready);
    assert_eq!(finished.version.as_deref(), Some("2.0.0"));
    assert_eq!(finished.message, None);
    assert!(prepare(app.handle(), "2.0.0").is_ok());
}

#[test]
fn a_download_that_fails_says_why_and_leaves_the_update_to_try_again() {
    let app = offering_app();

    let failed = download_answering(&app, Err(offline()));

    assert_eq!(failed.phase, Phase::Available);
    assert_eq!(failed.version.as_deref(), Some("2.0.0"));
    assert_eq!(failed.message.as_deref(), Some("offline"));
    let retried = download_answering(&app, Ok(PACKAGE.to_vec()));
    assert_eq!(retried.phase, Phase::Ready);
}

#[test]
fn a_download_the_signature_does_not_cover_is_never_ready() {
    let app = offering_app();

    let refused = download_answering(&app, Ok(b"tampered".to_vec()));

    assert_eq!(refused.phase, Phase::Available);
    assert_eq!(
        refused.message.as_deref(),
        Some("The update is not signed for this copy of Trunk")
    );
    assert!(prepare(app.handle(), "2.0.0").is_err());
}

#[test]
fn a_running_download_shows_how_far_it_has_come() {
    let app = offering_app();
    let panel = app.handle().clone();
    let mut shown = None;

    let download = download_with(app.handle().clone(), "2.0.0", |_, _| async {
        let so_far = Progress {
            downloaded: 2,
            total: Some(4),
        };
        report(&panel, &ProgressGate::default(), so_far);
        shown = Some(status(&panel));

        Err(offline())
    });
    tauri::async_runtime::block_on(download).unwrap();

    let shown = shown.unwrap();
    assert_eq!(shown.phase, Phase::Downloading);
    assert_eq!((shown.downloaded, shown.total), (2, Some(4)));
}

#[test]
fn cancelling_reaches_the_download_on_its_way() {
    let app = offering_app();
    let panel = app.handle().clone();

    let download = download_with(
        app.handle().clone(),
        "2.0.0",
        |_, cancellation| async move {
            cancel(&panel);
            cancellation.cancelled().await;

            Err(offline())
        },
    );
    let stopped = tauri::async_runtime::block_on(download).unwrap();

    assert_eq!(stopped.phase, Phase::Available);
}

#[test]
fn a_second_download_is_refused_while_one_runs() {
    let app = offering_app();
    let mut second = None;

    let download = download_with(app.handle().clone(), "2.0.0", |_, _| async {
        let refused = download_with(app.handle().clone(), "2.0.0", |_, _| async {
            panic!("a second download must not start")
        });
        second = refused.await.err();

        Ok(PACKAGE.to_vec())
    });
    let finished = tauri::async_runtime::block_on(download).unwrap();

    assert_eq!(second.map(|error| error.code), Some(Code::UpdateActive));
    assert_eq!(finished.phase, Phase::Ready);
}

#[test]
fn a_version_that_was_not_offered_has_to_be_checked_for_first() {
    let app = offering_app();

    assert_eq!(refusal_of(&app, "3.0.0").code, Code::UpdateStale);
}

#[test]
fn an_update_already_downloaded_is_not_downloaded_again() {
    let app = prepared_app();

    let refused = refusal_of(&app, "2.0.0");

    assert_eq!(refused.code, Code::UpdateActive);
    assert_eq!(refused.message, "An update is already downloaded");
}
