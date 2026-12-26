macro_rules! depends_on_none_of {
    ($($name:ident: $package:literal declares none of $prefixes:expr;)*) => {$(
        #[test]
        fn $name() {
            let found = declared_with_prefix($package, $prefixes);

            assert!(found.is_empty(), "{} declares {found:?}", $package);
        }
    )*};
}

pub(super) use depends_on_none_of;
