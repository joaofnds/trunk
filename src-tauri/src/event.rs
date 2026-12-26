use std::marker::PhantomData;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

pub(crate) struct Event<Payload> {
    pub name: &'static str,
    carries: PhantomData<fn(&Payload)>,
}

impl<Payload: Serialize> Event<Payload> {
    pub(crate) const fn named(name: &'static str) -> Self {
        Self {
            name,
            carries: PhantomData,
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "every other emit goes through this one, which knows what the event carries"
    )]
    pub(crate) fn emit<R: Runtime>(&self, app: &AppHandle<R>, payload: &Payload) {
        if let Err(error) = app.emit(self.name, payload) {
            eprintln!("{} did not reach the window: {error}", self.name);
        }
    }
}
