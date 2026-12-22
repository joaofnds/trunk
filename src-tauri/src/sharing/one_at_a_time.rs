use std::future::Future;

/// Run `step`, a Turn On or a Turn Off, once no other step is running, so two
/// steps never interleave, whichever windows asked for them.
pub(crate) async fn one_at_a_time<T>(step: impl Future<Output = T>) -> T {
    static STEPPING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _stepping = STEPPING.lock().await;

    step.await
}

#[cfg(test)]
mod tests;
