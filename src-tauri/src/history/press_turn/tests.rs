use super::*;
use tokio::sync::oneshot;

fn press(doing: &'static str) -> Press {
    Press {
        doing,
        timed_out: Code::FileHistoryTimeout,
    }
}

async fn order_of_ends(first: &str, second: &str) -> Vec<&'static str> {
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

#[tokio::test]
async fn a_press_waits_for_the_one_before_it_on_its_repository() {
    assert_eq!(
        order_of_ends("/repos/one", "/repos/one").await,
        ["first", "second"]
    );
}

#[tokio::test]
async fn a_press_waits_for_none_on_another_repository() {
    assert_eq!(
        order_of_ends("/repos/two", "/repos/three").await,
        ["second", "first"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_press_past_its_deadline_is_stopped() {
    let stopped: Result<(), TrunkError> = in_turn(
        Path::new("/repos/four"),
        press("Following these lines"),
        std::future::pending(),
    )
    .await;

    let error = stopped.unwrap_err();
    assert_eq!(error.code, Code::FileHistoryTimeout);
    assert_eq!(
        error.message,
        "Following these lines ran past 30 seconds and was stopped."
    );
}
