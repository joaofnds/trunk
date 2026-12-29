use std::path::Path;

use super::PROGRAM;
use crate::serve::secret::Secret;
use crate::sharing::agent::{self, Job, TARGET};
use crate::sharing::host::{Host, Places};

pub(in crate::sharing) struct Home {
    _directory: tempfile::TempDir,
    pub(in crate::sharing) places: Places,
}

pub(in crate::sharing) fn home() -> Home {
    let directory = tempfile::tempdir().unwrap();
    let places = Places {
        plist: agent::plist_path(directory.path()),
        data: directory.path().join("data"),
        last_exit: directory.path().join("data/sharing-last-exit"),
        refusals: directory.path().join("data/sharing-refusals"),
        secret: directory.path().join("data/sharing-secret"),
        program: PROGRAM.into(),
        cannot_share: None,
    };

    Home {
        _directory: directory,
        places,
    }
}

impl Home {
    pub(in crate::sharing) fn host(&self) -> Host {
        Host::Mac(Box::new(self.places.clone()))
    }

    pub(in crate::sharing) fn with_plist(self) -> Self {
        self.with_plist_running(Path::new(PROGRAM))
    }

    pub(in crate::sharing) fn with_plist_running(self, program: &Path) -> Self {
        std::fs::create_dir_all(self.places.plist.parent().unwrap()).unwrap();
        std::fs::write(
            &self.places.plist,
            Job {
                program,
                ..self.places.job()
            }
            .plist(),
        )
        .unwrap();

        self
    }

    pub(in crate::sharing) fn with_a_plist_that_will_not_read(self) -> Self {
        std::fs::create_dir_all(&self.places.plist).unwrap();
        self
    }

    pub(in crate::sharing) fn with_secret(self) -> Self {
        secret().write(&self.places.secret).unwrap();
        self
    }

    pub(in crate::sharing) fn mapped(&self) -> String {
        Secret::read(&self.places.secret).unwrap().target(TARGET)
    }
}

pub(in crate::sharing) fn secret() -> Secret {
    Secret::fresh().unwrap()
}
