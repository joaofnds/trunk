//! A commit's own record read as text: its message, who wrote and committed it and
//! when, and its parents.

/// Who wrote or committed a commit, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub email: String,
    /// Seconds since the epoch.
    pub time: i64,
    /// Their offset from UTC when they signed.
    pub offset_minutes: i32,
}

impl Signature {
    #[must_use]
    pub fn of(signature: &git2::Signature<'_>) -> Self {
        Self {
            name: String::from_utf8_lossy(signature.name_bytes()).into_owned(),
            email: String::from_utf8_lossy(signature.email_bytes()).into_owned(),
            time: signature.when().seconds(),
            offset_minutes: signature.when().offset_minutes(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub oid: git2::Oid,
    pub summary: String,
    pub body: Option<String>,
    /// The whole message as written, which `summary` and `body` reshape for display.
    pub message: String,
    pub author: Signature,
    pub committer: Signature,
    pub parents: Vec<git2::Oid>,
}

impl Commit {
    #[must_use]
    pub fn of(commit: &git2::Commit<'_>) -> Self {
        Self {
            oid: commit.id(),
            summary: summary(commit),
            body: body(commit),
            message: String::from_utf8_lossy(commit.message_bytes()).into_owned(),
            author: Signature::of(&commit.author()),
            committer: Signature::of(&commit.committer()),
            parents: commit.parent_ids().collect(),
        }
    }
}

/// The message's first paragraph, its lines joined, as git shows a commit in one line.
#[must_use]
pub fn summary(commit: &git2::Commit<'_>) -> String {
    commit
        .summary_bytes()
        .map(|summary| String::from_utf8_lossy(summary).into_owned())
        .unwrap_or_default()
}

/// The message after its summary, or none when there is nothing after it.
#[must_use]
pub fn body(commit: &git2::Commit<'_>) -> Option<String> {
    commit
        .body_bytes()
        .map(|body| String::from_utf8_lossy(body).into_owned())
}

#[cfg(test)]
mod tests {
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
                oid,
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
                parents: vec![parent],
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
}
