use super::*;

#[test]
fn renders_the_civil_date_of_a_timestamp() {
    assert_eq!(iso_date(1_755_000_000), "2025-08-12");
    assert_eq!(iso_date(0), "1970-01-01");
    assert_eq!(iso_date(951_782_400), "2000-02-29", "a leap day");
}

#[test]
fn the_default_title_carries_the_date_alone() {
    assert_eq!(default_title(1_755_000_000), "Review 2025-08-12");
}
