macro_rules! undeclared_among {
    ($($name:ident: $sources:expr => $found:expr;)*) => {$(
        #[test]
        fn $name() {
            let sources = $sources.map(|(file, source)| (PathBuf::from(file), source.to_owned()));

            let found = undeclared(&sources);

            let expected: [&str; _] = $found;
            assert_eq!(found, expected.map(Path::new));
        }
    )*};
}

pub(super) use undeclared_among;
