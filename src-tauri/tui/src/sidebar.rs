//! The refs the sidebar lists, read the way the GUI's `list_refs` reads them.

use git2::{BranchType, Repository};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub is_head: bool,
    /// The commit the branch points at, in hex.
    pub tip: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    /// The commit the tag peels to, in hex.
    pub tip: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub message: String,
    pub tip: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    pub local: Vec<Branch>,
    pub remote: Vec<Branch>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
}

/// # Errors
///
/// Returns the git error when the branches, tags or stashes will not list.
pub fn read(repo: &mut Repository) -> Result<Refs, git2::Error> {
    let head = repo
        .head()
        .ok()
        .filter(git2::Reference::is_branch)
        .and_then(|head| head.shorthand().ok().map(str::to_owned));

    let local = branches(repo, BranchType::Local, head.as_deref())?;
    let remote = branches(repo, BranchType::Remote, None)?;
    let tags = tags(repo)?;
    let stashes = stashes(repo)?;

    Ok(Refs {
        local,
        remote,
        tags,
        stashes,
    })
}

/// Every branch of `kind` that resolves to a commit and has a UTF-8 name. A remote's
/// `HEAD` is a symbolic alias of one of its branches, so it is left out.
fn branches(
    repo: &Repository,
    kind: BranchType,
    head: Option<&str>,
) -> Result<Vec<Branch>, git2::Error> {
    let mut listed = Vec::new();
    for entry in repo.branches(Some(kind))? {
        let (branch, _) = entry?;
        let reference = branch.get();
        if reference.symbolic_target_bytes().is_some() {
            continue;
        }

        let (Ok(Some(name)), Ok(tip)) = (branch.name(), reference.peel_to_commit()) else {
            continue;
        };

        listed.push(Branch {
            name: name.to_owned(),
            is_head: head == Some(name),
            tip: tip.id().to_string(),
        });
    }

    Ok(listed)
}

/// Every tag that peels to a commit and has a UTF-8 name.
fn tags(repo: &Repository) -> Result<Vec<Tag>, git2::Error> {
    let mut listed = Vec::new();
    let names = repo.tag_names(None)?;
    for name in names.iter().filter_map(|name| name.ok().flatten()) {
        let Ok(tip) = repo
            .revparse_single(&format!("refs/tags/{name}"))
            .and_then(|object| object.peel_to_commit())
        else {
            continue;
        };

        listed.push(Tag {
            name: name.to_owned(),
            tip: tip.id().to_string(),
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use git2::{Oid, Repository, Signature, StashFlags};
    use tempfile::TempDir;

    use super::{Branch, Stash, Tag, read};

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
                    tip: tip.clone(),
                },
                Branch {
                    name: "main".to_owned(),
                    is_head: true,
                    tip,
                },
            ]
        );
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
            [Branch {
                name: "origin/main".to_owned(),
                is_head: false,
                tip: tip.to_string(),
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
                tip: tip.to_string(),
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
