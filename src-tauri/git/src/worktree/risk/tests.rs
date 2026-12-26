mod fixtures;

use std::fs;

use git2::Repository;

use fixtures::{
    assert_goes_only_on_the_go_ahead, assert_warns_of, locked_because,
    locked_by_a_file_that_will_not_read, locked_with_submodules_in_both_places,
    with_a_deleted_file, with_a_repository_inside_it, with_an_edited_file,
    with_an_index_that_will_not_read, with_an_untracked_file,
    with_the_files_of_a_submodule_in_its_records,
};

use super::RemovalRisk;
use crate::index_entry::index_entry;
use crate::test_repo::{HeldBranch, HeldMode, head_commit};

mod a_worktree_with_an_edited_file {
    use super::*;

    #[test]
    fn warns_of_changes() {
        assert_warns_of(&with_an_edited_file(), [RemovalRisk::Changes]);
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&with_an_edited_file());
    }
}

mod a_worktree_with_a_deleted_file {
    use super::*;

    #[test]
    fn warns_of_changes() {
        assert_warns_of(&with_a_deleted_file(), [RemovalRisk::Changes]);
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&with_a_deleted_file());
    }
}

mod a_worktree_with_an_untracked_file {
    use super::*;

    #[test]
    fn warns_of_changes() {
        assert_warns_of(&with_an_untracked_file(), [RemovalRisk::Changes]);
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&with_an_untracked_file());
    }
}

mod a_worktree_with_an_index_that_will_not_read {
    use super::*;

    #[test]
    fn warns_of_what_it_could_not_check() {
        assert_warns_of(
            &with_an_index_that_will_not_read(),
            [RemovalRisk::Unchecked],
        );
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&with_an_index_that_will_not_read());
    }
}

mod a_worktree_with_a_lock_with_a_reason {
    use super::*;

    #[test]
    fn warns_of_the_lock_and_its_reason() {
        assert_warns_of(
            &locked_because("on a usb stick\n"),
            [RemovalRisk::Locked {
                reason: Some("on a usb stick".into()),
            }],
        );
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&locked_because("on a usb stick\n"));
    }
}

mod a_worktree_with_a_lock_without_a_reason {
    use super::*;

    #[test]
    fn warns_of_the_lock() {
        assert_warns_of(&locked_because(""), [RemovalRisk::Locked { reason: None }]);
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&locked_because(""));
    }
}

mod a_worktree_with_the_files_of_a_submodule_in_its_records {
    use super::*;

    #[test]
    fn warns_of_submodules() {
        assert_warns_of(
            &with_the_files_of_a_submodule_in_its_records(),
            [RemovalRisk::Submodules],
        );
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&with_the_files_of_a_submodule_in_its_records());
    }
}

mod a_worktree_with_a_repository_inside_it {
    use super::*;

    #[test]
    fn warns_of_submodules() {
        assert_warns_of(&with_a_repository_inside_it(), [RemovalRisk::Submodules]);
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&with_a_repository_inside_it());
    }
}

mod a_worktree_with_a_lock_and_submodules_in_both_places {
    use super::*;

    #[test]
    fn warns_of_each_once() {
        assert_warns_of(
            &locked_with_submodules_in_both_places(),
            [
                RemovalRisk::Submodules,
                RemovalRisk::Locked { reason: None },
            ],
        );
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&locked_with_submodules_in_both_places());
    }
}

mod a_worktree_with_a_lock_that_will_not_read {
    use super::*;

    #[test]
    fn warns_of_the_lock() {
        assert_warns_of(
            &locked_by_a_file_that_will_not_read(),
            [RemovalRisk::Locked { reason: None }],
        );
    }

    #[test]
    fn goes_only_on_the_go_ahead() {
        assert_goes_only_on_the_go_ahead(&locked_by_a_file_that_will_not_read());
    }
}

mod a_worktree_with_an_edited_file_that_will_not_read {
    use super::*;

    #[test]
    fn warns_of_what_it_could_not_check() {
        let held = HeldBranch::new();
        held.write("file.txt", "HELLO");
        let as_long_as_the_committed_one = held.worktree.join("file.txt");
        let _unreadable = HeldMode::new(&as_long_as_the_committed_one, 0o000, 0o644);

        assert_warns_of(&held, [RemovalRisk::Unchecked]);
    }
}

mod a_worktree_that_will_not_open {
    use super::*;

    #[test]
    fn warns_of_what_it_could_not_check() {
        let held = HeldBranch::new();
        fs::write(held.record("commondir"), "nowhere\n").unwrap();

        assert_warns_of(&held, [RemovalRisk::Unchecked]);
    }
}

mod a_worktree_with_a_submodule_whose_name_is_not_utf8 {
    use super::*;

    #[test]
    fn warns_of_submodules() {
        let held = HeldBranch::new();
        let repo = Repository::open(&held.worktree).unwrap();
        let mut index = repo.index().unwrap();
        let commit = head_commit(&repo);
        index
            .add(&index_entry(b"caf\xE9", commit, 0o160_000))
            .unwrap();
        index.write().unwrap();

        assert_warns_of(&held, [RemovalRisk::Changes, RemovalRisk::Submodules]);
    }
}

mod a_worktree_with_a_submodule_it_never_checked_out {
    use super::*;

    #[test]
    fn is_offered_without_a_warning() {
        let held = with_a_repository_inside_it();
        let inner = held.worktree.join("inner");
        fs::remove_dir_all(&inner).unwrap();
        fs::create_dir(&inner).unwrap();

        let assessed = held.assess().unwrap();

        assert_eq!(assessed, held.offered());
    }
}
