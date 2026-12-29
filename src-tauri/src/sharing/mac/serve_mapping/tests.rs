use trunk_git::error::Code;

use super::*;
use crate::sharing::agent::TARGET;

#[test]
fn a_port_serve_maps_to_trunks_listener_reads_as_its_target() {
    let printed = br#"{"TCP":{"443":{"HTTPS":true},"47801":{"HTTPS":true}},"Web":{"m5p.tail1234.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3773"}}},"m5p.tail1234.ts.net:47801":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:47811"}}}}}"#;

    assert_eq!(mapped_to(printed), Ok(Some(TARGET.to_owned())));
}

#[test]
fn a_port_serve_does_not_map_reads_as_none_whatever_else_it_maps() {
    let printed = br#"{"TCP":{"443":{"HTTPS":true}},"Web":{"m5p.tail1234.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3773"}}}}}"#;

    assert_eq!(mapped_to(printed), Ok(None));
    assert_eq!(mapped_to(b"{}"), Ok(None));
}

#[test]
fn a_serve_status_of_another_shape_is_not_understood() {
    let printed = br#"{"Web":{"m5p.tail1234.ts.net:47801":{"Handlers":[]}}}"#;

    let refusal = mapped_to(printed).unwrap_err();

    assert_eq!(refusal.code, Code::SharingUnanswered);
    assert!(
        refusal
            .message
            .starts_with("Tailscale said something Trunk does not understand about Serve: "),
        "{}",
        refusal.message
    );
}

#[test]
fn a_port_mapped_at_another_path_alone_reads_as_that_handler() {
    let printed = br#"{"Web":{"m5p.tail1234.ts.net:47801":{"Handlers":{"/x":{"Proxy":"http://127.0.0.1:9000"}}}}}"#;

    assert_eq!(
        mapped_to(printed),
        Ok(Some("/x → http://127.0.0.1:9000".to_owned()))
    );
}

#[test]
fn a_port_forwarded_as_tcp_reads_as_where_it_goes() {
    let printed = br#"{"TCP":{"47801":{"TCPForward":"127.0.0.1:22"}}}"#;

    assert_eq!(
        mapped_to(printed),
        Ok(Some("tcp://127.0.0.1:22".to_owned()))
    );
}

#[test]
fn a_port_mapped_to_files_reads_as_its_handlers() {
    let printed = br#"{"Web":{"m5p.tail1234.ts.net:47801":{"Handlers":{"/":{"Path":"/tmp"}}}}}"#;

    assert!(mapped_to(printed).unwrap().unwrap().contains("/tmp"));
}
