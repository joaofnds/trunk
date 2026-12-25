use criterion::{BenchmarkId, Criterion, criterion_group};
use std::sync::OnceLock;
use std::time::Duration;
use trunk_lib::commands::branches::RefsResponse;
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::OpenRepos;

#[path = "support/linear_repo.rs"]
mod linear_repo;
mod support;

use linear_repo::{BenchRepo, make_linear_repo};

fn make_startup_repo() -> BenchRepo {
    let (dir, repo) = support::init_repo_on_main();
    let sig = git2::Signature::now("Bench", "bench@test.com").unwrap();

    let mut parent_oid: Option<git2::Oid> = None;
    for i in 0..100 {
        std::fs::write(
            dir.path().join(format!("file{i}.txt")),
            format!("content-{i}"),
        )
        .unwrap();
        let mut index = repo.index().unwrap();
        index
            .add_path(std::path::Path::new(&format!("file{i}.txt")))
            .unwrap();
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();

        let parents: Vec<git2::Commit> = parent_oid
            .map(|oid| repo.find_commit(oid).unwrap())
            .into_iter()
            .collect();
        let parent_refs: Vec<&git2::Commit> = parents.iter().collect();

        let oid = repo
            .commit(
                Some("refs/heads/main"),
                &sig,
                &sig,
                &format!("Commit {i}"),
                &tree,
                &parent_refs,
            )
            .unwrap();
        parent_oid = Some(oid);
    }

    let head_commit = repo.find_commit(parent_oid.unwrap()).unwrap();
    for b in 0..10 {
        repo.branch(&format!("feature-{b}"), &head_commit, false)
            .unwrap();
    }

    std::fs::write(dir.path().join("file0.txt"), "modified content").unwrap();

    BenchRepo::holding(dir)
}

static REPO_1K: OnceLock<BenchRepo> = OnceLock::new();
static REPO_STARTUP: OnceLock<BenchRepo> = OnceLock::new();

fn bench_ipc_get_graph(c: &mut Criterion) {
    let mut group = c.benchmark_group("ipc_round_trip");
    group.warm_up_time(Duration::from_secs(3));
    group.measurement_time(Duration::from_secs(5));

    let bench_repo = REPO_1K.get_or_init(|| make_linear_repo(1_000));

    group.bench_function("get_commit_graph", |b| {
        b.iter(|| {
            let mut repo = git2::Repository::open(&bench_repo.path).unwrap();
            let result = trunk_git::graph::snapshot(
                &mut repo,
                &trunk_git::graph_input::RefVisibility::default(),
            )
            .unwrap()
            .page(0, 200);
            let response = trunk_lib::commands::history::GraphResponse {
                commits: result.commits,
                max_columns: result.max_columns,
                revision: 0,
                checked: true,
                has_more: true,
            };
            serde_json::to_string(&response).unwrap()
        });
    });

    group.finish();
}

fn bench_ipc_list_refs(c: &mut Criterion) {
    let mut group = c.benchmark_group("ipc_round_trip");

    let bench_repo = REPO_STARTUP.get_or_init(make_startup_repo);
    let path = RepoPath::from(bench_repo.path.to_str().unwrap());
    let state_map = OpenRepos::from_iter([(path.clone(), bench_repo.path.clone())]);

    group.bench_function("list_refs", |b| {
        b.iter(|| {
            let result = RefsResponse::from(state_map.list_refs(&path).unwrap());
            serde_json::to_string(&result).unwrap()
        });
    });

    group.finish();
}

fn bench_ipc_diff_unstaged(c: &mut Criterion) {
    let mut group = c.benchmark_group("ipc_round_trip");

    let bench_repo = REPO_STARTUP.get_or_init(make_startup_repo);

    group.bench_function("diff_unstaged", |b| {
        b.iter(|| {
            let result = trunk_lib::file_diff::unstaged_file(
                &git2::Repository::open(&bench_repo.path).unwrap(),
                "file0.txt",
                &trunk_git::diff::DiffRequestOptions::default(),
            )
            .unwrap();
            serde_json::to_string(&result).unwrap()
        });
    });

    group.finish();
}

fn bench_startup_sequence(c: &mut Criterion) {
    let mut group = c.benchmark_group("startup");
    group.warm_up_time(Duration::from_secs(3));
    group.measurement_time(Duration::from_secs(5));

    let bench_repo = REPO_STARTUP.get_or_init(make_startup_repo);
    let path = RepoPath::from(bench_repo.path.to_str().unwrap());

    let configs: &[(&str, usize)] = &[("100_commits", 100)];

    for &(label, _) in configs {
        let state_map = OpenRepos::from_iter([(path.clone(), bench_repo.path.clone())]);

        group.bench_with_input(
            BenchmarkId::from_parameter(label),
            &(&bench_repo.path, &path, &state_map),
            |b, &(repo_path, path, smap)| {
                b.iter(|| {
                    let mut repo = git2::Repository::open(repo_path).unwrap();

                    let graph = trunk_git::graph::snapshot(
                        &mut repo,
                        &trunk_git::graph_input::RefVisibility::default(),
                    )
                    .unwrap()
                    .page(0, 200);
                    let _ = serde_json::to_string(&trunk_lib::commands::history::GraphResponse {
                        commits: graph.commits,
                        max_columns: graph.max_columns,
                        revision: 0,
                        checked: true,
                        has_more: true,
                    })
                    .unwrap();

                    let refs = RefsResponse::from(smap.list_refs(path).unwrap());
                    let _ = serde_json::to_string(&refs).unwrap();

                    let status = trunk_lib::commands::staging::WorkingTreeStatus::read(
                        &git2::Repository::open(path.location()).unwrap(),
                    )
                    .unwrap();
                    let _ = serde_json::to_string(&status).unwrap();
                });
            },
        );
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_ipc_get_graph,
    bench_ipc_list_refs,
    bench_ipc_diff_unstaged,
    bench_startup_sequence
);

fn main() {
    support::run(benches);
}
