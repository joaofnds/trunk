use std::io;

use rustls::pki_types::CertificateDer;

use crate::serve::SERVE_PORT;

/// What a test puts in the place of the tailnet: where every machine is reached, in
/// place of its name there, and a root to trust beside the system's.
#[derive(Clone)]
pub(super) struct StandIn {
    pub(super) at: Option<String>,
    pub(super) root: Option<std::path::PathBuf>,
}

impl StandIn {
    /// What `TRUNK_TAILNET_AT` and `TRUNK_TAILNET_ROOT` name in `variable`.
    pub(super) fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            at: variable("TRUNK_TAILNET_AT"),
            root: variable("TRUNK_TAILNET_ROOT").map(Into::into),
        }
    }

    /// Where the machine whose name on the tailnet is `name` is reached.
    pub(super) fn address(&self, name: &str) -> String {
        if let Some(at) = &self.at {
            return at.clone();
        }

        format!("{name}:{SERVE_PORT}")
    }

    /// The roots trusted beside the system's.
    pub(super) fn roots(&self) -> io::Result<Vec<CertificateDer<'static>>> {
        if let Some(root) = &self.root {
            use rustls::pki_types::pem::PemObject;

            return CertificateDer::pem_file_iter(root)
                .and_then(Iterator::collect)
                .map_err(io::Error::other);
        }

        Ok(Vec::new())
    }
}
