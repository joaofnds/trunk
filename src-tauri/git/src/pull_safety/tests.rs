use super::*;

const NONE: Markers = Markers {
    rebase: false,
    merge: false,
    merge_autostash: false,
    conflicted: false,
};

#[test]
fn a_rebase_the_pull_left_behind_keeps_the_copy() {
    assert!(NONE.gained_in(Markers {
        rebase: true,
        ..NONE
    }));
}

#[test]
fn a_merge_the_pull_left_behind_keeps_the_copy() {
    assert!(NONE.gained_in(Markers {
        merge: true,
        ..NONE
    }));
}

#[test]
fn a_held_merge_autostash_the_pull_left_behind_keeps_the_copy() {
    assert!(NONE.gained_in(Markers {
        merge_autostash: true,
        ..NONE
    }));
}

#[test]
fn conflicted_files_the_pull_left_behind_keep_the_copy() {
    assert!(NONE.gained_in(Markers {
        conflicted: true,
        ..NONE
    }));
}

#[test]
fn a_marker_present_before_the_pull_does_not_keep_the_copy() {
    let merging = Markers {
        merge: true,
        ..NONE
    };

    assert!(!merging.gained_in(merging));
}

#[test]
fn a_marker_the_pull_cleared_does_not_keep_the_copy() {
    let rebasing = Markers {
        rebase: true,
        ..NONE
    };

    assert!(!rebasing.gained_in(NONE));
}

#[test]
fn a_repository_without_an_identity_signs_the_copy_as_trunk() {
    let missing = git2::Error::new(
        git2::ErrorCode::NotFound,
        git2::ErrorClass::Config,
        "config value 'user.name' was not found",
    );

    let signature = copy_signature(Err(missing)).unwrap();

    assert_eq!(
        (signature.name(), signature.email()),
        (Ok("Trunk"), Ok("trunk@localhost"))
    );
}

#[test]
fn an_identity_that_will_not_parse_is_not_replaced() {
    let malformed = git2::Error::new(
        git2::ErrorCode::GenericError,
        git2::ErrorClass::Invalid,
        "failed to parse signature",
    );

    assert!(copy_signature(Err(malformed)).is_err());
}

fn git_dir_with(entries: &[&str]) -> (tempfile::TempDir, git2::Repository) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    for entry in entries {
        let path = repo.path().join(entry);
        if entry.ends_with("_HEAD") || entry.ends_with("AUTOSTASH") {
            std::fs::write(path, "0000000000000000000000000000000000000000\n").unwrap();
        } else {
            std::fs::create_dir(path).unwrap();
        }
    }
    (dir, repo)
}

#[test]
fn reads_a_rebase_from_a_rebase_merge_directory_alone() {
    let (_dir, repo) = git_dir_with(&["rebase-merge"]);

    assert_eq!(
        Markers::read(&repo).unwrap(),
        Markers {
            rebase: true,
            ..NONE
        }
    );
}

#[test]
fn reads_a_rebase_from_a_rebase_apply_directory() {
    let (_dir, repo) = git_dir_with(&["rebase-apply"]);

    assert_eq!(
        Markers::read(&repo).unwrap(),
        Markers {
            rebase: true,
            ..NONE
        }
    );
}

#[test]
fn reads_a_merge_from_merge_head() {
    let (_dir, repo) = git_dir_with(&["MERGE_HEAD"]);

    assert_eq!(
        Markers::read(&repo).unwrap(),
        Markers {
            merge: true,
            ..NONE
        }
    );
}

#[test]
fn reads_a_held_merge_autostash_from_merge_autostash() {
    let (_dir, repo) = git_dir_with(&["MERGE_AUTOSTASH"]);

    assert_eq!(
        Markers::read(&repo).unwrap(),
        Markers {
            merge_autostash: true,
            ..NONE
        }
    );
}
