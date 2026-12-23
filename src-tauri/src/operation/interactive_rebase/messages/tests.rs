use super::*;

fn commit(digit: char) -> CommitId {
    digit.to_string().repeat(40).parse().unwrap()
}

fn item(oid: CommitId, action: RebaseAction, new_message: Option<&str>) -> RebaseTodoAction {
    RebaseTodoAction {
        oid,
        action,
        new_message: new_message.map(str::to_string),
    }
}

#[test]
fn a_reword_binds_its_message_to_its_own_commit() {
    let bindings = message_bindings(&[
        item(commit('a'), RebaseAction::Pick, None),
        item(commit('b'), RebaseAction::Reword, Some("New title")),
    ]);

    assert_eq!(bindings, vec![(commit('b'), "New title".to_string())]);
}

#[test]
fn a_squash_run_binds_one_message_to_the_commit_git_opens_the_editor_for() {
    // Git opens the editor once for the whole run, at its last item.
    let bindings = message_bindings(&[
        item(commit('a'), RebaseAction::Pick, None),
        item(commit('b'), RebaseAction::Squash, Some("Combined A")),
        item(commit('c'), RebaseAction::Squash, Some("Combined B")),
    ]);

    assert_eq!(bindings, vec![(commit('c'), "Combined B".to_string())]);
}

#[test]
fn a_squash_run_keeps_the_last_edited_message_even_when_later_squashes_have_none() {
    let bindings = message_bindings(&[
        item(commit('a'), RebaseAction::Pick, None),
        item(commit('b'), RebaseAction::Squash, Some("Combined A")),
        item(commit('c'), RebaseAction::Squash, None),
    ]);

    assert_eq!(bindings, vec![(commit('c'), "Combined A".to_string())]);
}

#[test]
fn an_unedited_squash_run_binds_nothing_and_keeps_gits_default() {
    let bindings = message_bindings(&[
        item(commit('a'), RebaseAction::Pick, None),
        item(commit('b'), RebaseAction::Squash, None),
    ]);

    assert!(bindings.is_empty(), "got {bindings:?}");
}

#[test]
fn a_reword_heading_a_run_keeps_its_message_for_its_own_invocation() {
    let bindings = message_bindings(&[
        item(commit('a'), RebaseAction::Reword, Some("Reworded head")),
        item(commit('b'), RebaseAction::Squash, None),
    ]);

    assert_eq!(
        bindings,
        vec![(commit('a'), "Reworded head".to_string())],
        "the run's own default is built on the reworded text, so nothing carries into it"
    );
}

#[test]
fn a_squash_without_a_message_cannot_take_a_later_rewords_message() {
    let bindings = message_bindings(&[
        item(commit('a'), RebaseAction::Pick, None),
        item(commit('b'), RebaseAction::Squash, None),
        item(commit('c'), RebaseAction::Reword, Some("New title")),
    ]);

    assert_eq!(bindings, vec![(commit('c'), "New title".to_string())]);
}

#[test]
fn dropped_items_bind_nothing() {
    let bindings = message_bindings(&[
        item(commit('a'), RebaseAction::Pick, None),
        item(commit('b'), RebaseAction::Drop, Some("Never applied")),
        item(commit('c'), RebaseAction::Reword, Some("New title")),
    ]);

    assert_eq!(bindings, vec![(commit('c'), "New title".to_string())]);
}
