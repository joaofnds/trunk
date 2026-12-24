//! The pieces of the Mac that sharing is made of, as the app asks about them and a
//! test's fake stands in for them.

use std::future::Future;
use std::path::{Path, PathBuf};

use trunk_git::error::TrunkError;

use crate::serve::accounts::SignIns;
use crate::tailscale::Status;

/// What the Mac tells about each piece of sharing, and what changes them.
pub(crate) trait System: Sync {
    /// How this machine stands on its tailnet.
    fn tailscale(&self) -> impl Future<Output = Result<Status, TrunkError>> + Send;
    /// Who can sign in to this Mac.
    fn sign_ins(&self) -> impl Future<Output = Result<SignIns, TrunkError>> + Send;
    /// What Serve maps the sharing port to, if anything.
    fn mapping(&self) -> impl Future<Output = Result<Option<String>, TrunkError>> + Send;
    /// Map the sharing port to `target`.
    fn map(&self, target: &str) -> impl Future<Output = Result<(), TrunkError>> + Send;
    /// Remove the sharing port's mapping, and no other.
    fn unmap(&self) -> impl Future<Output = Result<(), TrunkError>> + Send;
    /// Whether launchd has the listener's job loaded, which it has until the job's
    /// process has ended.
    fn loaded(&self) -> impl Future<Output = Result<bool, TrunkError>> + Send;
    /// Whether the user turned the job off in Login Items.
    fn disabled(&self) -> impl Future<Output = Result<bool, TrunkError>> + Send;
    /// Load the job the plist at `plist` describes.
    fn bootstrap(&self, plist: &Path) -> impl Future<Output = Result<(), TrunkError>> + Send;
    /// Unload the job, which stops the listener.
    fn bootout(&self) -> impl Future<Output = Result<(), TrunkError>> + Send;
    /// Which process of this account listens on the listener's port.
    fn listener(&self) -> impl Future<Output = Result<Listener, TrunkError>> + Send;
    /// Whether anything accepts a connection on the listener's port, which tells a
    /// process of another account, which `listener` cannot see, from none.
    fn port_answers(&self) -> impl Future<Output = bool> + Send;
    /// This Mac's name on its local network, without the `.local` that network adds,
    /// when the kernel gives one.
    fn host_name(&self) -> Option<String>;
}

/// Which process of this account listens on the listener's port.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Listener {
    #[default]
    Nobody,
    /// A process running the program at the path.
    Program(PathBuf),
    /// A process whose program cannot be read, described as far as it can be.
    Unseen(String),
}
