macro_rules! refused {
    ($($name:ident: $home:expr, $data:expr => $why:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let refusal = Folders::try_from(Named {
                    home: $home.into(),
                    data: $data.into(),
                })
                .unwrap_err();

                assert_eq!(refusal, $why);
            }
        )*
    };
}

pub(super) use refused;
