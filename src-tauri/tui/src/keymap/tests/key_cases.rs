macro_rules! key_cases {
    ($($name:ident: $key:expr => $action:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(action($key), $action);
        }
    )*};
}

macro_rules! prompt_key_cases {
    ($($name:ident: $key:expr => $action:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(prompt_action($key), $action);
        }
    )*};
}

pub(super) use {key_cases, prompt_key_cases};
