use tauri::Manager;
use trunk_git::error::Code;
use trunk_lib::activity::ActivityState;

use crate::background_fetch::fixtures::blocked_fetch::BlockedFetch;
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

fn prepare_an_update(harness: &Harness) -> Result<(), Code> {
    let activity = harness.app().state::<ActivityState>();
    let token = activity.begin_prepare().map_err(|refused| refused.code)?;
    activity.cancel_prepare(&token).unwrap();
    Ok(())
}

mod while_git_waits_on_a_remote {
    use super::*;

    #[test]
    fn the_fetch_holds_off_an_app_update() {
        let blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());

        assert_eq!(prepare_an_update(&blocked.harness), Err(Code::UpdateBusy));
    }

    #[test]
    fn another_background_fetch_of_the_repository_is_skipped() {
        let blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());

        let second = blocked.harness.fetch(blocked.fixture.clone.path());

        assert!(blocked.holds_the_repository());
        assert_eq!(second["outcome"], "skipped_busy");
    }

    #[test]
    fn a_background_fetch_of_another_repository_is_skipped() {
        let other = RemoteFixture::new();
        let mut blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());
        blocked.harness.open(other.clone.path());

        let second = blocked.harness.fetch(other.clone.path());

        assert_eq!(second["outcome"], "skipped_busy");
    }

    #[test]
    fn cancelling_ends_git_and_what_it_started() {
        let mut blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());

        let report = blocked.cancel();

        assert_eq!(report["outcome"], "cancelled");
        assert_eq!(report["remotes"][0]["outcome"], "cancelled");
        assert!(!blocked.holds_the_repository());
        assert_eq!(prepare_an_update(&blocked.harness), Ok(()));
    }

    #[test]
    fn cancelling_leaves_the_remotes_after_it_unchecked() {
        let fixture = RemoteFixture::new();
        fixture.clone().remote_delete("origin").unwrap();
        fixture.add_remote("aaa");
        fixture.add_remote("blocked");
        fixture.add_remote("zzz");
        let mut blocked = BlockedFetch::at_a_remote(fixture);

        let report = blocked.cancel();

        let checked: Vec<_> = report["remotes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|remote| &remote["remote"])
            .collect();
        assert_eq!(checked, ["aaa", "blocked"]);
    }

    #[test]
    fn the_fetch_after_a_cancelled_one_checks_every_remote_again() {
        let mut blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());
        blocked.cancel();
        blocked.fixture.clone().remote_delete("blocked").unwrap();

        let next = blocked.harness.fetch(blocked.fixture.clone.path());

        assert_eq!(
            next["outcome"], "changed",
            "removing the blocked remote changes the captured fetch mappings"
        );
        assert_eq!(next["remotes"][0]["outcome"], "unchanged");
        assert!(next["remotes"][0]["last_success_ms"].is_u64());
    }
}

mod while_git_writes_branches {
    use std::thread;

    use serde_json::json;

    use super::*;
    use crate::background_fetch::fixtures::piped_log::PipedLog;
    use crate::common::application::invoke;

    #[test]
    fn closing_the_repository_leaves_no_branch_locked() {
        let fixture = RemoteFixture::new();
        fixture.advance_main();
        fixture.move_other_to_main();
        let first = PipedLog::of(&fixture.clone(), "main");
        let _second = PipedLog::of(&fixture.clone(), "other");
        let mut harness = Harness::setup();
        harness.open(fixture.clone.path());
        let caller = harness.caller();
        let request = json!({ "path": fixture.path(), "intervalMs": 60_000 });
        let fetching = thread::spawn(move || invoke(&caller, "git_fetch_background", request));
        first.wait_until_written();

        harness.close(fixture.clone.path());

        let report = fetching.join().unwrap().unwrap();
        assert_eq!(report["outcome"], "cancelled");
        assert_eq!(fixture.locked_branches(), [] as [String; 0]);
    }
}

mod when_the_repository_is_closed_and_opened_again {
    use trunk_lib::state::PublishedGraphs;

    use super::*;
    use crate::background_fetch::fixtures::graph::head_oid;
    use crate::background_fetch::fixtures::remotes::remote_outcome;

    #[test]
    fn the_blocked_fetch_ends_without_a_rebuild() {
        let mut blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());

        let report = blocked.reopen_repository();

        assert_eq!(report["outcome"], "cancelled");
        assert_eq!(report["graph_rebuilds"], 0);
    }

    #[test]
    fn the_blocked_fetch_publishes_nothing_into_the_new_session() {
        let mut blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());
        let path = blocked.path().clone();
        let session = |blocked: &BlockedFetch| {
            let cache = blocked.harness.app().state::<PublishedGraphs>();
            cache.session_id(&path).unwrap()
        };
        let closed = session(&blocked);

        blocked.reopen_repository();

        let graph = blocked.harness.graph(blocked.fixture.clone.path());
        assert_ne!(session(&blocked), closed);
        assert_eq!(blocked.harness.changes(), []);
        assert_eq!(head_oid(&graph), blocked.fixture.root.to_string());
    }

    #[test]
    fn the_new_session_checks_the_remotes_itself() {
        let mut blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());
        blocked.reopen_repository();
        blocked.fixture.clone().remote_delete("blocked").unwrap();

        let checked = blocked.harness.fetch(blocked.fixture.clone.path());

        let origin = remote_outcome(&checked, "origin");
        assert_eq!(origin["outcome"], "unchanged");
        assert!(origin["last_success_ms"].is_u64());
    }
}
