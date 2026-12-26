macro_rules! choice_cases {
    ($($name:ident: $settings:expr => $chosen:expr,)*) => {$(
        #[test]
        fn $name() {
            let command = $settings.chosen().command(Path::new("/w/a.txt"), None);

            assert_eq!(arguments_of(&command)[2], $chosen);
        }
    )*};
}

macro_rules! line_cases {
    ($($name:ident: $editor:expr, $line:expr => $after_name:expr,)*) => {$(
        #[test]
        fn $name() {
            let settings = Settings { editor: Some($editor.into()), ..Settings::default() };

            let command = settings.chosen().command(Path::new("/w/a.txt"), $line);

            assert_eq!(arguments_of(&command)[3..], $after_name);
        }
    )*};
}

pub(super) use {choice_cases, line_cases};
