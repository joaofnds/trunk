//! Case 10: a merge stopped across four directory levels.
//!
//! One more file git calls resolved still holds diff3 markers. No generator survived for
//! the original, so each commit's tree is replayed from the snapshots under
//! content/nested-conflict.

use std::path::{Path, PathBuf};

use super::{Case, FIXTURE};
use crate::repo::Repo;

const THEIRS: &str = "feature/refactor-nested-modules";
const RESOLVED_WITH_MARKERS: &str = "lib/helpers/string/transform.ts";

pub const CASE: Case = Case {
    name: "10-nested-conflict",
    summary: "A repository parked mid-merge, conflicted across a deep directory tree.",
    repos: &["nested-conflict"],
    build,
};

fn content() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("content")
        .join("nested-conflict")
}

/// `snapshot <label> <day> <message>`: the worktree becomes content/<label> exactly, then
/// is committed. Replacing the tree wholesale is what makes the commit's tree the
/// recorded snapshot.
fn snapshot(repo: &mut Repo, label: &str, on: i64, msg: &str) {
    empty_worktree(repo.path());
    copy_tree(&content().join(label), repo.path());
    repo.add_all();
    repo.commit(FIXTURE.on_day(on), msg);
}

fn empty_worktree(workdir: &Path) {
    for entry in std::fs::read_dir(workdir).expect("list the worktree") {
        let path = entry.expect("read a worktree entry").path();
        if path.file_name().is_some_and(|name| name == ".git") {
            continue;
        }
        if path.is_dir() {
            std::fs::remove_dir_all(&path).expect("empty the worktree");
        } else {
            std::fs::remove_file(&path).expect("empty the worktree");
        }
    }
}

/// `cp -R <from>/. <to>/`, dotfiles included.
fn copy_tree(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).expect("list the snapshot") {
        let entry = entry.expect("read a snapshot entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("stat a snapshot entry").is_dir() {
            std::fs::create_dir_all(&target).expect("create a snapshot directory");
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy a snapshot file");
        }
    }
}

fn build(out: &Path) {
    let mut repo = Repo::init(&out.join("nested-conflict"), "main", FIXTURE);
    repo.config("commit.gpgsign", "false");

    a_shared_start(&mut repo);
    a_greeting_branch(&mut repo);
    main_moves_on(&mut repo);
    both_sides_of_the_conflict(&mut repo);
    stop_the_merge(&mut repo);

    let conflicted = repo.conflicted_paths().len();
    repo.write("SCENARIO.md", &format!("{}\n", scenario(conflicted)));
}

fn a_shared_start(repo: &mut Repo) {
    snapshot(
        repo,
        "01-initial",
        0,
        "feat: initial app with greet, add, and formatDate",
    );
    snapshot(repo, "02-string-utils", 1, "feat: add string utilities");
}

fn a_greeting_branch(repo: &mut Repo) {
    repo.branch("feature/better-greeting");
    repo.checkout("feature/better-greeting");
    snapshot(repo, "04-super-hello", 2, "super hello");
    snapshot(
        repo,
        "05-time-of-day",
        3,
        "feat: time-of-day greetings, relative dates, user cards",
    );
    repo.checkout("main");
}

fn main_moves_on(repo: &mut Repo) {
    snapshot(
        repo,
        "03-i18n",
        4,
        "feat: add i18n greetings and ISO date format",
    );
    snapshot(
        repo,
        "06-formal",
        5,
        "feat: formal greetings, math results, date formats, validation utils",
    );
    snapshot(
        repo,
        "07-nested",
        6,
        "feat: add nested project structure with components, services, utils, and lib",
    );
    repo.branch_at("interactive-rebase", "HEAD~1");
}

fn both_sides_of_the_conflict(repo: &mut Repo) {
    repo.branch(THEIRS);
    repo.checkout(THEIRS);
    snapshot(
        repo,
        "08-theirs",
        7,
        "feat: extend APIs with new roles, session management, currency support, and date formats",
    );
    repo.checkout("main");
    snapshot(
        repo,
        "09-ours",
        8,
        "feat: add AbortSignal support, owner role, Intl currency, timezone-aware dates",
    );
}

fn stop_the_merge(repo: &mut Repo) {
    repo.merge_stopped(Some(&format!("Merge branch '{THEIRS}'")), THEIRS)
        .expect("the two sides edit the same lines");

    repo.config("merge.conflictstyle", "diff3");
    repo.recheckout_diff3(RESOLVED_WITH_MARKERS);
    let resolved = std::fs::read_to_string(repo.path().join(RESOLVED_WITH_MARKERS))
        .expect("read the re-checked-out file");
    assert!(
        resolved.lines().any(|line| line.starts_with("<<<<<<<")),
        "{RESOLVED_WITH_MARKERS} was meant to stay full of markers while staged"
    );
}

/// The scenario, verbatim from the script; `fixture_scenario` adds the final newline.
fn scenario(conflicted: usize) -> String {
    format!(
        r"# Nested conflict — a stopped merge across a deep tree

The repository is **left mid-merge on purpose**. Opening it should land you in
the conflicted state directly, with no action needed first.

{conflicted} files are in conflict, spread over four directory levels:
`src/services/`, `src/utils/`, `src/components/` and `lib/helpers/`.

What to look at:

1. The staging panel's conflicted list — does it stay readable at {conflicted}
   files, and does the nesting group the way you expect?
2. The conflict header bars inside a file. Several are visible at once in the
   longer files; they should line up with each other and with the bars above
   and below them.
3. Resolving a subset. Resolve a few files and confirm the count and the
   Commit merge affordance track what is actually left.
4. `interactive-rebase` is a branch positioned so a rebase over its range
   replays a genuine multi-directory diff.

Both sides are real: `main` added AbortSignal support, an owner role, Intl
currency and timezone-aware dates; `feature/refactor-nested-modules` added
locale parameters, session management and new roles to the same functions.

Rebuild at any time with `just fixtures nested-conflict`, which also
resets a partly-resolved merge back to the stopped state."
    )
}
