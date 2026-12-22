use super::*;
use crate::machines::reach::failure::could_not_be_reached;

#[test]
fn a_stream_reads_each_message_in_turn_and_ends_when_they_do() {
    let (arrived, arriving) = mpsc::channel();
    arrived.send(Ok(b"ab".to_vec())).unwrap();
    arrived.send(Ok(Vec::new())).unwrap();
    arrived.send(Ok(b"c\n".to_vec())).unwrap();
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
fn a_stream_whose_machine_could_not_be_reached_reads_why() {
    let (arrived, arriving) = mpsc::channel();
    arrived.send(Err(could_not_be_reached())).unwrap();
    let mut stream = Arriving {
        arriving,
        unread: Cursor::default(),
    };

    let failure = stream.read(&mut [0; 8]).unwrap_err();

    assert_eq!(failure.to_string(), "it could not be reached");
}
