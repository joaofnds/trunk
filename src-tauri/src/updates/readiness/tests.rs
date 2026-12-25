use super::*;
use crate::updates::fixture::PersistenceFixture;
use crate::updates::{initialize, status};

mod an_intent_to_reach_2_0_0 {
    use super::*;

    fn is_met_by(version: &str, target: Option<&str>) -> bool {
        matches_intent(
            version,
            target,
            &Intent {
                from_version: "1.0.0".into(),
                to_version: "2.0.0".into(),
                target: "darwin-aarch64".into(),
                artifact_sha256: "fixture".into(),
            },
        )
    }

    #[test]
    fn is_met_by_that_version() {
        assert!(is_met_by("2.0.0", Some("darwin-aarch64")));
    }

    #[test]
    fn is_met_by_a_later_version() {
        assert!(is_met_by("2.1.0", Some("darwin-aarch64")));
    }

    #[test]
    fn is_not_met_by_the_version_it_started_from() {
        assert!(!is_met_by("1.0.0", Some("darwin-aarch64")));
    }

    #[test]
    fn is_not_met_by_another_target() {
        assert!(!is_met_by("2.0.0", Some("darwin-x86_64")));
    }

    #[test]
    fn is_not_met_by_an_unknown_target() {
        assert!(!is_met_by("2.0.0", None));
    }

    #[test]
    fn is_not_met_by_a_prerelease() {
        assert!(!is_met_by("2.1.0-beta", Some("darwin-aarch64")));
    }
}

#[test]
fn readiness_preserves_intent_and_blocks_work_when_preferences_corrupt_after_startup() {
    let fixture = PersistenceFixture::with_intent();
    let intent = fixture.intent();
    initialize(fixture.app.handle());
    assert!(fixture.ordinary_work_is_allowed());
    std::fs::write(fixture.path("trunk-prefs.json"), "{broken").unwrap();
    let why = serde_json::from_str::<serde_json::Value>("{broken").unwrap_err();

    let result = ready(fixture.app.handle());

    assert_eq!(
        result.err().map(|error| error.message),
        Some(format!("Saved preferences could not be verified: {why}"))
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
    let why = trunk_review::reviewdb::verify_readable(fixture.path("reviews.db").parent().unwrap())
        .unwrap_err();

    let result = ready(fixture.app.handle());

    assert_eq!(
        result.err().map(|error| error.message),
        Some(format!(
            "The saved review database could not be verified: {why}"
        ))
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
