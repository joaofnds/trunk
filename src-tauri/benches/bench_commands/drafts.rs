use criterion::Criterion;
use trunk_review::reviewdb::{self, drafts};
use trunk_review::test_review::lines_of;

pub(crate) fn autosave(criterion: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let store = reviewdb::open(dir.path()).unwrap();
    let mut burst = 0u64;

    criterion.bench_function("reviewdb_draft_write", |bencher| {
        bencher.iter(|| {
            burst += 1;
            drafts::autosave(
                &store,
                &repo,
                &drafts::Draft {
                    text: format!("keystroke burst {burst}"),
                    commit_oid: None,
                    lines: lines_of("src/main.rs", 1..=1),
                    whole_file: false,
                },
                1_000,
            )
            .unwrap();
        });
    });
}
