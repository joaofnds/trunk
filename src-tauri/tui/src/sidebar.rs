//! The refs the sidebar lists, read the way the GUI's `list_refs` reads them
//! (`src-tauri/src/commands/branches.rs` in the trunk repository, at 259699f).

use git2::{BranchType, Commit, ErrorCode, Oid, Repository};

/// Where HEAD points: a branch, which may not have a commit yet, or a bare commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    #[default]
    Detached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub is_head: bool,
    /// The commit the branch points at, in hex, when it points at one the repository has.
    pub tip: Option<String>,
    /// Commits on the branch and not its upstream, and the other way round.
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteBranch {
    pub remote: String,
    /// The branch's name on its remote, without the remote's prefix.
    pub name: String,
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    /// The commit the tag peels to, in hex, when it peels to one.
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub message: String,
    pub tip: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    pub head: Head,
    pub local: Vec<Branch>,
    pub remote: Vec<RemoteBranch>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
}

/// # Errors
///
/// Returns the git error when HEAD, the branches, tags or stashes will not read.
pub fn read(repo: &mut Repository) -> Result<Refs, git2::Error> {
    let head = head(repo)?;
    let local = local_branches(repo, &head)?;
    let remote = remote_branches(repo)?;
    let tags = tags(repo)?;
    let stashes = stashes(repo)?;

    Ok(Refs {
        head,
        local,
        remote,
        tags,
        stashes,
    })
}

/// HEAD's branch read from its symbolic target, so a branch with no commit yet, as in a
/// new repository, still counts as checked out.
fn head(repo: &Repository) -> Result<Head, git2::Error> {
    let reference = repo.find_reference("HEAD")?;
    let branch = reference
        .symbolic_target_bytes()
        .map(String::from_utf8_lossy)
        .and_then(|target| target.strip_prefix("refs/heads/").map(str::to_owned));

    Ok(branch.map_or(Head::Detached, Head::Branch))
}

/// Every local branch, named as UTF-8 even where git stored other bytes.
fn local_branches(repo: &Repository, head: &Head) -> Result<Vec<Branch>, git2::Error> {
    let mut listed = Vec::new();
    for entry in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = entry?;
        let name = lossy(branch.name_bytes()?);
        let tip = commit(branch.get().peel_to_commit())?;
        let (ahead, behind) = match (tip, upstream_tip(&branch)?) {
            (Some(local), Some(upstream)) => repo.graph_ahead_behind(local, upstream)?,
            _ => (0, 0),
        };

        listed.push(Branch {
            is_head: *head == Head::Branch(name.clone()),
            name,
            tip: tip.map(|tip| tip.to_string()),
            ahead,
            behind,
        });
    }

    Ok(listed)
}

fn upstream_tip(branch: &git2::Branch<'_>) -> Result<Option<Oid>, git2::Error> {
    match branch.upstream() {
        Ok(upstream) => Ok(upstream.get().target()),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Every remote-tracking branch, under the remote it tracks. A remote's `HEAD` is a
/// symbolic alias of one of its branches, so it is left out, as is a symbolic ref that
/// leads nowhere.
fn remote_branches(repo: &Repository) -> Result<Vec<RemoteBranch>, git2::Error> {
    let mut listed = Vec::new();
    for entry in repo.branches(Some(BranchType::Remote))? {
        let (branch, _) = entry?;
        let reference = branch.get();
        let shorthand = lossy(reference.shorthand_bytes());
        let tip = commit(reference.peel_to_commit())?;
        if reference.symbolic_target_bytes().is_some()
            && (shorthand.ends_with("/HEAD") || tip.is_none())
        {
            continue;
        }

        let remote = match repo.branch_remote_name(&lossy(reference.name_bytes())) {
            Ok(remote) => lossy(&remote),
            Err(error) if error.code() == ErrorCode::NotFound => shorthand
                .split_once('/')
                .map_or_else(String::new, |(remote, _)| remote.to_owned()),
            Err(error) => return Err(error),
        };
        let name = shorthand
            .strip_prefix(&format!("{remote}/"))
            .unwrap_or(&shorthand)
            .to_owned();

        listed.push(RemoteBranch {
            remote,
            name,
            tip: tip.map(|tip| tip.to_string()),
        });
    }

    Ok(listed)
}

/// Every tag, including one that names a tree or a blob, which has no commit to open.
fn tags(repo: &Repository) -> Result<Vec<Tag>, git2::Error> {
    let mut found = Vec::new();
    repo.tag_foreach(|oid, name| {
        found.push((oid, lossy(name)));
        true
    })?;

    let mut listed = Vec::new();
    for (oid, name) in found {
        let tip = commit(
            repo.find_object(oid, None)
                .and_then(|object| object.peel_to_commit()),
        )?;
        listed.push(Tag {
            name: name.strip_prefix("refs/tags/").unwrap_or(&name).to_owned(),
            tip: tip.map(|tip| tip.to_string()),
        });
    }

    Ok(listed)
}

fn stashes(repo: &mut Repository) -> Result<Vec<Stash>, git2::Error> {
    let mut listed = Vec::new();
    repo.stash_foreach(|index, message, tip| {
        listed.push(Stash {
            index,
            message: message.to_owned(),
            tip: tip.to_string(),
        });
        true
    })?;

    Ok(listed)
}

/// The commit a ref leads to, or none when it leads to something else or to an object
/// the repository does not have. The GUI lists such a ref all the same.
fn commit(peeled: Result<Commit<'_>, git2::Error>) -> Result<Option<Oid>, git2::Error> {
    match peeled {
        Ok(commit) => Ok(Some(commit.id())),
        Err(error)
            if matches!(
                error.code(),
                ErrorCode::NotFound | ErrorCode::Peel | ErrorCode::InvalidSpec
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use git2::{Oid, Repository, Signature, StashFlags};
    use tempfile::TempDir;

    use super::{Branch, Head, RemoteBranch, Stash, Tag, read};

    fn signature() -> Signature<'static> {
        Signature::new("Fixture", "fixture@example.invalid", &git2::Time::new(0, 0)).unwrap()
    }

    fn commit_file(repo: &Repository, name: &str, contents: &str) -> Oid {
        std::fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new(name)).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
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

    fn fixture() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        repo.set_head("refs/heads/main").unwrap();

        (dir, repo)
    }

    #[test]
    fn lists_local_branches_with_the_checked_out_one_marked() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1").to_string();
        repo.branch(
            "feature",
            &repo.find_commit(tip.parse().unwrap()).unwrap(),
            false,
        )
        .unwrap();

        let refs = read(&mut repo).unwrap();

        assert_eq!(
            refs.local,
            [
                Branch {
                    name: "feature".to_owned(),
                    is_head: false,
                    tip: Some(tip.clone()),
                    ahead: 0,
                    behind: 0,
                },
                Branch {
                    name: "main".to_owned(),
                    is_head: true,
                    tip: Some(tip),
                    ahead: 0,
                    behind: 0,
                },
            ]
        );
    }

    #[test]
    fn a_new_repositorys_head_is_its_branch_with_no_commit_yet() {
        let (_dir, mut repo) = fixture();

        let refs = read(&mut repo).unwrap();

        assert_eq!(refs.head, Head::Branch("main".to_owned()));
    }

    #[test]
    fn a_head_on_a_bare_commit_is_detached() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.set_head_detached(tip).unwrap();

        let refs = read(&mut repo).unwrap();

        assert_eq!(refs.head, Head::Detached);
    }

    #[test]
    fn a_branch_counts_the_commits_it_is_ahead_of_and_behind_its_upstream() {
        let (_dir, mut repo) = fixture();
        let base = commit_file(&repo, "a", "1");
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        repo.reference("refs/remotes/origin/main", base, false, "fixture")
            .unwrap();
        repo.find_branch("main", git2::BranchType::Local)
            .unwrap()
            .set_upstream(Some("origin/main"))
            .unwrap();
        commit_file(&repo, "b", "2");
        commit_file(&repo, "c", "3");

        let refs = read(&mut repo).unwrap();

        assert_eq!((refs.local[0].ahead, refs.local[0].behind), (2, 0));
    }

    #[test]
    fn lists_remote_branches_without_the_remotes_head_alias() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        repo.reference("refs/remotes/origin/main", tip, false, "fixture")
            .unwrap();
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
            false,
            "fixture",
        )
        .unwrap();

        let refs = read(&mut repo).unwrap();

        assert_eq!(
            refs.remote,
            [RemoteBranch {
                remote: "origin".to_owned(),
                name: "main".to_owned(),
                tip: Some(tip.to_string()),
            }]
        );
    }

    #[test]
    fn lists_tags_at_the_commit_they_peel_to() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        {
            let target = repo.find_object(tip, None).unwrap();
            repo.tag("v1", &target, &signature(), "annotated", false)
                .unwrap();
        }

        let refs = read(&mut repo).unwrap();

        assert_eq!(
            refs.tags,
            [Tag {
                name: "v1".to_owned(),
                tip: Some(tip.to_string()),
            }]
        );
    }

    #[test]
    fn lists_a_tag_of_a_tree_with_no_commit_to_open() {
        let (_dir, mut repo) = fixture();
        let tip = commit_file(&repo, "a", "1");
        {
            let tree = repo.find_commit(tip).unwrap().tree().unwrap();
            repo.tag_lightweight("tree", tree.as_object(), false)
                .unwrap();
        }

        let refs = read(&mut repo).unwrap();

        assert_eq!(
            refs.tags,
            [Tag {
                name: "tree".to_owned(),
                tip: None,
            }]
        );
    }

    #[test]
    fn lists_stashes_newest_first() {
        let (_dir, mut repo) = fixture();
        commit_file(&repo, "a", "1");
        std::fs::write(repo.workdir().unwrap().join("a"), "2").unwrap();
        let older = repo
            .stash_save(&signature(), "older", Some(StashFlags::DEFAULT))
            .unwrap();
        std::fs::write(repo.workdir().unwrap().join("a"), "3").unwrap();
        let newer = repo
            .stash_save(&signature(), "newer", Some(StashFlags::DEFAULT))
            .unwrap();

        let refs = read(&mut repo).unwrap();

        assert_eq!(
            refs.stashes,
            [
                Stash {
                    index: 0,
                    message: "On main: newer".to_owned(),
                    tip: newer.to_string(),
                },
                Stash {
                    index: 1,
                    message: "On main: older".to_owned(),
                    tip: older.to_string(),
                },
            ]
        );
    }
}
