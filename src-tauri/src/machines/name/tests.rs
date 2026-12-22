use super::*;

#[test]
fn a_name_is_written_the_way_it_is_read() {
    let name = Name {
        machine: "delta",
        path: "/Users/ada/code/trunk",
    };

    assert_eq!(name.to_string(), "tailnet://delta/Users/ada/code/trunk");
}

#[test]
fn a_name_holds_the_machine_and_the_path_on_it() {
    assert_eq!(
        Name::parse("tailnet://delta/Users/ada/code/trunk"),
        Some(Name {
            machine: "delta",
            path: "/Users/ada/code/trunk",
        })
    );
}

#[test]
fn a_path_on_this_machine_is_no_name() {
    assert_eq!(Name::parse("/Users/ada/code/trunk"), None);
}

#[test]
fn a_name_without_a_machine_is_no_name() {
    assert_eq!(Name::parse("tailnet:///Users/ada/code/trunk"), None);
}

#[test]
fn a_name_without_a_path_is_no_name() {
    assert_eq!(Name::parse("tailnet://delta"), None);
}
