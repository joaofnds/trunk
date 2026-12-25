use std::io::Write;

use super::fixture::{Closed, Written};
use super::*;

/// What takes nothing written to it until the test lets it, as a stream to a
/// machine that has stopped reading does once it is full, and says when a write
/// to it has begun.
struct TakesNothing {
    begun: mpsc::Sender<()>,
    until: mpsc::Receiver<()>,
}

impl Write for TakesNothing {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.begun.send(());
        let _ = self.until.recv();

        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn whether_a_connection_has_ended_is_known_while_a_request_is_being_written_on_it() {
    let (begun, begins) = mpsc::channel();
    let (lets_go, until) = mpsc::channel();
    let taking_nothing = Link::over(TakesNothing { begun, until });
    let connection = Arc::new(Connection::over(taking_nothing, Value::Null, usize::MAX));
    let written_on = Arc::clone(&connection);
    let writing = std::thread::spawn(move || {
        written_on.send("get_status", Map::new(), Box::new(|_| {}));
    });
    begins.recv().unwrap();

    let ended = connection.has_ended();

    assert!(!ended);
    drop(lets_go);
    writing.join().unwrap();
}

#[test]
fn an_answer_that_arrives_while_a_request_is_being_written_reaches_its_request() {
    let (begun, begins) = mpsc::channel();
    let (lets_go, until) = mpsc::channel();
    let taking_nothing = Link::over(TakesNothing { begun, until });
    let connection = Arc::new(Connection::over(taking_nothing, Value::Null, usize::MAX));
    let written_on = Arc::clone(&connection);
    let (answered, answers) = mpsc::channel();
    let writing = std::thread::spawn(move || {
        written_on.send(
            "get_status",
            Map::new(),
            Box::new(move |answer| answered.send(answer).unwrap()),
        );
    });
    begins.recv().unwrap();

    deliver(
        &b"{\"id\":1,\"ok\":7}\n"[..],
        &connection.link,
        |_| {},
        &Heard::default(),
    );

    assert_eq!(answers.recv().unwrap(), Ok(json!(7)));
    drop(lets_go);
    writing.join().unwrap();
}

#[test]
fn an_open_is_recorded_before_its_write_can_block() {
    let written = Written::default();
    let connection = Connection::over(Link::over(written.clone()), Value::Null, usize::MAX);
    let mut before_open = None;

    connection.send_if("open_repo", &Map::new(), Box::new(|_| {}), || {
        before_open = Some(written.text());
        true
    });

    assert_eq!(before_open.as_deref(), Some(""));
}

#[test]
fn a_request_sent_after_the_connection_ended_is_rejected_where_it_is_sent() {
    let connection = Connection::over(Link::over(Written::default()), json!("ended"), usize::MAX);
    connection.link.end(&json!("ended"));
    let (answered, answers) = mpsc::channel();

    connection.send(
        "get_status",
        Map::new(),
        Box::new(move |answer| answered.send(answer).unwrap()),
    );
    drop(connection);

    assert_eq!(answers.recv(), Ok(Err(json!("ended"))));
}

#[test]
fn a_connection_a_request_cannot_be_written_on_has_ended() {
    let connection = Connection::over(Link::over(Closed), json!("ended"), usize::MAX);

    connection.send("get_status", Map::new(), Box::new(|_| {}));

    assert!(connection.has_ended());
}

#[test]
fn an_asset_request_exactly_at_the_byte_limit_is_sent() {
    let written = Written::default();
    let request = r#"{"asset":"trunk-asset://a.png","id":1}"#;
    let connection = Connection::over(Link::over(written.clone()), Value::Null, request.len());

    connection.request_asset("trunk-asset://a.png", Box::new(|_| {}));

    assert_eq!(written.text(), format!("{request}\n"));
}
