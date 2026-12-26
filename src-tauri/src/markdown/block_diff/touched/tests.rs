mod counterparts;

use counterparts::counterparts_of;

#[test]
fn a_block_edited_on_one_side_only_is_still_its_counterpart_on_the_other() {
    let before = "# Title\n\npara\n\n- one\n- two\n\ntail";
    let after = "# Title\n\npara\n\n- one\n- inserted\n- two\n\ntail";

    assert_eq!(
        counterparts_of(before, after),
        vec![(0, 0), (1, 1), (2, 2), (3, 3)]
    );
}

#[test]
fn a_wholly_new_block_has_no_counterpart() {
    let before = "# Title\n\npara\n\ntail";
    let after = "# Title\n\npara\n\nnew para\n\ntail";

    assert_eq!(counterparts_of(before, after), vec![(0, 0), (1, 1), (2, 3)]);
}
