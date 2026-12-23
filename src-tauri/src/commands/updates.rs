//! The frontend can request transitions, never choose a key, URL or installer.
use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};

use crate::activity::UpdatePermit;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub async fn updates_resume<R: Runtime>(app: AppHandle<R>) -> Result<(), TrunkError> {
    tauri::async_runtime::spawn_blocking(move || {
        updates::resume_after_update(&app).map_err(TrunkError::from)
    })
    .await
    .map_err(|_| stopped("Repositories could not be refreshed after the update was deferred"))?
}

#[tauri::command]
pub fn updates_status<R: Runtime>(app: AppHandle<R>) -> UpdateStatus {
    updates::status(&app)
}

#[tauri::command]
pub async fn updates_enable<R: Runtime>(
    app: AppHandle<R>,
    enabled: bool,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::enable(&app, enabled))
        .await
        .map_err(|_| stopped("Update settings could not be saved"))?
}

#[tauri::command]
pub async fn updates_check<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus, TrunkError> {
    // The owned task settles its state even when a webview drops its IPC caller.
    tauri::async_runtime::spawn(updates::check(app))
        .await
        .map_err(|_| stopped("The update check stopped unexpectedly"))?
}

#[tauri::command]
pub async fn updates_download<R: Runtime>(
    app: AppHandle<R>,
    version: String,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn(async move { updates::download(app, &version).await })
        .await
        .map_err(|_| stopped("The update download stopped unexpectedly"))?
}

#[tauri::command]
pub fn updates_cancel<R: Runtime>(app: AppHandle<R>) -> UpdateStatus {
    updates::cancel(&app)
}

#[tauri::command]
pub fn updates_prepare<R: Runtime>(
    app: AppHandle<R>,
    version: String,
) -> Result<UpdatePermit, TrunkError> {
    updates::prepare(&app, &version)
}

#[tauri::command]
pub async fn updates_drained<R: Runtime>(
    app: AppHandle<R>,
    token: UpdatePermit,
) -> Result<(), TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::drained(&app, &token))
        .await
        .map_err(|_| stopped("Preparation stopped unexpectedly"))?
}

#[tauri::command]
pub fn updates_abort<R: Runtime>(
    app: AppHandle<R>,
    token: UpdatePermit,
) -> Result<UpdateStatus, TrunkError> {
    updates::abort(&app, &token)
}

#[tauri::command]
pub async fn updates_install<R: Runtime>(
    app: AppHandle<R>,
    version: String,
    token: UpdatePermit,
) -> Result<(), TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::install(&app, &version, &token))
        .await
        .map_err(|_| {
            stopped("The installer stopped unexpectedly; quit Trunk and reinstall manually")
        })?
}

#[tauri::command]
pub async fn updates_ready<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::ready(&app))
        .await
        .map_err(|_| stopped("The updated application could not confirm readiness"))?
}

fn stopped(message: &str) -> TrunkError {
    TrunkError::new(Code::SpawnError, message)
}
