use crate::test_repo::builder::steps::BuildStep;

pub(super) fn write_a_txt(content: &str) -> BuildStep {
    BuildStep::WriteFile {
        path: "a.txt".to_owned(),
        content: content.as_bytes().to_vec(),
    }
}
