use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn thread_names_the_current_file_and_prints_none_of_it() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_the_whole_file();

    let printed = repo.printed_by(&["thread", thread.as_str()]);

    assert!(
        printed.contains("a.txt (whole file, current file)"),
        "{printed}"
    );
    assert!(!printed.contains("two"), "{printed}");
    assert!(!printed.contains("No excerpt was captured"), "{printed}");
}

#[test]
fn thread_names_the_file_and_its_commit_and_prints_none_of_it() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_the_whole_file_of_a_commit();

    let printed = repo.printed_by(&["thread", thread.as_str()]);

    assert!(printed.contains("a.txt (whole file, aaaaaaa"), "{printed}");
    assert!(!printed.contains("two"), "{printed}");
    assert!(!printed.contains("No excerpt was captured"), "{printed}");
}
