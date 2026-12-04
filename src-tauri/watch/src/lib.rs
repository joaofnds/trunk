//! Telling when a repository changed on disk: what a changed path is to a view of the
//! repository, which worktree paths git ignores, which paths a watch registers, and when
//! a batch of changes goes out.

pub mod git_dirs;
pub mod ignores;
pub mod pacer;
pub mod roots;

#[cfg(test)]
mod test_repo;
