use super::{End, Hunk, LineRange, map_line, overlaps};

const TWO_AND_THREE: LineRange = LineRange { start: 2, end: 3 };

const fn hunk(old_start: u32, old_lines: u32, new_start: u32, new_lines: u32) -> Hunk {
    Hunk {
        old_start,
        old_lines,
        new_start,
        new_lines,
    }
}

#[test]
fn a_line_below_an_insertion_shifts_down_by_the_inserted_lines() {
    assert_eq!(map_line(&[hunk(0, 0, 1, 2)], 4, End::Start), 6);
}

#[test]
fn a_line_above_a_change_keeps_its_number() {
    assert_eq!(map_line(&[hunk(7, 1, 7, 3)], 4, End::Start), 4);
}

#[test]
fn a_deleted_line_lands_on_the_line_after_the_gap() {
    assert_eq!(map_line(&[hunk(3, 2, 2, 0)], 4, End::Start), 3);
}

#[test]
fn each_end_of_a_partly_changed_range_maps_on_its_own() {
    let hunks = [hunk(4, 1, 4, 2)];

    let range = (
        map_line(&hunks, 2, End::Start),
        map_line(&hunks, 5, End::End),
    );

    assert_eq!(range, (2, 6));
}

#[test]
fn the_end_of_a_range_inside_a_replacement_takes_the_replacements_last_line() {
    assert_eq!(map_line(&[hunk(4, 1, 4, 3)], 4, End::End), 6);
}

#[test]
fn an_insertion_between_two_lines_of_the_range_changes_its_code() {
    assert!(overlaps(&hunk(2, 0, 3, 1), TWO_AND_THREE));
}

#[test]
fn an_insertion_at_either_boundary_leaves_its_code_unchanged() {
    assert!(!overlaps(&hunk(1, 0, 2, 1), TWO_AND_THREE));
    assert!(!overlaps(&hunk(3, 0, 4, 1), TWO_AND_THREE));
}

#[test]
fn a_hunk_touching_one_line_of_the_range_changes_its_code() {
    assert!(overlaps(&hunk(3, 1, 3, 1), TWO_AND_THREE));
}
