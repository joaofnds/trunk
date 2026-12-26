mod stand_ins;

use stand_ins::StandIns;

#[test]
fn trunk_opens_again_once_the_old_copy_has_ended() {
    let mac = StandIns::with_the_old_copy_running_for(2);

    let relaunched = mac.relaunch(100);

    assert_eq!(
        relaunched.opened,
        "-n Trunk.app, old copy ended, still listed: 0\n"
    );
}

#[test]
fn trunk_opens_again_once_the_old_copy_is_no_longer_listed() {
    let mac = StandIns::with_the_old_copy_running_for(1).listing_it_for(2);

    let relaunched = mac.relaunch(100);

    assert_eq!(
        relaunched.opened,
        "-n Trunk.app, old copy ended, still listed: 0\n"
    );
}

#[test]
fn an_old_copy_slow_to_end_is_waited_for_past_the_last_lookup() {
    let mac = StandIns::with_the_old_copy_running_for(4);

    let relaunched = mac.relaunch(2);

    assert_eq!(
        relaunched.opened,
        "-n Trunk.app, old copy ended, still listed: 0\n"
    );
}

#[test]
fn trunk_opens_again_when_the_ended_copy_stays_listed() {
    let mac = StandIns::with_the_old_copy_running_for(1).listing_it_for(5);

    let relaunched = mac.relaunch(2);

    assert_eq!(
        relaunched.opened,
        "-n Trunk.app, old copy ended, still listed: 3\n"
    );
}

#[test]
fn trunk_starts_on_its_own_when_launch_services_cannot_open_it() {
    let mac = StandIns::with_the_old_copy_running_for(1).failing_to_open();

    let relaunched = mac.relaunch(100);

    assert_eq!(relaunched.opened, "started on its own\n");
}

/// macOS ends what is left of an app's process group when the app ends.
#[test]
fn the_wait_outlives_the_old_copys_process_group() {
    let mac = StandIns::with_the_old_copy_running_for(1);

    let relaunched = mac.relaunch(100);

    assert!(relaunched.in_a_group_of_its_own);
}
