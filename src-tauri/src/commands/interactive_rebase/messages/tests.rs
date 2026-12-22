use super::*;

fn item(oid: &str, action: RebaseAction, new_message: Option<&str>) -> RebaseTodoAction {
    RebaseTodoAction {
        oid: oid.to_string(),
        action,
        new_message: new_message.map(str::to_string),
    }
}

#[test]
fn a_reword_binds_its_message_to_its_own_commit() {
    let bindings = message_bindings(&[
        item("aaa", RebaseAction::Pick, None),
        item("bbb", RebaseAction::Reword, Some("New title")),
    ]);

    assert_eq!(bindings, vec![("bbb".to_string(), "New title".to_string())]);
}

#[test]
fn a_squash_run_binds_one_message_to_the_commit_git_opens_the_editor_for() {
    // Git opens the editor once for the whole run, at its last item.
    let bindings = message_bindings(&[
        item("aaa", RebaseAction::Pick, None),
        item("bbb", RebaseAction::Squash, Some("Combined A")),
        item("ccc", RebaseAction::Squash, Some("Combined B")),
    ]);

    assert_eq!(
        bindings,
        vec![("ccc".to_string(), "Combined B".to_string())]
    );
}

#[test]
fn a_squash_run_keeps_the_last_edited_message_even_when_later_squashes_have_none() {
    let bindings = message_bindings(&[
        item("aaa", RebaseAction::Pick, None),
        item("bbb", RebaseAction::Squash, Some("Combined A")),
        item("ccc", RebaseAction::Squash, None),
    ]);

    assert_eq!(
        bindings,
        vec![("ccc".to_string(), "Combined A".to_string())]
    );
}

#[test]
fn an_unedited_squash_run_binds_nothing_and_keeps_gits_default() {
    let bindings = message_bindings(&[
        item("aaa", RebaseAction::Pick, None),
        item("bbb", RebaseAction::Squash, None),
    ]);

    assert!(bindings.is_empty(), "got {bindings:?}");
}

#[test]
fn a_reword_heading_a_run_keeps_its_message_for_its_own_invocation() {
    let bindings = message_bindings(&[
        item("aaa", RebaseAction::Reword, Some("Reworded head")),
        item("bbb", RebaseAction::Squash, None),
    ]);

    assert_eq!(
        bindings,
        vec![("aaa".to_string(), "Reworded head".to_string())],
        "the run's own default is built on the reworded text, so nothing carries into it"
    );
}

#[test]
fn a_squash_without_a_message_cannot_take_a_later_rewords_message() {
    let bindings = message_bindings(&[
        item("aaa", RebaseAction::Pick, None),
        item("bbb", RebaseAction::Squash, None),
        item("ccc", RebaseAction::Reword, Some("New title")),
    ]);

    assert_eq!(bindings, vec![("ccc".to_string(), "New title".to_string())]);
}

#[test]
fn dropped_items_bind_nothing() {
    let bindings = message_bindings(&[
        item("aaa", RebaseAction::Pick, None),
        item("bbb", RebaseAction::Drop, Some("Never applied")),
        item("ccc", RebaseAction::Reword, Some("New title")),
    ]);

    assert_eq!(bindings, vec![("ccc".to_string(), "New title".to_string())]);
}
