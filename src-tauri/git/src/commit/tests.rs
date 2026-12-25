use git2::{Oid, Repository, Time};
use tempfile::TempDir;

use super::{Commit, Signature};

const WRITTEN_AT: i64 = 1_700_000_000;
const COMMITTED_AT: i64 = 1_700_000_600;

fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    (dir, repo)
}

/// Commits the empty tree with `message` on `parents`, written by Ada at UTC+1 and
/// committed by Grace at UTC-5.
fn commit(repo: &Repository, message: &str, parents: &[Oid]) -> Oid {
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

fn read(repo: &Repository, oid: Oid) -> Commit {
    Commit::of(&repo.find_commit(oid).unwrap())
}

#[test]
fn carries_its_message_signatures_and_parents() {
    let (_dir, repo) = fixture();
    let parent = commit(&repo, "first", &[]);
    let oid = commit(&repo, "subject\n\nbody line\n", &[parent]);

    let read = read(&repo, oid);

    assert_eq!(
        read,
        Commit {
            oid: oid.into(),
            summary: "subject".to_owned(),
            body: Some("body line".to_owned()),
            message: "subject\n\nbody line\n".to_owned(),
            author: Signature {
                name: "Ada".to_owned(),
                email: "ada@example.invalid".to_owned(),
                time: WRITTEN_AT,
                offset_minutes: 60,
            },
            committer: Signature {
                name: "Grace".to_owned(),
                email: "grace@example.invalid".to_owned(),
                time: COMMITTED_AT,
                offset_minutes: -300,
            },
            parents: vec![parent.into()],
        }
    );
}

#[test]
fn a_commit_without_a_body_has_none() {
    let (_dir, repo) = fixture();
    let oid = commit(&repo, "only a subject", &[]);

    let read = read(&repo, oid);

    assert_eq!(read.body, None);
}

/// A commit written straight into the object store, so its signatures and message
/// can hold bytes that are not UTF-8.
fn raw_commit(repo: &Repository, author: &[u8], message: &[u8]) -> Oid {
    let tree = repo.index().unwrap().write_tree().unwrap();
    let mut raw = format!("tree {tree}\nauthor ").into_bytes();
    raw.extend_from_slice(author);
    raw.extend_from_slice(
        b" 1700000000 +0100\ncommitter Grace <grace@example.invalid> 1700000600 -0500\n\n",
    );
    raw.extend_from_slice(message);

    repo.odb()
        .unwrap()
        .write(git2::ObjectType::Commit, &raw)
        .unwrap()
}

macro_rules! not_utf_8_cases {
        ($($name:ident: $field:expr => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let (_dir, repo) = fixture();
                let oid = raw_commit(
                    &repo,
                    b"Caf\xe9 <caf\xe9@example.invalid>",
                    b"caf\xe9 subject\n\ncaf\xe9 body\n",
                );

                let read = read(&repo, oid);

                assert_eq!($field(&read), $expected);
            }
        )*};
    }

not_utf_8_cases! {
    a_name_that_is_not_utf_8_reads_with_replacement_characters:
        |read: &Commit| read.author.name.clone() => "Caf\u{FFFD}".to_owned(),
    an_email_that_is_not_utf_8_reads_with_replacement_characters:
        |read: &Commit| read.author.email.clone() => "caf\u{FFFD}@example.invalid".to_owned(),
    a_summary_that_is_not_utf_8_reads_with_replacement_characters:
        |read: &Commit| read.summary.clone() => "caf\u{FFFD} subject".to_owned(),
    a_body_that_is_not_utf_8_reads_with_replacement_characters:
        |read: &Commit| read.body.clone() => Some("caf\u{FFFD} body".to_owned()),
}

mod looking_one_up {
    use super::*;
    use crate::commit::find;

    #[test]
    fn gives_the_commit() {
        let (_dir, repo) = fixture();
        let oid = raw_commit(&repo, b"Ada <ada@example.invalid>", b"subject");

        let found = find(&repo, oid).unwrap();

        assert_eq!(found.map(|commit| commit.id()), Some(oid));
    }

    #[test]
    fn gives_nothing_for_an_id_the_repository_lacks() {
        let (_dir, repo) = fixture();
        let missing = git2::Oid::from_bytes(&[1; 20]).unwrap();

        let found = find(&repo, missing).unwrap();

        assert!(found.is_none());
    }

    #[test]
    fn gives_nothing_for_an_id_that_names_something_else() {
        let (_dir, repo) = fixture();
        let blob = repo.blob(b"text").unwrap();

        let found = find(&repo, blob).unwrap();

        assert!(found.is_none());
    }
}
