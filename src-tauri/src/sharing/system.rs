use std::future::Future;
use std::path::{Path, PathBuf};

use trunk_git::error::TrunkError;

use crate::serve::accounts::SignIns;
use crate::tailscale::Status;

pub(crate) trait System: Sync {
    fn tailscale(&self) -> impl Future<Output = Result<Status, TrunkError>> + Send;
    fn sign_ins(&self) -> impl Future<Output = Result<SignIns, TrunkError>> + Send;
    fn mapping(&self) -> impl Future<Output = Result<Option<String>, TrunkError>> + Send;
    fn map(&self, target: &str) -> impl Future<Output = Result<(), TrunkError>> + Send;
    fn unmap(&self) -> impl Future<Output = Result<(), TrunkError>> + Send;
    /// Whether launchd has the listener's job loaded, which it has until the job's
    /// process has ended.
    fn loaded(&self) -> impl Future<Output = Result<bool, TrunkError>> + Send;
    fn disabled(&self) -> impl Future<Output = Result<bool, TrunkError>> + Send;
    fn bootstrap(&self, plist: &Path) -> impl Future<Output = Result<(), TrunkError>> + Send;
    fn bootout(&self) -> impl Future<Output = Result<(), TrunkError>> + Send;
    fn listener(&self) -> impl Future<Output = Result<Listener, TrunkError>> + Send;
    /// Whether anything accepts a connection on the listener's port, which tells a
    /// process of another account, which `listener` cannot see, from none.
    fn port_answers(&self) -> impl Future<Output = bool> + Send;
    fn host_name(&self) -> Option<String>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Listener {
    #[default]
    Nobody,
    Program(PathBuf),
    Unseen(String),
}
