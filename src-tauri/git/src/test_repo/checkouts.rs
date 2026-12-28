#[cfg(unix)]
use std::process::Command;

#[cfg(unix)]
use git2::Repository;

use crate::checkout::{Checkout, EditsInTheWay};
use crate::git_process::on_path;
#[cfg(unix)]
use crate::{child, git_process::start_in};

pub(crate) const REFUSING_EDITS: Checkout = Checkout {
    git: on_path,
    edits_in_the_way: EditsInTheWay::Refuse,
};

pub(crate) const STASHING_EDITS: Checkout = Checkout {
    git: on_path,
    edits_in_the_way: EditsInTheWay::Autostash,
};

#[cfg(unix)]
pub(crate) const REFUSED_ONCE_STASHED: Checkout = Checkout {
    git: refusing_to_switch_over_a_stash,
    edits_in_the_way: EditsInTheWay::Autostash,
};

#[cfg(unix)]
pub(crate) const FAILING_ONCE_STASHED: Checkout = Checkout {
    git: failing_after_it_stashes,
    edits_in_the_way: EditsInTheWay::Autostash,
};

#[cfg(unix)]
pub(crate) const NEVER_PUT_BACK: Checkout = Checkout {
    git: refusing_to_apply_a_stash,
    edits_in_the_way: EditsInTheWay::Autostash,
};

#[cfg(unix)]
fn refusing_to_switch_over_a_stash(repo: &Repository) -> Command {
    failing(
        repo,
        r#"[ "$1" = switch ] && git rev-parse --quiet --verify refs/stash >/dev/null"#,
    )
}

#[cfg(unix)]
fn failing_after_it_stashes(repo: &Repository) -> Command {
    failing(repo, r#"[ "$1 $2" = "stash push" ] && git "$@""#)
}

#[cfg(unix)]
fn refusing_to_apply_a_stash(repo: &Repository) -> Command {
    failing(repo, r#"[ "$1 $2" = "stash apply" ]"#)
}

#[cfg(unix)]
fn failing(repo: &Repository, when: &str) -> Command {
    let mut git = child::command("sh");
    git.args([
        "-c",
        &format!("if {when}; then echo 'the disk is full' >&2; exit 128; fi; exec git \"$@\""),
        "git",
    ]);
    start_in(&mut git, repo);

    git
}
