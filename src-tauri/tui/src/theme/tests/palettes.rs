macro_rules! palette {
    ($($name:ident: $colour:expr => $token:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!($colour, token($token));
        }
    )*};
}

pub(super) use palette;
