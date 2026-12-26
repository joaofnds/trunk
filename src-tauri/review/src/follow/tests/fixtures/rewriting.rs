use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::git;

use crate::test_context::TestContext;
use crate::test_review::ReviewRepo;

const SAME_SECOND: i64 = 1_800_000_000;

/// `local adds four`, the commit HEAD is on, adds line four of `a.txt`, and a pull with rebase
/// puts it one line lower.
pub(crate) fn behind_upstream() -> ReviewRepo {
    ReviewRepo::over(
        TestContext::builder()
            .with_a_commit_behind_upstream("a.txt")
            .build(),
    )
}

/// `local adds four` as in [`behind_upstream`], on a commit from the same second that adds
/// `b.txt`.
pub(crate) fn on_a_sibling_from_the_same_second() -> ReviewRepo {
    ReviewRepo::over(
        TestContext::builder()
            .with_file("a.txt", "one\ntwo\nthree\n")
            .with_commit("base")
            .with_file("b.txt", "sibling\n")
            .with_commit_at("sibling adds b", SAME_SECOND)
            .with_file("a.txt", "one\ntwo\nthree\nfour\n")
            .with_commit_at("local adds four", SAME_SECOND)
            .build(),
    )
}

/// `a.txt` holding `before`, and the commit HEAD is on making it `after`.
pub(crate) fn over_an_edit(before: &str, after: &str) -> ReviewRepo {
    ReviewRepo::over(
        TestContext::builder()
            .with_file("a.txt", before)
            .with_commit("before")
            .with_file("a.txt", after)
            .with_commit("after")
            .build(),
    )
}

impl ReviewRepo {
    pub(crate) fn git(&self, args: &[&str]) {
        git(self.ctx.repo_path(), args);
    }

    pub(crate) fn pull_with_rebase(&self) -> CommitId {
        self.git(&["pull", "--rebase", "--quiet"]);

        self.ctx.id_of("HEAD")
    }

    pub(crate) fn reword_as(&self, subject: &str) -> CommitId {
        self.git(&["commit", "--quiet", "--amend", "-m", subject]);

        self.ctx.id_of("HEAD")
    }

    pub(crate) fn amend(&self) -> CommitId {
        self.git(&["commit", "--quiet", "--amend", "--no-edit"]);

        self.ctx.id_of("HEAD")
    }

    pub(crate) fn amend_as(&self, author: &str) {
        self.git(&[
            "commit",
            "--quiet",
            "--amend",
            "--no-edit",
            "--author",
            author,
        ]);
    }

    pub(crate) fn amend_dated(&self, seconds: i64) {
        let date = format!("@{seconds}");
        self.git(&["commit", "--quiet", "--amend", "--no-edit", "--date", &date]);
    }

    pub(crate) fn amend_to_hold(&self, content: &str) -> CommitId {
        self.edit(content);
        self.git(&["add", "a.txt"]);

        self.amend()
    }

    pub(crate) fn amend_adding(&self, file: &str) -> CommitId {
        self.ctx.write(file, "another file\n");
        self.git(&["add", file]);

        self.amend()
    }

    /// A branch off the commit before HEAD that adds `file` and then the same change as `commit`.
    pub(crate) fn copy_onto_a_branch_adding(&self, commit: CommitId, file: &str) {
        self.git(&["checkout", "--quiet", "-b", file, "HEAD~1"]);
        self.ctx.write(file, "another file\n");
        self.git(&["add", file]);
        self.git(&["commit", "--quiet", "--message", file]);
        self.git(&["cherry-pick", &commit.to_string()]);
        self.git(&["checkout", "--quiet", "main"]);
    }

    pub(crate) fn go_back_to(&self, commit: CommitId) {
        self.git(&["reset", "--quiet", "--keep", &commit.to_string()]);
    }
}
