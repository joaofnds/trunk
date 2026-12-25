use std::io;

use rustls::pki_types::CertificateDer;

use crate::serve::SERVE_PORT;

#[derive(Clone)]
pub(super) struct StandIn {
    pub(super) at: Option<String>,
    pub(super) root: Option<std::path::PathBuf>,
}

impl StandIn {
    pub(super) fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            at: variable("TRUNK_TAILNET_AT"),
            root: variable("TRUNK_TAILNET_ROOT").map(Into::into),
        }
    }

    pub(super) fn address(&self, name: &str) -> String {
        if let Some(at) = &self.at {
            return at.clone();
        }

        format!("{name}:{SERVE_PORT}")
    }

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
