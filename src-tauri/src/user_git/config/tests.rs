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
