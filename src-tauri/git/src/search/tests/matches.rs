macro_rules! matches_cases {
    ($($name:ident: $query:expr, $commit:expr => $expected:expr,)*) => {$(
        #[test]
        fn $name() {
            let query = Query::new($query).unwrap();

            assert_eq!(query.matches(&$commit), $expected);
        }
    )*};
}

pub(super) use matches_cases;
