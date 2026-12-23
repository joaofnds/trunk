use super::*;

#[test]
fn the_default_title_carries_the_date_alone() {
    assert_eq!(default_title(1_755_000_000), "Review 2025-08-12");
}

#[test]
fn a_month_and_a_day_of_one_digit_are_padded() {
    assert_eq!(default_title(0), "Review 1970-01-01");
}
