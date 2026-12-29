use crate::updates::fixture::PersistenceFixture;
use crate::updates::readiness::ready;
use crate::updates::{Phase, initialize};

pub(super) fn message_after_installing(version: &str) -> Option<String> {
    let fixture = PersistenceFixture::after_installing(version);
    initialize(fixture.app.handle());

    let status = ready(fixture.app.handle()).unwrap();

    assert_eq!(status.phase, Phase::Manual);
    assert_eq!(fixture.installing(), None);

    status.message
}
