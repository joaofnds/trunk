use criterion::Criterion;
use git2::{Oid, Repository, Signature};
use trunk_lib::commands::branches::RefsResponse;
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::OpenRepos;

use crate::repos::BenchRepo;
use crate::support;

const BRANCHES: usize = 50;
const COMMITS_ON_EACH: usize = 2;

pub(crate) fn list(c: &mut Criterion) {
    let bench_repo = repo_with_branches();
    let path = RepoPath::from(bench_repo.path().to_str().unwrap());
    let open_repos = OpenRepos::from_iter([(path.clone(), bench_repo.path())]);

    c.bench_function("list_refs_inner", |b| {
        b.iter(|| RefsResponse::from(open_repos.list_refs(&path).unwrap()));
    });
}

fn repo_with_branches() -> BenchRepo {
    let (dir, repo) = support::init_repo_on_main();
    let initial = commit_file(&repo, "refs/heads/main", None, "README.md");

    for branch in 0..BRANCHES {
        let name = format!("branch-{branch}");
        repo.branch(&name, &repo.find_commit(initial).unwrap(), false)
            .unwrap();

        let mut tip = initial;
        for commit in 0..COMMITS_ON_EACH {
            let file = format!("file-{branch}-{commit}.txt");
            tip = commit_file(&repo, &format!("refs/heads/{name}"), Some(tip), &file);
        }
    }

    BenchRepo::holding(dir)
}

/// Moves `reference` to a commit on `parent` that holds one file, `name`.
fn commit_file(repo: &Repository, reference: &str, parent: Option<Oid>, name: &str) -> Oid {
    let signature = Signature::now("Bench", "bench@test.com").unwrap();
    let blob = repo.blob(name.as_bytes()).unwrap();
    let mut entries = repo.treebuilder(None).unwrap();
    entries.insert(name, blob, 0o100_644).unwrap();
    let tree = repo.find_tree(entries.write().unwrap()).unwrap();
    let parent = parent.map(|oid| repo.find_commit(oid).unwrap());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

    repo.commit(
        Some(reference),
        &signature,
        &signature,
        name,
        &tree,
        &parents,
    )
    .unwrap()
}
