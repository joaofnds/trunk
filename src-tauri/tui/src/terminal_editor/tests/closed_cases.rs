macro_rules! closed_cases {
    ($($name:ident: $status:expr => $closed:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(how_it_closed($status), $closed);
        }
    )*};
}

pub(super) use closed_cases;
