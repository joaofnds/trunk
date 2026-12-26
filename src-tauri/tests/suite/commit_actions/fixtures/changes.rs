use crate::common::context::TestContext;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChangedPaths {
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
}

pub(crate) fn changed_paths(ctx: &TestContext) -> ChangedPaths {
    let status = ctx.get_status().unwrap();

    ChangedPaths {
        staged: status
            .staged
            .into_iter()
            .map(|file| file.path.text)
            .collect(),
        unstaged: status
            .unstaged
            .into_iter()
            .map(|file| file.path.text)
            .collect(),
    }
}
