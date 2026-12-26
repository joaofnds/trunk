macro_rules! stale_hunk_cases {
    ($($name:ident: $since:expr,)*) => {$(
        #[test]
        fn $name() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[("a", Some("hello\n"))]);
            fs::write(dir.path().join("a"), "changed\n").unwrap();
            let shown = unstaged_hunk(&repo, "a", 0);
            fs::write(dir.path().join("a"), $since).unwrap();

            let refused = stage_hunk(&repo, "a", &shown);

            assert_eq!(
                (refused, staged_text(&repo, "a")),
                (Err(Code::StaleHunk), "hello\n".to_owned())
            );
        }
    )*};
}

macro_rules! quoted_name_cases {
    ($($name:ident: $path:literal,)*) => {$(
        #[test]
        fn $name() {
            let (dir, repo) = fixture();
            commit_files(&repo, &[($path, Some("one\n"))]);
            fs::write(dir.path().join($path), "one\ntwo\n").unwrap();
            let only = unstaged_hunk(&repo, $path, 0);

            stage_hunk(&repo, $path, &only).unwrap();

            assert_eq!(staged_text(&repo, $path), "one\ntwo\n");
        }
    )*};
}

pub(super) use {quoted_name_cases, stale_hunk_cases};
