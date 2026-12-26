use crate::markdown::tests::fixtures::{ChangedBlock, changed, list_doc};

pub(super) fn numbers(range: std::ops::RangeInclusive<usize>) -> Vec<usize> {
    range.collect()
}

pub(super) fn notes(html: &str) -> usize {
    html.matches("rendered-fold-note").count()
}

pub(super) fn with_the_tenth_item_edited() -> ChangedBlock {
    changed(&list_doc(20, 10, "old"), &list_doc(20, 10, "new"))
}
