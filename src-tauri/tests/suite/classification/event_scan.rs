use crate::classification::fixtures::emits::{Emitted, emitted_events};

#[test]
fn the_event_scan_reads_names_from_method_calls_function_calls_and_macro_bodies() {
    let source = r#"
        fn production(app: &tauri::AppHandle) {
            let _ = app.emit("literal", ());
            let _ = app.emit_to("main", NAMED, ());
            let _ = tauri::Emitter::emit(app, "function", ());
            tokio::select! {
                _ = done => { let _ = app.emit_filter("in-a-macro", (), |_| true); },
            }
        }
    "#;

    let found = emitted_events(source);

    assert_eq!(
        found,
        [
            Emitted::Literal("literal".into()),
            Emitted::Constant("NAMED".into()),
            Emitted::Literal("function".into()),
            Emitted::Literal("in-a-macro".into()),
        ]
    );
}

#[test]
fn the_event_scan_reads_a_name_past_a_turbofish() {
    let source = r#"
        fn production(app: &tauri::AppHandle) {
            let _ = app.emit::<()>("method", ());
            let _ = tauri::Emitter::emit::<Vec<u8>>(app, "function", Vec::new());
        }
    "#;

    let found = emitted_events(source);

    assert_eq!(
        found,
        [
            Emitted::Literal("method".into()),
            Emitted::Literal("function".into()),
        ]
    );
}

#[test]
fn the_event_scan_reports_a_name_it_cannot_read() {
    let source = r#"fn production() { let _ = app.emit(&format!("{prefix}-changed"), ()); }"#;

    let found = emitted_events(source);

    assert!(
        matches!(found.as_slice(), [Emitted::Computed(_)]),
        "{found:?}"
    );
}

#[test]
fn the_event_scan_skips_a_method_that_only_shares_the_name() {
    let source = r"
        impl Coordinator {
            fn emit<R: Runtime>(&self, app: &AppHandle<R>) -> UpdateStatus { self.status() }
        }
        fn production() { coordinator.emit(app); }
    ";

    let found = emitted_events(source);

    assert_eq!(found, []);
}
