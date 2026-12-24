use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use git2::Repository;
use tempfile::TempDir;

use crate::diff::{DiffRequestOptions, Hunk};
use crate::error::{Code, TrunkError};
use crate::staging::{LineSelection, discard_lines, stage_all, stage_lines, stage_paths};
use crate::status::{Change, working_tree};
use crate::test_repo::{commit_files, conflict, file, fixture, stage};
use crate::users_git;

const HIDES: &str = "sed s/secret/hidden/";

/// A repository that sends each `.key` file through the filter `hide`, whose clean
/// command is `clean`, as git-crypt sends the files it hides.
fn hiding_keys_with(clean: &str) -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(".gitattributes", Some("*.key filter=hide\n"))]);
    let mut config = repo.config().unwrap();
    config.set_str("filter.hide.clean", clean).unwrap();
    config.set_bool("filter.hide.required", true).unwrap();

    (dir, repo)
}

/// What the index on disk holds for `path`.
fn staged_text(repo: &Repository, path: &str) -> Option<String> {
    let mut index = repo.index().unwrap();
    index.read(true).unwrap();
    let entry = index.get_path(Path::new(path), 0)?;
    let blob = repo.find_blob(entry.id).unwrap();

    Some(String::from_utf8(blob.content().to_vec()).unwrap())
}

fn code(result: Result<(), TrunkError>) -> Result<(), Code> {
    result.map_err(|error| error.code)
}

mod staging_chosen_files {
    use super::*;

    fn stage_chosen(repo: &Repository, paths: &[&str]) -> Result<(), TrunkError> {
        stage_paths(repo, paths, users_git::on_path)
    }

    #[test]
    fn stores_what_the_filter_makes() {
        let (dir, repo) = hiding_keys_with(HIDES);
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_chosen(&repo, &["a.key"]).unwrap();

        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a hidden\n");
    }

    #[test]
    fn leaves_no_change_unstaged() {
        let (dir, repo) = hiding_keys_with(HIDES);
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_chosen(&repo, &["a.key"]).unwrap();

        let left = working_tree(&repo).unwrap();
        assert_eq!(left.staged, [file("a.key", Change::New)]);
        assert_eq!(left.unstaged, []);
    }

    #[test]
    fn stages_the_ordinary_files_chosen_with_it() {
        let (dir, repo) = hiding_keys_with(HIDES);
        commit_files(&repo, &[("gone", Some("1\n")), ("kept", Some("1\n"))]);
        fs::remove_file(dir.path().join("gone")).unwrap();
        fs::write(dir.path().join("kept"), "2\n").unwrap();
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_chosen(&repo, &["a.key", "gone", "kept"]).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap().staged,
            [
                file("a.key", Change::New),
                file("gone", Change::Deleted),
                file("kept", Change::Modified)
            ]
        );
    }

    #[test]
    fn stages_one_whose_directory_takes_the_place_of_a_file() {
        let (dir, repo) = hiding_keys_with(HIDES);
        commit_files(&repo, &[("a", Some("1\n"))]);
        fs::remove_file(dir.path().join("a")).unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a/b.key"), "a secret\n").unwrap();

        stage_chosen(&repo, &["a/b.key", "a"]).unwrap();

        assert_eq!(staged_text(&repo, "a/b.key").unwrap(), "a hidden\n");
        assert_eq!(staged_text(&repo, "a"), None);
    }

    #[test]
    fn refuses_one_that_would_drop_a_file_not_chosen() {
        let (dir, repo) = hiding_keys_with(HIDES);
        commit_files(&repo, &[("a", Some("1\n"))]);
        fs::remove_file(dir.path().join("a")).unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a/b.key"), "a secret\n").unwrap();

        let refused = stage_chosen(&repo, &["a/b.key"]);

        assert_eq!(code(refused), Err(Code::IndexConflict));
        assert_eq!(staged_text(&repo, "a").unwrap(), "1\n");
    }

    #[test]
    fn stores_what_the_filter_makes_when_only_the_index_still_names_it() {
        let (dir, repo) = hiding_keys_with(HIDES);
        fs::remove_file(dir.path().join(".gitattributes")).unwrap();
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_chosen(&repo, &["a.key"]).unwrap();

        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a hidden\n");
    }

    #[test]
    fn keeps_the_line_endings_the_index_already_holds() {
        let (dir, repo) = hiding_keys_with(HIDES);
        commit_files(&repo, &[("a.key", Some("one\r\n"))]);
        let attributes = "*.key filter=hide text=auto\n";
        commit_files(&repo, &[(".gitattributes", Some(attributes))]);
        fs::write(dir.path().join("a.key"), "a secret\r\n").unwrap();

        stage_chosen(&repo, &["a.key"]).unwrap();

        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a hidden\r\n");
    }

    #[test]
    fn stores_an_encoded_file_as_utf_8() {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[(
                ".gitattributes",
                Some("*.txt working-tree-encoding=UTF-16LE\n"),
            )],
        );
        fs::write(dir.path().join("a.txt"), b"h\0i\0\n\0").unwrap();

        stage_chosen(&repo, &["a.txt"]).unwrap();

        assert_eq!(staged_text(&repo, "a.txt").unwrap(), "hi\n");
    }

    #[test]
    fn stores_the_file_as_it_is_when_nobody_set_the_filter_up() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[(".gitattributes", Some("*.key filter=hide\n"))]);
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_chosen(&repo, &["a.key"]).unwrap();

        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a secret\n");
    }

    #[test]
    fn stages_none_of_them_when_the_filter_fails() {
        let (dir, repo) = hiding_keys_with("false");
        fs::write(dir.path().join("a"), "1\n").unwrap();
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        let refused = stage_chosen(&repo, &["a", "a.key"]);

        assert_eq!(code(refused), Err(Code::StageFailed));
        assert_eq!(working_tree(&repo).unwrap().staged, []);
    }

    #[test]
    fn refuses_one_with_a_conflict() {
        let (dir, repo) = hiding_keys_with(HIDES);
        conflict(&repo, "a.key", ["base\n", "ours\n", "theirs\n"]);
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        let refused = stage_chosen(&repo, &["a.key"]);

        assert_eq!(code(refused), Err(Code::FileConflicted));
    }
}

mod staging_every_change {
    use super::*;

    #[test]
    fn stores_what_the_filter_makes_beside_the_ordinary_changes() {
        let (dir, repo) = hiding_keys_with(HIDES);
        commit_files(&repo, &[("gone", Some("1\n"))]);
        fs::remove_file(dir.path().join("gone")).unwrap();
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_all(&repo, users_git::on_path).unwrap();

        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a hidden\n");
        assert_eq!(staged_text(&repo, "gone"), None);
        assert_eq!(working_tree(&repo).unwrap().unstaged, []);
    }

    #[test]
    fn stages_a_directory_that_became_a_link_to_the_same_files() {
        let (dir, repo) = hiding_keys_with(HIDES);
        fs::create_dir(dir.path().join("conf")).unwrap();
        commit_files(&repo, &[("conf/x", Some("1\n"))]);
        fs::rename(dir.path().join("conf"), dir.path().join("shared")).unwrap();
        symlink("shared", dir.path().join("conf")).unwrap();
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_all(&repo, users_git::on_path).unwrap();

        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a hidden\n");
        assert_eq!(staged_text(&repo, "conf").unwrap(), "shared");
        assert_eq!(working_tree(&repo).unwrap().unstaged, []);
    }

    #[test]
    fn leaves_a_conflicted_file_conflicted() {
        let (dir, repo) = hiding_keys_with(HIDES);
        conflict(&repo, "b.key", ["base\n", "ours\n", "theirs\n"]);
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_all(&repo, users_git::on_path).unwrap();

        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a hidden\n");
        assert_eq!(working_tree(&repo).unwrap().conflicted.len(), 1);
    }

    #[test]
    fn stages_nothing_when_the_filter_fails() {
        let (dir, repo) = hiding_keys_with("false");
        fs::write(dir.path().join("a"), "1\n").unwrap();
        fs::write(dir.path().join("b.key"), "a secret\n").unwrap();

        let refused = stage_all(&repo, users_git::on_path);

        assert_eq!(code(refused), Err(Code::StageFailed));
        assert_eq!(working_tree(&repo).unwrap().staged, []);
    }
}

mod when_another_git_stages_while_the_filter_runs {
    use super::*;

    fn another_git(repo: &Repository) -> Repository {
        Repository::open(repo.workdir().unwrap()).unwrap()
    }

    #[test]
    fn keeps_what_it_staged() {
        let (dir, repo) = hiding_keys_with(HIDES);
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        stage_paths(&repo, &["a.key"], |repo| {
            let other = another_git(repo);
            if staged_text(&other, "other").is_none() {
                stage(&other, &[("other", "1\n")]);
            }
            users_git::on_path(repo)
        })
        .unwrap();

        assert_eq!(staged_text(&repo, "other").unwrap(), "1\n");
        assert_eq!(staged_text(&repo, "a.key").unwrap(), "a hidden\n");
    }

    #[test]
    fn refuses_once_it_stages_again_on_every_try() {
        let (dir, repo) = hiding_keys_with(HIDES);
        fs::write(dir.path().join("a.key"), "a secret\n").unwrap();

        let refused = stage_paths(&repo, &["a.key"], |repo| {
            let other = another_git(repo);
            let before = staged_text(&other, "other").unwrap_or_default();
            stage(&other, &[("other", &format!("{before}again\n"))]);
            users_git::on_path(repo)
        });

        assert_eq!(code(refused), Err(Code::GitLocked));
        assert_eq!(staged_text(&repo, "a.key"), None);
        assert!(staged_text(&repo, "other").is_some());
    }
}

mod acting_on_some_of_its_lines {
    use super::*;

    const EVERY_HUNK: fn(&Hunk) -> bool = |_| true;

    #[test]
    fn refuses_to_stage_them() {
        let (dir, repo) = hiding_keys_with(HIDES);
        commit_files(&repo, &[("a.key", Some("one\n"))]);
        fs::write(dir.path().join("a.key"), "one\na secret\n").unwrap();

        let refused = stage_lines(
            &repo,
            b"a.key",
            EVERY_HUNK,
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        );

        assert_eq!(code(refused.map(drop)), Err(Code::ConvertedByGit));
        assert_eq!(staged_text(&repo, "a.key").unwrap(), "one\n");
    }

    #[test]
    fn refuses_to_stage_those_of_an_encoded_file() {
        let (dir, repo) = fixture();
        let attributes = "*.txt working-tree-encoding=UTF-16LE\n";
        commit_files(
            &repo,
            &[(".gitattributes", Some(attributes)), ("a.txt", Some("1\n"))],
        );
        fs::write(dir.path().join("a.txt"), "2\n").unwrap();

        let refused = stage_lines(
            &repo,
            b"a.txt",
            EVERY_HUNK,
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        );

        assert_eq!(code(refused.map(drop)), Err(Code::ConvertedByGit));
    }

    #[test]
    fn refuses_to_discard_them() {
        let (dir, repo) = hiding_keys_with(HIDES);
        commit_files(&repo, &[("a.key", Some("one\n"))]);
        fs::write(dir.path().join("a.key"), "one\na secret\n").unwrap();

        let refused = discard_lines(
            &repo,
            b"a.key",
            EVERY_HUNK,
            LineSelection::WholeHunk,
            &DiffRequestOptions::default(),
        );

        assert_eq!(code(refused.map(drop)), Err(Code::ConvertedByGit));
        assert_eq!(
            fs::read_to_string(dir.path().join("a.key")).unwrap(),
            "one\na secret\n"
        );
    }
}
