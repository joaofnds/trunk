use super::*;

fn sent(action: &str) -> Result<RebaseTodoAction, serde_json::Error> {
    serde_json::from_value(serde_json::json!({
        "oid": CommitId::repeating('a'),
        "action": action,
        "newMessage": null,
    }))
}

macro_rules! an_action_the_editor_sends {
    ($($name:ident => $sent:literal, $action:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(sent($sent).unwrap().action, $action);
            }
        )*
    };
}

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
