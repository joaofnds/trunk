use super::*;
use crate::machines::Unreached;

#[test]
fn a_stream_reads_each_message_in_turn_and_ends_when_they_do() {
    let (arrived, arriving) = mpsc::channel();
    arrived.send(b"ab".to_vec()).unwrap();
    arrived.send(Vec::new()).unwrap();
    arrived.send(b"c\n".to_vec()).unwrap();
    drop(arrived);
    let mut stream = Arriving {
        arriving,
        unread: Cursor::default(),
    };

    let mut read = String::new();
    stream.read_to_string(&mut read).unwrap();

    assert_eq!(read, "abc\n");
}

#[test]
fn a_write_longer_than_a_message_carries_goes_in_messages_no_longer() {
    let (sent, sending) = mpsc::sync_channel(8);
    let mut departing = Departing(sent);

    departing
        .write_all(&vec![b'x'; 2 * MESSAGE_BYTES + 1])
        .unwrap();
    drop(departing);

    let lengths: Vec<usize> = sending.iter().map(|message| message.len()).collect();
    assert_eq!(lengths, [MESSAGE_BYTES, MESSAGE_BYTES, 1]);
}

#[test]
fn why_a_machine_was_not_reached_is_told_before_its_stream_ends() {
    let (told, telling) = mpsc::channel();
    let unreached = std::future::ready(Err(Failure::passing("it is asleep", Unreached::NoAnswer)));

    let mut carrier = carried(unreached, move |failure| told.send(failure).unwrap());

    let read = carrier.output.read(&mut [0; 8]).unwrap();
    assert_eq!(read, 0);
    assert_eq!(telling.try_recv().unwrap().why, "it is asleep");
}
