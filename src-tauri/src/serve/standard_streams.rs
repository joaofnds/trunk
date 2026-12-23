//! One session on this process's own standard input and output.

use std::io::BufWriter;
use std::os::fd::{AsFd, AsRawFd};
use std::sync::Arc;

use trunk_git::environment::Environment;

use super::session::{Application, Limits, Pace, Session};
use super::signals::Signals;

pub(super) fn serve(home: &str, environment: Environment) -> std::io::Result<i32> {
    let (input, output) = keep_the_wire_from_children()?;
    let signals = Signals::listen()?;
    let session = Arc::new(Session::start(
        input,
        BufWriter::new(output),
        home,
        &Limits::SHIPPED,
        Pace::every(Limits::SHIPPED.beat),
        Application::repository(environment),
    )?);
    signals.end(Arc::clone(&session));
    let code = session.wait();
    crate::shell_env::wait_for_background();

    Ok(code)
}

/// The viewer's stream, moved to descriptors that close when a child starts. A child
/// that inherits standard input reads `/dev/null`, and what one writes to standard
/// output goes to standard error, so neither a git hook nor a merge driver can take
/// or write a byte of a message.
fn keep_the_wire_from_children() -> std::io::Result<(std::fs::File, std::fs::File)> {
    let input = std::io::stdin().as_fd().try_clone_to_owned()?;
    let output = std::io::stdout().as_fd().try_clone_to_owned()?;
    let nothing = std::fs::File::open("/dev/null")?;
    replace_descriptor(libc::STDIN_FILENO, nothing.as_raw_fd())?;
    replace_descriptor(libc::STDOUT_FILENO, libc::STDERR_FILENO)?;

    Ok((input.into(), output.into()))
}

fn replace_descriptor(replaced: libc::c_int, with: libc::c_int) -> std::io::Result<()> {
    // SAFETY: both are open descriptors of this process, and nothing holds `replaced`
    // as an owned descriptor that would close it twice.
    if unsafe { libc::dup2(with, replaced) } < 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}
