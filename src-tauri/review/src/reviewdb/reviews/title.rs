/// The ISO date the review was opened, e.g. `Review 2026-08-12`. The short id
/// stays out of it, since every place that shows a title prints the id beside it.
pub(super) fn default_title(now: i64) -> String {
    format!("Review {}", iso_date(now))
}

/// The civil date of a unix timestamp, UTC. Hinnant's `civil_from_days`, which
/// is the whole of what the default title needs, and no reason to take a date
/// dependency.
fn iso_date(unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;

    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests;
