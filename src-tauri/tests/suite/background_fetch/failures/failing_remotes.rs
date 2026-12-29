use super::FIRST_FETCH_MS;
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

pub(super) fn opened(fixture: &RemoteFixture) -> Harness {
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    harness.set_time_ms(FIRST_FETCH_MS);

    harness
}

pub(super) fn clone_with_a_missing_remote() -> RemoteFixture {
    let fixture = RemoteFixture::new();
    fixture.add_missing_remote("z-failed");

    fixture
}
