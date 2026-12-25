use trunk_git::calendar::CivilDate;

pub(super) fn default_title(now: i64) -> String {
    let CivilDate { year, month, day } = CivilDate::days_after_epoch(now.div_euclid(86_400));

    format!("Review {year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests;
