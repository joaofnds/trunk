use tokio_tungstenite::tungstenite;

use crate::machines::reach::dial::refused;
use crate::machines::reach::failure::Failure;

pub(super) fn refused_answering(status: u16) -> Failure {
    let response = tungstenite::http::Response::builder()
        .status(status)
        .body(None)
        .unwrap();

    refused(&tungstenite::Error::Http(Box::new(response)))
}

pub(super) fn answered(status: u16) -> String {
    refused_answering(status).why
}

macro_rules! answered_needing_a_change {
    ($($name:ident: $status:expr => $needs:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let failure = refused_answering($status);

                assert_eq!(failure.needs_a_change, $needs);
            }
        )*
    };
}

macro_rules! answered_as {
    ($($name:ident: $status:expr => $reason:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let failure = refused_answering($status);

                assert_eq!(failure.reason, $reason);
            }
        )*
    };
}

pub(super) use {answered_as, answered_needing_a_change};
