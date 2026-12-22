use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use git2::{Oid, Repository, Signature, Time};
use trunk_git::error::TrunkError;
use trunk_git::test_repo::{commit_files_as, fixture, head_commit};

use super::RememberedBlames;
use crate::blame::{Blame, BlameQuery, Detection, IgnoreLists, blame};

const PLAIN: Detection = Detection {
    ignore_whitespace: false,
    moves: false,
    copies: false,
};

const ROOM: usize = 100;

fn by(name: &str, seconds: i64) -> Signature<'static> {
    Signature::new(
        name,
        &format!("{name}@example.invalid"),
        &Time::new(seconds, 0),
    )
    .unwrap()
}

/// Commits Mia's `retry.ts`, then Leo's change to its second line.
fn mia_then_leo(repo: &Repository) {
    let (mia, leo) = (by("Mia", 100), by("Leo", 200));
    commit_files_as(repo, &[("retry.ts", Some("a\nb\nc\n"))], &mia, "Retry");
    commit_files_as(repo, &[("retry.ts", Some("a\nB\nc\n"))], &leo, "Wait");
}

fn query(commit: Oid, path: &str, lines: RangeInclusive<u32>) -> BlameQuery<'_> {
    BlameQuery {
        commit,
        path: path.as_bytes(),
        lines: vec![lines],
        ignore_lists: IgnoreLists::Applied,
        detection: PLAIN,
    }
}

fn authors(blame: &Blame) -> Vec<(u32, u32, &str)> {
    blame
        .runs
        .iter()
        .map(|run| {
            let commit = run.commit.as_ref().unwrap();
            (
                run.line,
                run.count,
                blame.commits[commit].author_name.as_str(),
            )
        })
        .collect()
}

fn commit_at(repo: &Repository, revision: &str) -> Oid {
    repo.revparse_single(revision).unwrap().id()
}

/// Deletes the text `path` held in `revision`, so git cannot blame past it and only
/// a remembered blame still answers.
fn lose_text(repo: &Repository, revision: &str, path: &str) -> PathBuf {
    let id = commit_at(repo, &format!("{revision}:{path}")).to_string();
    let object = repo.path().join("objects").join(&id[..2]).join(&id[2..]);
    std::fs::remove_file(&object).unwrap();
    object
}

async fn authors_of(
    blames: &RememberedBlames,
    dir: &Path,
    query: &BlameQuery<'_>,
) -> Result<Vec<(u32, u32, String)>, TrunkError> {
    let blame = blames.blame(dir, query).await?;

    Ok(authors(&blame)
        .into_iter()
        .map(|(line, count, name)| (line, count, name.to_owned()))
        .collect())
}

fn credited(runs: &[(u32, u32, &str)]) -> Vec<(u32, u32, String)> {
    runs.iter()
        .map(|&(line, count, name)| (line, count, name.to_owned()))
        .collect()
}

const MIA_LEO_MIA: [(u32, u32, &str); 3] = [(1, 1, "Mia"), (2, 1, "Leo"), (3, 1, "Mia")];

#[tokio::test]
async fn answers_as_git_blames() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let asked = query(head_commit(&repo), "retry.ts", 1..=3);

    let answer = RememberedBlames::new(ROOM)
        .blame(dir.path(), &asked)
        .await
        .unwrap();

    assert_eq!(answer, blame(dir.path(), &asked).await.unwrap());
}

#[tokio::test]
async fn answers_a_version_blamed_before_without_reading_its_history() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let blames = RememberedBlames::new(ROOM);
    let asked = query(head_commit(&repo), "retry.ts", 1..=3);
    blames.blame(dir.path(), &asked).await.unwrap();
    lose_text(&repo, "HEAD~1", "retry.ts");

    let again = authors_of(&blames, dir.path(), &asked).await.unwrap();

    assert_eq!(again, credited(&MIA_LEO_MIA));
}

#[tokio::test]
async fn a_later_commit_that_left_the_file_alone_answers_without_reading_its_history() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let blames = RememberedBlames::new(ROOM);
    let before = query(head_commit(&repo), "retry.ts", 1..=3);
    blames.blame(dir.path(), &before).await.unwrap();
    lose_text(&repo, "HEAD~1", "retry.ts");
    commit_files_as(&repo, &[("other.ts", Some("x\n"))], &by("Ann", 300), "X");

    let after = query(head_commit(&repo), "retry.ts", 1..=3);
    let answer = authors_of(&blames, dir.path(), &after).await.unwrap();

    assert_eq!(answer, credited(&MIA_LEO_MIA));
}

#[tokio::test]
async fn an_earlier_commit_that_shows_the_same_file_answers_without_reading_its_history() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let earlier = head_commit(&repo);
    commit_files_as(&repo, &[("other.ts", Some("x\n"))], &by("Ann", 300), "X");
    let blames = RememberedBlames::new(ROOM);
    let later = query(head_commit(&repo), "retry.ts", 1..=3);
    blames.blame(dir.path(), &later).await.unwrap();
    lose_text(&repo, "HEAD~2", "retry.ts");

    let answer = authors_of(&blames, dir.path(), &query(earlier, "retry.ts", 1..=3))
        .await
        .unwrap();

    assert_eq!(answer, credited(&MIA_LEO_MIA));
}

#[tokio::test]
async fn a_later_commit_that_changed_the_file_is_credited() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let blames = RememberedBlames::new(ROOM);
    let before = query(head_commit(&repo), "retry.ts", 1..=3);
    blames.blame(dir.path(), &before).await.unwrap();
    let ann = by("Ann", 300);
    commit_files_as(&repo, &[("retry.ts", Some("a\nB\nC\n"))], &ann, "Cap");

    let after = query(head_commit(&repo), "retry.ts", 1..=3);
    let answer = authors_of(&blames, dir.path(), &after).await.unwrap();

    assert_eq!(
        answer,
        credited(&[(1, 1, "Mia"), (2, 1, "Leo"), (3, 1, "Ann")])
    );
}

#[tokio::test]
async fn a_text_put_back_is_credited_to_the_commit_that_put_it_back() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let first = commit_at(&repo, "HEAD~1");
    let blames = RememberedBlames::new(ROOM);
    blames
        .blame(dir.path(), &query(first, "retry.ts", 1..=3))
        .await
        .unwrap();
    let ann = by("Ann", 300);
    commit_files_as(&repo, &[("retry.ts", Some("a\nb\nc\n"))], &ann, "Undo");

    let undone = query(head_commit(&repo), "retry.ts", 1..=3);
    let answer = authors_of(&blames, dir.path(), &undone).await.unwrap();

    assert_eq!(
        answer,
        credited(&[(1, 1, "Mia"), (2, 1, "Ann"), (3, 1, "Mia")])
    );
}

/// Merges two commits that each wrote `b` over Mia's `a`, Leo's as the first parent
/// and Ann's as the second, and returns Ann's.
fn merge_of_the_same_change(repo: &Repository) -> Oid {
    commit_files_as(repo, &[("retry.ts", Some("a\n"))], &by("Mia", 100), "Retry");
    let base = repo.find_commit(head_commit(repo)).unwrap();
    commit_files_as(repo, &[("retry.ts", Some("b\n"))], &by("Leo", 200), "Leo's");
    let first = repo.find_commit(head_commit(repo)).unwrap();
    let (ann, tree) = (by("Ann", 300), first.tree().unwrap());
    let second = repo
        .commit(None, &ann, &ann, "Ann's", &tree, &[&base])
        .unwrap();
    let parents = [&first, &repo.find_commit(second).unwrap()];
    repo.commit(Some("HEAD"), &ann, &ann, "Merge", &tree, &parents)
        .unwrap();

    second
}

#[tokio::test]
async fn a_merge_takes_its_credit_from_the_parent_git_takes_it_from() {
    let (dir, repo) = fixture();
    let second = merge_of_the_same_change(&repo);
    let blames = RememberedBlames::new(ROOM);
    blames
        .blame(dir.path(), &query(second, "retry.ts", 1..=1))
        .await
        .unwrap();
    let merge = query(head_commit(&repo), "retry.ts", 1..=1);

    let answer = blames.blame(dir.path(), &merge).await.unwrap();

    assert_eq!(answer, blame(dir.path(), &merge).await.unwrap());
}

#[tokio::test]
async fn only_the_asked_lines_of_a_remembered_file_are_answered() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    commit_files_as(
        &repo,
        &[("retry.ts", Some("a\nB\nc\nd\ne\nf\n"))],
        &by("Ann", 300),
        "More",
    );
    let blames = RememberedBlames::new(ROOM);
    let head = head_commit(&repo);
    blames
        .blame(dir.path(), &query(head, "retry.ts", 1..=6))
        .await
        .unwrap();
    let asked = query(head, "retry.ts", 5..=6);

    let answer = blames.blame(dir.path(), &asked).await.unwrap();

    assert_eq!(answer, blame(dir.path(), &asked).await.unwrap());
}

#[tokio::test]
async fn lines_no_blame_read_yet_are_answered_with_the_ones_remembered() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let blames = RememberedBlames::new(ROOM);
    let head = head_commit(&repo);
    blames
        .blame(dir.path(), &query(head, "retry.ts", 2..=2))
        .await
        .unwrap();

    let answer = authors_of(&blames, dir.path(), &query(head, "retry.ts", 1..=3))
        .await
        .unwrap();

    assert_eq!(answer, credited(&MIA_LEO_MIA));
}

#[tokio::test]
async fn a_blame_git_refused_is_asked_again() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let blames = RememberedBlames::new(ROOM);
    let asked = query(head_commit(&repo), "retry.ts", 1..=3);
    let older = repo
        .revparse_single("HEAD~1:retry.ts")
        .unwrap()
        .peel_to_blob()
        .unwrap()
        .content()
        .to_vec();
    lose_text(&repo, "HEAD~1", "retry.ts");
    blames.blame(dir.path(), &asked).await.unwrap_err();
    repo.blob(&older).unwrap();

    let answer = authors_of(&blames, dir.path(), &asked).await.unwrap();

    assert_eq!(answer, credited(&MIA_LEO_MIA));
}

#[tokio::test]
async fn a_path_the_commit_lacks_is_refused_as_git_refuses_it() {
    let (dir, repo) = fixture();
    mia_then_leo(&repo);
    let asked = query(head_commit(&repo), "gone.ts", 1..=1);

    let error = RememberedBlames::new(ROOM)
        .blame(dir.path(), &asked)
        .await
        .unwrap_err();

    assert_eq!(error, blame(dir.path(), &asked).await.unwrap_err());
}

mod when_it_is_full {
    use super::*;

    /// Two files, each written by Mia and changed by Leo.
    fn two_files(repo: &Repository) {
        let (mia, leo) = (by("Mia", 100), by("Leo", 200));
        let first = [("one.ts", Some("a\nb\n")), ("two.ts", Some("c\nd\n"))];
        let second = [("one.ts", Some("a\nB\n")), ("two.ts", Some("c\nD\n"))];
        commit_files_as(repo, &first, &mia, "First");
        commit_files_as(repo, &second, &leo, "Second");
    }

    /// Room for the blame of one of the files, which is two runs.
    const ONE_FILE: usize = 2;

    #[tokio::test]
    async fn the_version_asked_for_longest_ago_is_read_again() {
        let (dir, repo) = fixture();
        two_files(&repo);
        let blames = RememberedBlames::new(ONE_FILE);
        let head = head_commit(&repo);
        let one = query(head, "one.ts", 1..=2);
        blames.blame(dir.path(), &one).await.unwrap();
        blames
            .blame(dir.path(), &query(head, "two.ts", 1..=2))
            .await
            .unwrap();
        lose_text(&repo, "HEAD~1", "one.ts");

        assert!(blames.blame(dir.path(), &one).await.is_err());
    }

    #[tokio::test]
    async fn the_version_asked_for_last_is_kept_however_large_it_is() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let blames = RememberedBlames::new(1);
        let asked = query(head_commit(&repo), "retry.ts", 1..=3);
        blames.blame(dir.path(), &asked).await.unwrap();
        lose_text(&repo, "HEAD~1", "retry.ts");

        let again = authors_of(&blames, dir.path(), &asked).await.unwrap();

        assert_eq!(again, credited(&MIA_LEO_MIA));
    }

    #[tokio::test]
    async fn a_version_asked_for_again_outlives_one_that_was_not() {
        let (dir, repo) = fixture();
        two_files(&repo);
        let (ann, kim) = (by("Ann", 300), by("Kim", 400));
        commit_files_as(&repo, &[("three.ts", Some("e\n"))], &ann, "Third");
        commit_files_as(&repo, &[("three.ts", Some("e\nf\n"))], &kim, "Longer");
        let blames = RememberedBlames::new(2 * ONE_FILE);
        let head = head_commit(&repo);
        let one = query(head, "one.ts", 1..=2);
        for path in ["one.ts", "two.ts", "one.ts", "three.ts"] {
            blames
                .blame(dir.path(), &query(head, path, 1..=2))
                .await
                .unwrap();
        }
        lose_text(&repo, "HEAD~3", "one.ts");

        let answer = authors_of(&blames, dir.path(), &one).await.unwrap();

        assert_eq!(answer, credited(&[(1, 1, "Mia"), (2, 1, "Leo")]));
    }
}

mod when_what_decides_a_blame_changes {
    use super::*;

    /// Blames that hold `retry.ts` as it is at HEAD.
    async fn having_blamed(dir: &Path, head: Oid) -> RememberedBlames {
        let blames = RememberedBlames::new(ROOM);
        blames
            .blame(dir, &query(head, "retry.ts", 1..=3))
            .await
            .unwrap();
        blames
    }

    async fn blamed_again(
        blames: &RememberedBlames,
        dir: &Path,
        head: Oid,
    ) -> Vec<(u32, u32, String)> {
        authors_of(blames, dir, &query(head, "retry.ts", 1..=3))
            .await
            .unwrap()
    }

    fn configure(repo: &Repository, name: &str, value: &str) {
        repo.config().unwrap().set_str(name, value).unwrap();
    }

    const LEO_RENAMED: &str = "Leonor <Leo@example.invalid>\n";
    const LEONOR: [(u32, u32, &str); 3] = [(1, 1, "Mia"), (2, 1, "Leonor"), (3, 1, "Mia")];
    const ALL_MIA: [(u32, u32, &str); 1] = [(1, 3, "Mia")];

    /// The authors with neighboring runs of one author joined, since git keeps the
    /// runs an ignored commit split apart.
    fn joined(runs: Vec<(u32, u32, String)>) -> Vec<(u32, u32, String)> {
        let mut joined: Vec<(u32, u32, String)> = Vec::new();
        for (line, count, name) in runs {
            match joined.last_mut() {
                Some(last) if last.2 == name => last.1 += count,
                _ => joined.push((line, count, name)),
            }
        }
        joined
    }

    #[tokio::test]
    async fn an_edited_mailmap_renames_the_author() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let blames = having_blamed(dir.path(), head_commit(&repo)).await;

        std::fs::write(dir.path().join(".mailmap"), LEO_RENAMED).unwrap();
        let answer = blamed_again(&blames, dir.path(), head_commit(&repo)).await;

        assert_eq!(answer, credited(&LEONOR));
    }

    #[tokio::test]
    async fn an_edited_mailmap_the_configuration_names_renames_the_author() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        std::fs::write(dir.path().join("names"), "").unwrap();
        configure(&repo, "mailmap.file", "names");
        let blames = having_blamed(dir.path(), head_commit(&repo)).await;

        std::fs::write(dir.path().join("names"), LEO_RENAMED).unwrap();
        let answer = blamed_again(&blames, dir.path(), head_commit(&repo)).await;

        assert_eq!(answer, credited(&LEONOR));
    }

    #[tokio::test]
    async fn a_mailmap_blob_that_moves_renames_the_author() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        configure(&repo, "mailmap.blob", "refs/names");
        let named = |text: &str| {
            let blob = repo.blob(text.as_bytes()).unwrap();
            repo.reference("refs/names", blob, true, "names").unwrap();
        };
        named("");
        let blames = having_blamed(dir.path(), head_commit(&repo)).await;

        named(LEO_RENAMED);
        let answer = blamed_again(&blames, dir.path(), head_commit(&repo)).await;

        assert_eq!(answer, credited(&LEONOR));
    }

    #[tokio::test]
    async fn a_mailmap_committed_to_a_bare_repository_renames_the_author() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        configure(&repo, "core.bare", "true");
        let leo = head_commit(&repo);
        let blames = having_blamed(dir.path(), leo).await;

        let ann = by("Ann", 300);
        commit_files_as(&repo, &[(".mailmap", Some(LEO_RENAMED))], &ann, "Names");
        std::fs::remove_file(dir.path().join(".mailmap")).unwrap();
        let answer = blamed_again(&blames, dir.path(), leo).await;

        assert_eq!(answer, credited(&LEONOR));
    }

    #[tokio::test]
    async fn a_commit_added_to_the_root_ignore_list_passes_its_credit_back() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let leo = head_commit(&repo);
        let blames = having_blamed(dir.path(), leo).await;

        std::fs::write(
            dir.path().join(".git-blame-ignore-revs"),
            format!("{leo}\n"),
        )
        .unwrap();
        let answer = blamed_again(&blames, dir.path(), head_commit(&repo)).await;

        assert_eq!(joined(answer), credited(&ALL_MIA));
    }

    #[tokio::test]
    async fn a_commit_added_to_a_configured_ignore_list_passes_its_credit_back() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let leo = head_commit(&repo);
        std::fs::write(dir.path().join("ignored"), "").unwrap();
        configure(&repo, "blame.ignoreRevsFile", "ignored");
        let blames = having_blamed(dir.path(), head_commit(&repo)).await;

        std::fs::write(dir.path().join("ignored"), format!("{leo}\n")).unwrap();
        let answer = blamed_again(&blames, dir.path(), head_commit(&repo)).await;

        assert_eq!(joined(answer), credited(&ALL_MIA));
    }

    #[tokio::test]
    async fn an_ignore_list_the_configuration_starts_to_name_passes_credit_back() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let leo = head_commit(&repo);
        std::fs::write(dir.path().join("ignored"), format!("{leo}\n")).unwrap();
        let blames = having_blamed(dir.path(), head_commit(&repo)).await;

        configure(&repo, "blame.ignoreRevsFile", "ignored");
        let answer = blamed_again(&blames, dir.path(), head_commit(&repo)).await;

        assert_eq!(joined(answer), credited(&ALL_MIA));
    }

    #[tokio::test]
    async fn another_way_to_compare_texts_credits_the_lines_it_pairs() {
        let (dir, repo) = fixture();
        let (mia, leo) = (by("Mia", 100), by("Leo", 200));
        let (before, after) = ("# say\none\n", "# say\ntwo\n\n# say\none\n");
        commit_files_as(&repo, &[("retry.ts", Some(before))], &mia, "Retry");
        commit_files_as(&repo, &[("retry.ts", Some(after))], &leo, "Wait");
        configure(&repo, "diff.indentHeuristic", "false");
        let blames = RememberedBlames::new(ROOM);
        let whole_file = query(head_commit(&repo), "retry.ts", 1..=5);
        blames.blame(dir.path(), &whole_file).await.unwrap();

        configure(&repo, "diff.indentHeuristic", "true");
        let answer = authors_of(&blames, dir.path(), &whole_file).await.unwrap();

        assert_eq!(answer, credited(&[(1, 3, "Leo"), (4, 2, "Mia")]));
    }

    #[tokio::test]
    async fn another_encoding_for_history_is_read_from_git_again() {
        let (dir, repo) = fixture();
        let zoe = by("Zoë", 100);
        commit_files_as(&repo, &[("retry.ts", Some("a\nb\nc\n"))], &zoe, "Retry");
        configure(&repo, "i18n.logOutputEncoding", "ISO-8859-1");
        let blames = having_blamed(dir.path(), head_commit(&repo)).await;

        configure(&repo, "i18n.logOutputEncoding", "UTF-8");
        let answer = blamed_again(&blames, dir.path(), head_commit(&repo)).await;

        assert_eq!(answer, credited(&[(1, 3, "Zoë")]));
    }

    #[tokio::test]
    async fn a_history_cut_short_credits_the_commit_at_its_edge() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let head = head_commit(&repo);
        let blames = having_blamed(dir.path(), head).await;

        std::fs::write(repo.path().join("shallow"), format!("{head}\n")).unwrap();
        let answer = blamed_again(&blames, dir.path(), head).await;

        assert_eq!(answer, credited(&[(1, 3, "Leo")]));
    }

    #[tokio::test]
    async fn a_commit_grafted_onto_no_parent_is_credited_with_the_whole_file() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let head = head_commit(&repo);
        let blames = having_blamed(dir.path(), head).await;

        std::fs::create_dir_all(repo.path().join("info")).unwrap();
        std::fs::write(repo.path().join("info/grafts"), format!("{head}\n")).unwrap();
        let answer = blamed_again(&blames, dir.path(), head).await;

        assert_eq!(answer, credited(&[(1, 3, "Leo")]));
    }

    #[tokio::test]
    async fn leaving_the_ignore_lists_out_is_not_answered_from_a_blame_with_them() {
        let (dir, repo) = fixture();
        mia_then_leo(&repo);
        let head = head_commit(&repo);
        std::fs::write(
            dir.path().join(".git-blame-ignore-revs"),
            format!("{head}\n"),
        )
        .unwrap();
        let blames = RememberedBlames::new(ROOM);
        let with = query(head, "retry.ts", 1..=3);
        blames.blame(dir.path(), &with).await.unwrap();

        let without = BlameQuery {
            ignore_lists: IgnoreLists::LeftOut,
            ..with
        };
        let answer = authors_of(&blames, dir.path(), &without).await.unwrap();

        assert_eq!(answer, credited(&MIA_LEO_MIA));
    }

    #[tokio::test]
    async fn ignoring_whitespace_is_not_answered_from_a_blame_that_did_not() {
        let (dir, repo) = fixture();
        let (mia, leo) = (by("Mia", 100), by("Leo", 200));
        commit_files_as(&repo, &[("retry.ts", Some("a\n"))], &mia, "Retry");
        commit_files_as(&repo, &[("retry.ts", Some("  a\n"))], &leo, "Indent");
        let blames = RememberedBlames::new(ROOM);
        let minding = query(head_commit(&repo), "retry.ts", 1..=1);
        blames.blame(dir.path(), &minding).await.unwrap();

        let ignoring = BlameQuery {
            detection: Detection {
                ignore_whitespace: true,
                ..PLAIN
            },
            ..minding
        };
        let answer = authors_of(&blames, dir.path(), &ignoring).await.unwrap();

        assert_eq!(answer, credited(&[(1, 1, "Mia")]));
    }
}
