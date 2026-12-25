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

struct Raw<'a> {
    author: &'a [u8],
    encoding: Option<&'a str>,
    message: &'a [u8],
}

fn raw_commit(repo: &Repository, raw: &Raw<'_>) -> Oid {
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

fn read_raw(raw: &Raw<'_>) -> Commit {
    let (_dir, repo) = fixture();
    let oid = raw_commit(&repo, raw);

    read(&repo, oid)
}

fn read_message(message: &str) -> Commit {
    read_raw(&Raw {
        author: b"Ada <ada@example.invalid>",
        encoding: None,
        message: message.as_bytes(),
    })
}

#[test]
fn joins_the_lines_of_its_first_paragraph_into_the_summary() {
    let read = read_message("Fix the parser\n- one\n  - two\n\nCloses #1\n");

    assert_eq!(read.summary, "Fix the parser - one - two");
    assert_eq!(read.body.as_deref(), Some("Closes #1"));
}

macro_rules! blank_line_cases {
    ($($name:ident: $message:expr,)*) => {$(
        #[test]
        fn $name() {
            let read = read_message($message);

            assert_eq!(read.summary, "subject");
            assert_eq!(read.body.as_deref(), Some("body line"));
        }
    )*};
}

blank_line_cases! {
    reads_the_body_under_a_blank_line: "subject\n\nbody line\n",
    reads_the_body_of_a_message_with_carriage_returns: "subject\r\n\r\nbody line\r\n",
    reads_the_body_under_a_line_that_holds_only_spaces: "subject\n  \nbody line\n",
    reads_the_body_under_several_blank_lines: "subject\n\n\n\nbody line\n",
}

macro_rules! not_utf_8_cases {
        ($($name:ident: $field:expr => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let read = read_raw(&Raw {
                    author: b"Caf\xe9 <caf\xe9@example.invalid>",
                    encoding: None,
                    message: b"caf\xe9 subject\n\ncaf\xe9 body\n",
                });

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

mod when_its_header_names_an_encoding {
    use super::*;

    #[test]
    fn reads_its_text_in_that_encoding() {
        let read = read_raw(&Raw {
            author: b"Jos\xe9 <jos\xe9@example.invalid>",
            encoding: Some("ISO-8859-1"),
            message: b"caf\xe9 subject\n\ncaf\xe9 body\n",
        });

        assert_eq!(read.author.name, "José");
        assert_eq!(read.author.email, "josé@example.invalid");
        assert_eq!(read.summary, "café subject");
        assert_eq!(read.body.as_deref(), Some("café body"));
        assert_eq!(read.message, "café subject\n\ncafé body\n");
    }

    #[test]
    fn reads_an_encoding_with_characters_of_several_bytes() {
        let read = read_raw(&Raw {
            author: b"Ada <ada@example.invalid>",
            encoding: Some("Shift_JIS"),
            message: b"\x93\xfa\x96\x7b\n",
        });

        assert_eq!(read.summary, "日本");
    }

    #[test]
    fn reads_utf_8_when_no_encoding_has_that_name() {
        let read = read_raw(&Raw {
            author: b"Ada <ada@example.invalid>",
            encoding: Some("x-unheard-of"),
            message: "café".as_bytes(),
        });

        assert_eq!(read.summary, "café");
    }
}

mod looking_one_up {
    use super::*;
    use crate::commit::find;

    #[test]
    fn gives_the_commit() {
        let (_dir, repo) = fixture();
        let oid = commit(&repo, "subject", &[]);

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
