#[derive(Debug, Clone, Copy)]
pub(crate) struct Page {
    pub skip: u32,
    pub limit: u32,
}

impl Page {
    #[must_use]
    pub(crate) fn read_to(self) -> u64 {
        u64::from(self.skip) + u64::from(self.limit) + 1
    }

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
