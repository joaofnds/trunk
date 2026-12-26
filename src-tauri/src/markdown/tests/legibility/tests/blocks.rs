use crate::markdown::tests::fixtures::ChangedBlock;

pub(super) fn pair(before: &str, after: &str) -> ChangedBlock {
    ChangedBlock {
        before: before.into(),
        after: after.into(),
        ..ChangedBlock::default()
    }
}

pub(super) fn merged(before: &str, after: &str, merged: &str) -> ChangedBlock {
    ChangedBlock {
        merged: Some(merged.into()),
        ..pair(before, after)
    }
}

pub(super) fn folded_to(folded: &str) -> ChangedBlock {
    let full = r#"<ul><li class="md-added">a</li><li>b</li></ul>"#;

    ChangedBlock {
        folded: Some(folded.into()),
        has_tints: true,
        ..merged("<ul><li>b</li></ul>", full, full)
    }
}
