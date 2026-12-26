use super::*;

#[test]
fn a_program_started_through_a_link_is_found_behind_it() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().canonicalize().unwrap();
    let program = folder.join("Trunk.app");
    std::fs::write(&program, "").unwrap();
    let command = folder.join("trunk");
    std::os::unix::fs::symlink(&program, &command).unwrap();

    assert_eq!(behind_a_link(&command), Some(program));
}

#[test]
fn a_program_started_from_a_linked_folder_is_found_behind_it() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().canonicalize().unwrap();
    let applications = folder.join("Applications");
    std::fs::create_dir(&applications).unwrap();
    std::fs::write(applications.join("trunk"), "").unwrap();
    let linked = folder.join("linked");
    std::os::unix::fs::symlink(&applications, &linked).unwrap();

    assert_eq!(
        behind_a_link(&linked.join("trunk")),
        Some(applications.join("trunk"))
    );
}

#[test]
fn a_program_started_from_its_own_path_has_no_link_to_follow() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().canonicalize().unwrap().join("trunk");
    std::fs::write(&program, "").unwrap();

    assert_eq!(behind_a_link(&program), None);
}
