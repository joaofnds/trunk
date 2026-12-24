use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_lib::operation::interactive_rebase::{
    self, RebasePreviewTarget, RebaseSource, RebaseStartResult, RebaseTodo, RebaseTodoAction,
};

impl TestContext {
    pub(crate) fn get_rebase_todo(
        &self,
        base_oid: &str,
        inclusive: bool,
    ) -> Result<RebaseTodo, TrunkError> {
        if inclusive {
            RebaseTodo::read(
                &self.repo(),
                &RebasePreviewTarget::Commit {
                    oid: base_oid.parse()?,
                },
            )
        } else {
            self.rebase_todo_from_branch(base_oid)
        }
    }

    pub(crate) fn rebase_todo_from_branch(&self, branch: &str) -> Result<RebaseTodo, TrunkError> {
        RebaseTodo::read(
            &self.repo(),
            &RebasePreviewTarget::Branch {
                ref_name: branch.to_owned(),
            },
        )
    }

    /// Runs the real `git rebase -i`, editor scripts and all.
    pub(crate) fn start_interactive_rebase(
        &self,
        base_oid: Option<&str>,
        todo_items: &[RebaseTodoAction],
    ) -> Result<RebaseStartResult, TrunkError> {
        let repo = self.repo();
        let head = repo.find_reference("HEAD")?;
        let source = RebaseSource {
            ref_name: head.symbolic_target()?.unwrap_or("HEAD").to_owned(),
            tip_oid: head.peel_to_commit()?.id().into(),
        };
        self.start_rebase(&source, base_oid, todo_items)
    }

    pub(crate) fn start_rebase_from_preview(
        &self,
        preview: &RebaseTodo,
        todo_items: &[RebaseTodoAction],
    ) -> Result<RebaseStartResult, TrunkError> {
        self.start_rebase(&preview.source, preview.base_oid.as_deref(), todo_items)
    }

    fn start_rebase(
        &self,
        source: &RebaseSource,
        base_oid: Option<&str>,
        todo_items: &[RebaseTodoAction],
    ) -> Result<RebaseStartResult, TrunkError> {
        interactive_rebase::start(
            &self.repo(),
            source,
            base_oid.map(str::parse).transpose()?,
            todo_items,
        )
    }
}
