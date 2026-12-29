mod parses;
mod usage_errors;

use super::*;
use parses::{parse, try_parse};

#[test]
fn list_parses_with_and_without_a_repo() {
    assert_eq!(parse(&["list"]), ReviewCmd::List { repo: None });
    assert_eq!(
        parse(&["list", "--repo", "/tmp/r"]),
        ReviewCmd::List {
            repo: Some(PathBuf::from("/tmp/r")),
        },
    );
}

#[test]
fn every_command_the_guide_spells_parses() {
    const BIN: &str = "/opt/trunk";
    let guide = trunk_review::guide::render(std::path::Path::new(BIN));
    let prefix = format!("`{BIN} review ");

    let commands: Vec<&str> = guide
        .match_indices(&prefix)
        .map(|(at, _)| {
            let rest = &guide[at + prefix.len()..];
            &rest[..rest.find('`').expect("a closing backtick")]
        })
        .collect();

    assert!(commands.len() >= 6, "found only {commands:?}");
    for command in commands {
        let args: Vec<&str> = command
            .split(' ')
            .map(|word| if word.starts_with('<') { "ID" } else { word })
            .collect();
        if let Err(error) = try_parse(&args) {
            panic!("the guide spells `{command}`, which the CLI refuses: {error}");
        }
    }
}

#[test]
fn guide_parses_with_no_arguments() {
    assert_eq!(parse(&["guide"]), ReviewCmd::Guide);
}

#[test]
fn threads_parses_its_review_id_and_optional_filters() {
    assert_eq!(
        parse(&["threads", "3F7K"]),
        ReviewCmd::Threads {
            review: "3F7K".to_string(),
            state: None,
            json: false,
            repo: None,
        },
    );
    assert_eq!(
        parse(&["threads", "3F7K", "--state", "open", "--json"]),
        ReviewCmd::Threads {
            review: "3F7K".to_string(),
            state: Some(ThreadState::Open),
            json: true,
            repo: None,
        },
    );
}

mod a_state_filter_is_refused_by {
    use super::usage_errors::assert_refuses_state;

    #[test]
    fn list() {
        assert_refuses_state(&["list"]);
    }

    #[test]
    fn show() {
        assert_refuses_state(&["show", "3F7K"]);
    }

    #[test]
    fn thread() {
        assert_refuses_state(&["thread", "ab12"]);
    }

    #[test]
    fn watch() {
        assert_refuses_state(&["watch"]);
    }

    #[test]
    fn address() {
        assert_refuses_state(&["address", "ab12"]);
    }
}

mod a_flag_is_never_taken_as_a_missing_positional {
    use super::usage_errors::assert_misses_a_positional;

    #[test]
    fn by_thread_before_json() {
        assert_misses_a_positional(&["thread", "--json"]);
    }

    #[test]
    fn by_threads_before_json() {
        assert_misses_a_positional(&["threads", "--json"]);
    }

    #[test]
    fn by_threads_before_a_state() {
        assert_misses_a_positional(&["threads", "--state", "open"]);
    }

    #[test]
    fn by_show_before_a_repository() {
        assert_misses_a_positional(&["show", "--repo", "/tmp/r"]);
    }

    #[test]
    fn by_address_before_a_repository() {
        assert_misses_a_positional(&["address", "--repo", "/tmp/r"]);
    }
}

#[test]
fn threads_rejects_a_state_outside_the_matrix() {
    let error = try_parse(&["threads", "3F7K", "--state", "pending"]).unwrap_err();

    assert!(error.to_string().contains("pending"), "got {error}");
}

#[test]
fn thread_parses_its_id_with_and_without_json() {
    assert_eq!(
        parse(&["thread", "ab12"]),
        ReviewCmd::Thread {
            id: "ab12".to_string(),
            json: false,
            repo: None,
        },
    );
    assert_eq!(
        parse(&["thread", "ab12", "--json", "--repo", "/tmp/r"]),
        ReviewCmd::Thread {
            id: "ab12".to_string(),
            json: true,
            repo: Some(PathBuf::from("/tmp/r")),
        },
    );
}

#[test]
fn reply_takes_inline_text_or_stdin_but_not_both() {
    assert_eq!(
        parse(&["reply", "ab12", "hello"]),
        ReviewCmd::Reply {
            id: "ab12".to_string(),
            text: Some("hello".to_string()),
            stdin: false,
            repo: None,
        },
    );
    assert_eq!(
        parse(&["reply", "ab12", "--stdin"]),
        ReviewCmd::Reply {
            id: "ab12".to_string(),
            text: None,
            stdin: true,
            repo: None,
        },
    );
    assert!(
        try_parse(&["reply", "ab12"]).is_err(),
        "text or --stdin is required",
    );
    assert!(
        try_parse(&["reply", "ab12", "hello", "--stdin"]).is_err(),
        "text and --stdin are mutually exclusive",
    );
}
