//! Fixed workloads the other benchmarks are divided by, so the gate compares Trunk's code
//! and not the speed of the runner. Changing one makes its series incomparable with the
//! results recorded before.

use criterion::{BatchSize, Criterion};
use git2::{ApplyLocation, DiffOptions, Repository, Signature, Time};
use std::path::Path;
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use trunk_git::test_repo::commit_files_as;
use trunk_git::working_tree_diff::index_to_working_tree;

use crate::repos::BenchRepo;
use crate::support;

/// One block of TypeScript, frozen. Nothing in `trunk_lib` may reach this
/// constant: the calibration benchmarks measure the runner, so the moment their
/// workload tracks Trunk's code they stop dividing runner speed out of the gate.
const CALIBRATION_TS_BLOCK: &str = r#"
export interface CalibrationRecord {
  readonly id: string;
  readonly label: string;
  readonly weight: number;
  readonly tags: readonly string[];
}

export function summarize(records: readonly CalibrationRecord[]): number {
  let total = 0;
  for (const record of records) {
    if (record.weight > 0 && record.tags.length > 0) {
      total += record.weight * record.tags.length;
    } else {
      total -= 1;
    }
  }
  return total;
}

export const DEFAULTS: CalibrationRecord = {
  id: "0",
  label: "default",
  weight: 1,
  tags: ["a", "b"],
};
"#;

const TS_BLOCKS: usize = 40;
const COMMITS: usize = 200;
const EDITED_FILE: &str = "calibration.txt";

/// A fixed syntect highlight, the divisor for every syntect-class benchmark.
pub(crate) fn syntect(c: &mut Criterion) {
    let source = CALIBRATION_TS_BLOCK.repeat(TS_BLOCKS);
    let syntaxes = two_face::syntax::extra_newlines();
    let themes = ThemeSet::load_defaults();
    let syntax = syntaxes.find_syntax_by_extension("ts").unwrap();
    let theme = &themes.themes["base16-ocean.dark"];

    c.bench_function("calibration/syntect-v1", |b| {
        b.iter(|| {
            let mut highlighter = HighlightLines::new(syntax, theme);
            let mut spans = 0usize;
            for line in source.split_inclusive('\n') {
                spans += highlighter.highlight_line(line, &syntaxes).unwrap().len();
            }
            spans
        });
    });
}

/// A fixed git2 walk, the divisor for every git2-class benchmark.
pub(crate) fn git2_walk(c: &mut Criterion) {
    let bench_repo = repo_with_long_history();

    c.bench_function("calibration/git2-v1", |b| {
        b.iter(|| {
            let repo = bench_repo.open();
            let mut walk = repo.revwalk().unwrap();
            walk.push_head().unwrap();

            let mut bytes = 0usize;
            for oid in walk {
                let commit = repo.find_commit(oid.unwrap()).unwrap();
                let tree = commit.tree().unwrap();
                for entry in &tree {
                    let object = entry.to_object(&repo).unwrap();
                    bytes += object.as_blob().map_or(0, |blob| blob.content().len());
                }
            }
            bytes
        });
    });
}

/// Fixed git2 status and diff reads, the divisor for working-tree benchmarks.
pub(crate) fn worktree(c: &mut Criterion) {
    let bench_repo = repo_with_an_edit();
    assert_eq!(status_and_diff(&bench_repo.open()), (1, 1));

    c.bench_function("calibration/worktree-v1", |b| {
        b.iter(|| status_and_diff(&bench_repo.open()));
    });
}

/// A fixed git2 apply to the index, the divisor for staging benchmarks.
pub(crate) fn staging(c: &mut Criterion) {
    let bench_repo = repo_with_an_edit();
    stage_the_edit(&bench_repo.open());
    assert_eq!(staged_contents(&bench_repo.open()), b"after\n");

    c.bench_function("calibration/staging-v1", |b| {
        b.iter_batched_ref(
            repo_with_an_edit,
            |bench_repo| stage_the_edit(&bench_repo.open()),
            BatchSize::SmallInput,
        );
    });
}

fn status_and_diff(repo: &Repository) -> (usize, usize) {
    #[expect(
        clippy::disallowed_methods,
        reason = "a fixed read the working-tree benchmarks are divided by"
    )]
    let statuses = repo.statuses(None).unwrap();
    let diff = index_to_working_tree(repo, &mut DiffOptions::new()).unwrap();

    (statuses.len(), diff.deltas().len())
}

fn stage_the_edit(repo: &Repository) {
    let diff = index_to_working_tree(repo, &mut DiffOptions::new()).unwrap();

    repo.apply(&diff, ApplyLocation::Index, None).unwrap();
}

fn staged_contents(repo: &Repository) -> Vec<u8> {
    let index = repo.index().unwrap();
    let entry = index.get_path(Path::new(EDITED_FILE), 0).unwrap();

    repo.find_blob(entry.id).unwrap().content().to_vec()
}

fn repo_with_an_edit() -> BenchRepo {
    BenchRepo::committed_by(&signature(), EDITED_FILE, "before\n").edited(EDITED_FILE, "after\n")
}

fn repo_with_long_history() -> BenchRepo {
    let (dir, repo) = support::init_repo_on_main();
    for n in 0..COMMITS {
        commit_files_as(
            &repo,
            &[(
                "calibration.ts",
                Some(&format!("{CALIBRATION_TS_BLOCK}{n}")),
            )],
            &signature(),
            &format!("Calibration commit {n}"),
        );
    }

    BenchRepo::holding(dir)
}

fn signature() -> Signature<'static> {
    let when = Time::new(1_700_000_000, 0);

    Signature::new("Calibration", "calibration@test.com", &when).unwrap()
}
