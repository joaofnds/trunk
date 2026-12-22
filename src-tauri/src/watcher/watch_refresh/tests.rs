use std::sync::mpsc;

use super::*;

#[tokio::test]
async fn an_abandoned_full_refresh_requests_a_catch_up() {
    let (outbox, inbox) = mpsc::channel();
    let (refresh, ()) = tokio::join!(WatchRefresh::request(outbox), async {
        let Message::CoverPending(covered) = inbox.try_recv().unwrap() else {
            panic!("the watcher should receive a request to cover its pending batch");
        };
        covered.send(true).unwrap();
    });

    drop(refresh.unwrap());

    assert!(matches!(inbox.try_recv(), Ok(Message::CatchUp)));
}
