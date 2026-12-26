use crate::markdown::tests::fixtures::{ChangedBlock, changed};

pub(super) fn one_cell_edited() -> ChangedBlock {
    changed(
        "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |",
        "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 99 |",
    )
}
