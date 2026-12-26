use crate::calendar::CivilDate;

pub(super) fn assert_falls_on(days: i64, (year, month, day): (i64, u8, u8)) {
    assert_eq!(
        CivilDate::days_after_epoch(days),
        CivilDate { year, month, day }
    );
}
