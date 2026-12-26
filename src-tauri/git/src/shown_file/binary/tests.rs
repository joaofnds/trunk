use crate::line_origin::{LineOrigin, Refusal, UncommittedChange};
use crate::shown_file::ShownFile;
use crate::shown_file::test_sides::{held, origins, refusal};
use crate::test_repo::{commit_files, fixture, head_commit, write_file};

#[test]
fn refuses_a_file_libgit2_reads_as_binary() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    write_file(&repo, "f", b"a\0b\n");

    assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
}

#[test]
fn refuses_a_text_file_the_attributes_mark_binary() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[(".gitattributes", Some("f binary\n")), ("f", Some("a\n"))],
    );
    write_file(&repo, "f", b"a\nb\n");

    assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
}

#[test]
fn reads_a_nul_file_as_text_where_the_diff_attribute_is_set() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            (".gitattributes", Some("f diff\n")),
            ("f", Some("a\0\nb\n")),
        ],
    );
    write_file(&repo, "f", b"a\0\nc\nb\n");
    let head = head_commit(&repo);

    assert_eq!(
        origins(&repo, ShownFile::WorkingTree, "f"),
        vec![
            held(head, "f", 1),
            LineOrigin::Written(UncommittedChange::Unstaged),
            held(head, "f", 2)
        ]
    );
}

#[test]
fn checks_the_content_of_a_file_whose_diff_driver_leaves_binary_unset() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[(".gitattributes", Some("f diff=pdf\n")), ("f", Some("a\n"))],
    );
    write_file(&repo, "f", b"a\0b\n");

    assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
}

#[test]
fn refuses_a_text_file_whose_diff_driver_is_binary() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[(".gitattributes", Some("f diff=pdf\n")), ("f", Some("a\n"))],
    );
    repo.config()
        .unwrap()
        .set_bool("diff.pdf.binary", true)
        .unwrap();

    assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
}

#[test]
fn reads_a_nul_file_as_text_where_its_diff_driver_is_not_binary() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            (".gitattributes", Some("f diff=pdf\n")),
            ("f", Some("a\0\n")),
        ],
    );
    repo.config()
        .unwrap()
        .set_bool("diff.pdf.binary", false)
        .unwrap();
    let head = head_commit(&repo);

    assert_eq!(
        origins(&repo, ShownFile::WorkingTree, "f"),
        vec![held(head, "f", 1)]
    );
}

#[test]
fn checks_the_content_where_a_diff_driver_reads_binary_as_auto() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[(".gitattributes", Some("f diff=pdf\n")), ("f", Some("a\n"))],
    );
    repo.config()
        .unwrap()
        .set_str("diff.pdf.binary", "auto")
        .unwrap();
    let head = head_commit(&repo);

    assert_eq!(
        origins(&repo, ShownFile::WorkingTree, "f"),
        vec![held(head, "f", 1)]
    );
}

#[test]
fn refuses_a_text_file_whose_older_version_is_binary() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\0b\n"))]);
    write_file(&repo, "f", b"a\nb\n");

    assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
}
