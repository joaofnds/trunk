use std::path::Path;

use git2::{ObjectType, Oid, Repository, RepositoryInitOptions, Signature, Time};

const FIRST_COMMIT_SECS: i64 = 1_767_225_600;

pub(crate) fn init(dir: &Path) -> Repository {
    let mut options = RepositoryInitOptions::new();
    options.initial_head("main");

    Repository::init_opts(dir, &options).unwrap()
}

pub(crate) fn commit_file(repo: &Repository, path: &str, content: &str, message: &str) -> Oid {
    std::fs::write(repo.workdir().unwrap().join(path), content).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(path)).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    let signature = pinned();

    repo.commit(
        Some("HEAD"),
        &signature,
        &signature,
        message,
        &tree,
        &parents,
    )
    .unwrap()
}

fn pinned() -> Signature<'static> {
    Signature::new(
        "Trunk Fixture",
        "fixture@trunk.test",
        &Time::new(FIRST_COMMIT_SECS, 0),
    )
    .unwrap()
}

pub(crate) fn small_repository(dir: &Path) -> Oid {
    let repo = init(dir);
    let commit = commit_file(&repo, "README.md", "hello\n", "feat: first\n");
    let head = repo.find_commit(commit).unwrap();
    repo.branch("topic", &head, false).unwrap();
    repo.tag_lightweight("v1", head.as_object(), false).unwrap();
    std::fs::write(dir.join("README.md"), "hello world\n").unwrap();
    std::fs::write(dir.join("notes.txt"), "todo\n").unwrap();

    commit
}

pub(crate) fn blob(content: &str) -> Oid {
    Oid::hash_object(ObjectType::Blob, content.as_bytes()).unwrap()
}

pub(crate) fn small_block(name: &str, commit: Oid) -> String {
    format!(
        "repo {name}\n\
         head branch refs/heads/main\n\
         ref refs/heads/main {commit}\n\
         ref refs/heads/topic {commit}\n\
         ref refs/tags/v1 {commit}\n\
         state clean\n\
         status .M README.md {} {}\n\
         status ?? notes.txt - {}\n",
        blob("hello\n"),
        blob("hello world\n"),
        blob("todo\n"),
    )
}
