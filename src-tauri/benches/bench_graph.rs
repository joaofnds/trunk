#[path = "support/linear_repo.rs"]
mod linear_repo;
mod support;

use std::sync::OnceLock;
use std::time::Duration;

use criterion::{BenchmarkId, Criterion, criterion_group};
use tempfile::TempDir;

use linear_repo::make_linear_repo;

static REPO_100: OnceLock<TempDir> = OnceLock::new();
static REPO_1K: OnceLock<TempDir> = OnceLock::new();
static REPO_10K: OnceLock<TempDir> = OnceLock::new();

static TOGGLE_REPO_1K: OnceLock<TempDir> = OnceLock::new();
static TOGGLE_REPO_10K: OnceLock<TempDir> = OnceLock::new();

criterion_group!(benches, bench_snapshot, bench_toggle_visibility);

fn bench_snapshot(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("snapshot");
    group.warm_up_time(Duration::from_secs(3));
    group.measurement_time(Duration::from_secs(5));

    let configs: &[(&str, usize, &OnceLock<TempDir>)] = &[
        ("100", 100, &REPO_100),
        ("1k", 1_000, &REPO_1K),
        ("10k", 10_000, &REPO_10K),
    ];

    for &(label, size, lock) in configs {
        let bench_repo = lock.get_or_init(|| make_linear_repo(size));

        if size >= 10_000 {
            group.sample_size(20);
        }

        group.bench_with_input(
            BenchmarkId::from_parameter(label),
            bench_repo.path(),
            |bencher, path| {
                bencher.iter(|| {
                    let repo = git2::Repository::open(path).unwrap();
                    trunk_git::graph::snapshot(
                        &repo,
                        &trunk_git::graph_input::RefVisibility::default(),
                    )
                    .unwrap()
                });
            },
        );
    }
    group.finish();
}

fn bench_toggle_visibility(criterion: &mut Criterion) {
    use trunk_git::graph_input::RefVisibility;

    let mut group = criterion.benchmark_group("toggle_visibility");
    group.warm_up_time(Duration::from_secs(3));
    group.measurement_time(Duration::from_secs(5));

    let configs: &[(&str, usize, &OnceLock<TempDir>)] = &[
        ("1k", 1_000, &TOGGLE_REPO_1K),
        ("10k", 10_000, &TOGGLE_REPO_10K),
    ];

    for &(label, size, lock) in configs {
        let bench_repo = lock.get_or_init(|| make_linear_repo_with_side_branch(size));
        let mut hidden = RefVisibility::default();
        hidden.hidden_refs.insert("refs/heads/side".to_owned());
        let cached = {
            let repo = git2::Repository::open(bench_repo.path()).unwrap();
            trunk_git::graph::snapshot(&repo, &RefVisibility::default()).unwrap()
        };

        if size >= 10_000 {
            group.sample_size(20);
        }

        group.bench_with_input(
            BenchmarkId::new("walk", label),
            bench_repo.path(),
            |bencher, path| {
                bencher.iter(|| {
                    let repo = git2::Repository::open(path).unwrap();
                    trunk_git::graph::snapshot(&repo, &hidden).unwrap()
                });
            },
        );
        group.bench_with_input(BenchmarkId::new("cached", label), &cached, |b, cached| {
            b.iter(|| cached.with_visibility(hidden.clone()));
        });
    }
    group.finish();
}

/// `make_linear_repo` plus `refs/heads/side` on the tip, so there is a ref to hide that is
/// not HEAD's.
fn make_linear_repo_with_side_branch(commits: usize) -> TempDir {
    let bench_repo = make_linear_repo(commits);
    let repo = git2::Repository::open(bench_repo.path()).unwrap();
    let tip = repo.head().unwrap().target().unwrap();
    repo.reference("refs/heads/side", tip, false, "bench")
        .unwrap();

    bench_repo
}

fn main() {
    support::run(benches);
}
