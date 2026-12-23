use trunk_lib::merge_editor::{self, Draft, MergeReadPurpose, MergeSides};

use crate::fixtures::conflicts::conflicted_file_txt;

const RESOLUTION: &str = "linked resolution";

#[cfg(unix)]
#[test]
fn staging_keeps_a_private_index_private() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let ctx = conflicted_file_txt();
    let index = ctx.repo().path().join("index");
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o600)).unwrap();
    let before = std::fs::metadata(&index).unwrap();

    ctx.save_merge_result("file.txt", "private").unwrap();

    let after = std::fs::metadata(&index).unwrap();
    assert_eq!(after.permissions().mode() & 0o777, 0o600);
    assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
}

#[cfg(target_os = "macos")]
mod when_the_index_and_its_folder_carry_access_rules {
    use std::path::Path;
    use std::process::Command;

    use super::*;
    use crate::common::context::TestContext;
    use crate::fixtures::recovery::saved_entries;

    fn conflict_with_access_rules() -> TestContext {
        let ctx = conflicted_file_txt();
        let git_dir = ctx.repo().path().to_owned();
        let index = git_dir.join("index");
        allow(&index, "+a", "everyone allow readattr");
        allow(&index, "+ai", "everyone allow readextattr");
        allow(
            &git_dir,
            "+a",
            "everyone allow read,file_inherit,directory_inherit",
        );
        ctx
    }

    fn allow(target: &Path, flag: &str, rule: &str) {
        let changed = Command::new("/bin/chmod")
            .args([flag, rule])
            .arg(target)
            .status()
            .unwrap();
        assert!(changed.success());
    }

    fn access_rules(path: &Path) -> Vec<String> {
        let listed = Command::new("/bin/ls")
            .arg("-led")
            .arg(path)
            .output()
            .unwrap();
        assert!(listed.status.success());
        String::from_utf8(listed.stdout)
            .unwrap()
            .lines()
            .skip(1)
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn staging_keeps_the_indexs_own() {
        let ctx = conflict_with_access_rules();
        let index = ctx.repo().path().join("index");
        let before = access_rules(&index);

        ctx.save_merge_result("file.txt", "private").unwrap();

        assert_eq!(before.len(), 2);
        assert_eq!(access_rules(&index), before);
    }

    #[test]
    fn the_saved_original_takes_none_from_the_folder() {
        let ctx = conflict_with_access_rules();

        ctx.save_merge_result("file.txt", "private").unwrap();

        let saved = saved_entries(ctx.repo().path());
        assert_eq!(saved.len(), 1);
        assert_eq!(access_rules(&saved[0]), [] as [String; 0]);
        assert_eq!(access_rules(saved[0].parent().unwrap()), [] as [String; 0]);
    }
}

mod in_a_linked_worktree {
    use git2::Repository;

    use super::*;
    use crate::common::context::TestContext;

    /// The main worktree with a conflict of its own, and a linked worktree that
    /// conflicts over the same file.
    fn both_conflicted() -> (TestContext, Repository) {
        let ctx = conflicted_file_txt();
        let repo = Repository::open(ctx.add_linked_worktree("linked", "feature")).unwrap();
        let main = repo.find_reference("refs/heads/main").unwrap();
        repo.merge(
            &[&repo.reference_to_annotated_commit(&main).unwrap()],
            None,
            None,
        )
        .unwrap();
        drop(main);
        (ctx, repo)
    }

    fn resolve(repo: &Repository) {
        let sides = MergeSides::read(repo, "file.txt", MergeReadPurpose::Editor).unwrap();
        merge_editor::save(
            repo,
            "file.txt",
            Draft {
                text: RESOLUTION,
                revision: &sides.revision,
            },
        )
        .unwrap();
    }

    #[test]
    fn a_resolution_is_staged_there_alone() {
        let (ctx, repo) = both_conflicted();

        resolve(&repo);

        let mut index = repo.index().unwrap();
        index.read(true).unwrap();
        let entry = index.get_path(std::path::Path::new("file.txt"), 0).unwrap();
        assert_eq!(
            repo.find_blob(entry.id).unwrap().content(),
            RESOLUTION.as_bytes()
        );
        assert!(ctx.repo().index().unwrap().has_conflicts());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn what_another_editor_wrote_late_is_saved_there_alone() {
        use std::io::Write;

        use crate::fixtures::recovery::{recovery_folder, saved_entries};

        let (ctx, repo) = both_conflicted();
        let file = repo.workdir().unwrap().join("file.txt");
        let mut other_editor = std::fs::File::options().append(true).open(&file).unwrap();
        resolve(&repo);

        other_editor.write_all(b"late editor change").unwrap();

        let saved = saved_entries(repo.path());
        let original = std::fs::read(saved[0].join("original")).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), RESOLUTION.as_bytes());
        assert_eq!(saved.len(), 1);
        assert_eq!(std::fs::read(saved[0].join("path")).unwrap(), b"file.txt");
        assert!(original.ends_with(b"late editor change"));
        assert!(!recovery_folder(ctx.repo().path()).exists());
    }
}
