//! The histories both sides build.

use trunk_fixtures::repo::Identity;

use crate::FIXTURE;
use crate::verbs::Build;

/// The author Trunk signs its review snapshots with, at the Unix epoch, which case 13
/// puts on a fetched commit. Git reads `@0` as a date too, so the epoch is a byte case.
const SNAPSHOT_AUTHOR: Identity = Identity {
    name: "Trunk",
    email: "review@trunk.local",
};

/// Every verb the corpus uses, in the shapes it uses them, each step on the repository
/// the one before it left.
pub(crate) fn every_verb(b: &mut dyn Build) {
    two_commits(b);
    a_merged_branch_and_a_split_date_commit(b);
    a_merge_of_two_topics(b);
    tags(b);
    an_octopus_of_three_topics(b);
    every_kind_of_stash(b);
    a_submodule_pointer(b);
    an_orphan_branch(b);
    renamed_and_deleted_branches(b);
    a_removed_and_a_moved_file(b);
    a_fast_forward_merge(b);
    a_hard_reset(b);
    a_tracking_branch_behind_its_remote(b);
    a_second_remote(b);
    a_mirror_clone(b);
    a_merge_stopped_by_conflicts(b);
}

fn two_commits(b: &mut dyn Build) {
    b.write("README.md", "# Parity\n");
    b.add_all();
    b.commit(FIXTURE.on_day(0), "feat: initial commit");
    b.write("src/lib.rs", "pub fn one() {}\n");
    b.add(&["src/lib.rs"]);
    b.commit(FIXTURE.on_day(1), "feat: add a library");
}

fn a_merged_branch_and_a_split_date_commit(b: &mut dyn Build) {
    b.branch("feature");
    b.checkout("feature");
    b.write("src/feature.rs", "pub fn feature() {}\n");
    b.add_all();
    b.commit(
        FIXTURE.on_day(2),
        "feat: feature work\n\nWith a body that says why.",
    );
    b.write("src/feature.rs", "pub fn feature() { claimed() }\n");
    b.add_all();
    b.commit(SNAPSHOT_AUTHOR.at(0), "feat: a commit dated at the epoch");
    b.checkout("main");
    b.write("docs/notes.md", "notes\n");
    b.add_all();
    b.commit_split(
        FIXTURE.on_day(30),
        FIXTURE.on_day(3),
        "docs: notes written earlier, committed later",
    );
    b.merge(FIXTURE.on_day(4), "Merge branch 'feature'", &["feature"]);
}

fn a_merge_of_two_topics(b: &mut dyn Build) {
    b.branch("topic-a");
    b.checkout("topic-a");
    b.write("a.txt", "a\n");
    b.add_all();
    b.commit(FIXTURE.on_day(5), "feat: topic a");
    b.checkout("main");
    b.branch_at("topic-b", "main~1");
    b.checkout("topic-b");
    b.write("b.txt", "b\n");
    b.add_all();
    b.commit(FIXTURE.on_day(6), "feat: topic b");
    b.checkout("main");
    b.merge(
        FIXTURE.on_day(7),
        "Merge topics a and b",
        &["topic-a", "topic-b"],
    );
}

fn tags(b: &mut dyn Build) {
    b.tag("v0.1.0", "main~2");
    b.tag_annotated(
        "v1.0.0",
        FIXTURE.on_day(8),
        "Release 1.0.0\n\nThe first release.",
    );
}

fn an_octopus_of_three_topics(b: &mut dyn Build) {
    for (n, topic) in (9..).zip(["topic-c", "topic-d", "topic-e"]) {
        b.branch(topic);
        b.checkout(topic);
        b.write(&format!("{topic}.txt"), &format!("{topic}\n"));
        b.add_all();
        b.commit(FIXTURE.on_day(n), &format!("feat: {topic}"));
        b.checkout("main");
    }
    b.write("main-two.txt", "main two\n");
    b.add_all();
    b.commit(FIXTURE.on_day(12), "feat: main two");
    b.merge(
        FIXTURE.on_day(13),
        "octopus three topics",
        &["topic-c", "topic-d", "topic-e"],
    );
}

/// The commit after the stashes would capture anything one of them left on disk.
fn every_kind_of_stash(b: &mut dyn Build) {
    b.write("README.md", "# Parity, half-finished\n");
    b.stash(FIXTURE.on_day(20), "half-finished notes");
    b.write("src/wip.rs", "pub fn wip() {}\n");
    b.add(&["src/wip.rs"]);
    b.stash(FIXTURE.on_day(21), "WIP: a file staged as new");
    b.write("src/untracked.rs", "pub fn untracked() {}\n");
    b.write("a.txt", "a, edited\n");
    b.stash_with_untracked(FIXTURE.on_day(22), "WIP: mixed tracked and untracked");
    b.write("after-the-stashes.txt", "clean\n");
    b.add_all();
    b.commit(FIXTURE.on_day(23), "feat: after the stashes");
    b.checkout_detached("main~1");
    b.write("b.txt", "b, edited while detached\n");
    b.stash(FIXTURE.on_day(24), "detached work");
}

fn a_submodule_pointer(b: &mut dyn Build) {
    b.checkout("main");
    b.gitlink("vendor/dep", "1111111111111111111111111111111111111111");
    b.commit(
        FIXTURE.on_day(25),
        "sub: add a submodule pointer\n\nSetup only: a gitlink entry.",
    );
    b.gitlink("vendor/dep", "2222222222222222222222222222222222222222");
    b.commit(FIXTURE.on_day(26), "sub: bump the submodule pointer");
}

fn an_orphan_branch(b: &mut dyn Build) {
    b.checkout_orphan("gh-pages");
    b.write("index.html", "<html><body>Hello</body></html>\n");
    b.add_all();
    b.commit(FIXTURE.on_day(27), "Initial GitHub Pages commit");
    b.write("style.css", "body { margin: 0 }\n");
    b.add_all();
    b.commit(FIXTURE.on_day(28), "Add styles");
}

fn renamed_and_deleted_branches(b: &mut dyn Build) {
    b.checkout("main");
    b.rename_branch("main", "old");
    b.branch("new");
    b.checkout("new");
    b.write("new-one.txt", "new one\n");
    b.add_all();
    b.commit(FIXTURE.on_day(29), "new one");
    b.checkout("old");
    b.rename_branch("old", "main");
    b.branch("scratch");
    b.checkout("scratch");
    b.write("released.txt", "released\n");
    b.add_all();
    b.commit(FIXTURE.on_day(30), "released one");
    b.tag("v2.0.0", "HEAD");
    b.checkout("main");
    b.delete_branch("scratch");
}

fn a_removed_and_a_moved_file(b: &mut dyn Build) {
    b.rm("docs/notes.md");
    b.commit(FIXTURE.on_day(31), "docs: drop the notes");
    b.mv("src/lib.rs", "src/library.rs");
    b.commit(FIXTURE.on_day(32), "refactor: rename the library file");
}

fn a_fast_forward_merge(b: &mut dyn Build) {
    b.branch("quick-fix");
    b.checkout("quick-fix");
    b.write("src/fix.rs", "// quick fix\n");
    b.add_all();
    b.commit(FIXTURE.on_day(33), "fix: quick patch");
    b.checkout("main");
    b.merge_ff("quick-fix");
    b.write("after-the-fast-forward.txt", "the worktree followed\n");
    b.add_all();
    b.commit(FIXTURE.on_day(34), "feat: after the fast-forward");
}

fn a_hard_reset(b: &mut dyn Build) {
    b.write("dropped.txt", "dropped\n");
    b.add_all();
    b.commit(FIXTURE.on_day(35), "feat: to be reset away");
    b.reset_hard("HEAD~1");
    b.write("after-the-reset.txt", "the index and worktree were reset\n");
    b.add_all();
    b.commit(FIXTURE.on_day(36), "feat: after the reset");
    b.checkout_detached("main~2");
}

fn a_tracking_branch_behind_its_remote(b: &mut dyn Build) {
    b.checkout("main");
    b.remote("origin");
    b.write("base-one.txt", "base one\n");
    b.add_all();
    b.commit(FIXTURE.on_day(40), "base one");
    b.write("base-two.txt", "base two\n");
    b.add_all();
    b.commit(FIXTURE.on_day(41), "base two");
    b.push_tracking("origin", "main");
    b.write("upstream-three.txt", "upstream three\n");
    b.add_all();
    b.commit(FIXTURE.on_day(42), "upstream three");
    b.write("upstream-four.txt", "upstream four\n");
    b.add_all();
    b.commit(FIXTURE.on_day(43), "upstream four");
    b.write("upstream-five.txt", "upstream five\n");
    b.add_all();
    b.commit(FIXTURE.on_day(44), "upstream five");
    b.push("origin", "main");
    b.reset_hard("HEAD~3");
    b.fetch("origin");
}

fn a_second_remote(b: &mut dyn Build) {
    b.merge_ff("origin/main");
    b.remote("upstream");
    b.push("upstream", "main");
    b.write("shared-three.txt", "shared three\n");
    b.add_all();
    b.commit(FIXTURE.on_day(45), "shared three");
    b.push("origin", "main");
}

fn a_mirror_clone(b: &mut dyn Build) {
    b.clone_bare("mirror");
    b.remote_existing("mirror");
    b.fetch("mirror");
}

fn a_merge_stopped_by_conflicts(b: &mut dyn Build) {
    b.write("a.txt", &regions("base"));
    b.add_all();
    b.commit(FIXTURE.on_day(49), "feat: three regions to conflict in");
    b.branch("conflicting");
    b.checkout("conflicting");
    b.write("a.txt", &regions("theirs"));
    b.write("README.md", "# Parity, theirs\n");
    b.write("theirs-only.txt", "clean on their side\n");
    b.add_all();
    b.commit(FIXTURE.on_day(50), "feat: their side of the conflict");
    b.checkout("main");
    b.write("a.txt", &regions("ours"));
    b.write("README.md", "# Parity, ours\n");
    b.add_all();
    b.commit(FIXTURE.on_day(51), "feat: our side of the conflict");
    b.merge_stopped(Some("Merge branch 'conflicting'"), "conflicting");
    b.config("merge.conflictstyle", "diff3");
    b.recheckout_diff3("README.md");
}

/// Case 08's file shape: three edited regions far enough apart to conflict separately.
fn regions(side: &str) -> String {
    let filler = "const FILLER = 0;\n".repeat(5);
    format!(
        "VERSION = {side}\n{filler}TIMEOUT = {side}\nRETRIES = {side}\n{filler}THEME = {side}\n"
    )
}

/// Case 08's shape: a merge with no message that stops.
pub(crate) fn stopped_merge_without_message(b: &mut dyn Build) {
    b.write("settings.txt", "base\n");
    b.add_all();
    b.commit(FIXTURE.on_day(0), "Add settings");
    b.branch("topic");
    b.checkout("topic");
    b.write("settings.txt", "topic\n");
    b.add_all();
    b.commit(FIXTURE.on_day(1), "Retune on topic");
    b.checkout("main");
    b.write("settings.txt", "main\n");
    b.add_all();
    b.commit(FIXTURE.on_day(2), "Retune on main");
    b.merge_stopped(None, "topic");
}

/// Case 14's shape: each side edits its own lines, and the merge stops before its commit.
pub(crate) fn merge_without_commit(b: &mut dyn Build) {
    b.write("settings.txt", "one\ntwo\nthree\n");
    b.add_all();
    b.commit(FIXTURE.on_day(0), "Add settings");
    b.branch("topic");
    b.checkout("topic");
    b.write("settings.txt", "one\ntwo\nTHREE\n");
    b.add_all();
    b.commit(FIXTURE.on_day(1), "Retune on topic");
    b.checkout("main");
    b.write("settings.txt", "ONE\ntwo\nthree\n");
    b.add_all();
    b.commit(FIXTURE.on_day(2), "Retune on main");
    b.merge_no_commit("topic");
}
