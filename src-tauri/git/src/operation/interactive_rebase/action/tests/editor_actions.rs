use crate::commit_id::CommitId;
use crate::operation::interactive_rebase::action::RebaseTodoAction;

pub(super) fn sent(action: &str) -> Result<RebaseTodoAction, serde_json::Error> {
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

pub(super) use an_action_the_editor_sends;
