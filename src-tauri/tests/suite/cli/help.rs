use crate::cli::fixtures::binary::{trunk, trunk_review};

#[test]
fn the_review_subcommand_exits_without_a_window() {
    let scratch = tempfile::TempDir::new().unwrap();

    let out = trunk_review(&[], scratch.path());

    assert_eq!(
        out.status.code(),
        Some(2),
        "a bare `trunk review` must exit with a usage error, not start the GUI",
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Usage: trunk review") && stderr.contains("list"),
        "stderr must teach the verbs, got {stderr:?}",
    );
}

fn assert_prints_without_a_window(word: &str, expected: &str) {
    let scratch = tempfile::TempDir::new().unwrap();

    let out = trunk(scratch.path(), &[word], scratch.path());

    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(expected), "{stdout}");
}

mod trunk_help_names_the_review_subcommand {
    use super::assert_prints_without_a_window;

    #[test]
    fn under_its_long_flag() {
        assert_prints_without_a_window("--help", "review");
    }

    #[test]
    fn under_its_short_flag() {
        assert_prints_without_a_window("-h", "review");
    }

    #[test]
    fn as_a_word() {
        assert_prints_without_a_window("help", "review");
    }
}

mod trunk_version_prints_the_crate_version {
    use super::assert_prints_without_a_window;

    #[test]
    fn under_its_long_flag() {
        assert_prints_without_a_window("--version", env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn under_its_short_flag() {
        assert_prints_without_a_window("-V", env!("CARGO_PKG_VERSION"));
    }
}

#[test]
fn review_threads_help_exits_zero_and_names_its_own_flags() {
    let scratch = tempfile::TempDir::new().unwrap();

    let out = trunk_review(&["threads", "--help"], scratch.path());

    assert_eq!(out.status.code(), Some(0), "per-verb --help must exit 0");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("--state"),
        "threads --help must name its own flags, got {stdout:?}",
    );
}

#[test]
fn a_mistyped_verb_suggests_the_closest_real_one() {
    let scratch = tempfile::TempDir::new().unwrap();

    let out = trunk_review(&["treads", "3F7K"], scratch.path());

    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("similar") && stderr.contains("threads"),
        "the mistyped verb must suggest the real one, got {stderr:?}",
    );
}

mod json_is_a_usage_error_on {
    use super::trunk_review;

    fn assert_refuses_json(words: &[&str]) {
        let scratch = tempfile::TempDir::new().unwrap();

        let out = trunk_review(&[words, &["--json"]].concat(), scratch.path());

        assert_eq!(
            out.status.code(),
            Some(2),
            "stdout {:?} stderr {:?}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
    }

    #[test]
    fn list() {
        assert_refuses_json(&["list"]);
    }

    #[test]
    fn show() {
        assert_refuses_json(&["show", "3F7K"]);
    }

    #[test]
    fn reply() {
        assert_refuses_json(&["reply", "3F7K", "text"]);
    }

    #[test]
    fn address() {
        assert_refuses_json(&["address", "3F7K"]);
    }
}
