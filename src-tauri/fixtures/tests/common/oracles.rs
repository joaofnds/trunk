use std::fmt::Write as _;
use std::path::Path;

use trunk_fixtures::fingerprint;

use super::case;

const CORPUS_DOCUMENTS: [(&str, &str); 4] = [
    ("graph-lanes/", ""),
    ("graph-merges/", ""),
    ("stash-lanes/", "stash-lanes/README.md"),
    ("remote-branch/", "remote-branch/WALKTHROUGH.md"),
];

pub(crate) fn assert_matches_oracle(name: &str) -> tempfile::TempDir {
    trunk_fixtures::isolate();
    let case = case(name);
    let out = tempfile::tempdir().unwrap();

    (case.build)(out.path());

    let actual = fingerprint::fingerprint(out.path(), case.repos).unwrap();
    let expected = oracle(name);
    assert!(
        actual == expected,
        "the built corpus differs from the oracle:\n{}",
        report(&expected, &actual)
    );
    assert_documented(out.path(), case.repos);

    out
}

fn assert_documented(out: &Path, repos: &[&str]) {
    let mut missing = Vec::new();
    for repo in repos {
        let document = match CORPUS_DOCUMENTS
            .iter()
            .find(|(corpus, _)| repo.starts_with(corpus))
        {
            Some((_, "")) => continue,
            Some((_, document)) => (*document).to_owned(),
            None => format!("{repo}/SCENARIO.md"),
        };

        if !out.join(&document).is_file() && !missing.contains(&document) {
            missing.push(document);
        }
    }
    assert!(missing.is_empty(), "documents missing: {missing:?}");
}

pub(crate) fn oracle(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("oracle")
        .join(format!("{name}.txt"));

    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

pub(crate) fn report(expected: &str, actual: &str) -> String {
    let blocks = |text: &str| {
        text.split("\n\n")
            .map(|block| {
                let mut lines = block.lines();
                let name = lines.next().unwrap_or_default().to_owned();

                (name, lines.map(str::to_owned).collect::<Vec<_>>())
            })
            .collect::<Vec<_>>()
    };
    let (expected, actual) = (blocks(expected), blocks(actual));
    let mut out = String::new();
    for (want, got) in expected.iter().zip(&actual) {
        if want == got {
            continue;
        }

        writeln!(out, "  {}", want.0).unwrap();
        let longest = want.1.len().max(got.1.len());
        for index in 0..longest {
            let (wanted, gotten) = (want.1.get(index), got.1.get(index));
            if wanted != gotten {
                writeln!(
                    out,
                    "    expected: {}\n    actual:   {}",
                    wanted.map_or("<none>", String::as_str),
                    gotten.map_or("<none>", String::as_str)
                )
                .unwrap();
            }
        }
    }
    if expected.len() != actual.len() {
        writeln!(
            out,
            "  expected {} blocks, got {}",
            expected.len(),
            actual.len()
        )
        .unwrap();
    }

    out
}
