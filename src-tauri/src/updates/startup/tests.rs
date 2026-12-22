use super::*;
use crate::updates::fixture::PersistenceFixture;
use crate::updates::{ready, status};

#[test]
fn startup_preserves_intent_and_blocks_work_when_preferences_are_corrupt() {
    let fixture = PersistenceFixture::with_intent();
    let intent = fixture.intent();
    std::fs::write(fixture.path("trunk-prefs.json"), "{broken").unwrap();

    initialize(fixture.app.handle());

    assert_eq!(status(fixture.app.handle()).phase, Phase::Recovery);
    assert!(!fixture.ordinary_work_is_allowed());
    assert!(ready(fixture.app.handle()).is_err());
    assert_eq!(fixture.intent(), intent);
    assert_eq!(
        std::fs::read(fixture.path("trunk-prefs.json")).unwrap(),
        b"{broken"
    );
}

#[test]
fn startup_preserves_intent_and_blocks_work_when_reviews_are_corrupt() {
    let fixture = PersistenceFixture::with_intent();
    let intent = fixture.intent();
    std::fs::write(fixture.path("reviews.db"), "broken review data").unwrap();

    initialize(fixture.app.handle());

    assert_eq!(status(fixture.app.handle()).phase, Phase::Recovery);
    assert!(!fixture.ordinary_work_is_allowed());
    assert!(ready(fixture.app.handle()).is_err());
    assert_eq!(fixture.intent(), intent);
    assert_eq!(
        std::fs::read(fixture.path("reviews.db")).unwrap(),
        b"broken review data"
    );
    assert!(!fixture.path("reviews.db.corrupt").exists());
}

#[test]
fn malformed_updater_state_preserves_the_record_and_leaves_ordinary_work_usable() {
    let fixture = PersistenceFixture::new();
    std::fs::write(fixture.path("trunk-updater.json"), "{broken").unwrap();

    initialize(fixture.app.handle());

    assert_eq!(status(fixture.app.handle()).phase, Phase::Manual);
    assert!(fixture.ordinary_work_is_allowed());
    assert_eq!(ready(fixture.app.handle()).unwrap().phase, Phase::Manual);
    assert_eq!(
        std::fs::read(fixture.path("trunk-updater.json")).unwrap(),
        b"{broken"
    );
}
