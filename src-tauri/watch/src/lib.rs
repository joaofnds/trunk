//! Telling when a repository changed on disk: what a changed path is to a view of the
//! repository, and which paths a watch registers.

pub mod git_dirs;
pub mod roots;

#[cfg(test)]
mod test_repo;
