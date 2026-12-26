mod editor_actions;

use super::*;
use editor_actions::{an_action_the_editor_sends, sent};

an_action_the_editor_sends! {
    reads_a_pick => "pick", RebaseAction::Pick;
    reads_a_reword => "reword", RebaseAction::Reword;
    reads_a_squash => "squash", RebaseAction::Squash;
    reads_a_drop => "drop", RebaseAction::Drop;
}

#[test]
fn refuses_one_git_would_run_as_a_command() {
    assert!(sent("exec").is_err());
}
