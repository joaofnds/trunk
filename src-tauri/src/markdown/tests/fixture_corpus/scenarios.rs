use std::path::Path;

use git2::{Commit, Repository, Tree};
use trunk_git::rev_spec::RevSpec;
use trunk_git::tree_entry;

use crate::markdown::diff_markdown_blocks;
use crate::markdown::tests::fixtures::asking;
use crate::markdown::tests::legibility::{Violation, illegible_rows};

pub(super) struct Scenario {
    /// The subject of its commit. The corpus is generated, and a rebuild may move every
    /// commit id.
    pub(super) subject: String,
    pub(super) path: String,
    before: String,
    after: String,
}

pub(super) fn violations_of(scenario: &Scenario) -> Vec<Violation> {
    let request = asking(&scenario.path, RevSpec::Head, RevSpec::WorkingTree);
    let diff = diff_markdown_blocks(&scenario.before, &scenario.after, &request);

    illegible_rows(&diff.rows)
        .into_iter()
        .map(|(_, violation)| violation)
        .collect()
}

pub(super) fn markdown_scenarios(corpus: &Path) -> Vec<Scenario> {
    let repo = Repository::open(corpus.join("diff-scenarios")).unwrap();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();

    walk.map(|oid| repo.find_commit(oid.unwrap()).unwrap())
        .filter(|commit| {
            commit
                .summary()
                .unwrap()
                .is_some_and(|s| s.starts_with("md: "))
        })
        .flat_map(|commit| scenarios_of(&repo, &commit))
        .collect()
}

fn scenarios_of(repo: &Repository, commit: &Commit<'_>) -> Vec<Scenario> {
    let before = commit.parent(0).unwrap().tree().unwrap();
    let after = commit.tree().unwrap();
    let diff = repo
        .diff_tree_to_tree(Some(&before), Some(&after), None)
        .unwrap();

    diff.deltas()
        .filter_map(|delta| delta.new_file().path()?.to_str())
        .filter(|path| path.to_ascii_lowercase().ends_with(".md"))
        .map(|path| Scenario {
            subject: commit.summary().unwrap().unwrap().to_string(),
            path: path.to_string(),
            before: text_in(repo, &before, path),
            after: text_in(repo, &after, path),
        })
        .collect()
}

fn text_in(repo: &Repository, tree: &Tree<'_>, path: &str) -> String {
    let Some(entry) = tree_entry::at(tree, Path::new(path)).unwrap() else {
        return String::new();
    };

    let blob = repo.find_blob(entry.id()).unwrap();

    String::from_utf8(blob.content().to_vec()).unwrap()
}
