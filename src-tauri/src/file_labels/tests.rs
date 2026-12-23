use super::*;

#[test]
fn full_path_round_trips_through_the_preferences_file() {
    let dir = tempfile::tempdir().unwrap();
    Style::FullPath
        .save(dir.path(), &Preferences::default())
        .unwrap();

    let reopened = Preferences::default();
    assert_eq!(
        reopened.get(dir.path(), "file_label_style").unwrap(),
        Some("full-path".into())
    );
    assert_eq!(Style::load(dir.path(), &reopened).unwrap(), Style::FullPath);
}

#[test]
fn only_the_latest_choice_waits_behind_an_active_save() {
    let gate = ActivityState::default();
    let lease = || gate.acquire_menu_save().unwrap();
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
