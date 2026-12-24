/// A page of a history, newest change first.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Page {
    /// How many of the newest changes an earlier page already showed.
    pub skip: u32,
    pub limit: u32,
}

impl Page {
    /// How many of the newest changes git reads to answer the page and say whether
    /// older ones stand behind it.
    #[must_use]
    pub(crate) fn read_to(self) -> u64 {
        u64::from(self.skip) + u64::from(self.limit) + 1
    }

    /// The page's part of `read`, the newest changes, and whether older ones stand
    /// behind it.
    #[must_use]
    pub(crate) fn of<T>(self, read: Vec<T>) -> (Vec<T>, bool) {
        let skip = usize::try_from(self.skip).unwrap_or(usize::MAX);
        let limit = usize::try_from(self.limit).unwrap_or(usize::MAX);
        let mut changes: Vec<T> = read.into_iter().skip(skip).collect();

        let more = changes.len() > limit;
        changes.truncate(limit);
        (changes, more)
    }
}

#[cfg(test)]
mod tests;
