use super::{available_features, defer_startup_windows};
use objc2::ClassType;
use objc2_foundation::NSObject;
use tauri::utils::config::WindowConfig;

#[test]
fn preserves_main_before_secondary_in_the_creation_order() {
    let mut windows = vec![
        WindowConfig::default(),
        WindowConfig {
            label: "secondary".into(),
            ..WindowConfig::default()
        },
    ];

    let deferred = defer_startup_windows(&mut windows);
    let order: Vec<_> = windows
        .iter()
        .filter(|window| window.create)
        .chain(deferred.iter())
        .map(|window| window.label.as_str())
        .collect();

    assert_eq!(order, ["main", "secondary"]);
}

#[test]
fn preserves_the_main_window_configuration_for_manual_creation() {
    let main = WindowConfig {
        title: "Configured window".into(),
        width: 913.0,
        height: 617.0,
        visible: false,
        focus: false,
        incognito: true,
        accept_first_mouse: true,
        data_store_identifier: Some([7; 16]),
        ..WindowConfig::default()
    };
    let before = WindowConfig {
        label: "before".into(),
        ..WindowConfig::default()
    };
    let disabled = WindowConfig {
        label: "disabled".into(),
        create: false,
        ..WindowConfig::default()
    };
    let after = WindowConfig {
        label: "secondary".into(),
        ..WindowConfig::default()
    };
    let mut windows = vec![
        before.clone(),
        main.clone(),
        disabled.clone(),
        after.clone(),
    ];

    let deferred = defer_startup_windows(&mut windows);

    assert_eq!(deferred, [before.clone(), main.clone(), after.clone()]);
    assert_eq!(
        windows,
        [
            WindowConfig {
                create: false,
                ..before
            },
            WindowConfig {
                create: false,
                ..main
            },
            disabled,
            WindowConfig {
                create: false,
                ..after
            },
        ]
    );
}

#[test]
fn leaves_an_explicitly_disabled_main_window_uncreated() {
    let mut windows = vec![
        WindowConfig {
            create: false,
            ..WindowConfig::default()
        },
        WindowConfig {
            label: "secondary".into(),
            ..WindowConfig::default()
        },
    ];
    let original = windows.clone();

    let deferred = defer_startup_windows(&mut windows);

    assert_eq!(deferred, Vec::<WindowConfig>::new());
    assert_eq!(windows, original);
}

#[test]
fn leaves_other_windows_on_their_existing_creation_path() {
    let mut windows = vec![WindowConfig {
        label: "secondary".into(),
        ..WindowConfig::default()
    }];
    let original = windows.clone();

    let deferred = defer_startup_windows(&mut windows);

    assert_eq!(deferred, Vec::<WindowConfig>::new());
    assert_eq!(windows, original);
}

#[test]
fn uses_the_fallback_when_the_feature_selector_is_absent() {
    assert!(available_features(NSObject::class()).is_none());
}
