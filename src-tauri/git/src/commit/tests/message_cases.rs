macro_rules! blank_line_cases {
    ($($name:ident: $message:expr,)*) => {$(
        #[test]
        fn $name() {
            let read = read_message($message);

            assert_eq!(read.summary, "subject");
            assert_eq!(read.body.as_deref(), Some("body line"));
        }
    )*};
}

macro_rules! not_utf_8_cases {
        ($($name:ident: $field:expr => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let read = read_raw(&RawCommit {
                    author: b"Caf\xe9 <caf\xe9@example.invalid>",
                    encoding: None,
                    message: b"caf\xe9 subject\n\ncaf\xe9 body\n",
                });

                assert_eq!($field(&read), $expected);
            }
        )*};
    }

pub(super) use {blank_line_cases, not_utf_8_cases};
