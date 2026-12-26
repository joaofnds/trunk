use super::*;
use crate::updates::fixture::PersistenceFixture;
use crate::updates::{Phase, allow_exit, ready, status};

#[test]
fn startup_keeps_the_record_and_blocks_work_when_preferences_are_corrupt() {
    let fixture = PersistenceFixture::after_installing("0.1.0");
    let installing = fixture.installing();
    std::fs::write(fixture.path("trunk-prefs.json"), "{broken").unwrap();

    initialize(fixture.app.handle());

    assert_eq!(status(fixture.app.handle()).phase, Phase::Recovery);
    assert!(!fixture.ordinary_work_is_allowed());
    assert!(ready(fixture.app.handle()).is_err());
    assert_eq!(fixture.installing(), installing);
    assert_eq!(
        std::fs::read(fixture.path("trunk-prefs.json")).unwrap(),
        b"{broken"
    );
}

#[test]
fn startup_keeps_the_record_and_blocks_work_when_reviews_are_corrupt() {
    let fixture = PersistenceFixture::after_installing("0.1.0");
    let installing = fixture.installing();
    std::fs::write(fixture.path("reviews.db"), "broken review data").unwrap();

    initialize(fixture.app.handle());

    assert_eq!(status(fixture.app.handle()).phase, Phase::Recovery);
    assert!(!fixture.ordinary_work_is_allowed());
    assert!(ready(fixture.app.handle()).is_err());
    assert_eq!(fixture.installing(), installing);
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

#[test]
fn a_launch_held_for_recovery_can_still_quit() {
    let fixture = PersistenceFixture::after_installing("0.1.0");
    std::fs::write(fixture.path("trunk-prefs.json"), "{broken").unwrap();

    initialize(fixture.app.handle());

    assert!(allow_exit(fixture.app.handle()));
}
