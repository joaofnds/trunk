use std::io;
use std::io::Error;
use std::sync::Arc;

use crate::serve::arrivals::Arrivals;
use crate::serve::deadlines::Deadlines;
use crate::serve::refusals;
use crate::serve::refusals::Refusals;

pub(super) fn arrivals_of(
    directory: &std::path::Path,
    tries: Vec<io::Result<u8>>,
) -> Arrivals<impl AsyncFnMut() -> io::Result<u8>> {
    let mut tries = tries.into_iter();

    Arrivals::new(
        async move || tries.next().expect("a try the test gives"),
        Deadlines::by_the_clock(),
        Arc::new(Refusals::at(refusals::within(directory), || {
            std::time::SystemTime::UNIX_EPOCH
        })),
    )
}

pub(super) fn out_of_files() -> io::Result<u8> {
    Err(Error::other("too many open files"))
}
