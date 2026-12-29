macro_rules! finds {
    ($($name:ident: $source:literal gives $found:expr;)*) => {$(
        #[test]
        fn $name() {
            let found: Vec<_> = unclear_in($source, &Abbreviations::read())
                .into_iter()
                .map(|unclear| unclear.why)
                .collect();

            assert_eq!(found, $found);
        }
    )*};
}

pub(super) use finds;
