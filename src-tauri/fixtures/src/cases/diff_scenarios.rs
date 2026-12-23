//! Case 02: one diff-rendering scenario per commit.
//!
//! Each commit's subject names the scenario and its body says what the diff views should
//! show; the working tree ends with one staged and two unstaged edits.

mod base_files;
mod code;
mod markdown;
mod structural;

use std::path::Path;

use super::{Case, FIXTURE};
use crate::repo::Repo;

pub const CASE: Case = Case {
    name: "02-diff-scenarios",
    summary: "One repo, one diff-rendering scenario per commit.",
    repos: &["diff-scenarios"],
    build,
};

/// One commit, whose message says what the diff views should show of its edits.
struct Scenario {
    subject: &'static str,
    body: &'static str,
    edits: &'static [Edit],
}

/// Puts `new` in the one place `file` holds `old`.
struct Edit {
    file: &'static str,
    old: &'static str,
    new: &'static str,
}

/// The repository, and the day of its next commit.
struct Scenarios {
    repo: Repo,
    day: i64,
}

impl Scenarios {
    fn play(&mut self, scenario: &Scenario) {
        for edit in scenario.edits {
            self.edit(edit.file, edit.old, edit.new);
        }

        let files: Vec<&str> = scenario.edits.iter().map(|edit| edit.file).collect();
        self.commit(scenario.subject, scenario.body, &files);
    }

    fn edit(&mut self, file: &str, old: &str, new: &str) {
        let text = std::fs::read_to_string(self.repo.path().join(file)).expect("read the file");
        assert!(
            text.matches(old).count() == 1,
            "{file}: pattern not unique or missing: {old:?}"
        );
        self.repo.write(file, &text.replace(old, new));
    }

    fn commit(&mut self, subject: &str, body: &str, files: &[&str]) {
        self.repo.add(files);
        self.commit_index(subject, body);
    }

    fn commit_index(&mut self, subject: &str, body: &str) {
        let when = FIXTURE.on_day(self.day);
        self.day += 1;
        self.repo.commit(when, &format!("{subject}\n\n{body}"));
    }
}

fn build(out: &Path) {
    let mut repo = Repo::init(&out.join("diff-scenarios"), "main", FIXTURE);
    repo.config("commit.gpgsign", "false");
    base_files::write(&mut repo);
    repo.add_all();
    let mut scenarios = Scenarios { repo, day: 0 };
    scenarios.commit_index(
        "add fixture files",
        "Base state for every scenario commit that follows.",
    );

    for scenario in code::SCENARIOS.iter().chain(markdown::SCENARIOS) {
        scenarios.play(scenario);
    }
    structural::play(&mut scenarios);
    leave_the_worktree_dirty(&mut scenarios);
}

fn leave_the_worktree_dirty(scenarios: &mut Scenarios) {
    scenarios.edit(
        "code/report.py",
        "totals.get(row.currency, 0)",
        "totals.get(row.currency, 0.0)",
    );
    scenarios.repo.add(&["code/report.py"]);
    scenarios.edit(
        "code/metrics.rs",
        "self.samples.len() as f64",
        "self.samples.len().max(1) as f64",
    );
    scenarios.edit(
        "docs/guide.md",
        "The card holds the proof.",
        "The card holds the evidence.",
    );
}
