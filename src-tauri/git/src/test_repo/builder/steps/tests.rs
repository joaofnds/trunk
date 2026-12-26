use std::fs::File;

use super::{Build, BuildStep};
use crate::status::{Change, working_tree};
use crate::test_repo::file;

#[test]
fn an_edit_in_the_clock_tick_of_the_version_it_replaces_is_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    let mut build = Build::start(dir.path());
    let mut config = build.repository().config().unwrap();
    config.set_bool("core.trustctime", false).unwrap();
    build.run(&write_a_txt("a"));
    build.run(&BuildStep::Commit {
        message: "First".to_owned(),
        secs: None,
    });
    let committed = path.metadata().unwrap().modified().unwrap();
    build.run(&write_a_txt("b"));
    let edited = File::options().write(true).open(&path).unwrap();
    edited.set_modified(committed).unwrap();

    build.finish();

    let unstaged = working_tree(build.repository()).unwrap().unstaged;
    assert_eq!(unstaged, [file("a.txt", Change::Modified)]);
}

fn write_a_txt(content: &str) -> BuildStep {
    BuildStep::WriteFile {
        path: "a.txt".to_owned(),
        content: content.as_bytes().to_vec(),
    }
}
