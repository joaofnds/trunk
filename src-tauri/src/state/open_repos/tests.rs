use super::*;

#[test]
fn an_unregistered_path_is_not_open() {
    let open = OpenRepos::default();

    let err = open.path_for(&"/not/a/registered/repo".into()).unwrap_err();

    assert_eq!(err.code, Code::NotOpen);
}

#[test]
fn the_not_open_message_names_the_repository_not_its_location() {
    let open = OpenRepos::default();

    let err = open
        .path_for(&"/home/someone/code/trunk".into())
        .unwrap_err();

    assert_eq!(err.message, "Repository not open: trunk");
}

#[test]
fn a_key_with_no_final_component_names_itself() {
    let open = OpenRepos::default();

    let err = open.path_for(&"/".into()).unwrap_err();

    assert_eq!(err.message, "Repository not open: /");
}

#[test]
fn a_registered_path_resolves_to_its_location_on_disk() {
    let open = OpenRepos::from_iter([("key".into(), PathBuf::from("/on/disk"))]);

    assert_eq!(open.path_for(&"key".into()).unwrap(), Path::new("/on/disk"));
}
