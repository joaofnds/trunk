use trunk_git::graph::capture;
use trunk_git::graph_input::{CapturedGraph, FixtureInput};

/// The count `RepoView.svelte` passes as `wipCount`. A bare repository has no worktree, so
/// counting them fails `EBAREREPO` rather than returning zero.
fn wip_count(repo_path: &str) -> usize {
    let repo = git2::Repository::open(repo_path).expect("open repository");
    if repo.is_bare() {
        return 0;
    }

    let tree = trunk_git::status::working_tree(&repo).expect("read the changed files");

    tree.staged.len() + tree.unstaged.len() + tree.conflicted.len()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: graph_capture <repo-path>");
        std::process::exit(2);
    };

    let mut repo = git2::Repository::open(&path).expect("open repository");
    let input = FixtureInput {
        wip_count: wip_count(&path),
        capture: CapturedGraph::from_source(&capture(&mut repo).expect("capture repository")),
    };

    let json = serde_json::to_string_pretty(&input).expect("serialize fixture input");
    println!("{json}");
}
