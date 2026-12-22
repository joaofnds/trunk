use std::path::Path;
use std::process::Command;

use git2::{ObjectType, Oid, Repository};

use super::cleaned;
use crate::line_origin::Refusal;
use crate::test_repo::{commit_files, fixture};
use crate::working_tree_diff::index_to_working_tree;

fn configure(repo: &Repository, attributes: &str) {
    let mut config = repo.config().unwrap();
    config.set_bool("core.autocrlf", false).unwrap();
    std::fs::write(repo.workdir().unwrap().join(".gitattributes"), attributes).unwrap();
}

fn git_stored_id(dir: &Path, path: &str) -> Oid {
    let output = Command::new("git")
        .args(["hash-object", "--", path])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git hash-object failed");
    Oid::from_str(String::from_utf8(output.stdout).unwrap().trim()).unwrap()
}

fn cleaned_id(repo: &Repository, path: &str, raw: &[u8]) -> Oid {
    std::fs::write(repo.workdir().unwrap().join(path), raw).unwrap();
    let text = cleaned(repo, path, raw).unwrap().unwrap();
    Oid::hash_object(ObjectType::Blob, &text).unwrap()
}

/// The id libgit2's working-tree diff reports for `path`, which it fills in only
/// once the patch loads the file, as the views' patches do.
fn diff_id(repo: &Repository, path: &str) -> Oid {
    let diff = index_to_working_tree(repo, &mut git2::DiffOptions::new()).unwrap();
    let delta = diff
        .deltas()
        .position(|delta| delta.new_file().path() == Some(Path::new(path)))
        .unwrap();
    let drawn = git2::Patch::from_diff(&diff, delta).unwrap().unwrap();
    drawn.delta().new_file().id()
}

/// A committed `f` whose size no fixture shares, so the diff never trusts the
/// index's stat data over the file's content.
const TRACKED: &str = "a committed placeholder of its own length\n";

fn assert_git_stores(attributes: &str, raw: &[u8]) {
    let (dir, repo) = fixture();
    configure(&repo, attributes);
    commit_files(&repo, &[("f", Some(TRACKED))]);

    let id = cleaned_id(&repo, "f", raw);

    let context = format!("{attributes:?} over {raw:?}");
    assert_eq!(id, git_stored_id(dir.path(), "f"), "{context}");
    assert_eq!(id, diff_id(&repo, "f"), "{context}");
}

#[test]
fn stores_crlf_text_with_lf_endings_as_git_does() {
    assert_git_stores("* text\n", b"a\r\nb\r\n");
}

#[test]
fn stores_a_lone_cr_as_git_does() {
    assert_git_stores("* text\n", b"a\rb\n");
}

#[test]
fn stores_mixed_endings_under_text_auto_as_git_does() {
    assert_git_stores("* text=auto\n", b"a\r\nb\nc\r\n");
}

#[test]
fn collapses_an_expanded_ident_as_git_does() {
    assert_git_stores("* ident\n", b"one\n$Id: 0123456789abcdef $\nthree\n");
}

#[test]
fn leaves_a_file_with_no_filters_as_it_is() {
    assert_git_stores("", b"a\r\nb\n");
}

#[test]
fn stores_an_lf_file_as_git_does_under_safecrlf() {
    let (dir, repo) = fixture();
    configure(&repo, "* text eol=crlf\n");
    commit_files(&repo, &[("f", Some(TRACKED))]);
    repo.config()
        .unwrap()
        .set_bool("core.safecrlf", true)
        .unwrap();

    let id = cleaned_id(&repo, "f", b"a\nb\n");

    assert_eq!(id, git_stored_id(dir.path(), "f"));
    assert_eq!(id, diff_id(&repo, "f"));
}

#[test]
fn writes_nothing_to_the_object_database() {
    let (_dir, repo) = fixture();
    configure(&repo, "* text ident\n");
    let objects = || {
        let mut count = 0;
        repo.odb()
            .unwrap()
            .foreach(|_| {
                count += 1;
                true
            })
            .unwrap();
        count
    };
    let before = objects();

    cleaned_id(&repo, "f", b"$Id: x $\r\n");

    assert_eq!(objects(), before);
}

fn refusal(attributes: &str, raw: &[u8]) -> Option<Refusal> {
    let (_dir, repo) = fixture();
    configure(&repo, attributes);
    std::fs::write(repo.workdir().unwrap().join("f"), raw).unwrap();
    cleaned(&repo, "f", raw).unwrap().err()
}

#[test]
fn refuses_a_second_expanded_ident_libgit2_leaves_and_git_collapses() {
    let refused = refusal("* ident\n", b"$Id: a $\n$Id: b $\n");

    assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
}

#[test]
fn refuses_a_dollar_id_word_libgit2_collapses_and_git_keeps() {
    let refused = refusal("* ident\n", b"X=$Identity\necho $HOME\n");

    assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
}

#[test]
fn refuses_an_ident_libgit2_closes_on_a_later_line() {
    let refused = refusal("* ident\n", b"v=$Id: abc\nnext $ line\n");

    assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
}

#[test]
fn refuses_an_ident_file_libgit2_guesses_is_binary() {
    let refused = refusal("* ident\n", b"$Id: abc $\n\x01\x01\x01\n");

    assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
}

#[test]
fn refuses_an_ident_file_with_a_utf16_byte_order_mark() {
    let refused = refusal("* ident\n", b"\xff\xfe$Id: abc $\n");

    assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
}

#[test]
fn stores_every_ident_file_it_does_not_refuse_as_git_does() {
    const PIECES: [&[u8]; 12] = [
        b"$Id: ",
        b"$Id: a $",
        b"$Id$",
        b"$Id",
        b"$",
        b":",
        b"a",
        b" ",
        b"\n",
        b"I",
        b"\x01",
        b"\xff\xfe",
    ];
    let mut random = 577_u64;
    let (mut collapsed, mut refused) = (0, 0);
    for case in 0..120 {
        let raw: Vec<u8> = (0..random_below(&mut random, 8))
            .flat_map(|_| {
                PIECES[random_below(&mut random, PIECES.len())]
                    .iter()
                    .copied()
            })
            .collect();
        let (dir, repo) = fixture();
        configure(&repo, "* ident\n");
        std::fs::write(repo.workdir().unwrap().join("f"), &raw).unwrap();

        let Ok(text) = cleaned(&repo, "f", &raw).unwrap() else {
            refused += 1;
            continue;
        };
        if text != raw {
            collapsed += 1;
        }

        assert_eq!(
            Oid::hash_object(ObjectType::Blob, &text).unwrap(),
            git_stored_id(dir.path(), "f"),
            "case {case}: {:?}",
            String::from_utf8_lossy(&raw)
        );
    }
    assert!(
        collapsed >= 10 && refused >= 10,
        "{collapsed} collapsed, {refused} refused"
    );
}

/// A fixed-seed generator, so a failing case reproduces.
fn random_below(state: &mut u64, bound: usize) -> usize {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    usize::try_from(*state >> 33).unwrap() % bound
}

#[test]
fn keeps_an_expanded_ident_on_a_path_without_the_attribute() {
    assert_eq!(refusal("", b"$Id: a $\n$Id: b $\n"), None);
}

#[test]
fn refuses_a_path_with_a_filter_driver() {
    assert_eq!(
        refusal("* filter=lfs\n", b"a\n"),
        Some(Refusal::FilterDriver)
    );
}

#[test]
fn keeps_a_path_whose_filter_is_unset() {
    assert_eq!(refusal("* -filter\n", b"a\n"), None);
}

#[test]
fn refuses_a_path_with_a_working_tree_encoding() {
    let refused = refusal("* working-tree-encoding=UTF-16\n", b"a\n");

    assert_eq!(refused, Some(Refusal::WorkingTreeEncoding));
}
