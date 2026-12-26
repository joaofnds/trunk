use git2::{Oid, Repository, Time};

use super::{COMMITTED_AT, WRITTEN_AT};
use crate::commit::Commit;
use crate::test_repo::fixture;

pub(super) fn commit(repo: &Repository, message: &str, parents: &[Oid]) -> Oid {
    let author =
        git2::Signature::new("Ada", "ada@example.invalid", &Time::new(WRITTEN_AT, 60)).unwrap();
    let committer = git2::Signature::new(
        "Grace",
        "grace@example.invalid",
        &Time::new(COMMITTED_AT, -300),
    )
    .unwrap();
    let tree = repo
        .find_tree(repo.index().unwrap().write_tree().unwrap())
        .unwrap();
    let parents: Vec<git2::Commit<'_>> = parents
        .iter()
        .map(|oid| repo.find_commit(*oid).unwrap())
        .collect();
    let parents: Vec<&git2::Commit<'_>> = parents.iter().collect();

    repo.commit(None, &author, &committer, message, &tree, &parents)
        .unwrap()
}

pub(super) fn read(repo: &Repository, oid: Oid) -> Commit {
    Commit::of(&repo.find_commit(oid).unwrap())
}

pub(super) struct RawCommit<'a> {
    pub(super) author: &'a [u8],
    pub(super) encoding: Option<&'a str>,
    pub(super) message: &'a [u8],
}

fn write_raw(repo: &Repository, raw: &RawCommit<'_>) -> Oid {
    let tree = repo.index().unwrap().write_tree().unwrap();
    let mut object = format!("tree {tree}\nauthor ").into_bytes();
    object.extend_from_slice(raw.author);
    object.extend_from_slice(
        b" 1700000000 +0100\ncommitter Grace <grace@example.invalid> 1700000600 -0500\n",
    );
    if let Some(encoding) = raw.encoding {
        object.extend_from_slice(format!("encoding {encoding}\n").as_bytes());
    }
    object.push(b'\n');
    object.extend_from_slice(raw.message);

    repo.odb()
        .unwrap()
        .write(git2::ObjectType::Commit, &object)
        .unwrap()
}

pub(super) fn read_raw(raw: &RawCommit<'_>) -> Commit {
    let (_dir, repo) = fixture();
    let oid = write_raw(&repo, raw);

    read(&repo, oid)
}

pub(super) fn read_message(message: &str) -> Commit {
    read_raw(&RawCommit {
        author: b"Ada <ada@example.invalid>",
        encoding: None,
        message: message.as_bytes(),
    })
}
