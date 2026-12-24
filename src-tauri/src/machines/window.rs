//! How the window is answered from another machine and told what changes there.

use std::sync::mpsc;

use serde_json::{Map, Value};
use tauri::ipc::InvokeResolver;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::{Answer, AssetRequest, Machines, Notice, Refused, Request};

/// What tells the window of `app` each thing the machines have to say about a
/// repository it has open there.
pub(super) fn telling<R: Runtime>(app: &AppHandle<R>) -> impl Fn(Notice) + Send + Sync + 'static {
    let window = app.clone();

    move |notice| {
        let _ = match notice {
            Notice::Repository(_) => window.emit("repo-changed", notice),
            Notice::Reviews => window.emit("reviews-changed", notice),
            Notice::Machine(_) => window.emit("machine-connection-changed", notice),
        };
    }
}

/// The bytes the asset URL `url` names on another machine, and their type.
///
/// The server there reads them. `None` when the URL names a repository on this
/// machine. It waits for the bytes, so it is called off the thread that delivered
/// the request.
///
/// # Errors
///
/// Returns what `Machines::asset` does.
pub(crate) fn asset<R: Runtime>(
    app: &AppHandle<R>,
    url: &str,
) -> Option<Result<(Vec<u8>, &'static str), Value>> {
    let asset = AssetRequest::of(url)?;

    Some(app.state::<Machines>().asset(&asset, telling(app)))
}

/// Answer `resolver` with what `request` answers on its machine.
///
/// It runs on the blocking pool, so the thread that delivered the command never waits
/// for a connection. `activity` is held until the answer, so update preparation waits
/// for it as it waits for a command answered here.
///
/// What the machines tell the window on the way is emitted as this Trunk's own
/// events, so the tab hears a change there as it hears one here.
pub(crate) fn forward<R: Runtime>(
    app: AppHandle<R>,
    request: Request,
    activity: crate::activity::Activity,
    resolver: InvokeResolver<R>,
) {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Machines>()
            .send(request, telling(&app), move |answer| {
                let _activity = activity;
                match answer {
                    Ok(value) => resolver.resolve(value),
                    Err(error) => resolver.reject(error),
                }
            });
    });
}

/// What `machine` answered `command`, asked with `arguments`, once it answers: `None`
/// when the connection ended first, and why it was not asked when it was not.
pub(super) fn asked_and_answered<R: Runtime>(
    app: &AppHandle<R>,
    machine: &str,
    command: &str,
    arguments: Map<String, Value>,
) -> Result<Option<Answer>, Refused> {
    let (answered, answer) = mpsc::channel();
    app.state::<Machines>()
        .ask(machine, command, arguments, telling(app), move |answer| {
            let _ = answered.send(answer);
        })?;

    Ok(answer.recv().ok())
}

/// Why a machine that was asked gave no answer.
pub(super) const ENDED_UNANSWERED: &str = "the connection ended before it answered";
