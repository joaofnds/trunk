use std::fs;

use trunk_git::test_repo::fixture;

use super::settings_version;
use crate::history::blame::ROOT_LIST;

#[test]
fn a_file_no_blame_reads_leaves_the_version_where_it_was() {
    let (dir, _repo) = fixture();
    let before = settings_version(dir.path()).unwrap();

    fs::write(dir.path().join("notes.txt"), "to do\n").unwrap();

    assert_eq!(settings_version(dir.path()).unwrap(), before);
}

#[test]
fn an_ignore_list_written_to_moves_the_version() {
    let (dir, _repo) = fixture();
    fs::write(dir.path().join(ROOT_LIST), "").unwrap();
    let before = settings_version(dir.path()).unwrap();

    fs::write(dir.path().join(ROOT_LIST), "# reformats\n").unwrap();

    assert_ne!(settings_version(dir.path()).unwrap(), before);
}
