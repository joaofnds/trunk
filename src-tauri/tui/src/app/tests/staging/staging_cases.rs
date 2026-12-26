macro_rules! staging_cases {
    ($($name:ident: $app:expr, [$($move:expr),*], $action:expr => $job:expr,)*) => {$(
        #[test]
        fn $name() {
            let mut app = $app;
            $(app.apply($move, 10);)*

            let job = app.apply($action, 10);

            assert_eq!(job, $job);
        }
    )*};
}

pub(super) use staging_cases;
