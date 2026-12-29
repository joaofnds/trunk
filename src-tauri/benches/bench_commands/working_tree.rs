use criterion::{BatchSize, Criterion};
use trunk_git::diff::DiffRequestOptions;
use trunk_git::shown_hunk::ShownHunk;
use trunk_git::staging::{LineSelection, stage_lines};
use trunk_lib::commands::staging::WorkingTreeStatus;
use trunk_lib::file_diff::unstaged_file;

use crate::repos::BenchRepo;

const README: &str = "README.md";

pub(crate) fn diff_unstaged(criterion: &mut Criterion) {
    let bench_repo = rewritten_readme();

    criterion.bench_function("diff_unstaged_inner", |bencher| {
        bencher.iter(|| {
            unstaged_file(
                &bench_repo.open(),
                &README.into(),
                &DiffRequestOptions::default(),
            )
            .unwrap();
        });
    });
}

pub(crate) fn status(criterion: &mut Criterion) {
    let bench_repo = rewritten_readme();

    criterion.bench_function("get_status_inner", |bencher| {
        bencher.iter(|| {
            WorkingTreeStatus::read(&bench_repo.open()).unwrap();
        });
    });
}

pub(crate) fn stage_hunk(criterion: &mut Criterion) {
    let shown = shown_rewrite();

    criterion.bench_function("stage_hunk_inner", |bencher| {
        bencher.iter_batched_ref(
            rewritten_readme_line,
            |bench_repo| {
                stage_lines(
                    &bench_repo.open(),
                    &README.into(),
                    |hunk| shown.matches(hunk),
                    LineSelection::WholeHunk,
                    &DiffRequestOptions::default(),
                )
                .unwrap();
            },
            BatchSize::SmallInput,
        );
    });
}

fn rewritten_readme() -> BenchRepo {
    BenchRepo::committed(README, "initial content").edited(README, "modified content")
}

fn rewritten_readme_line() -> BenchRepo {
    BenchRepo::committed(README, "initial content\n").edited(README, "modified content\n")
}

fn shown_rewrite() -> ShownHunk {
    let bench_repo = rewritten_readme_line();
    let file = unstaged_file(
        &bench_repo.open(),
        &README.into(),
        &DiffRequestOptions::default(),
    )
    .unwrap()
    .unwrap();
    let hunk = &file.hunks[0];

    ShownHunk {
        old_start: hunk.old_start,
        fingerprint: hunk.fingerprint.clone().unwrap(),
    }
}
