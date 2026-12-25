use super::fixtures::asking;
use super::legibility::{Violation, illegible_rows};
use crate::commands::markdown::diff_markdown_blocks;
use git2::{Commit, Repository, Tree};
use std::path::Path;
use trunk_git::blob_reader::RevSpec;
use trunk_git::tree_entry;

/// The scenarios of the fixture corpus that fail the reader today, each named with its card
/// and what is wrong. The test fails on a violation that is not listed and on a listed one
/// that stopped, so the list only shrinks.
const KNOWN_ILLEGIBLE: &[(&str, Violation)] = &[];

/// A commit of the corpus that edits a markdown document.
struct Scenario {
    /// The subject of its commit. The corpus is generated, and a rebuild may move every
    /// commit id.
    subject: String,
    path: String,
    before: String,
    after: String,
}

/// Skips when the corpus is absent, since a fresh clone has not built it.
#[test]
fn every_fixture_scenario_renders_legibly() {
    let Some(scenarios) = markdown_scenarios() else {
        eprintln!("SKIP: build the corpus with `just fixtures 02-diff-scenarios`");
        return;
    };

    let violations: Vec<(&str, Violation)> = scenarios
        .iter()
        .flat_map(|scenario| {
            violations_of(scenario)
                .into_iter()
                .map(|violation| (scenario.subject.as_str(), violation))
        })
        .collect();

    assert!(scenarios.len() >= 14, "{} scenarios", scenarios.len());
    assert_eq!(violations, KNOWN_ILLEGIBLE);
}

fn violations_of(scenario: &Scenario) -> Vec<Violation> {
    let request = asking(&scenario.path, RevSpec::Head, RevSpec::WorkingTree);
    let diff = diff_markdown_blocks(&scenario.before, &scenario.after, &request);

    illegible_rows(&diff.rows)
        .into_iter()
        .map(|(_, violation)| violation)
        .collect()
}

fn markdown_scenarios() -> Option<Vec<Scenario>> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .join("repos/diff-scenarios");
    let repo = Repository::open(corpus).ok()?;
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();

    let scenarios = walk
        .map(|oid| repo.find_commit(oid.unwrap()).unwrap())
        .filter(|commit| {
            commit
                .summary()
                .unwrap()
                .is_some_and(|s| s.starts_with("md: "))
        })
        .flat_map(|commit| scenarios_of(&repo, &commit))
        .collect();

    Some(scenarios)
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

/// What `path` holds in `tree`, nothing where the tree has no such file.
fn text_in(repo: &Repository, tree: &Tree<'_>, path: &str) -> String {
    let Some(entry) = tree_entry::at(tree, Path::new(path)).unwrap() else {
        return String::new();
    };
    let blob = repo.find_blob(entry.id()).unwrap();

    String::from_utf8(blob.content().to_vec()).unwrap()
}
