macro_rules! wip_files_footer_cases {
    ($($name:ident: $conflicted:expr, [$($move:expr),*] => $expected:expr,)*) => {$(
        #[test]
        fn $name() {
            let changes = uncommitted($conflicted);
            let mut app = wip_app(changes);
            app.apply(Action::FocusRight, 1);
            $(app.apply($move, 1);)*

            let hints = footer(&mut app);

            assert!(hints.starts_with($expected), "{hints:?}");
        }
    )*};
}

macro_rules! wip_diff_footer_cases {
    ($($name:ident: [$($move:expr),*], $changeset:expr => $expected:expr,)*) => {$(
        #[test]
        fn $name() {
            let mut app = wip_diff_app(&[$($move),*], $changeset);

            let hints = footer(&mut app);

            assert!(hints.starts_with($expected), "{hints:?}");
        }
    )*};
}

macro_rules! hint_key_cases {
    ($($name:ident: $app:expr,)*) => {$(
        #[test]
        fn $name() {
            let app = $app;

            let idle: Vec<String> = hints(&app)
                .into_iter()
                .flat_map(|(named, _)| named)
                .filter(|&&key| keymap::action(key).is_none())
                .map(|key| keys::spelt(std::slice::from_ref(key)))
                .collect();

            assert_eq!(idle, Vec::<String>::new());
        }
    )*};
}

pub(super) use {hint_key_cases, wip_diff_footer_cases, wip_files_footer_cases};
