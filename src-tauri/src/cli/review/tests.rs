use super::*;
use clap::Parser;

/// `ReviewCmd` is a clap `Subcommand`, not a standalone `Parser`: wrap it
/// the same way `crate::cli::Command::Review` does, so a test drives the
/// exact grammar the binary parses.
#[derive(Parser)]
struct Harness {
    #[command(subcommand)]
    cmd: ReviewCmd,
}

fn try_parse(words: &[&str]) -> Result<ReviewCmd, clap::Error> {
    let mut argv = vec!["review"];
    argv.extend_from_slice(words);
    Harness::try_parse_from(argv).map(|h| h.cmd)
}

fn parse(args: &[&str]) -> ReviewCmd {
    try_parse(args).unwrap_or_else(|e| panic!("{args:?} must parse, got {e}"))
}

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
        if let Err(e) = try_parse(&args) {
            panic!("the guide spells `{command}`, which the CLI refuses: {e}");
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

#[test]
fn only_threads_takes_a_state_filter() {
    // A verb that does not declare --state refuses it as an unknown
    // argument, structurally: silently ignoring it would answer a
    // narrowed question with the unnarrowed result.
    for verb in [
        vec!["list", "--state", "open"],
        vec!["show", "3F7K", "--state", "open"],
        vec!["thread", "ab12", "--state", "open"],
        vec!["watch", "--state", "open"],
        vec!["address", "ab12", "--state", "open"],
    ] {
        assert!(try_parse(&verb).is_err(), "{verb:?} must refuse --state");
    }
}

#[test]
fn a_flag_is_never_taken_as_a_missing_positional() {
    // `trunk review thread --json` is a forgotten id, not a request for a
    // thread named `--json`. Reading it as an id spends the store lookup
    // and answers not_found, which sends the agent hunting for an id it
    // never had.
    for args in [
        vec!["thread", "--json"],
        vec!["threads", "--json"],
        vec!["threads", "--state", "open"],
        vec!["show", "--repo", "/tmp/r"],
        vec!["address", "--repo", "/tmp/r"],
    ] {
        let err = try_parse(&args).unwrap_err();

        assert_eq!(
            err.kind(),
            clap::error::ErrorKind::MissingRequiredArgument,
            "{args:?} must read as a missing positional, got {err}",
        );
    }
}

#[test]
fn threads_rejects_a_state_outside_the_matrix() {
    let err = try_parse(&["threads", "3F7K", "--state", "pending"]).unwrap_err();

    assert!(err.to_string().contains("pending"), "got {err}");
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

#[test]
fn reply_text_from_parts_accepts_exactly_the_two_shapes_clap_can_produce() {
    assert_eq!(
        ReplyText::from_parts(Some("hello".to_string()), false),
        Ok(ReplyText::Inline("hello".to_string())),
    );
    assert_eq!(ReplyText::from_parts(None, true), Ok(ReplyText::Stdin));
}

#[test]
fn reply_text_from_parts_refuses_the_combinations_clap_already_forbids() {
    // clap's own grammar never produces these two, but ReviewCmd::Reply's
    // fields carry no invariant of their own: a second, non-clap
    // construction site (a test, a future in-process caller) could still
    // reach here, and it must not have `text` silently win.
    assert!(ReplyText::from_parts(Some("hello".to_string()), true).is_err());
    assert!(ReplyText::from_parts(None, false).is_err());
}
