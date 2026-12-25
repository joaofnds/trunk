use criterion::Criterion;
use trunk_review::anchor::{FileLines, Side, Source};
use trunk_review::reviewdb::{self, drafts};

/// The debounced draft autosave, which is the write the `synchronous = NORMAL`
/// pragma choice trades against. A number here is readable over time; the same
/// measurement as a threshold in the correctness suite only reports how loaded
/// the CI runner was.
pub(crate) fn autosave(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let store = reviewdb::open(dir.path()).unwrap();
    let mut burst = 0u64;

    c.bench_function("reviewdb_draft_write", |b| {
        b.iter(|| {
            burst += 1;
            drafts::autosave(
                &store,
                &repo,
                &drafts::Draft {
                    text: format!("keystroke burst {burst}"),
                    commit_oid: None,
                    lines: FileLines {
                        file_path: "src/main.rs".to_string(),
                        source: Source::Diff,
                        side: Side::New,
                        start_line: 1,
                        end_line: 1,
                    },
                    whole_file: false,
                },
                1_000,
            )
            .unwrap();
        });
    });
}
