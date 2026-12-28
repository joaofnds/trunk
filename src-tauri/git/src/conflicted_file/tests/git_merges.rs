pub(in crate::conflicted_file) fn merge(
    base: &str,
    ours: &str,
    theirs: &str,
    configure: impl Fn(&mut git2::MergeFileOptions),
) -> String {
    fn input(content: &str) -> git2::MergeFileInput<'_> {
        let mut input = git2::MergeFileInput::new();
        input.content(content.as_bytes()).path("file");

        input
    }

    // git2 0.21's `merge_file` never initialises libgit2, which then fails with "no
    // error", and opening a config is one call that does.
    drop(git2::Config::new());
    let mut options = git2::MergeFileOptions::new();
    configure(&mut options);
    let result = git2::merge_file(
        &input(base),
        &input(ours),
        &input(theirs),
        Some(&mut options),
    )
    .unwrap();

    String::from_utf8(result.content().to_vec()).unwrap()
}
