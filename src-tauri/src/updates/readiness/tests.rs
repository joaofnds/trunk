use super::*;
use crate::updates::fixture::PersistenceFixture;
use crate::updates::{Phase, initialize, status};

mod a_launch_whose_saved_data_opens {
    use super::*;

    fn message_after_installing(version: &str) -> Option<String> {
        let fixture = PersistenceFixture::after_installing(version);
        initialize(fixture.app.handle());

        let status = ready(fixture.app.handle()).unwrap();

        assert_eq!(status.phase, Phase::Manual);
        assert_eq!(fixture.installing(), None);
        status.message
    }

    #[test]
    fn confirms_the_version_the_update_set_out_to_install() {
        assert_eq!(
            message_after_installing("0.1.0").as_deref(),
            Some("Trunk was updated to 0.1.0")
        );
    }

    #[test]
    fn confirms_a_later_version_installed_by_hand() {
        assert_eq!(
            message_after_installing("0.0.9").as_deref(),
            Some("Trunk was updated to 0.1.0")
        );
    }

    #[test]
    fn says_so_when_the_old_version_is_the_one_running() {
        assert_eq!(
            message_after_installing("2.0.0").as_deref(),
            Some("Trunk 2.0.0 is not installed. This is version 0.1.0.")
        );
    }
}

#[test]
fn readiness_keeps_the_record_and_blocks_work_when_preferences_corrupt_after_startup() {
    let fixture = PersistenceFixture::after_installing("0.1.0");
    let installing = fixture.installing();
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
    assert_eq!(fixture.installing(), installing);
    assert_eq!(
        std::fs::read(fixture.path("trunk-prefs.json")).unwrap(),
        b"{broken"
    );
}

#[test]
fn readiness_keeps_the_record_and_blocks_work_when_reviews_corrupt_after_startup() {
    let fixture = PersistenceFixture::after_installing("0.1.0");
    let installing = fixture.installing();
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
    assert_eq!(fixture.installing(), installing);
    assert_eq!(
        std::fs::read(fixture.path("reviews.db")).unwrap(),
        b"broken review data"
    );
    assert!(!fixture.path("reviews.db.corrupt").exists());
}
