macro_rules! finds {
    ($($name:ident: $source:literal gives $found:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(bare_flags_in($source), $found);
        }
    )*};
}

pub(super) use finds;
