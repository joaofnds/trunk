macro_rules! misanswers {
    ($($name:ident => $markup:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let answer = answered_with(&json!([{ "html": { "markup": $markup } }]));

                assert_eq!(code_of(answer), "machine_misanswered");
            }
        )*
    };
}

macro_rules! refusals {
    ($($name:ident: $refusal:expr => $code:expr, $message:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(rejected_with(&$refusal), rejection($code, $message));
            }
        )*
    };
}

macro_rules! drops_the_app_event {
    ($($name:ident => $event:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let link = Link::over(Written::default());
                let event = wire::event(wire::Event {
                    name: $event,
                    payload: "null",
                });
                let heard = Mutex::new(Vec::new());

                deliver(
                    format!("{event}\n").as_bytes(),
                    &link,
                    |reported| heard.lock().unwrap().push(reported),
                    &Heard::default(),
                );

                assert_eq!(heard.into_inner().unwrap(), []);
            }
        )*
    };
}

pub(super) use {drops_the_app_event, misanswers, refusals};
