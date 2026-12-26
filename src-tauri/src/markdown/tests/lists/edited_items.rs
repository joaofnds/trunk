use crate::markdown::tests::fixtures::{ChangedBlock, changed};

pub(super) fn unbolded() -> ChangedBlock {
    changed("- **x** item\n- keep", "- x item\n- keep")
}
