use crate::markdown::tests::fixtures::{diff_rows, kinds};

pub(super) fn row_kinds(before: &str, after: &str) -> String {
    kinds(&diff_rows(before, after))
}
