//! Stashes a timestamp sort would misplace.

use git2::Oid;

use super::{History, MAIN, Shape};

/// `Add notes` -> `Add app` on main, with a stash on the tip whose committer time predates
/// both. Mirrors QA fixture 15. The tree is left clean, so the stash is inline-eligible.
pub(crate) fn backdated_stash_repo() -> Shape {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_699_913_600, "backdated");

    history.finish()
}

/// `Add notes` -> `Add app` on `main`, returning `Add notes`.
fn add_notes_and_app(history: &History) -> Oid {
    let main = history.on(MAIN);
    let notes = main.commit(1_700_000_000, "Add notes", ("notes.txt", "notes v1"), &[]);
    main.commit(1_700_086_400, "Add app", ("app.txt", "app v1"), &[notes]);

    notes
}

/// The backdated shape with a lightweight tag on the stash commit, so the stash is reachable
/// from `refs/tags` as well as from `refs/stash`.
pub(crate) fn tagged_stash_repo() -> Shape {
    let (directory, repo) = backdated_stash_repo();
    let stash = repo
        .find_object(repo.refname_to_id("refs/stash").unwrap(), None)
        .unwrap();
    repo.tag_lightweight("keep", &stash, false).unwrap();
    drop(stash);

    (directory, repo)
}

/// Stash B taken while HEAD is detached on stash A, so `B^ == A`. B is timestamped *before*
/// A: under a time-ordered merge the newer parent sorts above its child, which is the
/// inversion the topological walk has to rule out.
///
/// The detach is load-bearing. It puts A in the head chain, so A's column is reserved before
/// B is placed.
pub(crate) fn stash_on_stash_repo() -> Shape {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stash A");
    let a = history.stash(1_700_259_200, "stash A");

    history.checkout_detached(a);
    history.write("notes.txt", "notes v3 \u{2014} stash B");
    let b = history.stash(1_700_172_800, "stash B");

    assert_eq!(
        history.repo.find_commit(b).unwrap().parent_id(0).unwrap(),
        a,
        "fixture is wrong: B's first parent must be stash A"
    );
    history.finish()
}

/// Two stashes on the same parent, both timestamped before it.
pub(crate) fn two_backdated_stashes_repo() -> Shape {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_699_827_200, "older backdated");
    history.write("app.txt", "app v2 \u{2014} stashed");
    history.stash(1_699_913_600, "newer backdated");

    history.finish()
}

/// QA fixture 12's shape: the stash's parent is dropped from every ref by `reset --hard`, so
/// the only thing still pointing at it is the stash itself.
pub(crate) fn orphan_stash_repo() -> Shape {
    let mut history = History::new();
    let notes = add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_700_864_000, "half-finished notes");
    history.reset_hard(notes);

    history.finish()
}
