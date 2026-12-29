use git2::Oid;

use super::{History, MAIN, Shape};

pub(crate) fn backdated_stash_repo() -> Shape {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_699_913_600, "backdated");

    history.finish()
}

fn add_notes_and_app(history: &History) -> Oid {
    let main = history.on(MAIN);
    let notes = main.commit(1_700_000_000, "Add notes", ("notes.txt", "notes v1"), &[]);
    main.commit(1_700_086_400, "Add app", ("app.txt", "app v1"), &[notes]);

    notes
}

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
    let first = history.stash(1_700_259_200, "stash A");

    history.checkout_detached(first);
    history.write("notes.txt", "notes v3 \u{2014} stash B");
    let second = history.stash(1_700_172_800, "stash B");

    assert_eq!(
        history
            .repo
            .find_commit(second)
            .unwrap()
            .parent_id(0)
            .unwrap(),
        first,
        "fixture is wrong: B's first parent must be stash A"
    );

    history.finish()
}

pub(crate) fn two_backdated_stashes_repo() -> Shape {
    let mut history = History::new();
    add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_699_827_200, "older backdated");
    history.write("app.txt", "app v2 \u{2014} stashed");
    history.stash(1_699_913_600, "newer backdated");

    history.finish()
}

pub(crate) fn orphan_stash_repo() -> Shape {
    let mut history = History::new();
    let notes = add_notes_and_app(&history);
    history.write("notes.txt", "notes v2 \u{2014} stashed");
    history.stash(1_700_864_000, "half-finished notes");
    history.reset_hard(notes);

    history.finish()
}
