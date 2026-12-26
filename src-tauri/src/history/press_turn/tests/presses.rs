use std::path::Path;
use std::sync::Mutex;

use tokio::sync::oneshot;
use trunk_git::error::Code;

use crate::history::press_turn::{Press, in_turn};

pub(super) fn press(doing: &'static str) -> Press {
    Press {
        doing,
        timed_out: Code::FileHistoryTimeout,
    }
}

pub(super) async fn order_of_ends(first: &str, second: &str) -> Vec<&'static str> {
    let ends = Mutex::new(Vec::new());
    let (let_first_end, held) = oneshot::channel();

    let _ = tokio::join!(
        in_turn(Path::new(first), press("Waiting"), async {
            held.await.unwrap();
            ends.lock().unwrap().push("first");
            Ok(())
        }),
        in_turn(Path::new(second), press("Running"), async {
            ends.lock().unwrap().push("second");
            Ok(())
        }),
        async { let_first_end.send(()).unwrap() },
    );

    ends.into_inner().unwrap()
}
