macro_rules! finds {
    ($($name:ident: $source:literal gives $found:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(misused_steps_in($source), $found);
        }
    )*};
}

pub(super) use finds;
