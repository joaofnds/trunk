use serde_json::json;

use super::*;

#[test]
fn an_answer_that_was_understood_is_handed_on() {
    let answered = answer_to(Ok(Some(Ok(json!(7)))), |answer| answer.as_u64());

    assert_eq!(answered, Ok(7));
}

#[test]
fn an_answer_that_was_not_understood_says_so() {
    assert_eq!(
        why_not(Ok(Some(Ok(json!("seven"))))),
        failed("it answered with something Trunk does not understand")
    );
}

#[test]
fn a_rejected_question_says_what_the_machine_said() {
    let rejected =
        json!(r#"{"code":"unknown_command","message":"Unknown command: folder_entries"}"#);

    assert_eq!(
        why_not(Ok(Some(Err(rejected)))),
        failed("Unknown command: folder_entries")
    );
}

#[test]
fn a_connection_that_ended_first_says_so() {
    assert_eq!(
        why_not(Ok(None)),
        failed("the connection ended before it answered")
    );
}

#[test]
fn a_machine_that_was_not_asked_says_why() {
    let unreached = Refused::Unreached {
        reason: Unreached::NotSharing,
        why: "Trunk is not sharing there".into(),
    };

    assert_eq!(
        [
            why_not(Err(unreached)),
            why_not(Err(Refused::Lost)),
            why_not(Err(Refused::Unavailable)),
        ],
        [
            NotAnswered::Unreached {
                reason: Unreached::NotSharing,
                why: "Trunk is not sharing there".into()
            },
            NotAnswered::NotConnected,
            NotAnswered::Unavailable,
        ]
    );
}

fn why_not(asked: Result<Option<Answer>, Refused>) -> NotAnswered {
    answer_to(asked, |answer| answer.as_u64()).unwrap_err()
}

fn failed(why: &str) -> NotAnswered {
    NotAnswered::Failed { why: why.into() }
}
