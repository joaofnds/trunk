use trunk_fixtures::repo::Identity;

use crate::FIXTURE;
use crate::verbs::Build;

/// The author Trunk signs its review snapshots with, at the Unix epoch, which case 13
/// puts on a fetched commit. Git reads `@0` as a date too, so the epoch is a byte case.
const SNAPSHOT_AUTHOR: Identity = Identity {
    name: "Trunk",
    email: "review@trunk.local",
};

pub(crate) fn every_verb(repo: &mut dyn Build) {
    two_commits(repo);
    a_merged_branch_and_a_split_date_commit(repo);
    a_merge_of_two_topics(repo);
    tags(repo);
    an_octopus_of_three_topics(repo);
    every_kind_of_stash(repo);
    a_submodule_pointer(repo);
    an_orphan_branch(repo);
    renamed_and_deleted_branches(repo);
    a_removed_and_a_moved_file(repo);
    a_fast_forward_merge(repo);
    a_hard_reset(repo);
    a_tracking_branch_behind_its_remote(repo);
    a_second_remote(repo);
    a_mirror_clone(repo);
    a_merge_stopped_by_conflicts(repo);
}

pub(crate) fn stashes(repo: &mut dyn Build) {
    two_commits(repo);
    a_merge_of_two_topics(repo);
    every_kind_of_stash(repo);
}

pub(crate) fn stopped_merge(repo: &mut dyn Build) {
    two_commits(repo);
    a_merge_stopped_by_conflicts(repo);
}

fn two_commits(repo: &mut dyn Build) {
    repo.write("README.md", "# Parity\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(0), "feat: initial commit");
    repo.write("src/lib.rs", "pub fn one() {}\n");
    repo.add(&["src/lib.rs"]);
    repo.commit(FIXTURE.on_day(1), "feat: add a library");
}

fn a_merged_branch_and_a_split_date_commit(repo: &mut dyn Build) {
    repo.branch("feature");
    repo.checkout("feature");
    repo.write("src/feature.rs", "pub fn feature() {}\n");
    repo.add_all();
    repo.commit(
        FIXTURE.on_day(2),
        "feat: feature work\n\nWith a body that says why.",
    );
    repo.write("src/feature.rs", "pub fn feature() { claimed() }\n");
    repo.add_all();
    repo.commit(SNAPSHOT_AUTHOR.at(0), "feat: a commit dated at the epoch");
    repo.checkout("main");
    repo.write("docs/notes.md", "notes\n");
    repo.add_all();
    repo.commit_split(
        FIXTURE.on_day(30),
        FIXTURE.on_day(3),
        "docs: notes written earlier, committed later",
    );
    repo.merge(FIXTURE.on_day(4), "Merge branch 'feature'", &["feature"]);
}

fn a_merge_of_two_topics(repo: &mut dyn Build) {
    repo.branch("topic-a");
    repo.checkout("topic-a");
    repo.write("a.txt", "a\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(5), "feat: topic a");
    repo.checkout("main");
    repo.branch_at("topic-b", "main~1");
    repo.checkout("topic-b");
    repo.write("b.txt", "b\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(6), "feat: topic b");
    repo.checkout("main");
    repo.merge(
        FIXTURE.on_day(7),
        "Merge topics a and b",
        &["topic-a", "topic-b"],
    );
}

fn tags(repo: &mut dyn Build) {
    repo.tag("v0.1.0", "main~2");
    repo.tag_annotated(
        "v1.0.0",
        FIXTURE.on_day(8),
        "Release 1.0.0\n\nThe first release.",
    );
}

fn an_octopus_of_three_topics(repo: &mut dyn Build) {
    for (day, topic) in (9..).zip(["topic-c", "topic-d", "topic-e"]) {
        repo.branch(topic);
        repo.checkout(topic);
        repo.write(&format!("{topic}.txt"), &format!("{topic}\n"));
        repo.add_all();
        repo.commit(FIXTURE.on_day(day), &format!("feat: {topic}"));
        repo.checkout("main");
    }
    repo.write("main-two.txt", "main two\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(12), "feat: main two");
    repo.merge(
        FIXTURE.on_day(13),
        "octopus three topics",
        &["topic-c", "topic-d", "topic-e"],
    );
}

/// The commit after the stashes would capture anything one of them left on disk.
fn every_kind_of_stash(repo: &mut dyn Build) {
    repo.write("README.md", "# Parity, half-finished\n");
    repo.stash(FIXTURE.on_day(20), "half-finished notes");
    repo.write("src/wip.rs", "pub fn wip() {}\n");
    repo.add(&["src/wip.rs"]);
    repo.stash(FIXTURE.on_day(21), "WIP: a file staged as new");
    repo.write("src/untracked.rs", "pub fn untracked() {}\n");
    repo.write("a.txt", "a, edited\n");
    repo.stash_with_untracked(FIXTURE.on_day(22), "WIP: mixed tracked and untracked");
    repo.write("after-the-stashes.txt", "clean\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(23), "feat: after the stashes");
    repo.checkout_detached("main~1");
    repo.write("b.txt", "b, edited while detached\n");
    repo.stash(FIXTURE.on_day(24), "detached work");
}

fn a_submodule_pointer(repo: &mut dyn Build) {
    repo.checkout("main");
    repo.gitlink("vendor/dep", "1111111111111111111111111111111111111111");
    repo.commit(
        FIXTURE.on_day(25),
        "sub: add a submodule pointer\n\nSetup only: a gitlink entry.",
    );
    repo.gitlink("vendor/dep", "2222222222222222222222222222222222222222");
    repo.commit(FIXTURE.on_day(26), "sub: bump the submodule pointer");
}

fn an_orphan_branch(repo: &mut dyn Build) {
    repo.checkout_orphan("gh-pages");
    repo.write("index.html", "<html><body>Hello</body></html>\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(27), "Initial GitHub Pages commit");
    repo.write("style.css", "body { margin: 0 }\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(28), "Add styles");
}

fn renamed_and_deleted_branches(repo: &mut dyn Build) {
    repo.checkout("main");
    repo.rename_branch("main", "old");
    repo.branch("new");
    repo.checkout("new");
    repo.write("new-one.txt", "new one\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(29), "new one");
    repo.checkout("old");
    repo.rename_branch("old", "main");
    repo.branch("scratch");
    repo.checkout("scratch");
    repo.write("released.txt", "released\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(30), "released one");
    repo.tag("v2.0.0", "HEAD");
    repo.checkout("main");
    repo.delete_branch("scratch");
}

fn a_removed_and_a_moved_file(repo: &mut dyn Build) {
    repo.rm("docs/notes.md");
    repo.commit(FIXTURE.on_day(31), "docs: drop the notes");
    repo.mv("src/lib.rs", "src/library.rs");
    repo.commit(FIXTURE.on_day(32), "refactor: rename the library file");
}

fn a_fast_forward_merge(repo: &mut dyn Build) {
    repo.branch("quick-fix");
    repo.checkout("quick-fix");
    repo.write("src/fix.rs", "// quick fix\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(33), "fix: quick patch");
    repo.checkout("main");
    repo.merge_ff("quick-fix");
    repo.write("after-the-fast-forward.txt", "the worktree followed\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(34), "feat: after the fast-forward");
}

fn a_hard_reset(repo: &mut dyn Build) {
    repo.write("dropped.txt", "dropped\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(35), "feat: to be reset away");
    repo.reset_hard("HEAD~1");
    repo.write("after-the-reset.txt", "the index and worktree were reset\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(36), "feat: after the reset");
    repo.checkout_detached("main~2");
}

fn a_tracking_branch_behind_its_remote(repo: &mut dyn Build) {
    repo.checkout("main");
    repo.remote("origin");
    repo.write("base-one.txt", "base one\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(40), "base one");
    repo.write("base-two.txt", "base two\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(41), "base two");
    repo.push_tracking("origin", "main");
    repo.write("upstream-three.txt", "upstream three\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(42), "upstream three");
    repo.write("upstream-four.txt", "upstream four\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(43), "upstream four");
    repo.write("upstream-five.txt", "upstream five\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(44), "upstream five");
    repo.push("origin", "main");
    repo.reset_hard("HEAD~3");
    repo.fetch("origin");
}

fn a_second_remote(repo: &mut dyn Build) {
    repo.merge_ff("origin/main");
    repo.remote("upstream");
    repo.push("upstream", "main");
    repo.write("shared-three.txt", "shared three\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(45), "shared three");
    repo.push("origin", "main");
}

fn a_mirror_clone(repo: &mut dyn Build) {
    repo.clone_bare("mirror");
    repo.remote_existing("mirror");
    repo.fetch("mirror");
}

fn a_merge_stopped_by_conflicts(repo: &mut dyn Build) {
    repo.write("a.txt", &regions("base"));
    repo.add_all();
    repo.commit(FIXTURE.on_day(49), "feat: three regions to conflict in");
    repo.branch("conflicting");
    repo.checkout("conflicting");
    repo.write("a.txt", &regions("theirs"));
    repo.write("README.md", "# Parity, theirs\n");
    repo.write("theirs-only.txt", "clean on their side\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(50), "feat: their side of the conflict");
    repo.checkout("main");
    repo.write("a.txt", &regions("ours"));
    repo.write("README.md", "# Parity, ours\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(51), "feat: our side of the conflict");
    repo.merge_stopped(Some("Merge branch 'conflicting'"), "conflicting");
    repo.config("merge.conflictstyle", "diff3");
    repo.recheckout_diff3("README.md");
}

/// Case 08's file shape: three edited regions far enough apart to conflict separately.
fn regions(side: &str) -> String {
    let filler = "const FILLER = 0;\n".repeat(5);
    format!(
        "VERSION = {side}\n{filler}TIMEOUT = {side}\nRETRIES = {side}\n{filler}THEME = {side}\n"
    )
}

pub(crate) fn stopped_merge_without_message(repo: &mut dyn Build) {
    repo.write("settings.txt", "base\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(0), "Add settings");
    repo.branch("topic");
    repo.checkout("topic");
    repo.write("settings.txt", "topic\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(1), "Retune on topic");
    repo.checkout("main");
    repo.write("settings.txt", "main\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(2), "Retune on main");
    repo.merge_stopped(None, "topic");
}

pub(crate) fn merge_without_commit(repo: &mut dyn Build) {
    repo.write("settings.txt", "one\ntwo\nthree\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(0), "Add settings");
    repo.branch("topic");
    repo.checkout("topic");
    repo.write("settings.txt", "one\ntwo\nTHREE\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(1), "Retune on topic");
    repo.checkout("main");
    repo.write("settings.txt", "ONE\ntwo\nthree\n");
    repo.add_all();
    repo.commit(FIXTURE.on_day(2), "Retune on main");
    repo.merge_no_commit("topic");
}
