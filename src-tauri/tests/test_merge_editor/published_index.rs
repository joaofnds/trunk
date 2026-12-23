use trunk_lib::merge_editor::{self, Draft, MergeReadPurpose, MergeSides};

use crate::fixtures::conflicts::conflicted_file_txt;

#[cfg(unix)]
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn staging_keeps_a_private_index_private() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    #[cfg(target_os = "macos")]
    fn acl(path: &std::path::Path) -> Vec<String> {
        let output = std::process::Command::new("/bin/ls")
            .arg("-led")
            .arg(path)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .skip(1)
            .map(str::to_owned)
            .collect()
    }

    let ctx = conflicted_file_txt();
    let git_dir = ctx.repo().path().to_owned();
    let index = git_dir.join("index");
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o600)).unwrap();
    #[cfg(target_os = "macos")]
    let expected_acl = {
        for (target, flag, rule) in [
            (&index, "+a", "everyone allow readattr"),
            (&index, "+ai", "everyone allow readextattr"),
            (
                &git_dir,
                "+a",
                "everyone allow read,file_inherit,directory_inherit",
            ),
        ] {
            assert!(
                std::process::Command::new("/bin/chmod")
                    .args([flag, rule])
                    .arg(target)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        acl(&index)
    };
    let before = std::fs::metadata(&index).unwrap();

    ctx.save_merge_result("file.txt", "private").unwrap();

    let after = std::fs::metadata(&index).unwrap();
    assert_eq!(after.permissions().mode() & 0o777, 0o600);
    assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
    #[cfg(target_os = "macos")]
    {
        assert_eq!(acl(&index), expected_acl);
        let recovery = git_dir.join(format!("trunk-merge-recovery-{}", unsafe {
            libc::geteuid()
        }));
        assert_eq!(acl(&recovery), Vec::<String>::new());
        let entries: Vec<_> = std::fs::read_dir(recovery)
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(acl(&entries[0].path()), Vec::<String>::new());
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn a_linked_worktree_publishes_only_its_own_resolution() {
    let ctx = conflicted_file_txt();
    let dir = ctx.add_linked_worktree("linked", "feature");
    let repo = git2::Repository::open(&dir).unwrap();
    let head = repo.find_reference("refs/heads/main").unwrap();
    repo.merge(
        &[&repo.reference_to_annotated_commit(&head).unwrap()],
        None,
        None,
    )
    .unwrap();
    #[cfg(target_os = "macos")]
    let mut other_editor = std::fs::File::options()
        .append(true)
        .open(dir.join("file.txt"))
        .unwrap();
    let sides = MergeSides::read(&repo, "file.txt", MergeReadPurpose::Editor).unwrap();

    merge_editor::save(
        &repo,
        "file.txt",
        Draft {
            text: "linked resolution",
            revision: &sides.revision,
        },
    )
    .unwrap();

    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        other_editor.write_all(b"late editor change").unwrap();
        drop(other_editor);
        assert_eq!(
            std::fs::read(dir.join("file.txt")).unwrap(),
            b"linked resolution"
        );

        let recovery = format!("trunk-merge-recovery-{}", unsafe { libc::geteuid() });
        assert!(!ctx.repo().path().join(&recovery).exists());
        let folders: Vec<_> = std::fs::read_dir(repo.path().join(recovery))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        let [save] = folders.as_slice() else {
            panic!("expected one recovery entry for the linked worktree, found {folders:?}");
        };
        assert_eq!(std::fs::read(save.join("path")).unwrap(), b"file.txt");
        assert!(
            std::fs::read(save.join("original"))
                .unwrap()
                .ends_with(b"late editor change")
        );
    }

    let mut index = repo.index().unwrap();
    index.read(true).unwrap();
    let entry = index.get_path(std::path::Path::new("file.txt"), 0).unwrap();
    assert_eq!(
        repo.find_blob(entry.id).unwrap().content(),
        b"linked resolution"
    );
    assert!(ctx.repo().index().unwrap().has_conflicts());
}
