macro_rules! badge_cases {
    ($($name:ident: $status:expr => $letter:literal, $colour:expr,)*) => {$(
        #[test]
        fn $name() {
            let changes = Changes {
                files: vec![changed("zzz", None, $status)],
                ..Changes::default()
            };
            let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), changes)));

            let style = style_of(&mut app, concat!(" ", $letter, "  zzz"));

            assert_eq!(style.fg, Some($colour));
        }
    )*};
}

pub(super) use badge_cases;
