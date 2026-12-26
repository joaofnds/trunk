use crate::activity::UpdatePermit;
use crate::updates::fixture::prepared_app;
use crate::updates::install::{install_with, prepare};
use crate::updates::{Phase, status};

pub(super) fn refused_for(version: &str, permit: Option<UpdatePermit>) {
    let app = prepared_app();
    let prepared = prepare(app.handle(), "2.0.0").unwrap();
    let mut ran = false;

    let refused = install_with(
        app.handle(),
        version,
        &permit.unwrap_or(prepared),
        |_, _| {
            ran = true;
            Ok(())
        },
    );

    assert!(refused.is_err());
    assert!(!ran);
    assert_eq!(status(app.handle()).phase, Phase::Preparing);
}
