use crate::stash::save_staged;
use crate::test_repo::{TestRepository, stage};

/// `.gitattributes` has `file.txt` checked out with CRLF, and it is, holding `lines`.
fn checked_out_with_crlf(lines: &str) -> TestRepository {
    let repository = TestRepository::builder()
        .with_file(".gitattributes", "*.txt text eol=crlf\n")
        .with_file("file.txt", lines)
        .with_commit("base")
        .build();
    stage(&repository.repo(), &[("file.txt", &crlf(lines))]);

    repository
}

fn crlf(lines: &str) -> String {
    lines.replace('\n', "\r\n")
}

#[test]
fn puts_the_file_back_with_the_endings_it_had() {
    let repository = checked_out_with_crlf("one\n");
    stage(&repository.repo(), &[("file.txt", &crlf("two\n"))]);

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", &crlf("one\n"));
}

#[test]
fn keeps_an_unstaged_edit_to_another_line() {
    let repository = checked_out_with_crlf("1\n2\n3\n4\n5\n");
    let staged = crlf("staged\n2\n3\n4\n5\n");
    stage(&repository.repo(), &[("file.txt", &staged)]);
    repository.write("file.txt", crlf("staged\n2\n3\n4\nunstaged\n"));

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", &crlf("1\n2\n3\n4\nunstaged\n"));
}
