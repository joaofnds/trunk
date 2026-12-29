macro_rules! finds {
    ($($name:ident: $source:literal gives $found:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(misplaced_in($source), $found);
        }
    )*};
}

pub(super) use finds;
