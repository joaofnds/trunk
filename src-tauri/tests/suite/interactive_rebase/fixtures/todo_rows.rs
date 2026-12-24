use trunk_lib::operation::interactive_rebase::RebaseAction;
use trunk_lib::operation::interactive_rebase::RebaseTodoAction;

pub(crate) fn todo(
    oid: git2::Oid,
    action: RebaseAction,
    new_message: Option<&str>,
) -> RebaseTodoAction {
    RebaseTodoAction {
        oid: oid.into(),
        action,
        new_message: new_message.map(str::to_string),
    }
}
