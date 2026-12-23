use super::CivilDate;

fn assert_date(days: i64, (year, month, day): (i64, u8, u8)) {
    assert_eq!(
        CivilDate::days_after_epoch(days),
        CivilDate { year, month, day }
    );
}

#[test]
fn starts_at_the_epoch() {
    assert_date(0, (1970, 1, 1));
}

#[test]
fn counts_back_from_the_epoch() {
    assert_date(-1, (1969, 12, 31));
}

#[test]
fn ends_the_year_on_december_31() {
    assert_date(20_453, (2025, 12, 31));
}

#[test]
fn has_a_leap_day_in_a_year_divisible_by_400() {
    assert_date(11_016, (2000, 2, 29));
}

#[test]
fn has_a_leap_day_every_fourth_year() {
    assert_date(19_782, (2024, 2, 29));
}

#[test]
fn has_no_leap_day_in_a_century_not_divisible_by_400() {
    assert_date(47_541, (2100, 3, 1));
}
