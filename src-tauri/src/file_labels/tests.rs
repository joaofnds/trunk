use super::*;

#[test]
fn full_path_round_trips_through_the_preferences_file() {
    let dir = tempfile::tempdir().unwrap();
    Style::FullPath
        .save(dir.path(), &PrefsState::default())
        .unwrap();

    let reopened = PrefsState::default();
    assert_eq!(
        prefs_get_inner(dir.path(), &reopened, "file_label_style").unwrap(),
        Some("full-path".into())
    );
    assert_eq!(Style::load(dir.path(), &reopened).unwrap(), Style::FullPath);
}

#[test]
fn only_the_latest_choice_waits_behind_an_active_save() {
    let gate = ActivityState::default();
    let lease = || gate.acquire_preference_save().unwrap();
    let mut labels = Selection::default();

    let active = labels.choose(Style::FullPath, lease()).unwrap();
    assert!(labels.choose(Style::FullPath, lease()).is_none());
    assert!(labels.choose(Style::FilenameFirst, lease()).is_none());

    assert!(!labels.restore_if_current(active.revision, Style::FullPath));
    assert_eq!(labels.current, Style::FilenameFirst);
    let latest = labels.next_save().unwrap();
    assert_eq!(latest.style, Style::FilenameFirst);
    assert!(labels.restore_if_current(latest.revision, Style::FullPath));
    assert_eq!(labels.current, Style::FullPath);
    assert!(labels.next_save().is_none());
}
