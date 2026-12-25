use serde::{Deserialize, Serialize};
use std::io::{BufRead, Read, Write};
use trunk_git::error::{Code, TrunkError};
pub use trunk_git::fetch::{FetchOutcome, FetchRequest as WorkerRequest, execute_with_receipt};

/// The worker's last line.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct WorkerResult {
    pub error: Option<TrunkError>,
    pub metadata_written: bool,
}

pub(crate) const WORKER_ARGUMENT: &str = "--background-fetch-worker";

/// Has the worker ask before it moves the first branch. Trunk up to 0.86.7 leaves it out and
/// would take the question for a broken result, and one still open when a newer Trunk is
/// installed over it runs the newer worker.
pub(crate) const ASKING_ARGUMENT: &str = "--ask-before-writing";

pub(crate) const ASKS_TO_WRITE: &str = "asks to write";
pub(crate) const MAY_WRITE: &str = "write";

const LONGEST_REQUEST: u64 = 1024 * 1024;

pub const RESOLVED_PATH_VARIABLE: &str = "TRUNK_RESOLVED_PATH";

/// Handle the private worker entry point before Tauri or its runtime starts.
#[must_use]
pub fn run_if_worker() -> bool {
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() != Some(WORKER_ARGUMENT) {
        return false;
    }

    let asks = arguments.next().as_deref() == Some(ASKING_ARGUMENT);
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let outcome = match configure_worker().and_then(|()| read_request(&mut input)) {
        Ok(request) => execute_with_receipt(&request, || {
            if asks {
                ask_to_write(&mut input, &mut output)
            } else {
                Ok(())
            }
        }),
        Err(error) => FetchOutcome {
            result: Err(error),
            metadata_written: false,
        },
    };
    let result = WorkerResult {
        error: outcome.result.err(),
        metadata_written: outcome.metadata_written,
    };
    let _ = serde_json::to_writer(&mut output, &result);
    let _ = output.write_all(b"\n");
    true
}

#[expect(
    clippy::disallowed_methods,
    reason = "the worker starts here, and libgit2 and ssh read what it sets from the process"
)]
fn configure_worker() -> Result<(), TrunkError> {
    let path =
        std::env::var(RESOLVED_PATH_VARIABLE).unwrap_or_else(|_| crate::shell_env::worker_path());
    // This entry point runs before Tauri. The only other threads are the PATH
    // lookup's, which never touch the environment. Libgit2 timeout options and
    // noninteractive environment policy are process-global state.
    unsafe {
        std::env::set_var("PATH", path);
        std::env::set_var("GIT_TERMINAL_PROMPT", "0");
        std::env::set_var("GCM_INTERACTIVE", "never");
        std::env::set_var("SSH_ASKPASS_REQUIRE", "never");
        git2::opts::set_server_connect_timeout_in_milliseconds(10_000)
            .map_err(worker_setup_error)?;
        git2::opts::set_server_timeout_in_milliseconds(15_000).map_err(worker_setup_error)?;
    }
    Ok(())
}

fn worker_setup_error(error: git2::Error) -> TrunkError {
    TrunkError::new(
        Code::WorkerSetup,
        format!("could not configure native fetch timeouts: {error}"),
    )
}

fn read_request(input: &mut impl BufRead) -> Result<WorkerRequest, TrunkError> {
    let request = read_line(input)?;

    serde_json::from_str(&request)
        .map_err(|_| TrunkError::new(Code::WorkerRequest, "invalid fetch request"))
}

fn ask_to_write(input: &mut impl BufRead, output: &mut impl Write) -> Result<(), TrunkError> {
    writeln!(output, "{ASKS_TO_WRITE}")
        .and_then(|()| output.flush())
        .map_err(|error| {
            TrunkError::new(
                Code::WorkerOutput,
                format!("could not ask to write the fetched branches: {error}"),
            )
        })?;
    if read_line(input)?.trim_end() != MAY_WRITE {
        return Err(TrunkError::new(
            Code::Cancelled,
            "the fetched branches were not to be written",
        ));
    }

    Ok(())
}

fn read_line(input: &mut impl BufRead) -> Result<String, TrunkError> {
    let mut line = String::new();
    input
        .take(LONGEST_REQUEST)
        .read_line(&mut line)
        .map_err(|error| {
            TrunkError::new(
                Code::WorkerRequest,
                format!("could not read from Trunk: {error}"),
            )
        })?;

    Ok(line)
}
