macro_rules! finds {
    ($($name:ident: $source:literal gives $found:expr;)*) => {$(
        #[test]
        fn $name() {
            let found: Vec<_> = misplaced_in($source)
                .into_iter()
                .map(|misplaced| misplaced.helper)
                .collect();

            assert_eq!(found, $found);
        }
    )*};
}

pub(super) use finds;
