use std::future::Future;

pub(crate) async fn one_at_a_time<T>(step: impl Future<Output = T>) -> T {
    static STEPPING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _stepping = STEPPING.lock().await;

    step.await
}

#[cfg(test)]
mod tests;
