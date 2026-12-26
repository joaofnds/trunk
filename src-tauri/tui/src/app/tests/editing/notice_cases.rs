macro_rules! edit_notice_cases {
    ($($name:ident: $notice:expr,)*) => {$(
        #[test]
        fn $name() {
            let read_failed = Notice::ReadFailed("locked".to_owned());
            let mut app = app();
            app.note(read_failed.clone());
            app.note($notice);

            app.apply(Action::Move(Motion::Down), 10);

            assert_eq!(app.notice(), Some(&read_failed));
        }
    )*};
}

pub(super) use edit_notice_cases;
