//! The application on Tauri's mock runtime: no window server, one `main` webview, and
//! commands delivered the way a real webview delivers them.
//!
//! Tauri's `test` module, which holds that runtime, is unstable across 2.x releases.
//! A host that runs the whole application without a window goes through this file, so
//! a change to that module is met here once for every host. A test that builds part of
//! the application names the module itself.

use serde_json::Value;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeError, InvokeResponse, InvokeResponseBody};
use tauri::{App, WebviewWindow};

/// The origin the application's capability set answers. It refuses a command from
/// `http://tauri.localhost`, and the refusal reads like a missing plugin.
const ORIGIN: &str = "tauri://localhost";

/// The runtime the application runs on here. A host names it from this file, so a move
/// of the type in Tauri's `test` module is met here too.
pub type Runtime = tauri::test::MockRuntime;

/// What a command answered: its value, or the error it rejected with.
pub type Answer = Result<InvokeResponseBody, Value>;

/// A builder for an application that runs on the mock runtime.
#[must_use]
pub fn builder() -> tauri::Builder<Runtime> {
    tauri::test::mock_builder()
}

/// A built application, and the caller that delivers commands to its one webview.
pub struct Headless {
    app: App<Runtime>,
    caller: Caller,
}

impl Headless {
    /// Build the application under Trunk's own context and create its `main` webview.
    ///
    /// # Errors
    ///
    /// Returns Tauri's error when the application or its webview cannot be built.
    pub fn boot(builder: tauri::Builder<Runtime>) -> tauri::Result<Self> {
        let app = builder.build(crate::context())?;
        let caller = Caller {
            webview: main_webview(&app)?,
            origin: ORIGIN.parse().map_err(tauri::Error::InvalidUrl)?,
            invoke_key: app.invoke_key().to_owned(),
        };

        Ok(Self { app, caller })
    }

    #[must_use]
    pub const fn app(&self) -> &App<Runtime> {
        &self.app
    }

    /// The caller of the `main` webview's commands. The application stays on the thread
    /// that built it, and a clone of its caller can call from any other.
    #[must_use]
    pub const fn caller(&self) -> &Caller {
        &self.caller
    }
}

/// Delivers commands to an application's `main` webview as the webview would.
#[derive(Clone)]
pub struct Caller {
    webview: WebviewWindow<Runtime>,
    origin: tauri::Url,
    invoke_key: String,
}

impl Caller {
    /// Deliver `command` as the webview would. `answer` is given what the command
    /// answered, on the thread that finishes it, and is never called for a command
    /// that never answers.
    pub fn invoke(
        &self,
        command: &str,
        body: InvokeBody,
        answer: impl FnOnce(Answer) + Send + 'static,
    ) {
        let request = tauri::webview::InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: self.origin.clone(),
            body,
            headers: tauri::http::HeaderMap::default(),
            invoke_key: self.invoke_key.clone(),
        };

        #[expect(
            clippy::disallowed_methods,
            reason = "the one delivery to a webview, which the ban sends every host to"
        )]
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

fn main_webview(app: &App<Runtime>) -> tauri::Result<WebviewWindow<Runtime>> {
    // On Linux and Windows, Tauri creates a webview's browsing data directory in the
    // user's home unless one is named. The mock runtime runs no browser engine and never
    // reads it, so the directory has to exist only while the webview is built.
    let browsing_data = tempfile::tempdir()?;

    tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
        .data_directory(browsing_data.path().to_owned())
        .build()
}
