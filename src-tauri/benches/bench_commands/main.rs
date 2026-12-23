use criterion::criterion_group;

mod calibration;
mod code_file;
mod drafts;
mod large_file;
mod refs;
mod repos;
#[path = "../support/mod.rs"]
mod support;
mod working_tree;

criterion_group!(
    benches,
    calibration::syntect,
    calibration::git2_walk,
    calibration::worktree,
    calibration::staging,
    drafts::autosave,
    refs::list,
    working_tree::diff_unstaged,
    code_file::diff,
    large_file::diff,
    code_file::enrich,
    working_tree::status,
    working_tree::stage_hunk
);

fn main() {
    support::run(benches);
}
