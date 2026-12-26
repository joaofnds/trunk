mod configurations;

use super::*;
use configurations::declared_identifiers;

#[test]
fn accepts_every_identifier_a_tracked_config_declares() {
    let declared = declared_identifiers();

    let refused: Vec<_> = declared
        .iter()
        .filter(|(_, identifier)| refuse_unknown(identifier).is_err())
        .collect();

    assert_eq!(declared.len(), 3, "got {declared:?}");
    assert!(refused.is_empty(), "refused {refused:?}");
}

#[test]
fn refuses_an_identifier_no_config_declares() {
    assert!(refuse_unknown("com.joaofnds.trunk.observe").is_err());
}
