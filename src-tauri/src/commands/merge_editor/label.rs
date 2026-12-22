use std::path::Path;

pub(super) fn current_label(repo: &git2::Repository, side: &git2::IndexEntry) -> Option<String> {
    let head = repo.head().ok()?;
    let commit = head.peel_to_commit().ok()?;
    if !supplies(&commit, side) {
        return None;
    }
    if head.is_branch() {
        return head.shorthand().ok().map(str::to_owned);
    }
    Some(
        commit
            .as_object()
            .short_id()
            .ok()?
            .as_str()
            .ok()?
            .to_owned(),
    )
}

pub(super) fn incoming_label(repo: &git2::Repository, side: &git2::IndexEntry) -> Option<String> {
    use git2::RepositoryState;
    let state = repo.state();
    let head = match state {
        RepositoryState::Merge => "MERGE_HEAD",
        RepositoryState::CherryPick | RepositoryState::CherryPickSequence => "CHERRY_PICK_HEAD",
        RepositoryState::Rebase
        | RepositoryState::RebaseInteractive
        | RepositoryState::RebaseMerge => "REBASE_HEAD",
        _ => return None,
    };
    // A merge can have multiple heads. The index does not identify which of
    // them provided this side, so only accept a single recorded commit.
    let contents = std::fs::read_to_string(repo.path().join(head)).ok()?;
    let oid = git2::Oid::from_str(contents.trim()).ok()?;
    let commit = repo.find_commit(oid).ok()?;
    if !supplies(&commit, side) {
        return None;
    }
    if state == RepositoryState::Merge {
        let message = repo.message().ok();
        if let Some(name) =
            crate::commands::operation_state::extract_merge_source(message.as_deref())
            && repo
                .resolve_reference_from_short_name(&name)
                .and_then(|reference| reference.peel_to_commit())
                .is_ok_and(|named| named.id() == oid)
        {
            return Some(name);
        }
    }
    let short = commit.as_object().short_id().ok()?;
    let id = short.as_str().ok()?;
    Some(if head == "REBASE_HEAD" {
        format!("Replaying {id}")
    } else {
        id.to_owned()
    })
}

/// Only name a revision when its tree supplies this side's actual index blob.
/// A stashed local change, a rename or a missing operation ref can leave the
/// side perfectly readable without a corresponding revision to display.
fn supplies(commit: &git2::Commit<'_>, side: &git2::IndexEntry) -> bool {
    let Ok(path) = std::str::from_utf8(&side.path) else {
        return false;
    };
    commit
        .tree()
        .and_then(|tree| tree.get_path(Path::new(path)))
        .is_ok_and(|entry| entry.id() == side.id)
}

/// Whether `text` is all of the side whose lines `regions` holds, so the pane that shows
/// them shows that revision's file.
pub(super) fn is_whole_side<'a>(regions: impl Iterator<Item = &'a [String]>, text: &str) -> bool {
    regions.flatten().map(String::as_str).eq(text.split('\n'))
}
