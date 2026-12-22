//! Case 14: a merge under way that deleted a line between lines the current branch keeps.
//!
//! A line history pressed across the file reaches both sides of the merge and lists
//! neither, while one pressed on the current branch's lines alone lists that branch's
//! history.

use std::path::Path;

use super::Case;
use crate::repo::{Identity, Repo};

const MIA: Identity = Identity {
    name: "Mia Lindqvist",
    email: "mia@example.invalid",
};
const LEO: Identity = Identity {
    name: "Leo Okafor",
    email: "leo@example.invalid",
};
const ANA: Identity = Identity {
    name: "Ana Ribeiro",
    email: "ana@example.invalid",
};
const STAMP_SECS: i64 = 1_767_225_600;
const DAY_SECS: i64 = 86_400;

pub const CASE: Case = Case {
    name: "14-merge-line-history",
    summary: "A merge under way whose lines reach both sides, which no one history lists.",
    repos: &["merge-line-history"],
    build,
};

const SETTINGS: [&str; 6] = [
    "export const ATTEMPTS = 3;",
    "export const TIMEOUT_SECONDS = 30;",
    "export const BACKOFF = \"exponential\";",
    "export const VERBOSE = true;",
    "export const JITTER = 0.1;",
    "export const DELAY_MS = 100;",
];

const SCENARIO: &str = "\
# Line history during a merge

`main` is merging `quiet`, and nothing conflicts. The merge is left uncommitted on
purpose, so the file's lines come from two commits: `main`'s tip and `quiet`'s.

`quiet` deleted `VERBOSE` from `retry.ts`. `main` changed `ATTEMPTS`, `TIMEOUT_SECONDS`
and `DELAY_MS` since the file was added, each by a different author.

1. Open this repository in the app. The staging panel says Merging quiet into main.
2. Select `retry.ts` under the resolved files. Its diff shows the `VERBOSE` line
   deleted.
3. Drag down the line-number gutter from the first line to the last, then press
   Line history.
4. The pane lists no versions and says Multiple parents contributed. Open one side
   to trace it. The deletion reached `quiet`'s tip, and the kept lines `main`'s.
5. Press Line history on the first line alone. The pane lists `main`'s changes to
   `ATTEMPTS`, newest first.

A defect is a list in step 4, which would show one side's history as the whole
answer, or no list in step 5.

Rebuild at any time with `just fixtures merge-line`, which also undoes a committed
or aborted merge.
";

fn build(out: &Path) {
    let dest = out.join("merge-line-history");
    let mut repo = Repo::init(&dest, "main", MIA);
    let mut day = 0;
    let mut commit = |repo: &mut Repo, author: Identity, settings: &[&str], msg: &str| {
        repo.write("retry.ts", &(settings.join("\n") + "\n"));
        repo.add_all();
        day += 1;
        repo.commit(author.at(STAMP_SECS + day * DAY_SECS), msg);
    };

    commit(&mut repo, MIA, &SETTINGS, "Add the retry settings");

    repo.branch("quiet");
    repo.checkout("quiet");
    let quiet: Vec<&str> = SETTINGS
        .into_iter()
        .filter(|line| !line.contains("VERBOSE"))
        .collect();
    commit(&mut repo, ANA, &quiet, "Drop the verbose flag");

    repo.checkout("main");
    let mut main = SETTINGS;
    main[0] = "export const ATTEMPTS = 5;";
    commit(&mut repo, LEO, &main, "Try five times");
    main[1] = "export const TIMEOUT_SECONDS = 60;";
    commit(&mut repo, MIA, &main, "Wait a minute before giving up");
    main[5] = "export const DELAY_MS = 250;";
    commit(&mut repo, LEO, &main, "Back off longer between attempts");

    repo.merge_no_commit("quiet");

    repo.write("SCENARIO.md", SCENARIO);
}
