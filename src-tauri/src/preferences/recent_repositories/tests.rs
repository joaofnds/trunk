use trunk_git::error::Code;

use super::*;

fn prefs(json: &str) -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    std::fs::write(data.path().join("trunk-prefs.json"), json).unwrap();
    data
}

#[test]
fn the_recent_repositories_are_the_paths_the_recent_picker_lists_in_its_order() {
    let data = prefs(
        r#"{"recent_repos":[
                {"name":"trunk","path":"/Users/ada/code/trunk"},
                {"name":"atlas","path":"/Users/ada/code/atlas"}
            ],"theme":"dark"}"#,
    );

    assert_eq!(
        recent_repositories(data.path()).unwrap(),
        ["/Users/ada/code/trunk", "/Users/ada/code/atlas"]
    );
}

#[test]
fn the_recent_repositories_leave_out_the_ones_on_other_machines() {
    let data = prefs(
        r#"{"recent_repos":[
                {"name":"atlas on delta","path":"tailnet://delta/Users/ada/code/atlas"},
                {"name":"trunk","path":"/Users/ada/code/trunk"}
            ]}"#,
    );

    assert_eq!(
        recent_repositories(data.path()).unwrap(),
        ["/Users/ada/code/trunk"]
    );
}

#[test]
fn a_machine_whose_trunk_kept_no_preferences_has_no_recent_repositories() {
    let data = tempfile::tempdir().unwrap();

    assert_eq!(
        recent_repositories(data.path()).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn preferences_that_will_not_open_are_an_error_rather_than_no_recent_repositories() {
    let data = tempfile::tempdir().unwrap();
    std::fs::create_dir(data.path().join("trunk-prefs.json")).unwrap();

    let error = recent_repositories(data.path()).unwrap_err();

    assert_eq!(error.code, Code::IoError);
}

#[test]
fn damaged_preferences_list_no_recent_repositories_and_stay_as_they_are() {
    let data = prefs("{not json");

    let listed = recent_repositories(data.path()).unwrap();

    assert_eq!(listed, Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(data.path().join("trunk-prefs.json")).unwrap(),
        "{not json"
    );
}

#[test]
fn an_entry_that_is_not_a_recent_repository_is_left_out() {
    let data =
        prefs(r#"{"recent_repos":[{"name":"no path"},7,{"name":"ok","path":"/Users/ada/ok"}]}"#);

    assert_eq!(recent_repositories(data.path()).unwrap(), ["/Users/ada/ok"]);
}
