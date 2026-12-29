mod push_targets;

use std::fs;

use super::*;
use crate::git_process::on_path;
use crate::test_repo::{TestRepository, add_to_config};
use push_targets::{on_main, read, target};

mod the_remote {
    use super::*;

    #[test]
    fn is_the_push_remote_of_the_branch_first() {
        let context = on_main();
        context.set_config(&[
            ("branch.main.pushRemote", "mirror"),
            ("remote.pushDefault", "fallback"),
            ("branch.main.remote", "origin"),
        ]);

        assert_eq!(read(&context), target("mirror", "main"));
    }

    #[test]
    fn is_the_push_default_where_the_branch_has_no_push_remote() {
        let context = on_main();
        context.set_config(&[
            ("remote.pushDefault", "mirror"),
            ("branch.main.remote", "origin"),
        ]);

        assert_eq!(read(&context), target("mirror", "main"));
    }

    #[test]
    fn is_the_remote_of_the_branch_where_nothing_names_one_for_pushes() {
        let context = on_main();
        context.set_config(&[("branch.main.remote", "upstream")]);

        assert_eq!(read(&context), target("upstream", "main"));
    }

    #[test]
    fn is_origin_where_nothing_names_one() {
        let context = on_main();

        assert_eq!(read(&context), target("origin", "main"));
    }

    #[test]
    fn is_none_where_the_only_one_is_not_named_origin() {
        let context = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_remote("upstream")
            .build();

        assert_eq!(
            read(&context),
            PushTarget {
                remote: None,
                ..target("upstream", "main")
            }
        );
    }

    #[test]
    fn is_read_from_the_repository_whose_working_tree_is_elsewhere() {
        let context = on_main();
        context.set_config(&[("branch.main.pushRemote", "mirror")]);
        context.move_working_tree_out(&["file.txt"]);

        assert_eq!(read(&context), target("mirror", "main"));
    }
}

mod the_branch {
    use super::*;

    #[test]
    fn is_the_upstream_when_pushes_go_to_it() {
        let context = on_main();
        context.set_config(&[
            ("push.default", "upstream"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ]);

        assert_eq!(read(&context), target("origin", "trunk"));
    }

    #[test]
    fn is_the_upstream_under_the_older_name_of_that_setting() {
        let context = on_main();
        context.set_config(&[
            ("push.default", "tracking"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ]);

        assert_eq!(read(&context), target("origin", "trunk"));
    }

    #[test]
    fn keeps_its_name_on_a_remote_other_than_the_upstreams() {
        let context = on_main();
        context.set_config(&[
            ("push.default", "upstream"),
            ("branch.main.pushRemote", "mirror"),
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ]);

        assert_eq!(read(&context), target("mirror", "main"));
    }

    #[test]
    fn keeps_its_name_under_the_default_push_mode() {
        let context = on_main();
        context.set_config(&[
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ]);

        assert_eq!(read(&context), target("origin", "main"));
    }

    #[test]
    fn follows_a_setting_git_includes_only_where_a_remote_is_configured() {
        let context = on_main();
        context.set_config(&[
            ("branch.main.remote", "origin"),
            ("branch.main.merge", "refs/heads/trunk"),
        ]);
        let repo = context.repo();
        fs::write(
            repo.path().join("extra.cfg"),
            "[push]\n\tdefault = upstream\n",
        )
        .unwrap();
        add_to_config(
            &repo,
            "[includeIf \"hasconfig:remote.*.url:**\"]\n\tpath = extra.cfg\n",
        );

        assert_eq!(read(&context), target("origin", "trunk"));
    }

    #[test]
    fn is_none_on_a_detached_head() {
        let context = on_main();
        let repo = context.repo();
        repo.set_head_detached(repo.head().unwrap().target().unwrap())
            .unwrap();

        assert_eq!(read(&context).branch, None);
    }

    #[test]
    fn is_none_before_its_first_commit() {
        let context = on_main();
        context.repo().set_head("refs/heads/empty").unwrap();

        assert_eq!(read(&context).branch, None);
    }
}

#[test]
fn a_configuration_git_cannot_read_is_an_error_and_not_a_missing_remote() {
    let context = on_main();
    let repo = context.repo();
    add_to_config(&repo, "[branch \"main\"\n\tremote = origin\n");

    let error = PushTarget::read(&repo, on_path).unwrap_err();

    assert_eq!(error.code, Code::GitError);
    assert!(error.message.contains("config"), "{}", error.message);
}

#[test]
fn a_head_that_cannot_be_read_is_an_error_and_not_a_missing_branch() {
    let context = on_main();
    let repo = context.repo();
    fs::write(repo.path().join("HEAD"), "ref: refs/heads/a..b\n").unwrap();

    let error = PushTarget::read(&repo, on_path).unwrap_err();

    assert_ne!(error.code, Code::GitUnbornBranch, "{}", error.message);
}
