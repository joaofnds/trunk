//! The refs a repository has, as its sidebar lists them: the local branches with what
//! they track, the remote-tracking branches, the tags and the stashes.

use git2::{BranchType, Oid, Repository};

use crate::error::TrunkError;
use crate::remote_tracking::{Remotes, is_remote_head_alias};

/// Where HEAD points: a branch, which may have no commit yet, or a bare commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    #[default]
    Detached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalBranch {
    pub name: String,
    pub is_head: bool,
    /// The remote-tracking branch it tracks, such as `origin/main`.
    pub upstream: Option<String>,
    /// The commit it points at, in hex, when it leads to one.
    pub tip: Option<String>,
    /// Commits on the branch and not on its upstream, and the other way round.
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteTrackingBranch {
    /// The branch's short name, such as `origin/main`.
    pub name: String,
    /// The remote it belongs to, which may itself hold a "/". None when no remote's
    /// fetch refspec writes it, or more than one does.
    pub remote: Option<String>,
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The tag's full ref name, such as `refs/tags/v1`.
    pub name: String,
    pub short_name: String,
    /// The commit it peels to, when it peels to one.
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub message: String,
    pub oid: String,
    /// The commit the stash was made on.
    pub parent_oid: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    pub head: Head,
    pub local: Vec<LocalBranch>,
    pub remote: Vec<RemoteTrackingBranch>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
}

/// Every ref `repo` has. A branch that will not read is left out, and one whose
/// upstream or tip will not read is listed without it.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, or the branches, tags or stashes
/// will not enumerate.
pub fn list(repo: &mut Repository) -> Result<Refs, TrunkError> {
    let checked_out = checked_out(repo)?;
    let local = local_branches(repo, checked_out.as_deref())?;
    let remote = remote_tracking_branches(repo)?;
    let tags = tags(repo)?;
    let stashes = stashes(repo)?;

    Ok(Refs {
        head: head(checked_out.as_deref()),
        local,
        remote,
        tags,
        stashes,
    })
}

/// The branch a commit is known by, the one whose tip it is.
///
/// That is the checked-out branch where the commit is its tip, or else the one local
/// branch whose tip it is. Two other branches there leave which one is meant
/// unknowable, so neither is named.
#[must_use]
pub fn branch_at(repo: &Repository, commit: Oid) -> Option<String> {
    if let Ok(head) = repo.head()
        && head.is_branch()
        && head.target() == Some(commit)
    {
        return head.shorthand().ok().map(str::to_owned);
    }
    let mut at_tip = repo
        .branches(Some(BranchType::Local))
        .ok()?
        .flatten()
        .filter(|(branch, _)| branch.get().target() == Some(commit));
    let (branch, _) = at_tip.next()?;
    if at_tip.next().is_some() {
        return None;
    }

    branch.name().ok().flatten().map(str::to_owned)
}

/// The full name of the branch HEAD points at, read from its symbolic target so that
/// a branch with no commit yet, as in a new repository, still counts as checked out.
/// None when HEAD is a bare commit.
fn checked_out(repo: &Repository) -> Result<Option<Vec<u8>>, TrunkError> {
    let reference = repo.find_reference("HEAD")?;

    Ok(reference.symbolic_target_bytes().map(<[u8]>::to_vec))
}

fn head(checked_out: Option<&[u8]>) -> Head {
    checked_out
        .and_then(|target| target.strip_prefix(b"refs/heads/"))
        .map_or(Head::Detached, |name| Head::Branch(lossy(name)))
}

fn local_branches(
    repo: &Repository,
    checked_out: Option<&[u8]>,
) -> Result<Vec<LocalBranch>, TrunkError> {
    let branches = repo
        .branches(Some(BranchType::Local))?
        .filter_map(Result::ok)
        .map(|(branch, _)| {
            let name = branch.name_bytes().map(lossy).unwrap_or_default();
            let upstream = branch.upstream().ok();
            let tip = branch.get().peel_to_commit().ok();
            let (ahead, behind) = match (&upstream, &tip) {
                (Some(upstream), Some(tip)) => upstream.get().target().map_or((0, 0), |theirs| {
                    repo.graph_ahead_behind(tip.id(), theirs).unwrap_or((0, 0))
                }),
                _ => (0, 0),
            };

            LocalBranch {
                is_head: checked_out == Some(branch.get().name_bytes()),
                name,
                upstream: upstream.and_then(|upstream| upstream.name_bytes().ok().map(lossy)),
                tip: tip.as_ref().map(|tip| tip.id().to_string()),
                ahead,
                behind,
                last_commit_timestamp: tip.map_or(0, |tip| tip.author().when().seconds()),
            }
        })
        .collect();

    Ok(branches)
}

/// Every remote-tracking branch but a remote's HEAD, and but a symbolic ref that
/// leads nowhere, named with its remote.
fn remote_tracking_branches(repo: &Repository) -> Result<Vec<RemoteTrackingBranch>, TrunkError> {
    let remotes = Remotes::read(repo);
    let branches = repo
        .branches(Some(BranchType::Remote))?
        .filter_map(Result::ok)
        .filter_map(|(branch, _)| {
            let reference = branch.get();
            let tip = reference.peel_to_commit().ok();
            if reference.symbolic_target_bytes().is_some()
                && (is_remote_head_alias(reference, || &remotes) || tip.is_none())
            {
                return None;
            }
            let name = lossy(branch.name_bytes().ok()?);

            Some(RemoteTrackingBranch {
                name,
                remote: remotes.name_of(&lossy(reference.name_bytes())),
                tip: tip.map(|tip| tip.id().to_string()),
            })
        })
        .collect();

    Ok(branches)
}

/// Every tag, including one that names a tree or a blob, which has no commit to open.
fn tags(repo: &Repository) -> Result<Vec<Tag>, TrunkError> {
    let mut found = Vec::new();
    repo.tag_foreach(|oid, name| {
        found.push((oid, lossy(name)));
        true
    })?;

    let tags = found
        .into_iter()
        .map(|(oid, name)| Tag {
            short_name: name.strip_prefix("refs/tags/").unwrap_or(&name).to_owned(),
            tip: repo
                .find_object(oid, None)
                .and_then(|object| object.peel_to_commit())
                .ok()
                .map(|commit| commit.id().to_string()),
            name,
        })
        .collect();

    Ok(tags)
}

/// Every stash, newest first. Reading them needs `repo` mutably, so the commit each
/// was made on is looked up once the walk is over.
fn stashes(repo: &mut Repository) -> Result<Vec<Stash>, TrunkError> {
    let mut found = Vec::new();
    repo.stash_foreach(|index, message, oid| {
        found.push((index, message.to_owned(), *oid));
        true
    })?;

    let stashes = found
        .into_iter()
        .map(|(index, message, oid)| Stash {
            index,
            message,
            oid: oid.to_string(),
            parent_oid: repo
                .find_commit(oid)
                .and_then(|commit| commit.parent_id(0))
                .ok()
                .map(|parent| parent.to_string()),
        })
        .collect();

    Ok(stashes)
}

/// A ref's name as text, with any bytes that are not UTF-8 replaced, so that the
/// reader still sees which ref it is.
fn lossy(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use git2::{BranchType, Oid, Repository, Signature, StashFlags};
    use tempfile::TempDir;

    use super::{Head, LocalBranch, RemoteTrackingBranch, Stash, Tag, branch_at, list};

    const COMMITTED_AT: i64 = 1_700_000_000;

    fn signature() -> Signature<'static> {
        Signature::new(
            "Fixture",
            "fixture@example.invalid",
            &git2::Time::new(COMMITTED_AT, 0),
        )
        .unwrap()
    }

    fn commit_file(repo: &Repository, name: &str, contents: &str) -> Oid {
        std::fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new(name)).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

        repo.commit(
            Some("HEAD"),
            &signature(),
            &signature(),
            name,
            &tree,
            &parents,
        )
        .unwrap()
    }

    fn tag_annotated(repo: &Repository, name: &str, commit: Oid) {
        let target = repo.find_object(commit, None).unwrap();
        repo.tag(name, &target, &signature(), "annotated", false)
            .unwrap();
    }

    fn tag_tree_of(repo: &Repository, name: &str, commit: Oid) {
        let tree = repo.find_commit(commit).unwrap().tree().unwrap();
        repo.tag_lightweight(name, tree.as_object(), false).unwrap();
    }

    /// Writes refs straight into `packed-refs`, so their names can hold bytes that are
    /// not UTF-8, which neither git2's API nor a macOS file name accepts.
    fn pack_refs(repo: &Repository, names: &[&[u8]], target: Oid) {
        let mut lines = Vec::new();
        for name in names {
            lines.extend_from_slice(format!("{target} ").as_bytes());
            lines.extend_from_slice(name);
            lines.push(b'\n');
        }
        std::fs::write(repo.path().join("packed-refs"), lines).unwrap();
    }

    fn fixture() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        repo.set_head("refs/heads/main").unwrap();

        (dir, repo)
    }

    #[test]
    fn names_the_checked_out_branch_at_its_tip_over_another_branch_there() {
        let (_dir, repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.branch("copy", &repo.find_commit(tip).unwrap(), false)
            .unwrap();

        assert_eq!(branch_at(&repo, tip).as_deref(), Some("main"));
    }

    #[test]
    fn names_the_one_branch_at_a_commit_head_is_not_on() {
        let (_dir, repo) = fixture();
        let merged = commit_file(&repo, "a", "1");
        repo.branch("quiet", &repo.find_commit(merged).unwrap(), false)
            .unwrap();
        commit_file(&repo, "b", "2");

        assert_eq!(branch_at(&repo, merged).as_deref(), Some("quiet"));
    }

    #[test]
    fn names_no_branch_where_two_share_a_commit_head_is_not_on() {
        let (_dir, repo) = fixture();
        let shared = commit_file(&repo, "a", "1");
        for name in ["one", "two"] {
            repo.branch(name, &repo.find_commit(shared).unwrap(), false)
                .unwrap();
        }
        commit_file(&repo, "b", "2");

        assert_eq!(branch_at(&repo, shared), None);
    }

    #[test]
    fn names_no_branch_at_a_detached_head_no_branch_points_at() {
        let (_dir, repo) = fixture();
        commit_file(&repo, "a", "1");
        let detached = commit_file(&repo, "b", "2");
        repo.set_head_detached(detached).unwrap();
        repo.find_reference("refs/heads/main")
            .unwrap()
            .delete()
            .unwrap();

        assert_eq!(branch_at(&repo, detached), None);
    }

    #[test]
    fn names_no_branch_at_a_commit_no_branch_points_at() {
        let (_dir, repo) = fixture();
        let older = commit_file(&repo, "a", "1");
        commit_file(&repo, "b", "2");

        assert_eq!(branch_at(&repo, older), None);
    }

    #[test]
    fn lists_local_branches_with_the_checked_out_one_marked() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.branch("feature", &repo.find_commit(tip).unwrap(), false)
            .unwrap();

        let refs = list(&mut repo).unwrap();

        let branch = |name: &str, is_head| LocalBranch {
            name: name.to_owned(),
            is_head,
            upstream: None,
            tip: Some(tip.to_string()),
            ahead: 0,
            behind: 0,
            last_commit_timestamp: COMMITTED_AT,
        };
        assert_eq!(refs.local, [branch("feature", false), branch("main", true)]);
    }

    #[test]
    fn a_new_repositorys_head_is_its_branch_with_no_commit_yet() {
        let (_dir, mut repo) = fixture();

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.head, Head::Branch("main".to_owned()));
    }

    #[test]
    fn a_head_on_a_bare_commit_is_detached() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.set_head_detached(tip).unwrap();

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.head, Head::Detached);
    }

    #[test]
    fn a_branch_names_its_upstream_and_counts_the_commits_it_is_ahead_and_behind() {
        let (_dir, mut repo) = fixture();
        let base = commit_file(&repo, "a", "1");
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        repo.reference("refs/remotes/origin/main", base, false, "fixture")
            .unwrap();
        repo.find_branch("main", BranchType::Local)
            .unwrap()
            .set_upstream(Some("origin/main"))
            .unwrap();
        commit_file(&repo, "b", "2");
        commit_file(&repo, "c", "3");

        let refs = list(&mut repo).unwrap();

        let main = &refs.local[0];
        assert_eq!(
            (main.upstream.as_deref(), main.ahead, main.behind),
            (Some("origin/main"), 2, 0)
        );
    }

    #[test]
    fn lists_remote_tracking_branches_under_their_remote_without_its_head_alias() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        repo.reference("refs/remotes/origin/main", tip, false, "fixture")
            .unwrap();
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
            false,
            "fixture",
        )
        .unwrap();

        let refs = list(&mut repo).unwrap();

        assert_eq!(
            refs.remote,
            [RemoteTrackingBranch {
                name: "origin/main".to_owned(),
                remote: Some("origin".to_owned()),
                tip: Some(tip.to_string()),
            }]
        );
    }

    #[test]
    fn lists_tags_at_the_commit_they_peel_to() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        tag_annotated(&repo, "v1", tip);

        let refs = list(&mut repo).unwrap();

        assert_eq!(
            refs.tags,
            [Tag {
                name: "refs/tags/v1".to_owned(),
                short_name: "v1".to_owned(),
                tip: Some(tip.to_string()),
            }]
        );
    }

    #[test]
    fn lists_a_tag_of_a_tree_with_no_commit_to_open() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        tag_tree_of(&repo, "tree", tip);

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.tags[0].tip, None);
    }

    #[test]
    fn lists_stashes_newest_first_with_the_commit_each_was_made_on() {
        let (_dir, mut repo) = fixture();
        let base = commit_file(&repo, "a", "1");
        std::fs::write(repo.workdir().unwrap().join("a"), "2").unwrap();
        let older = repo
            .stash_save(&signature(), "older", Some(StashFlags::DEFAULT))
            .unwrap();
        std::fs::write(repo.workdir().unwrap().join("a"), "3").unwrap();
        let newer = repo
            .stash_save(&signature(), "newer", Some(StashFlags::DEFAULT))
            .unwrap();

        let refs = list(&mut repo).unwrap();

        let stash = |index, message: &str, oid: Oid| Stash {
            index,
            message: message.to_owned(),
            oid: oid.to_string(),
            parent_oid: Some(base.to_string()),
        };
        assert_eq!(
            refs.stashes,
            [
                stash(0, "On main: newer", newer),
                stash(1, "On main: older", older),
            ]
        );
    }

    const LOSSY: &str = "caf\u{FFFD}";

    #[test]
    fn a_branch_whose_name_is_not_utf8_is_listed_with_the_bad_bytes_replaced() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        pack_refs(&repo, &[b"refs/heads/caf\xe9"], tip);

        let refs = list(&mut repo).unwrap();

        let mut names: Vec<&str> = refs
            .local
            .iter()
            .map(|branch| branch.name.as_str())
            .collect();
        names.sort_unstable();
        assert_eq!(names, [LOSSY, "main"]);
    }

    #[test]
    fn a_remote_tracking_branch_whose_name_is_not_utf8_is_listed_with_the_bad_bytes_replaced() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        pack_refs(&repo, &[b"refs/remotes/origin/caf\xe9"], tip);

        let refs = list(&mut repo).unwrap();

        let names: Vec<&str> = refs
            .remote
            .iter()
            .map(|branch| branch.name.as_str())
            .collect();
        assert_eq!(names, [format!("origin/{LOSSY}")]);
    }

    #[test]
    fn a_tag_whose_name_is_not_utf8_is_listed_with_the_bad_bytes_replaced() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        pack_refs(&repo, &[b"refs/tags/caf\xe9"], tip);

        let refs = list(&mut repo).unwrap();

        assert_eq!(
            (refs.tags[0].name.as_str(), refs.tags[0].short_name.as_str()),
            (format!("refs/tags/{LOSSY}").as_str(), LOSSY)
        );
    }

    #[test]
    fn an_upstream_whose_name_is_not_utf8_is_named_with_the_bad_bytes_replaced() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        pack_refs(&repo, &[b"refs/remotes/origin/caf\xe9"], tip);
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        let config = repo.path().join("config");
        let mut contents = std::fs::read(&config).unwrap();
        contents.extend_from_slice(
            b"[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/caf\xe9\n",
        );
        std::fs::write(&config, contents).unwrap();

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.local[0].upstream, Some(format!("origin/{LOSSY}")));
    }

    #[test]
    fn of_two_branches_whose_names_differ_only_in_bytes_that_are_not_utf8_one_is_head() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        pack_refs(&repo, &[b"refs/heads/caf\xe8", b"refs/heads/caf\xe9"], tip);
        std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

        let refs = list(&mut repo).unwrap();

        assert_eq!(refs.local.iter().filter(|branch| branch.is_head).count(), 1);
    }
}
