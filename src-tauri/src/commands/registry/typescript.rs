mod answered_replies;
mod arguments;
#[path = "../../../tests/common/commands.rs"]
#[expect(
    dead_code,
    reason = "the tests that place each command read where it is declared"
)]
mod commands;
mod declared_commands;
mod events;
mod generated_file;
mod left_out;
mod read_only;
mod replies;
mod typescript_types;

use typescript_types::unqualified;

#[test]
fn a_type_is_named_alike_by_its_path_and_by_its_name() {
    assert_eq!(
        unqualified("HashMap<String,trunk_review::anchor::Anchor>"),
        "HashMap<String,Anchor>"
    );
}
