//! Enumerating the files a revision holds, for picking which file's history to read
//! from that revision back.

use crate::error::TrunkError;
use crate::repository::display_git_path;
use serde::Serialize;

/// One file in a revision's tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RevisionFile {
    pub path: String,
    /// Populated only when a displayed name needs byte escapes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_bytes: Option<Vec<u8>>,
}

/// List every file the tree of `commit` holds, sorted by path.
///
/// # Errors
///
/// Returns the git error when `commit` names no commit or its tree will not read.
pub fn files_at(
    repo: &git2::Repository,
    commit: git2::Oid,
) -> Result<Vec<RevisionFile>, TrunkError> {
    let tree = repo.find_commit(commit)?.tree()?;
    let mut paths = Vec::new();
    collect_files(repo, &tree, b"", &mut paths)?;

    Ok(paths
        .iter()
        .map(|path| {
            let (path, path_bytes) = display_git_path(path);
            RevisionFile { path, path_bytes }
        })
        .collect())
}

/// Push the path of every blob under `tree`, in tree order, which is path order.
fn collect_files(
    repo: &git2::Repository,
    tree: &git2::Tree<'_>,
    prefix: &[u8],
    paths: &mut Vec<Vec<u8>>,
) -> Result<(), TrunkError> {
    for entry in tree {
        let mut path = prefix.to_vec();
        path.extend_from_slice(entry.name_bytes());
        match entry.kind() {
            Some(git2::ObjectType::Tree) => {
                path.push(b'/');
                collect_files(repo, &repo.find_tree(entry.id())?, &path, paths)?;
            }
            Some(git2::ObjectType::Blob) => paths.push(path),
            _ => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::index_entry;
    use crate::test_repo::fixture;

    const FILE: u32 = 0o100_644;
    const LINK: u32 = 0o120_000;
    const SUBMODULE: u32 = 0o160_000;

    /// Commit a tree holding exactly `entries`, each a path and a mode, on top of `parent`.
    fn commit_tree(
        repo: &git2::Repository,
        entries: &[(&[u8], u32)],
        parent: Option<git2::Oid>,
    ) -> git2::Oid {
        let mut index = git2::Index::new().unwrap();
        for &(path, mode) in entries {
            let id = if mode == SUBMODULE {
                git2::Oid::from_str("0123456789012345678901234567890123456789").unwrap()
            } else {
                repo.blob(path).unwrap()
            };
            index.add(&index_entry(path, id, mode)).unwrap();
        }
        let tree = repo.find_tree(index.write_tree_to(repo).unwrap()).unwrap();
        let signature =
            git2::Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap();
        let parent = parent.map(|id| repo.find_commit(id).unwrap());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

        repo.commit(None, &signature, &signature, "change", &tree, &parents)
            .unwrap()
    }

    fn paths(files: &[RevisionFile]) -> Vec<&str> {
        files.iter().map(|file| file.path.as_str()).collect()
    }

    #[test]
    fn lists_the_files_the_commit_left_untouched() {
        let (_dir, repo) = fixture();
        let first = commit_tree(
            &repo,
            &[(b"README.md", FILE), (b"src/retry.ts", FILE)],
            None,
        );
        let second = commit_tree(
            &repo,
            &[
                (b"README.md", FILE),
                (b"src/retry.ts", FILE),
                (b"src/queue.ts", FILE),
            ],
            Some(first),
        );

        let files = files_at(&repo, second).unwrap();

        assert_eq!(
            paths(&files),
            vec!["README.md", "src/queue.ts", "src/retry.ts"]
        );
    }

    #[test]
    fn leaves_out_a_file_added_after_the_revision() {
        let (_dir, repo) = fixture();
        let first = commit_tree(&repo, &[(b"README.md", FILE)], None);
        commit_tree(
            &repo,
            &[(b"README.md", FILE), (b"later.ts", FILE)],
            Some(first),
        );

        let files = files_at(&repo, first).unwrap();

        assert_eq!(paths(&files), vec!["README.md"]);
    }

    #[test]
    fn sorts_paths_across_directories() {
        let (_dir, repo) = fixture();
        let commit = commit_tree(
            &repo,
            &[(b"a.b", FILE), (b"a/z.ts", FILE), (b"a0", FILE)],
            None,
        );

        let files = files_at(&repo, commit).unwrap();

        assert_eq!(paths(&files), vec!["a.b", "a/z.ts", "a0"]);
    }

    #[test]
    fn keeps_a_symlink() {
        let (_dir, repo) = fixture();
        let commit = commit_tree(&repo, &[(b"current", LINK)], None);

        let files = files_at(&repo, commit).unwrap();

        assert_eq!(paths(&files), vec!["current"]);
    }

    #[test]
    fn leaves_out_a_submodule() {
        let (_dir, repo) = fixture();
        let commit = commit_tree(
            &repo,
            &[(b"README.md", FILE), (b"vendor/lib", SUBMODULE)],
            None,
        );

        let files = files_at(&repo, commit).unwrap();

        assert_eq!(paths(&files), vec!["README.md"]);
    }

    #[test]
    fn keeps_the_bytes_of_a_name_that_is_not_utf8() {
        let (_dir, repo) = fixture();
        let commit = commit_tree(&repo, &[(b"caf\xe9.ts", FILE)], None);

        let files = files_at(&repo, commit).unwrap();

        assert_eq!(
            files,
            vec![RevisionFile {
                path: "caf\\xe9.ts".to_owned(),
                path_bytes: Some(b"caf\xe9.ts".to_vec()),
            }]
        );
    }

    #[test]
    fn keeps_the_bytes_of_a_directory_name_that_is_not_utf8() {
        let (_dir, repo) = fixture();
        let commit = commit_tree(&repo, &[(b"caf\xe9/menu.ts", FILE)], None);

        let files = files_at(&repo, commit).unwrap();

        assert_eq!(
            files,
            vec![RevisionFile {
                path: "caf\\xe9/menu.ts".to_owned(),
                path_bytes: Some(b"caf\xe9/menu.ts".to_vec()),
            }]
        );
    }

    #[test]
    fn rejects_an_id_that_names_no_commit() {
        let (_dir, repo) = fixture();
        let blob = repo.blob(b"text").unwrap();

        let listed = files_at(&repo, blob);

        assert!(listed.is_err());
    }
}
