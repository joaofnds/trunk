//! Each connection carries one session, the standard streams of a `trunk serve` started
//! for it alone.
//!
//! So nothing one viewer chooses reaches another, and a command running when a connection
//! drops finishes.

mod admission;
mod carry;
mod executable;
mod refused_connection;
mod sessions;

use std::path::Path;
use std::sync::Arc;

use tokio::net::TcpListener;

pub(crate) use admission::Admission;
use admission::Admissions;
pub(super) use admission::sessions_at_once;
use executable::Executable;
use sessions::Sessions;

use super::accounts::OthersSignIn;
use super::arrivals::Arrivals;
use super::deadlines::{Deadline, Deadlines};
use super::last_exit;
use super::signals::Signals;
use super::wall_clock;

/// Every stop it means exits 0, so launchd, which starts the listener again only when it
/// fails, leaves it stopped. A failure exits 1, and why it exited goes to `last_exit`.
#[must_use]
pub(super) fn run(port: u16, admission: Admission, last_exit: &Path) -> i32 {
    let ended = Executable::now().map(Arc::new).and_then(|executable| {
        let listening = listen(port, admission, Arc::clone(&executable));
        tauri::async_runtime::block_on(listening).map(|ended| (ended, executable))
    });
    let (code, reason) = match ended {
        Ok((Ended::Told, _)) => (0, "ended when told to".to_owned()),
        Ok((Ended::ToldAgain, _)) => (0, "told again to end while its sessions ended".to_owned()),
        Ok((Ended::OthersSignIn(others), _)) => {
            (0, format!("this Mac does not share, as {others}"))
        }
        Ok((Ended::Replaced, executable)) => {
            let error = executable.replace_this_process();
            failed(&format!("the updated Trunk could not be started: {error}"))
        }
        Err(error) => failed(&error.to_string()),
    };
    last_exit::record(last_exit, wall_clock::now(), &reason);

    code
}

fn failed(reason: &str) -> (i32, String) {
    eprintln!("trunk serve: {reason}");
    (1, reason.to_owned())
}

enum Ended {
    Told,
    ToldAgain,
    OthersSignIn(OthersSignIn),
    Replaced,
}

async fn listen(
    port: u16,
    admission: Admission,
    executable: Arc<Executable>,
) -> std::io::Result<Ended> {
    let mut signals = Signals::of_this_runtime()?;
    if let Some(others) = admission.others().await? {
        return Ok(Ended::OthersSignIn(others));
    }

    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    say(&format!("listening on {}", listener.local_addr()?));
    let deadlines = admission.deadlines.clone();
    let mut arrivals = Arrivals::new(
        async move || listener.accept().await.map(|(connection, _)| connection),
        deadlines.clone(),
        Arc::clone(&admission.refusals),
    );
    let sessions = Sessions::default();
    let (ends, mut ended_by) = tokio::sync::mpsc::unbounded_channel();
    let admissions = Admissions::new(admission, Arc::clone(&executable), sessions.clone(), ends);
    let mut update_waits = false;
    // Made once per look rather than on every turn of the loop, so connections that
    // keep arriving do not put the look off.
    let look = deadlines.passed(Deadline::Update);
    tokio::pin!(look);

    let ended = loop {
        tokio::select! {
            connection = arrivals.next() => admissions.begin(connection),
            Some(ended) = ended_by.recv() => break ended,
            () = &mut look => {
                look.set(deadlines.passed(Deadline::Update));
                if executable.is_replaced() {
                    if admissions.nobody_served() {
                        break Ended::Replaced;
                    }
                    if !update_waits {
                        say("updated, starts again once no viewer is served or let in");
                        update_waits = true;
                    }
                }
            }
            () = signals.next() => break Ended::Told,
        }
    };

    drop(arrivals);
    sessions.end_each();
    tokio::select! {
        () = wind_down(&ended, &sessions, &deadlines) => {}
        () = signals.next() => return Ok(Ended::ToldAgain),
    }

    if matches!(ended, Ended::Replaced) && signals.let_go() {
        return Ok(Ended::Told);
    }

    Ok(ended)
}

async fn wind_down(ended: &Ended, sessions: &Sessions, deadlines: &Deadlines) {
    if !matches!(ended, Ended::Replaced) {
        return sessions.all_ended().await;
    }

    tokio::select! {
        () = sessions.all_ended() => {}
        () = deadlines.passed(Deadline::Sessions) => {}
    }
}

/// Write `line` on standard output, which says what the listener does. The listener
/// goes on when nothing reads it.
pub(super) fn say(line: &str) {
    use std::io::Write;

    let _ = writeln!(std::io::stdout(), "{line}");
}
