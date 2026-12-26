macro_rules! search_cases {
    ($($name:ident: [$($before:expr),*], $query:expr, [$($after:expr),*] => $row:expr,)*) => {$(
        #[test]
        fn $name() {
            let mut app = search_app();
            $(app.apply($before, 10);)*

            search(&mut app, $query);
            $(app.apply($after, 10);)*

            assert_eq!(app.graph.row(), $row);
        }
    )*};
}

macro_rules! prompt_cases {
    ($($name:ident: [$($action:expr),*] => $prompt:expr,)*) => {$(
        #[test]
        fn $name() {
            let mut app = search_app();

            $(app.apply($action, 10);)*

            assert_eq!(app.prompt(), $prompt);
        }
    )*};
}

macro_rules! outside_the_graph_cases {
    ($($name:ident: $action:expr,)*) => {$(
        #[test]
        fn $name() {
            let mut app = search_app();
            search(&mut app, "fix");
            app.apply(Action::FocusRight, 10);

            app.apply($action, 10);

            assert_eq!(app.graph.row(), 1);
        }
    )*};
}

pub(super) use {outside_the_graph_cases, prompt_cases, search_cases};
