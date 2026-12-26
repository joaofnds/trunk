macro_rules! state_may_pass {
    ($($name:ident: $state:expr => $passes:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut printed =
                    status(&json!({ "UserID": 7, "DNSName": "delta.tail1234.ts.net." }));
                printed["BackendState"] = json!($state);

                let failure = read(&printed).unwrap_err();

                assert_eq!(failure.may_pass(), $passes);
            }
        )*
    };
}

pub(super) use state_may_pass;
