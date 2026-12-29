use super::*;

#[test]
fn the_last_value_set_is_the_one_git_uses() {
    let config = UserConfig::parse(b"pull.rebase\ntrue\0pull.rebase\nfalse\0");

    assert_eq!(config.get("pull.rebase"), Some("false"));
}

#[test]
fn a_name_set_with_no_value_reads_as_set_without_one() {
    let config = UserConfig::parse(b"pull.rebase\0");

    assert!(config.is_set("pull.rebase"));
    assert_eq!(config.get("pull.rebase"), None);
}

#[test]
fn a_value_keeps_its_own_line_breaks() {
    let config = UserConfig::parse(b"alias.two\nlog\n-1\0");

    assert_eq!(config.get("alias.two"), Some("log\n-1"));
}

mod reading {
    use super::*;
    use crate::git_process::on_path;
    use crate::test_repo::{TestRepository, add_to_config};

    #[test]
    fn answers_the_settings_whose_names_match() {
        let context = TestRepository::new_empty();
        context.set_config(&[("trunk.one", "1"), ("trunk.two", "2")]);

        let config = UserConfig::read(&context.repo(), r"^trunk\.one$", Code::GitError, on_path);

        assert_eq!(config.unwrap(), UserConfig::parse(b"trunk.one\n1\0"));
    }

    #[test]
    fn finds_nothing_where_no_name_matches() {
        let context = TestRepository::new_empty();

        let config = UserConfig::read(&context.repo(), r"^trunk\.", Code::GitError, on_path);

        assert_eq!(config.unwrap(), UserConfig::parse(b""));
    }

    #[test]
    fn a_broken_file_is_an_error_in_the_callers_code() {
        let context = TestRepository::new_empty();
        let repo = context.repo();
        add_to_config(&repo, "[trunk\n");

        let refused = UserConfig::read(&repo, r"^trunk\.", Code::BlameError, on_path).unwrap_err();

        assert_eq!(refused.code, Code::BlameError);
        assert!(
            refused.message.contains("bad config"),
            "{}",
            refused.message
        );
    }
}
