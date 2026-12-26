macro_rules! flush_cases {
    ($($name:ident: $command:literal,)*) => {$(
        #[test]
        fn $name() {
            let state = ActivityState::default();
            let permit = state.begin_prepare().unwrap();

            assert!(state.command_with(&permit, $command).is_ok());
        }
    )*};
}

pub(super) use flush_cases;
