use super::*;
use crate::updates::fixture::PersistenceFixture;
use crate::updates::{initialize, status};

#[test]
fn readiness_requires_same_lane_and_at_least_the_expected_stable_version() {
    let intent = Intent {
        from_version: "1.0.0".into(),
        to_version: "2.0.0".into(),
        target: "darwin-aarch64".into(),
        artifact_sha256: "fixture".into(),
    };
    assert!(matches_intent("2.0.0", Some("darwin-aarch64"), &intent));
    assert!(matches_intent("2.1.0", Some("darwin-aarch64"), &intent));
    for (version, target) in [
        ("1.0.0", Some("darwin-aarch64")),
        ("2.0.0", Some("darwin-x86_64")),
        ("2.0.0", None),
        ("2.1.0-beta", Some("darwin-aarch64")),
    ] {
        assert!(!matches_intent(version, target, &intent));
    }
}

#[test]
fn readiness_preserves_intent_and_blocks_work_when_preferences_corrupt_after_startup() {
    let fixture = PersistenceFixture::with_intent();
    let intent = fixture.intent();
    initialize(fixture.app.handle());
    assert!(fixture.ordinary_work_is_allowed());
    std::fs::write(fixture.path("trunk-prefs.json"), "{broken").unwrap();

    let result = ready(fixture.app.handle());

    assert_eq!(
        result.err().map(|error| error.message).as_deref(),
        Some("Saved preferences could not be verified")
    );
    assert_eq!(status(fixture.app.handle()).phase, Phase::Recovery);
    assert!(!fixture.ordinary_work_is_allowed());
    assert_eq!(fixture.intent(), intent);
    assert_eq!(
        std::fs::read(fixture.path("trunk-prefs.json")).unwrap(),
        b"{broken"
    );
}

#[test]
fn readiness_preserves_intent_and_blocks_work_when_reviews_corrupt_after_startup() {
    let fixture = PersistenceFixture::with_intent();
    let intent = fixture.intent();
    initialize(fixture.app.handle());
    assert!(fixture.ordinary_work_is_allowed());
    std::fs::write(fixture.path("reviews.db"), "broken review data").unwrap();

    let result = ready(fixture.app.handle());

    assert_eq!(
        result.err().map(|error| error.message).as_deref(),
        Some("The saved review database could not be verified")
    );
    assert_eq!(status(fixture.app.handle()).phase, Phase::Recovery);
    assert!(!fixture.ordinary_work_is_allowed());
    assert_eq!(fixture.intent(), intent);
    assert_eq!(
        std::fs::read(fixture.path("reviews.db")).unwrap(),
        b"broken review data"
    );
    assert!(!fixture.path("reviews.db.corrupt").exists());
}
