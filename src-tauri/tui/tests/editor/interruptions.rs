macro_rules! interrupted_editor_cases {
    ($($name:ident: $keys:expr,)*) => {$(
        #[test]
        fn $name() {
            let mut app = TerminalApp::setup(Editor::Tidy);
            app.open_the_file_in_the_editor();

            app.type_into_the_editor($keys);
            app.wait_for_the_terminal_back();
            app.quit();

            assert_eq!(app.ended_with(), ExitStatus::default());
        }
    )*};
}

pub(crate) use interrupted_editor_cases;
