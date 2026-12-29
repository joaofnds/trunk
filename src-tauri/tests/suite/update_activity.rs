mod activity_leases;
mod executor_guard;

use std::path::{Path, PathBuf};

use trunk_git::error::Code;
use trunk_lib::activity::ActivityState;

use crate::commands::command_sites;
use crate::shipped_code::shipped_files;
use activity_leases::is_an_activity_lease;
use executor_guard::unowned_executors;

#[test]
fn active_work_defers_preparation() {
    let state = ActivityState::default();
    let work = state.acquire().unwrap();

    assert_eq!(state.begin_prepare().unwrap_err().code, Code::UpdateBusy);
    drop(work);
    assert!(state.begin_prepare().is_ok());
}

#[test]
fn every_command_outside_the_updater_holds_an_activity_lease() {
    let without_a_lease: Vec<String> = command_sites()
        .into_iter()
        .filter_map(|site| site.declared.ok())
        .filter(|command| !command.name.starts_with("updates_"))
        .filter(|command| !command.parameters.iter().any(is_an_activity_lease))
        .map(|command| command.name)
        .collect();

    assert_eq!(
        without_a_lease,
        Vec::<String>::new(),
        "an update waits for each command that holds an Activity, and would restart Trunk under these"
    );
}

/// The production files that start blocking work without a lease: the lease itself, the
/// updater that waits for every lease, reads an update may cut short, and the processes
/// that no window of this one waits on.
const STARTS_WORK_WITHOUT_A_LEASE: [&str; 16] = [
    "activity/lease.rs",
    "application.rs",
    "commands/updates/updates_abort.rs",
    "commands/updates/updates_cancel.rs",
    "commands/updates/updates_drained.rs",
    "commands/updates/updates_install.rs",
    "commands/updates/updates_prepare.rs",
    "commands/updates/updates_ready.rs",
    "commands/updates/updates_resume.rs",
    "commands/updates/updates_status.rs",
    "drive/instance.rs",
    "drive/requests.rs",
    "file_labels.rs",
    "machines/window.rs",
    "off_the_runtime.rs",
    "serve/session/reader.rs",
];

#[test]
fn only_the_named_files_start_blocking_work_without_a_lease() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut starting: Vec<_> = ["lib.rs", "main.rs"]
        .iter()
        .flat_map(|file| shipped_files(&root.join(file)))
        .filter(|path| !unowned_executors(&std::fs::read_to_string(path).unwrap()).is_empty())
        .map(|path| path.strip_prefix(&root).unwrap().to_owned())
        .collect();
    starting.sort();

    assert_eq!(starting, STARTS_WORK_WITHOUT_A_LEASE.map(PathBuf::from));
}

#[test]
fn executor_guard_checks_production_after_test_only_helpers() {
    let source = r"
        #[cfg(test)]
        fn helper() { tauri::async_runtime::spawn_blocking(|| ()); }
        #[cfg(test)]
        mod tests { fn helper() { std::thread::spawn(|| ()); } }
        #[cfg(test)]
        impl Fixture { fn helper() { std::thread::spawn(|| ()); } }
        impl Fixture {
            #[cfg(test)]
            fn helper() { std::thread::spawn(|| ()); }
        }
        fn production() {
            activity.spawn_blocking(|| ());
            tauri::async_runtime::spawn_blocking(|| ());
            std::thread::spawn(|| ());
        }
    ";

    let violations = unowned_executors(source);

    assert_eq!(
        violations,
        ["tauri::async_runtime::spawn_blocking", "std::thread::spawn"]
    );
}

#[test]
fn executor_guard_checks_macro_bodies_without_matching_strings_or_guarded_calls() {
    let source = r#"
        fn production() {
            tokio::select! {
                _ = activity.spawn_blocking(|| ()) => {},
                _ = tauri::async_runtime::spawn_blocking(|| ()) => {},
            }
            invoke!(std::thread::spawn(|| ()));
            println!("thread::spawn and spawn_blocking are forbidden");
        }
    "#;

    let violations = unowned_executors(source);

    assert_eq!(violations, ["spawn_blocking in macro", "spawn in macro"]);
}

#[test]
fn executor_guard_rejects_renamed_blocking_executor_imports() {
    let source = "use tauri::async_runtime::spawn_blocking as run; fn work() { run(|| ()); }";

    let violations = unowned_executors(source);

    assert_eq!(violations, ["spawn_blocking import"]);
}
