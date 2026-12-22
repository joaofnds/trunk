use super::*;
use serde_json::json;
use tempfile::TempDir;

#[test]
fn get_on_an_empty_dir_returns_none_without_creating_a_file() {
    let dir = TempDir::new().unwrap();

    let got = prefs_get_inner(dir.path(), &PrefsState::default(), "zoom_level").unwrap();

    assert_eq!(got, None);
    assert!(!dir.path().join(PREFS_FILE).exists());
}

#[test]
fn round_trips_a_set_value_within_one_state() {
    let dir = TempDir::new().unwrap();
    let state = PrefsState::default();

    prefs_set_inner(dir.path(), &state, "zoom_level".into(), json!(1.5)).unwrap();

    let got = prefs_get_inner(dir.path(), &state, "zoom_level").unwrap();
    assert_eq!(got, Some(json!(1.5)));
}

#[test]
fn a_fresh_state_reads_the_value_a_previous_state_persisted() {
    let dir = TempDir::new().unwrap();
    prefs_set_inner(
        dir.path(),
        &PrefsState::default(),
        "zoom_level".into(),
        json!(2.0),
    )
    .unwrap();

    let got = prefs_get_inner(dir.path(), &PrefsState::default(), "zoom_level").unwrap();

    assert_eq!(got, Some(json!(2.0)));
}

#[test]
fn serves_values_from_a_plugin_written_flat_json_file() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(PREFS_FILE),
        r#"{"column_visibility":{"sha":false},"zoom_level":1.25}"#,
    )
    .unwrap();

    let got = prefs_get_inner(dir.path(), &PrefsState::default(), "column_visibility").unwrap();

    assert_eq!(got, Some(json!({"sha": false})));
}

#[test]
fn a_stored_null_round_trips_as_null() {
    let dir = TempDir::new().unwrap();
    let state = PrefsState::default();

    prefs_set_inner(dir.path(), &state, "open_repo".into(), Value::Null).unwrap();

    let got = prefs_get_inner(dir.path(), &PrefsState::default(), "open_repo").unwrap();
    assert_eq!(got, Some(Value::Null));
}

#[test]
fn quarantines_an_unparseable_file_and_proceeds_empty() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(PREFS_FILE), "{not json").unwrap();
    let state = PrefsState::default();

    let got = prefs_get_inner(dir.path(), &state, "zoom_level").unwrap();

    assert_eq!(got, None);
    assert!(!dir.path().join(PREFS_FILE).exists());
    assert!(dir.path().join("trunk-prefs.json.corrupt").exists());

    prefs_set_inner(dir.path(), &state, "zoom_level".into(), json!(1.0)).unwrap();
    let reread = prefs_get_inner(dir.path(), &PrefsState::default(), "zoom_level").unwrap();
    assert_eq!(reread, Some(json!(1.0)));
}

#[cfg(unix)]
fn set_dir_mode(dir: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
#[test]
fn an_unreadable_file_reports_an_error_instead_of_serving_an_empty_map() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(PREFS_FILE);
    fs::write(&path, r#"{"zoom_level":1.5}"#).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();

    let err = prefs_get_inner(dir.path(), &PrefsState::default(), "zoom_level").unwrap_err();

    assert_eq!(err.code, Code::Io);
    assert!(!dir.path().join("trunk-prefs.json.corrupt").exists());
}

#[cfg(unix)]
#[test]
fn a_failed_write_does_not_leave_the_value_readable() {
    let dir = TempDir::new().unwrap();
    let state = PrefsState::default();
    set_dir_mode(dir.path(), 0o555);

    let result = prefs_set_inner(dir.path(), &state, "zoom_level".into(), json!(1.5));
    set_dir_mode(dir.path(), 0o755);

    assert!(result.is_err());
    let got = prefs_get_inner(dir.path(), &state, "zoom_level").unwrap();
    assert_eq!(got, None);
}

#[cfg(unix)]
#[test]
fn a_failed_write_keeps_serving_the_previously_persisted_value() {
    let dir = TempDir::new().unwrap();
    let state = PrefsState::default();
    prefs_set_inner(dir.path(), &state, "zoom_level".into(), json!(1.0)).unwrap();
    set_dir_mode(dir.path(), 0o555);

    let result = prefs_set_inner(dir.path(), &state, "zoom_level".into(), json!(2.0));
    set_dir_mode(dir.path(), 0o755);

    assert!(result.is_err());
    let got = prefs_get_inner(dir.path(), &state, "zoom_level").unwrap();
    assert_eq!(got, Some(json!(1.0)));
}

fn save(writer: u64, revision: u64, tabs: Value, active_tab_id: String) -> TabSave {
    TabSave {
        writer,
        revision,
        tabs,
        tab_groups: json!({ "groups": [] }),
        active_tab_id,
    }
}

#[cfg(unix)]
#[test]
fn a_failed_tab_save_leaves_the_last_good_snapshot_and_allows_a_retry() {
    let dir = TempDir::new().unwrap();
    let state = PrefsState::default();
    let writer = prefs_open_tabs_inner(dir.path(), &state).unwrap().writer;
    let saved = json!([{ "id": "stay", "repoPath": null, "repoName": "Stay" }]);
    let closed = json!([{ "id": "new", "repoPath": null, "repoName": "New Tab" }]);
    prefs_set_tabs_inner(
        dir.path(),
        &state,
        save(writer, 1, saved.clone(), "stay".into()),
    )
    .unwrap();
    set_dir_mode(dir.path(), 0o555);

    let failed = prefs_set_tabs_inner(
        dir.path(),
        &state,
        save(writer, 3, closed.clone(), "new".into()),
    );
    set_dir_mode(dir.path(), 0o755);
    prefs_set_tabs_inner(
        dir.path(),
        &state,
        save(writer, 2, json!([]), "earlier".into()),
    )
    .unwrap();

    assert!(failed.is_err());
    assert_eq!(
        prefs_get_inner(dir.path(), &state, OPEN_TABS).unwrap(),
        Some(saved.clone())
    );
    assert_eq!(
        prefs_get_inner(dir.path(), &state, ACTIVE_TAB_ID).unwrap(),
        Some(json!("stay"))
    );
    let on_disk = load_from_disk(dir.path()).unwrap();
    assert_eq!(on_disk.get(OPEN_TABS), Some(&saved));
    assert_eq!(on_disk.get(ACTIVE_TAB_ID), Some(&json!("stay")));

    prefs_set_tabs_inner(
        dir.path(),
        &state,
        save(writer, 4, closed.clone(), "new".into()),
    )
    .unwrap();

    let restarted = prefs_open_tabs_inner(dir.path(), &PrefsState::default()).unwrap();
    assert_eq!(restarted.tabs, Some(closed));
    assert_eq!(restarted.active_tab_id, Some(json!("new")));
}

#[test]
fn a_remount_can_save_its_first_choice_and_rejects_the_previous_writer() {
    let dir = TempDir::new().unwrap();
    let state = PrefsState::default();
    let before = prefs_open_tabs_inner(dir.path(), &state).unwrap().writer;
    let tabs = json!([
        { "id": "first", "repoPath": "/repo", "repoName": "First" },
        { "id": "second", "repoPath": null, "repoName": "Second" },
    ]);
    prefs_set_tabs_inner(
        dir.path(),
        &state,
        save(before, 5, tabs.clone(), "first".into()),
    )
    .unwrap();
    let after = prefs_open_tabs_inner(dir.path(), &state).unwrap();

    prefs_set_tabs_inner(
        dir.path(),
        &state,
        save(after.writer, 1, tabs.clone(), "second".into()),
    )
    .unwrap();
    let old = prefs_set_tabs_inner(
        dir.path(),
        &state,
        save(before, 6, tabs.clone(), "first".into()),
    );

    assert_eq!(after.tabs, Some(tabs));
    assert_eq!(after.active_tab_id, Some(json!("first")));
    assert_eq!(old.unwrap_err().code, Code::TabSessionReplaced);
    assert_eq!(
        load_from_disk(dir.path()).unwrap().get(ACTIVE_TAB_ID),
        Some(&json!("second"))
    );
}

#[test]
fn the_tab_groups_come_back_with_the_tabs_they_were_saved_with() {
    let dir = TempDir::new().unwrap();
    let state = PrefsState::default();
    let writer = prefs_open_tabs_inner(dir.path(), &state).unwrap().writer;
    let tabs = json!([{ "id": "first", "repoPath": "/repo", "repoName": "First" }]);
    let groups = json!({
        "groups": [{
            "id": "work", "name": "Work", "color": 2, "folded": true, "members": ["first"],
        }],
    });
    let mut snapshot = save(writer, 1, tabs, "first".into());
    snapshot.tab_groups = groups.clone();

    prefs_set_tabs_inner(dir.path(), &state, snapshot).unwrap();

    let restarted = prefs_open_tabs_inner(dir.path(), &PrefsState::default()).unwrap();
    assert_eq!(restarted.tab_groups, Some(groups));
}

#[test]
fn leaves_no_tmp_file_after_a_set() {
    let dir = TempDir::new().unwrap();

    prefs_set_inner(dir.path(), &PrefsState::default(), "k".into(), json!(true)).unwrap();

    let tmp_leftovers: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| {
            std::path::Path::new(name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("tmp"))
        })
        .collect();
    assert_eq!(tmp_leftovers, Vec::<String>::new());
}
