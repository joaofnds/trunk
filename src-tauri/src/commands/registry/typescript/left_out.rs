//! ts-rs types a field serde can leave out as always there unless it carries
//! `#[ts(optional)]`, and the frontend then reads `undefined` out of a field its type
//! promises.

mod promised_fields;

use std::path::Path;

use super::commands::sources::rust_sources;
use promised_fields::promised;

const CRATES: [&str; 3] = ["src", "git/src", "review/src"];

#[test]
fn a_field_serde_can_leave_out_is_optional_to_the_frontend() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    let found: Vec<String> = CRATES
        .into_iter()
        .flat_map(|source| rust_sources(&root.join(source)))
        .flat_map(|path| promised(&std::fs::read_to_string(path).unwrap()))
        .collect();

    assert_eq!(found, Vec::<String>::new(), "give each #[ts(optional)]");
}

#[test]
fn a_field_left_out_without_ts_optional_is_found() {
    let source = r#"
        #[derive(Serialize, TS)]
        struct Reply {
            #[serde(skip_serializing_if = "Option::is_none")]
            hidden: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            #[ts(optional)]
            told: Option<u32>,
        }
    "#;

    assert_eq!(promised(source), ["Reply.hidden"]);
}

#[test]
fn a_field_of_a_type_no_command_answers_with_is_let_be() {
    let source = r#"
        #[derive(Serialize)]
        struct Printed {
            #[serde(skip_serializing_if = "Option::is_none")]
            hidden: Option<u32>,
        }
    "#;

    assert_eq!(promised(source), Vec::<String>::new());
}
