//! The application on Tauri's mock runtime: no window server, one `main` webview, and
//! commands delivered the way a real webview delivers them.
//!
//! Tauri's `test` module, which holds that runtime, is unstable across 2.x releases.
//! A host that runs the whole application without a window goes through this file, so
//! a change to that module is met here once for every host. A test that builds part of
//! the application names the module itself.

use serde_json::Value;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeError, InvokeResponse, InvokeResponseBody};
use tauri::test::MockRuntime;
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow};

/// The origin the application's capability set answers. It refuses a command from
/// `http://tauri.localhost`, and the refusal reads like a missing plugin.
const ORIGIN: &str = "tauri://localhost";

/// What a command answered: its value, or the error it rejected with.
pub type Answer = Result<InvokeResponseBody, Value>;

/// A builder for an application that runs on the mock runtime.
#[must_use]
pub fn builder() -> tauri::Builder<MockRuntime> {
    tauri::test::mock_builder()
}

/// Create the `main` webview of an application built on the mock runtime.
///
/// # Errors
///
/// Returns Tauri's error when the webview cannot be built.
pub fn main_webview(app: &App<MockRuntime>) -> tauri::Result<WebviewWindow<MockRuntime>> {
    // On Linux and Windows, Tauri creates a webview's browsing data directory in the
    // user's home unless one is named. The mock runtime runs no browser engine and never
    // reads it, so the directory has to exist only while the webview is built.
    let browsing_data = tempfile::tempdir()?;

    tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
        .data_directory(browsing_data.path().to_owned())
        .build()
}

/// A built application and its one webview.
pub struct Headless {
    app: App<MockRuntime>,
    webview: WebviewWindow<MockRuntime>,
    origin: tauri::Url,
}

impl Headless {
    /// Build the application under Trunk's own context and create its `main` webview.
    ///
    /// # Errors
    ///
    /// Returns Tauri's error when the application or its webview cannot be built.
    pub fn boot(builder: tauri::Builder<MockRuntime>) -> tauri::Result<Self> {
        let app = builder.build(crate::context())?;
        let webview = main_webview(&app)?;
        let origin = ORIGIN.parse().map_err(tauri::Error::InvalidUrl)?;

        Ok(Self {
            app,
            webview,
            origin,
        })
    }

    #[must_use]
    pub const fn app(&self) -> &App<MockRuntime> {
        &self.app
    }

    /// Deliver `command` as the webview would. `answer` is given what the command
    /// answered, on the thread that finishes it, and is never called for a command
    /// that never answers.
    pub fn invoke(
        &self,
        command: &str,
        body: InvokeBody,
        answer: impl FnOnce(Answer) + Send + 'static,
    ) {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: self.origin.clone(),
            body,
            headers: tauri::http::HeaderMap::default(),
            invoke_key: self.app.invoke_key().to_string(),
        };

        self.webview.as_ref().clone().on_message(
            request,
            Box::new(move |_webview, _command, response, _callback, _error| {
                answer(match response {
                    InvokeResponse::Ok(body) => Ok(body),
                    InvokeResponse::Err(InvokeError(error)) => Err(error),
                });
            }),
        );
    }
}
