//! Case 11: the rendered-markdown diff defects, one commit pair each.
//!
//! An unchanged image beside changed words, a markup-only edit, the fold inside a list and
//! inside a blockquote, a quote that stops being a container, and a task list.

mod blocks;
mod folds;
mod scenario;

use std::path::Path;

use super::{Case, FIXTURE};
use crate::repo::Repo;
use scenario::SCENARIO;

pub const CASE: Case = Case {
    name: "11-rendered-markdown",
    summary: "The rendered-markdown diff defects: badge, image-only block, markup, fold, quote, task list.",
    repos: &["rendered-markdown"],
    build,
};

/// A 16x16 PNG.
const BADGE_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x10, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x91, 0x68,
    0x36, 0x00, 0x00, 0x00, 0x16, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xd0, 0xad, 0xbd, 0x41,
    0x12, 0x62, 0x18, 0xd5, 0x30, 0xaa, 0x61, 0xf8, 0x6a, 0x00, 0x00, 0x8a, 0xa2, 0x82, 0x10, 0x4a,
    0x06, 0xc5, 0x31, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// A document, and an edit to it that the rendered view once showed wrong.
struct Defect {
    file: &'static str,
    before: String,
    /// The message of the commit that adds the document.
    added: &'static str,
    after: String,
    /// The message of the commit that edits it, which says what the view should show.
    edited: &'static str,
}

impl Defect {
    /// Commits the document on `first_day` and its edit on the day after.
    fn commit(&self, repo: &mut Repo, first_day: i64) {
        write(repo, self.file, &self.before);
        commit_all(repo, first_day, self.added);
        write(repo, self.file, &self.after);
        commit_all(repo, first_day + 1, self.edited);
    }
}

fn write(repo: &mut Repo, rel: &str, content: &str) {
    repo.write(rel, &format!("{content}\n"));
}

fn commit_all(repo: &mut Repo, on: i64, msg: &str) {
    repo.add_all();
    repo.commit(FIXTURE.on_day(on), msg);
}

fn build(out: &Path) {
    let mut repo = Repo::init(&out.join("rendered-markdown"), "main", FIXTURE);
    repo.config("commit.gpgsign", "false");
    repo.write_bytes("badge.png", BADGE_PNG);

    let defects = [
        blocks::badge(),
        blocks::unbolded_item(),
        folds::unbolded_step(),
        folds::quoted_list(),
        blocks::quote_that_gains_a_paragraph(),
        blocks::shapes_that_stay(),
        blocks::raw_html(),
        blocks::task_list(),
        folds::paragraph_far_from_the_edit(),
        folds::heading_far_from_the_edit(),
        folds::two_edits_far_apart(),
        folds::table(),
    ];
    for (first_day, defect) in (0..).step_by(2).zip(&defects) {
        defect.commit(&mut repo, first_day);
    }
    write(&mut repo, "SCENARIO.md", SCENARIO);
    commit_all(&mut repo, 25, "docs: record what to look at");
    blocks::image_alone().commit(&mut repo, 26);

    write(&mut repo, "README.md", UNSTAGED_README);
}

const UNSTAGED_README: &str = r"# Project

![badge](badge.png) A caption that has now changed, beside a badge that still did not.

The paragraph below is here so the file has more than one block.
";
