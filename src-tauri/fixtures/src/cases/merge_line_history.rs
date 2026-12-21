//! Case 14: a merge under way that deleted a line between lines the current branch
//! keeps, so a line history pressed across the file reaches both sides of the merge,
//! and follows the current branch's lines as one block, the deleted line included.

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
    summary: "A merge under way whose lines reach both sides, each followed as one block.",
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
purpose, so the history pane has two commits to start from: `main`'s and `quiet`'s.

`quiet` deleted `VERBOSE` from `retry.ts`. `main` changed `ATTEMPTS`, `TIMEOUT_SECONDS`
and `DELAY_MS` since the file was added, each by a different author.

1. Open this repository in the app. The staging panel says Merging quiet into main.
2. Select `retry.ts` under the resolved files. Its diff shows the `VERBOSE` line
   deleted.
3. Drag down the line-number gutter from the first line to the last, then press
   Line history.
4. Beside From, the pane names two commits, `main`'s tip and `quiet`'s tip. Choose
   each to read its list.

`main`'s list follows its own `retry.ts` from line 1 to line 6, the block from the
first line the merge keeps to the last, so the deleted line's history rides along.
`quiet`'s list follows the whole file, since only the place between two lines
reached `quiet`'s tip.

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
