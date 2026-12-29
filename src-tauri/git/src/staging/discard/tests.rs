mod batches;
mod restored_modes;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use super::{DiscardBatch, EmptyParent, Entry};
use crate::diff::hunks_of;
use crate::error::Code;
use crate::staging::LineSelection;
use crate::staging::selected_lines::SelectedLines;
use crate::test_repo::{HeldMode, commit_files, fixture};
use batches::{restore_from_index, select};
use restored_modes::Tool;

#[test]
fn a_replacement_during_hunk_publication_reports_a_stale_diff() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("notes", Some("base\n"))]);
    let notes = dir.path().join("notes");
    let draft = b"draft\n";
    fs::write(&notes, draft).unwrap();
    let root = super::working_tree(&repo).unwrap();
    let target =
        super::Destination::inspect(&root, Path::new("notes"), Some(git2::FileMode::Blob.into()))
            .unwrap();
    let expected = git2::Oid::hash_object(git2::ObjectType::Blob, draft).unwrap();
    let change = git2::Patch::from_buffers(b"base\n", None, draft, None, None).unwrap();
    let shown = hunks_of(&change).unwrap().swap_remove(0);
    let whole = SelectedLines::of(shown, LineSelection::WholeHunk).unwrap();
    let reverted =
        super::RevertedFile::of_edited(&repo, Path::new("notes"), expected, &whole).unwrap();
    let save = dir.path().join("save");
    fs::write(&save, draft).unwrap();
    fs::rename(save, &notes).unwrap();

    let result = super::checkout::write_reverted(&root, target, &reverted);

    assert_eq!(fs::read(notes).unwrap(), draft);
    assert_eq!(result.unwrap_err().code, Code::StaleHunk);
}

#[test]
fn a_folder_that_may_not_be_read_is_not_a_changed_file() {
    let (dir, repo) = fixture();
    let folder = dir.path().join("folder");
    fs::create_dir(&folder).unwrap();
    let _closed = HeldMode::new(&folder, 0o000, 0o755);

    let notes = "folder/notes".into();

    let result = Entry::before_diff(&repo, &notes);

    assert_eq!(result.err().unwrap().code, Code::LineApplyFailed);
}

#[test]
fn a_deleted_path_recreated_after_selection_keeps_the_new_file() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("notes", Some("staged"))]);
    let notes = dir.path().join("notes");
    fs::remove_file(&notes).unwrap();
    let mut batch = select(&repo, &["notes"]);
    assert_eq!(
        repo.status_file(Path::new("notes")).unwrap(),
        git2::Status::WT_DELETED
    );
    fs::write(&notes, "new save").unwrap();

    let result = batch.restore_from_index(&["notes"]);

    assert_eq!(fs::read(notes).unwrap(), b"new save");
    assert_eq!(result.unwrap_err().code, Code::IoError);
}

#[test]
fn an_untracked_file_replaced_between_restore_and_removal_survives() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("tracked", Some("staged"))]);
    fs::write(dir.path().join("tracked"), "edit").unwrap();
    let draft = dir.path().join("draft");
    fs::write(&draft, "shown").unwrap();
    let saved = dir.path().join("saved");
    fs::write(&saved, "later").unwrap();
    let mut batch = select(&repo, &["draft", "tracked"]);
    batch.restore_from_index(&["tracked"]).unwrap();
    fs::rename(&saved, &draft).unwrap();

    let result = batch.remove_untracked(Path::new("draft"), EmptyParent::Keep);

    assert_eq!(fs::read(draft).unwrap(), b"later");
    assert!(result.is_err());
}

#[test]
fn restoring_a_batch_preserves_a_save_to_a_file_already_checked() {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[("first", Some("staged")), ("second", Some("base"))],
    );
    let first = dir.path().join("first");
    fs::write(&first, "draft").unwrap();
    fs::write(dir.path().join("second"), "edit").unwrap();
    let paths = ["first", "second"];
    let mut batch = select(&repo, &paths);
    fs::write(&first, "later").unwrap();

    let result = batch.restore_from_index(&paths);

    assert_eq!(fs::read(first).unwrap(), b"later");
    assert_eq!(result.unwrap_err().code, Code::IoError);
}

#[cfg(target_os = "macos")]
#[test]
fn a_writer_opened_after_preflight_can_still_save_to_the_original_file() {
    use std::io::Write;

    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[("first", Some("staged")), ("second", Some("base"))],
    );
    let first = dir.path().join("first");
    fs::write(&first, "draft").unwrap();
    let paths = ["first", "second"];
    let mut batch = select(&repo, &paths);
    let mut writer = fs::OpenOptions::new().append(true).open(&first).unwrap();

    let result = batch.restore_from_index(&paths);
    writer.write_all(b" saved").unwrap();

    assert_eq!(fs::read(first).unwrap(), b"draft saved");
    assert_eq!(result.unwrap_err().code, Code::IoError);
}

#[test]
fn a_batch_uses_the_attributes_it_restores() {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            (".gitattributes", Some("*.txt text eol=crlf\n")),
            ("tool.txt", Some("run\n")),
        ],
    );
    fs::write(dir.path().join(".gitattributes"), "*.txt text eol=lf\n").unwrap();
    fs::write(dir.path().join("tool.txt"), "draft\n").unwrap();

    restore_from_index(&repo, &["tool.txt", ".gitattributes"]).unwrap();

    assert_eq!(fs::read(dir.path().join("tool.txt")).unwrap(), b"run\r\n");
}

#[test]
fn a_missing_file_stays_out_of_a_replacement_working_tree() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[("first", Some("staged")), ("second", Some("base"))],
    );
    let trees = tempfile::tempdir().unwrap();
    let work = trees.path().join("working");
    let other = trees.path().join("other");
    fs::create_dir(&work).unwrap();
    fs::create_dir(&other).unwrap();
    repo.set_workdir(&work, false).unwrap();
    let paths = ["first", "second"];
    let mut batch = select(&repo, &paths);
    fs::rename(&work, trees.path().join("original")).unwrap();
    std::os::unix::fs::symlink(&other, &work).unwrap();

    let result = batch.restore_from_index(&paths);

    assert_eq!(fs::read_dir(other).unwrap().count(), 0);
    assert_eq!(result.unwrap_err().code, Code::IoError);
}

#[test]
fn restoring_a_private_file_drops_execute_access_when_the_index_tracks_it() {
    let tool = Tool {
        committed: 0o644,
        edited: 0o700,
        tracks_modes: true,
    };

    assert_eq!(tool.mode_once_restored(), 0o600);
}

#[test]
fn restoring_a_private_file_keeps_execute_access_when_git_ignores_it() {
    let tool = Tool {
        committed: 0o644,
        edited: 0o700,
        tracks_modes: false,
    };

    assert_eq!(tool.mode_once_restored(), 0o700);
}

#[test]
fn restoring_an_executable_file_lets_only_those_who_can_read_it_run_it() {
    let tool = Tool {
        committed: 0o755,
        edited: 0o650,
        tracks_modes: true,
    };

    assert_eq!(tool.mode_once_restored(), 0o750);
}

#[test]
fn a_file_refused_when_it_was_selected_stays_refused() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("notes", Some("staged"))]);
    let notes = dir.path().join("notes");
    fs::write(&notes, "draft").unwrap();
    let link = dir.path().join("link");
    fs::hard_link(&notes, &link).unwrap();
    let mut batch = select(&repo, &["notes"]);
    fs::remove_file(link).unwrap();

    let result = batch.restore_from_index(&["notes"]);

    assert_eq!(result.unwrap_err().code, Code::IoError);
    assert_eq!(fs::read(notes).unwrap(), b"draft");
}

#[test]
fn restores_a_missing_directory_with_filtered_executable_content() {
    let (dir, repo) = fixture();
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let tool = bin.join("tool");
    fs::write(&tool, "run\n").unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
    commit_files(
        &repo,
        &[
            (".gitattributes", Some("bin/tool text eol=crlf\n")),
            ("bin/tool", Some("run\n")),
        ],
    );
    fs::remove_file(&tool).unwrap();
    fs::remove_dir(&bin).unwrap();

    restore_from_index(&repo, &["bin/tool"]).unwrap();

    assert_eq!(fs::read(&tool).unwrap(), b"run\r\n");
    assert_ne!(fs::metadata(tool).unwrap().permissions().mode() & 0o100, 0);
}

#[test]
fn discarding_a_file_never_follows_a_parent_replaced_by_a_symlink() {
    let (dir, repo) = fixture();
    let outside = tempfile::tempdir().unwrap();
    let draft = outside.path().join("draft");
    fs::write(&draft, "keep").unwrap();
    symlink(outside.path(), dir.path().join("folder")).unwrap();

    let selected = std::path::Path::new("folder/draft");
    let mut batch = DiscardBatch::inspect(&repo, [selected]).unwrap();
    let result = batch.remove_untracked(selected, EmptyParent::Remove);

    assert!(result.is_err());
    assert_eq!(fs::read(draft).unwrap(), b"keep");
}
