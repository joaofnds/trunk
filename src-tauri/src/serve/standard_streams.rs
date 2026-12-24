use std::io::BufWriter;
use std::os::fd::{AsFd, AsRawFd};
use std::sync::Arc;

use super::session::{Application, Limits, Pace, Session};
use super::signals::Signals;

pub(super) fn serve(home: &str, application: Application) -> std::io::Result<i32> {
    let (input, output) = keep_the_wire_from_children()?;
    let signals = Signals::listen()?;
    let session = Arc::new(Session::start(
        input,
        BufWriter::new(output),
        home,
        &Limits::SHIPPED,
        Pace::every(Limits::SHIPPED.beat),
        application,
    )?);
    signals.end(Arc::clone(&session));
    let code = session.wait();
    crate::shell_env::end_background();

    Ok(code)
}

/// A child that inherits standard input reads `/dev/null`, and what one writes to
/// standard output goes to standard error, so neither a git hook nor a merge driver can
/// take or write a byte of a message.
fn keep_the_wire_from_children() -> std::io::Result<(std::fs::File, std::fs::File)> {
    let input = std::io::stdin().as_fd().try_clone_to_owned()?;
    let output = std::io::stdout().as_fd().try_clone_to_owned()?;
    let nothing = std::fs::File::open("/dev/null")?;
    Redirection {
        descriptor: libc::STDIN_FILENO,
        to: nothing.as_raw_fd(),
    }
    .make()?;
    Redirection {
        descriptor: libc::STDOUT_FILENO,
        to: libc::STDERR_FILENO,
    }
    .make()?;

    Ok((input.into(), output.into()))
}

/// What is read from or written to `descriptor` goes to the file `to` is open on.
struct Redirection {
    descriptor: libc::c_int,
    to: libc::c_int,
}

impl Redirection {
    fn make(self) -> std::io::Result<()> {
        // SAFETY: both are open descriptors of this process, and nothing holds
        // `descriptor` as an owned one that would close it twice.
        if unsafe { libc::dup2(self.to, self.descriptor) } < 0 {
            return Err(std::io::Error::last_os_error());
        }

        Ok(())
    }
}
