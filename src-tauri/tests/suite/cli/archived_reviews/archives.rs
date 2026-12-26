use crate::cli::fixtures::reviewed::Reviewed;

pub(super) fn archived() -> Reviewed {
    let repo = Reviewed::new();
    repo.archive();

    repo
}
