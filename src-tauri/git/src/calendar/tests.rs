mod dates;

use dates::assert_falls_on;

#[test]
fn starts_at_the_epoch() {
    assert_falls_on(0, (1970, 1, 1));
}

#[test]
fn counts_back_from_the_epoch() {
    assert_falls_on(-1, (1969, 12, 31));
}

#[test]
fn ends_the_year_on_december_31() {
    assert_falls_on(20_453, (2025, 12, 31));
}

#[test]
fn has_a_leap_day_in_a_year_divisible_by_400() {
    assert_falls_on(11_016, (2000, 2, 29));
}

#[test]
fn has_a_leap_day_every_fourth_year() {
    assert_falls_on(19_782, (2024, 2, 29));
}

#[test]
fn has_no_leap_day_in_a_century_not_divisible_by_400() {
    assert_falls_on(47_541, (2100, 3, 1));
}
