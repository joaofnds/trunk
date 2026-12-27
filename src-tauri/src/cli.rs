//! Runs before any Tauri machinery, so a CLI invocation never activates the GUI and a
//! running app never sees it.

pub(crate) mod lookup;
pub mod review;

use clap::{Parser, Subcommand};
use trunk_git::environment::Environment;

#[derive(Parser)]
#[command(
    name = "trunk",
    bin_name = "trunk",
    version,
    about = "Trunk, a desktop Git client. Run it with no arguments to open the app."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read and answer code reviews from the terminal
    Review {
        #[command(subcommand)]
        cmd: review::ReviewCmd,
    },
}

/// Run the CLI and return the process exit code.
///
/// Output goes to stdout, errors to stderr with a nonzero exit and no partial write.
/// Usage mistakes exit 2, store and repo failures exit 1, help and version exit 0.
#[must_use]
pub(crate) fn run(args: &[String], environment: &Environment) -> i32 {
    // The release binary is `windows_subsystem = "windows"` and gets no console, so
    // `trunk.exe review list` typed into cmd.exe would print nothing without the
    // parent's.
    //
    // Interactive use on Windows is unverified.
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }

    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(usage) => {
            let _ = usage.print();
            return usage.exit_code();
        }
    };
    let Command::Review { cmd } = cli.command;

    let identifier = crate::context::<tauri::Wry>().config().identifier.clone();
    match review::run(cmd, &identifier, environment, &mut std::io::stdout()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{}: {}", e.code, e.message);
            1
        }
    }
}
