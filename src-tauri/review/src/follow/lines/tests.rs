use std::ops::Range;

use trunk_git::changed_run::ChangedRun;

use super::{End, LineRange, map_line, overlaps};

const TWO_AND_THREE: LineRange = LineRange { start: 2, end: 3 };

const fn run(old_lines: Range<u32>, new_lines: Range<u32>) -> ChangedRun {
    ChangedRun {
        old_lines,
        new_lines,
    }
}

#[test]
fn a_line_below_an_insertion_shifts_down_by_the_inserted_lines() {
    assert_eq!(map_line(&[run(1..1, 1..3)], 4, End::Start), 6);
}

#[test]
fn a_line_above_a_change_keeps_its_number() {
    assert_eq!(map_line(&[run(7..8, 7..10)], 4, End::Start), 4);
}

#[test]
fn a_deleted_line_lands_on_the_line_after_the_gap() {
    assert_eq!(map_line(&[run(3..5, 3..3)], 4, End::Start), 3);
}

#[test]
fn each_end_of_a_partly_changed_range_maps_on_its_own() {
    let runs = [run(4..5, 4..6)];

    let range = (map_line(&runs, 2, End::Start), map_line(&runs, 5, End::End));

    assert_eq!(range, (2, 6));
}

#[test]
fn the_end_of_a_range_inside_a_replacement_takes_the_replacements_last_line() {
    assert_eq!(map_line(&[run(4..5, 4..7)], 4, End::End), 6);
}

#[test]
fn an_insertion_between_two_lines_of_the_range_changes_its_code() {
    assert!(overlaps(&run(3..3, 3..4), TWO_AND_THREE));
}

#[test]
fn an_insertion_at_either_boundary_leaves_its_code_unchanged() {
    assert!(!overlaps(&run(2..2, 2..3), TWO_AND_THREE));
    assert!(!overlaps(&run(4..4, 4..5), TWO_AND_THREE));
}

#[test]
fn a_run_touching_one_line_of_the_range_changes_its_code() {
    assert!(overlaps(&run(3..4, 3..4), TWO_AND_THREE));
}
