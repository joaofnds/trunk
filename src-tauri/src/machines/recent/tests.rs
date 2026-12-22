use super::*;
use serde_json::json;

fn listed(answer: Value) -> Recent {
    Recent::answered("m5p", Ok(answer))
}

fn repository(path: &str) -> Repository {
    Repository {
        name: format!("tailnet://m5p{path}"),
        path: path.into(),
    }
}

#[test]
fn each_recent_repository_there_is_named_on_its_machine_in_its_order() {
    assert_eq!(
        listed(json!(["/Users/ada/trunk", "/Users/ada/atlas"])),
        Recent::Sharing {
            repositories: vec![
                repository("/Users/ada/trunk"),
                repository("/Users/ada/atlas")
            ],
            dropped: 0,
        }
    );
}

#[test]
fn a_path_that_would_name_a_repository_on_another_machine_is_dropped() {
    assert_eq!(
        listed(json!(["-rex/Users/x", "/Users/ada/trunk"])),
        Recent::Sharing {
            repositories: vec![repository("/Users/ada/trunk")],
            dropped: 1,
        }
    );
}

#[test]
fn a_path_with_a_control_character_or_too_long_or_not_a_path_is_dropped() {
    let long = format!("/{}", "a".repeat(1024));

    assert_eq!(
        listed(json!(["/a\nb", "/a\u{0}b", long, 7, "relative/x", "/ok"])),
        Recent::Sharing {
            repositories: vec![repository("/ok")],
            dropped: 5,
        }
    );
}

#[test]
fn a_list_past_its_cap_keeps_the_first_and_counts_the_rest_as_dropped() {
    let paths: Vec<String> = (0..1003).map(|n| format!("/r{n}")).collect();

    let Recent::Sharing {
        repositories,
        dropped,
    } = listed(json!(paths))
    else {
        panic!("a list is sharing");
    };

    assert_eq!(
        (
            repositories.len(),
            repositories.last().map(|r| r.path.as_str()),
            dropped
        ),
        (1000, Some("/r999"), 3)
    );
}

#[test]
fn an_answer_that_is_no_list_is_not_understood() {
    assert_eq!(
        listed(json!({ "paths": [] })),
        Recent::Failed {
            why: "it answered with something Trunk does not understand".into()
        }
    );
}

#[test]
fn a_rejected_question_says_what_the_machine_said() {
    let rejected = Value::String(
        trunk_git::error::TrunkError::new(
            "unknown_command",
            "Unknown command: recent_repositories",
        )
        .to_json(),
    );

    assert_eq!(
        Recent::answered("m5p", Err(rejected)),
        Recent::Failed {
            why: "Unknown command: recent_repositories".into()
        }
    );
}

#[test]
fn a_rejection_in_words_that_read_as_a_number_says_those_words() {
    assert_eq!(
        Recent::answered("m5p", Err(Value::String("404".into()))),
        Recent::Failed { why: "404".into() }
    );
}

#[test]
fn a_machine_that_was_not_asked_says_why() {
    let unreached = Refused::Unreached {
        reason: Unreached::NotSharing,
        why: "Trunk is not sharing there".into(),
    };

    assert_eq!(
        Recent::refused(unreached),
        Recent::Unreached {
            reason: Unreached::NotSharing,
            why: "Trunk is not sharing there".into()
        }
    );
    assert_eq!(Recent::refused(Refused::Lost), Recent::NotConnected);
    assert_eq!(Recent::refused(Refused::Unavailable), Recent::Unavailable);
}
