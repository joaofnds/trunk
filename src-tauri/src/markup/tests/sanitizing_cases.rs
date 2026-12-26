macro_rules! trunk_renders {
    ($($name:ident => $feature:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let rendered = trunk_rendered().to_string();

                assert!(rendered.contains($feature), "{rendered}");
            }
        )*
    };
}

macro_rules! draws_a_checkbox {
    ($($name:ident => $html:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let sanitized = Markup::sanitized($html);

                assert_eq!(&*sanitized, r#"<input type="checkbox">"#);
            }
        )*
    };
}

pub(super) use {draws_a_checkbox, trunk_renders};
