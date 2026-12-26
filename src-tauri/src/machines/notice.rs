use std::ops::Deref;
use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use super::Name;
use super::reach::Failure;
use crate::repo_changed::{RepoChanged, WhatChanged};

pub enum Notice {
    Repository(RepoChanged),
    Reviews,
    Machine(MachineLink),
}

impl Notice {
    pub(super) fn server_replaced(repository: &Name<'_>) -> Self {
        Self::Repository(RepoChanged {
            repo: repository.to_string().into(),
            change: WhatChanged::ServerReplaced,
        })
    }

    pub(super) fn not_connected(machine: &str, why: Option<&Failure>) -> Self {
        Self::Machine(MachineLink {
            machine: machine.into(),
            connected: false,
            reason: why.map(|failure| failure.why.clone()),
            needs_a_change: why.is_some_and(|failure| failure.needs_a_change),
        })
    }

    /// Also told when the window closed the last repository it could not reach there.
    pub(super) fn connected(machine: &str) -> Self {
        Self::Machine(MachineLink {
            machine: machine.into(),
            connected: true,
            reason: None,
            needs_a_change: false,
        })
    }
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct MachineLink {
    machine: String,
    /// False while the window has repositories open there that no connection reaches.
    connected: bool,
    /// `None` when the machine is not connected with no try made.
    reason: Option<String>,
    needs_a_change: bool,
}

#[derive(Clone)]
pub(super) struct Tell(Arc<dyn Fn(Notice) + Send + Sync>);

impl Tell {
    pub(super) fn new(tell: impl Fn(Notice) + Send + Sync + 'static) -> Self {
        Self(Arc::new(tell))
    }
}

impl Deref for Tell {
    type Target = dyn Fn(Notice) + Send + Sync;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

#[cfg(test)]
mod tests;
