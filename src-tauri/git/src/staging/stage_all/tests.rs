use std::fs;
use std::path::Path;

use git2::{IndexEntry, Repository};

use crate::error::{Code, TrunkError};
use crate::git_process;
use crate::staging::stage_paths;
use crate::status::{Change, working_tree};
use crate::test_repo::{TestRepository, commit_files, file, fixture};

fn stage_all(repo: &Repository) -> Result<(), TrunkError> {
    super::stage_all(repo, git_process::on_path)
}

mod when_an_untracked_repository_is_nested_in_the_working_tree {
    use super::*;

    const COMMIT_OF_ANOTHER_REPOSITORY: u32 = 0o160_000;

    fn nested_repository(parent: &Path) -> git2::Oid {
        let nested = Repository::init(parent.join("nested")).unwrap();
        fs::write(parent.join("nested/inside"), "1\n").unwrap();
        commit_files(&nested, &[("inside", Some("1\n"))]);

        nested.head().unwrap().target().unwrap()
    }

    fn staged_commit(repo: &Repository) -> Option<(git2::Oid, u32)> {
        let index = repo.index().unwrap();
        let entry = index.get_path(Path::new("nested"), 0)?;

        Some((entry.id, entry.mode))
    }

    #[test]
    fn stages_the_commit_it_is_at() {
        let (dir, repo) = fixture();
        let commit = nested_repository(dir.path());

        stage_all(&repo).unwrap();

        assert_eq!(
            staged_commit(&repo),
            Some((commit, COMMIT_OF_ANOTHER_REPOSITORY))
        );
    }

    #[test]
    fn stages_every_other_change() {
        let (dir, repo) = fixture();
        nested_repository(dir.path());
        fs::write(dir.path().join("a"), "1\n").unwrap();
        fs::write(dir.path().join("z"), "1\n").unwrap();

        stage_all(&repo).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap().staged,
            [
                file("a", Change::New),
                file("nested", Change::New),
                file("z", Change::New)
            ]
        );
    }

    #[test]
    fn staging_its_row_stages_the_same_commit() {
        let (dir, repo) = fixture();
        let commit = nested_repository(dir.path());

        stage_paths(&repo, &["nested/"], git_process::on_path).unwrap();

        assert_eq!(
            staged_commit(&repo),
            Some((commit, COMMIT_OF_ANOTHER_REPOSITORY))
        );
    }

    #[test]
    fn refuses_one_with_no_commit_yet_and_stages_nothing() {
        let (dir, repo) = fixture();
        Repository::init(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested/inside"), "1\n").unwrap();
        fs::write(dir.path().join("a"), "1\n").unwrap();

        let refused = stage_all(&repo);

        assert_eq!(refused.map_err(|error| error.code), Err(Code::StageFailed));
        assert_eq!(working_tree(&repo).unwrap().staged, []);
    }
}

/// Shown as text, the conflicted file's name is the same as the other file's.
#[test]
fn stages_a_file_beside_a_conflicted_one_whose_name_is_not_utf_8() {
    let repository = TestRepository::builder()
        .with_a_conflict_over("file.txt")
        .build();
    let conflicted = b"version-\xff.txt";
    let repo = repository.repo();
    let mut index = repo.index().unwrap();
    for stage in 1..=3 {
        let side = index.get_path(Path::new("file.txt"), stage).unwrap();
        index
            .add(&IndexEntry {
                path: conflicted.to_vec(),
                ..side
            })
            .unwrap();
    }
    index.write().unwrap();
    repository.write("version-\u{fffd}.txt", "new file");

    stage_all(&repo).unwrap();

    index.read(true).unwrap();
    let stages = |name: &[u8]| -> Vec<_> {
        index
            .iter()
            .filter(|entry| entry.path == name)
            .map(|entry| entry.id)
            .collect()
    };
    assert_eq!(
        repository.staged_content("version-\u{fffd}.txt"),
        "new file"
    );
    assert_eq!(stages(conflicted), stages(b"file.txt"));
    assert_eq!(stages(conflicted).len(), 3);
}
