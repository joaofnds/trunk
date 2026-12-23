//! Dates on the calendar, which is all the review titles and the terminal app's
//! commit dates need, and no reason to take a date dependency.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilDate {
    pub year: i64,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
}

impl CivilDate {
    /// The date `days` after 1970-01-01, by Howard Hinnant's `civil_from_days`.
    #[must_use]
    pub fn days_after_epoch(days: i64) -> Self {
        let from_year_zero = days + 719_468;
        let era = from_year_zero.div_euclid(146_097);
        let day_of_era = from_year_zero.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let months_since_march = (5 * day_of_year + 2) / 153;

        let day = day_of_year - (153 * months_since_march + 2) / 5 + 1;
        let month = if months_since_march < 10 {
            months_since_march + 3
        } else {
            months_since_march - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);

        Self {
            year,
            month: within_a_month(month),
            day: within_a_month(day),
        }
    }
}

fn within_a_month(number: i64) -> u8 {
    u8::try_from(number).expect("a month is at most 12 and a day of the month at most 31")
}

#[cfg(test)]
mod tests;
