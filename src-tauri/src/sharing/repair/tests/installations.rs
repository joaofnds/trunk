use std::path::Path;

use crate::sharing::agent;
use crate::sharing::agent::Job;
use crate::sharing::folders::{Folders, Named};
use crate::sharing::host::{Places, places};

pub(super) fn installed(home: &Path) -> Places {
    let program = home.join("Applications/Trunk.app/Contents/MacOS/trunk");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, "").unwrap();
    std::fs::create_dir_all(agent::plist_path(home).parent().unwrap()).unwrap();

    let folders = Folders::try_from(Named {
        home: home.to_owned(),
        data: home.join("data"),
    })
    .unwrap();

    places(crate::app_identity::RELEASED, program, &folders)
}

pub(super) fn plist_running(program: &Path, places: &Places) -> Vec<u8> {
    let job = Job {
        program,
        ..places.job()
    };

    job.plist()
}
