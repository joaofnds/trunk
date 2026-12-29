macro_rules! finds {
    ($($name:ident: $body:literal gives $lines:expr;)*) => {$(
        #[test]
        fn $name() {
            let source = format!("fn save() -> A {{\n{}\n}}", $body);

            assert_eq!(crowded_in(&source), $lines);
        }
    )*};
}

pub(super) use finds;
