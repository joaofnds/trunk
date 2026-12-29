macro_rules! rejects_invalid_path {
    ($($name:ident => $path:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let (_dir, repo) = fixture_with_a_staged_file("tracked.txt", "ordinary");

                let error =
                    read_working_tree_file_without_links(&repo, $path).unwrap_err();

                assert_eq!(error.code, Code::InvalidPath);
            }
        )*
    };
}

pub(super) use rejects_invalid_path;
