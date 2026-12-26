use crate::test_repo::{TestRepository, stage};

/// `.gitattributes` has `file.txt` checked out with CRLF, and it is, holding `lines`.
pub(super) fn checked_out_with_crlf(lines: &str) -> TestRepository {
    let repository = TestRepository::builder()
        .with_file(".gitattributes", "*.txt text eol=crlf\n")
        .with_file("file.txt", lines)
        .with_commit("base")
        .build();
    stage(&repository.repo(), &[("file.txt", &crlf(lines))]);

    repository
}

pub(super) fn crlf(lines: &str) -> String {
    lines.replace('\n', "\r\n")
}
