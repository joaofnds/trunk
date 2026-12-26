macro_rules! line_at_cases {
    ($($name:ident: $row:expr => $line:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(two_hunks().new_line_at($row), $line);
        }
    )*};
}

macro_rules! side_cases {
    ($($name:ident: $changeset:expr => $removed:expr, $added:expr,)*) => {$(
        #[test]
        fn $name() {
            let (_dir, repo) = changed_on_both_sides();

            let diff = read(&repo, &$changeset, &"a".into()).unwrap();

            assert_eq!(
                diff.hunks[0].lines,
                [
                    line(Origin::Delete, $removed, Some(1), None),
                    line(Origin::Add, $added, None, Some(1)),
                ]
            );
        }
    )*};
}

pub(super) use {line_at_cases, side_cases};
