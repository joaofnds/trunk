macro_rules! empty_selection_cases {
    ($($name:ident: $indices:expr,)*) => {$(
        #[test]
        fn $name() {
            let (_dir, repo) = fixture();
            commit_files(&repo, &[("util", Some(&numbered(&[])))]);
            stage_move(&repo, "util", "math-util");
            stage(&repo, &[("math-util", &numbered(&[7]))]);
            let shown = staged_hunk(&repo, "math-util", 0);

            unstage_lines(
                &repo,
                &"math-util".into(),
                |hunk| ShownHunk::of(&shown).matches(hunk),
                LineSelection::Lines(&$indices),
                &DiffRequestOptions::default(),
            )
            .unwrap();

            assert_eq!(index_paths(&repo), ["math-util"]);
            assert_eq!(staged_text(&repo, "math-util"), numbered(&[7]));
        }
    )*};
}

macro_rules! staged_rename_cases {
    ($($name:ident: $from:literal -> $to:literal beside $beside:expr, leaves $left:expr,)*) => {$(
        #[test]
        fn $name() {
            let (dir, repo) = fixture();
            let beside: &[&str] = &$beside;
            let mut committed: Vec<_> =
                beside.iter().map(|&name| (name, Some("beside\n"))).collect();
            let original = numbered(&[]);
            committed.push(($from, Some(&original)));
            commit_files(&repo, &committed);
            stage_move(&repo, $from, $to);
            stage(&repo, &[($to, &numbered(&[7]))]);
            let only = staged_hunk(&repo, $to, 0);

            unstage_hunk(&repo, $to, &only).unwrap();

            let left = $left.map(String::from).to_vec();
            assert_eq!((index_paths(&repo), dir.path().join($to).exists()), (left, true));
        }
    )*};
}

pub(super) use {empty_selection_cases, staged_rename_cases};
