use std::fmt::Write as _;
use std::path::Path;

use trunk_fixtures::fingerprint;
use trunk_fixtures::repo::Repo;

use super::FIXTURE;
use super::git_cli::GitCli;
use super::verbs::Build;

pub(crate) fn assert_same_fingerprint(root: &Path, git_side: &str, repo_side: &str) {
    let git_paths = repositories_of(root, git_side);
    let repo_paths = repositories_of(root, repo_side);
    let expected = fingerprint::fingerprint(root, &borrowed(&git_paths)).unwrap();
    let actual = fingerprint::fingerprint(root, &borrowed(&repo_paths)).unwrap();

    let strip = |text: &str| {
        text.lines()
            .filter(|line| !line.starts_with("repo "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (expected, actual) = (strip(&expected), strip(&actual));

    if expected != actual {
        let mut report = String::from("git and Repo disagree:\n");
        for (want, got) in expected.iter().zip(&actual) {
            if want != got {
                writeln!(report, "  git:  {want}\n  repo: {got}").unwrap();
            }
        }
        if expected.len() != actual.len() {
            writeln!(
                report,
                "  git printed {} lines, repo {}",
                expected.len(),
                actual.len()
            )
            .unwrap();
        }
        panic!("{report}");
    }
}

fn repositories_of(root: &Path, side: &str) -> Vec<String> {
    let remotes = match std::fs::read_dir(root.join(format!("{side}.remotes"))) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return vec![side.to_owned()],
        Err(error) => panic!("list {side}.remotes: {error}"),
    };

    let mut bare: Vec<String> = remotes
        .map(|entry| {
            let file = entry.unwrap().file_name();
            format!("{side}.remotes/{}", file.to_str().unwrap())
        })
        .collect();
    bare.sort();
    let mut paths = vec![side.to_owned()];
    paths.extend(bare);

    paths
}

fn borrowed(paths: &[String]) -> Vec<&str> {
    paths.iter().map(String::as_str).collect()
}

pub(crate) fn build_both(root: &Path, scenario: fn(&mut dyn Build)) {
    let mut git = GitCli::init(&root.join("git"), "main", FIXTURE);
    let mut repo = Repo::init(&root.join("repo"), "main", FIXTURE);
    repo.config("commit.gpgsign", "false");

    scenario(&mut git);
    scenario(&mut repo);
}
