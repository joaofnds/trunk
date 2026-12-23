use trunk_git::calendar::CivilDate;

/// The ISO date in UTC the review was opened, e.g. `Review 2026-08-12`. The short id
/// stays out of it, since every place that shows a title prints the id beside it.
pub(super) fn default_title(now: i64) -> String {
    let CivilDate { year, month, day } = CivilDate::days_after_epoch(now.div_euclid(86_400));

    format!("Review {year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests;
