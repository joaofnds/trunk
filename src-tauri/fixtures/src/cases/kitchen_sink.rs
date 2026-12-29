use std::path::Path;

use super::{Case, FIXTURE};
use crate::repo::{Repo, Signature};

pub const CASE: Case = Case {
    name: "09-kitchen-sink",
    summary: "The kitchen-sink repository: one repo carrying sixteen graph shapes at once.",
    repos: &["kitchen-sink"],
    build,
};

struct Sink {
    repo: Repo,
    day: i64,
}

impl Sink {
    fn commit(&mut self, file: &str, content: &str, message: &str) {
        self.repo.write(file, &format!("{content}\n"));
        self.repo.add(&[file]);

        let when = self.now();
        self.repo.commit(when, message);

        self.day += 1;
    }

    const fn now(&self) -> Signature {
        FIXTURE.on_day(self.day)
    }

    fn merge(&mut self, branch: &str, message: &str) {
        let when = self.now();
        self.repo.merge(when, message, &[branch]);
        self.day += 1;
    }

    fn stash(&mut self, message: &str) {
        let when = self.now();
        self.repo.stash(when, message);
        self.day += 1;
    }

    fn stash_with_untracked(&mut self, message: &str) {
        let when = self.now();
        self.repo.stash_with_untracked(when, message);
        self.day += 1;
    }

    fn tag_annotated(&mut self, name: &str, message: &str) {
        let when = self.now();
        self.repo.tag_annotated(name, when, message);
    }

    fn checkout_new(&mut self, name: &str) {
        self.repo.branch(name);
        self.repo.checkout(name);
    }
}

fn build(out: &Path) {
    let mut repo = Repo::init(&out.join("kitchen-sink"), "main", FIXTURE);
    repo.config("commit.gpgsign", "false");
    let mut sink = Sink { repo, day: 0 };

    first_commits(&mut sink);
    a_branch_merged_back(&mut sink);
    three_branches_at_once(&mut sink);
    a_branch_merged_while_main_moves(&mut sink);
    a_branch_off_a_branch(&mut sink);
    three_stashes(&mut sink);
    a_hotfix(&mut sink);
    an_orphan_root(&mut sink);
    branches_left_behind_main(&mut sink);
    a_release(&mut sink);
    a_long_chain(&mut sink);
    a_criss_cross_merge(&mut sink);
    a_fast_forward(&mut sink);
    main_merged_into_a_branch(&mut sink);
    a_dirty_worktree(&mut sink);
}

fn first_commits(sink: &mut Sink) {
    sink.commit("README.md", "# Test repository", "Initial commit");

    sink.commit(
        "src/main.ts",
        "console.log('hello')",
        "feat: add main entry point",
    );
    sink.commit(
        "src/utils.ts",
        "export function add(a: number, b: number) { return a + b }",
        "feat: add utils module",
    );
    sink.repo.tag("v0.1.0", "HEAD");
    sink.tag_annotated("v0.2.0", "Annotated tag for v0.2.0");
}

fn a_branch_merged_back(sink: &mut Sink) {
    sink.checkout_new("feature/auth");
    sink.commit(
        "src/auth.ts",
        "export function login() {}",
        "feat: add auth module",
    );
    sink.commit(
        "src/auth.ts",
        "export function login()\nexport function logout() {}",
        "feat: add logout",
    );
    sink.repo.checkout("main");
    sink.commit(
        "src/config.ts",
        "export const PORT = 3000",
        "feat: add config",
    );
    sink.merge("feature/auth", "Merge branch 'feature/auth' into main");
}

fn three_branches_at_once(sink: &mut Sink) {
    sink.checkout_new("feature/api");
    sink.commit(
        "src/api.ts",
        "export function fetchUsers() {}",
        "feat: add API client",
    );
    sink.commit(
        "src/api.ts",
        "export function fetchPosts() {}",
        "feat: add fetchPosts",
    );
    sink.repo.checkout("main");
    sink.checkout_new("feature/ui");
    sink.commit(
        "src/ui.ts",
        "export function render() {}",
        "feat: add UI renderer",
    );
    sink.commit(
        "src/ui.ts",
        "export function hydrate() {}",
        "feat: add hydrate",
    );
    sink.repo.checkout("main");
    sink.checkout_new("feature/db");
    sink.commit(
        "src/db.ts",
        "export function connect() {}",
        "feat: add database module",
    );
    sink.repo.checkout("main");
    sink.merge("feature/api", "Merge branch 'feature/api' into main");
    sink.merge("feature/ui", "Merge branch 'feature/ui' into main");
    sink.merge("feature/db", "Merge branch 'feature/db' into main");
    sink.repo.tag("v0.3.0", "HEAD");
}

fn a_branch_merged_while_main_moves(sink: &mut Sink) {
    sink.checkout_new("develop");
    sink.commit(
        "src/logger.ts",
        "export function log(msg: string) { console.log(msg) }",
        "feat: add logger",
    );
    sink.commit(
        "src/logger.ts",
        "export function log(msg: string) { console.log('[LOG]', msg) }",
        "refactor: prefix log messages",
    );
    sink.commit(
        "src/errors.ts",
        "export class AppError extends Error {}",
        "feat: add custom error class",
    );
    sink.repo.checkout("main");
    sink.commit(
        "docs/README.md",
        "# Documentation",
        "docs: add documentation folder",
    );
    sink.commit("docs/api.md", "# API Docs", "docs: add API documentation");
    sink.merge("develop", "Merge branch 'develop' into main");
}

fn a_branch_off_a_branch(sink: &mut Sink) {
    sink.checkout_new("feature/notifications");
    sink.commit(
        "src/notify.ts",
        "export function notify() {}",
        "feat: add notification system",
    );
    sink.checkout_new("feature/notifications-email");
    sink.commit(
        "src/email.ts",
        "export function sendEmail() {}",
        "feat: add email notifications",
    );
    sink.commit(
        "src/email.ts",
        "export function formatEmail() {}",
        "feat: add email formatting",
    );
    sink.repo.checkout("feature/notifications");
    sink.commit(
        "src/notify.ts",
        "export function subscribe() {}",
        "feat: add subscribe",
    );
    sink.merge(
        "feature/notifications-email",
        "Merge email into notifications",
    );
    sink.repo.checkout("main");
    sink.merge(
        "feature/notifications",
        "Merge branch 'feature/notifications' into main",
    );
}

fn three_stashes(sink: &mut Sink) {
    sink.repo.write("src/wip1.ts", "work in progress 1\n");
    sink.repo.add(&["src/wip1.ts"]);
    sink.stash("WIP: experimental feature");
    sink.repo.write("src/wip2.ts", "work in progress 2\n");
    sink.repo.add(&["src/wip2.ts"]);
    sink.stash("WIP: another experiment");
    sink.repo.write("src/wip3.ts", "unstaged changes\n");
    append(&mut sink.repo, "src/main.ts", "modified\n");
    sink.stash_with_untracked("WIP: mixed staged and untracked");
}

fn a_hotfix(sink: &mut Sink) {
    sink.checkout_new("hotfix/typo");
    sink.commit(
        "docs/README.md",
        "# Documentation\nFixed typo",
        "fix: typo in docs",
    );
    sink.repo.checkout("main");
    sink.merge("hotfix/typo", "Merge branch 'hotfix/typo' into main");
}

fn an_orphan_root(sink: &mut Sink) {
    sink.repo.checkout_orphan("gh-pages");
    sink.commit(
        "index.html",
        "<html><body>Hello</body></html>",
        "Initial GitHub Pages commit",
    );
    sink.commit("style.css", "body { margin: 0 }", "Add styles");

    sink.repo.checkout("main");
}

fn branches_left_behind_main(sink: &mut Sink) {
    sink.checkout_new("feature/search");
    sink.commit(
        "src/search.ts",
        "export function search() {}",
        "feat: add search",
    );
    sink.commit(
        "src/search.ts",
        "export function filter() {}",
        "feat: add filter",
    );
    sink.commit(
        "src/search.ts",
        "export function sort() {}",
        "feat: add sort",
    );
    sink.repo.checkout("main");
    sink.checkout_new("feature/cache");
    sink.commit(
        "src/cache.ts",
        "export function cache() {}",
        "feat: add caching layer",
    );
    sink.repo.checkout("main");
    sink.checkout_new("bugfix/memory-leak");
    sink.commit("src/utils.ts", "// fixed leak", "fix: memory leak in utils");

    sink.repo.checkout("main");
}

fn a_release(sink: &mut Sink) {
    sink.commit("CHANGELOG.md", "# Changelog", "docs: add changelog");
    sink.commit(
        "package.json",
        "{\"name\":\"trunk-test\",\"version\":\"0.4.0\"}",
        "chore: bump version",
    );
    sink.repo.tag("v0.4.0", "HEAD");
}

fn a_long_chain(sink: &mut Sink) {
    sink.checkout_new("feature/refactor");
    for step in 1..=8 {
        sink.commit(
            &format!("src/refactor-{step}.ts"),
            &format!("// refactor step {step}"),
            &format!("refactor: step {step} of migration"),
        );
    }

    sink.repo.checkout("main");
}

fn a_criss_cross_merge(sink: &mut Sink) {
    sink.checkout_new("branch-a");
    sink.commit("src/a1.ts", "// a1", "feat: branch-a commit 1");
    sink.repo.checkout("main");
    sink.checkout_new("branch-b");
    sink.commit("src/b1.ts", "// b1", "feat: branch-b commit 1");
    sink.merge("branch-a", "Merge branch-a into branch-b");
    sink.repo.checkout("branch-a");
    sink.commit("src/a2.ts", "// a2", "feat: branch-a commit 2");
    sink.merge("branch-b", "Merge branch-b into branch-a");
    sink.repo.checkout("main");
    sink.merge("branch-a", "Merge branch-a (criss-cross) into main");

    sink.tag_annotated("v0.5.0-rc1", "Release candidate 1");
}

fn a_fast_forward(sink: &mut Sink) {
    sink.checkout_new("feature/quick-fix");
    sink.commit("src/fix.ts", "// quick fix", "fix: quick patch");
    sink.repo.checkout("main");
    sink.repo.merge_ff("feature/quick-fix");
}

fn main_merged_into_a_branch(sink: &mut Sink) {
    sink.checkout_new("feature/long-lived");
    sink.commit("src/ll1.ts", "// ll1", "feat: long-lived work 1");
    sink.repo.checkout("main");
    sink.commit("src/hotpatch.ts", "// hotpatch", "fix: critical hotpatch");
    sink.repo.checkout("feature/long-lived");
    sink.merge("main", "Merge main into feature/long-lived (update)");
    sink.commit("src/ll2.ts", "// ll2", "feat: long-lived work 2");

    sink.repo.checkout("main");
}

fn a_dirty_worktree(sink: &mut Sink) {
    sink.repo
        .write("src/uncommitted.ts", "// uncommitted new file\n");
    append(&mut sink.repo, "CHANGELOG.md", "// modified\n");
    sink.repo.add(&["CHANGELOG.md"]);

    sink.repo.write("SCENARIO.md", &format!("{SCENARIO}\n"));
}

fn append(repo: &mut Repo, path: &str, text: &str) {
    let mut content = std::fs::read_to_string(repo.path().join(path)).expect("read the file");
    content.push_str(text);
    repo.write(path, &content);
}

const SCENARIO: &str = r"# Kitchen sink — every graph shape in one repository

The widest fixture in the corpus. Open it to look at lane allocation, edge
routing, ref pills and colouring all under pressure at once. When you want to
isolate a single rule, use a narrower fixture instead.

What is in here, and what each part is for:

| Shape | Where to look |
|---|---|
| Merge commits (hollow dots) | `feature/auth`, `feature/api`, `feature/ui`, `feature/db` merges into main |
| Three branches alive at once | the `feature/api`/`feature/ui`/`feature/db` span |
| Branch off a branch | `feature/notifications-email` off `feature/notifications` |
| Criss-cross merge | `branch-a` and `branch-b` each merge the other |
| Orphan root | `gh-pages` has no ancestor in common with main |
| Fast-forward merge | `feature/quick-fix` — no merge commit is created |
| Merge main into a branch | `feature/long-lived`, left unmerged on purpose |
| Long chain | `feature/refactor`, 8 commits |
| Branches behind main | `feature/search`, `feature/cache`, `bugfix/memory-leak` |
| Lightweight and annotated tags | `v0.1.0`/`v0.3.0`/`v0.4.0` are lightweight; `v0.2.0`/`v0.5.0-rc1` are tag objects |
| Tag on a merge commit | `v0.5.0-rc1` |
| Three stashes | one of them carrying untracked files |
| Dirty worktree | `CHANGELOG.md` staged, `src/uncommitted.ts` untracked |

Rebuild at any time with `just fixtures kitchen-sink`. The repo is
disposable — edit it freely.";
