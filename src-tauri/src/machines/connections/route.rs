use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use super::Connections;
use crate::machines::connection::Connection;
use crate::machines::notice::{Notice, Tell};
use crate::machines::open_repositories::OpenRepositories;
use crate::machines::reached::{Reached, Standing};
use crate::machines::{Refused, Request};

pub(in crate::machines) enum Route {
    There(Arc<Connection>, OpenRepositories),
    /// Where it is made, with nothing: it closes a repository no server holds, on a
    /// machine that is not connected or where the window has it not open.
    Here,
}

impl Connections {
    /// A close on a disconnected machine takes effect here under the lock. A connected
    /// machine handles closes in wire order. No connection is made to close a repository
    /// the window has not open.
    pub(in crate::machines) fn route(
        self: &Arc<Self>,
        request: &Request,
        tell: &Tell,
    ) -> Result<Route, Value> {
        let mut reached = self.once_no_try_keeps_a_request(&request.machine);
        if closes_what_is_not_open(&reached, request) {
            return Ok(Route::Here);
        }

        let made;
        (reached, made) = self.connection_of(reached, &request.machine, tell);
        let route = match made {
            Ok(connection) => {
                let known = &reached[&request.machine];
                Route::There(connection, known.open.clone())
            }
            Err(refused) => {
                if !closes_what_cannot_be_reached(&mut reached, request, tell) {
                    waits_for_its_machine(&mut reached, request, &refused, tell);
                    return Err(refused.rejection(&request.machine));
                }

                Route::Here
            }
        };
        drop(reached);

        Ok(route)
    }
}

/// A machine with no connection need not be reached to close a repository that
/// is not open. On a live connection an open can still be on its way.
fn closes_what_is_not_open(reached: &HashMap<String, Reached>, request: &Request) -> bool {
    request.closes()
        && reached
            .get(&request.machine)
            .is_none_or(|known| known.connection().is_none() && !known.open.holds(request.path()))
}

/// The machine is forgotten with its last repository, since nothing then waits for it,
/// unless it is being tried: the try forgets it then, when it is over.
fn closes_what_cannot_be_reached(
    reached: &mut HashMap<String, Reached>,
    request: &Request,
    tell: &Tell,
) -> bool {
    let Some(known) = reached.get(&request.machine) else {
        return false;
    };

    if !known.is_lost() || !request.closes() {
        return false;
    }

    known.open.keep(request);
    if !known.is_being_tried() && known.open.is_empty() {
        reached.remove(&request.machine);
        tell(Notice::connected(&request.machine));
    }

    true
}

/// The next try that reaches the machine opens the repository there, so a tab put back
/// while its machine is away needs no second request. The window closes one it will not
/// wait for.
fn waits_for_its_machine(
    reached: &mut HashMap<String, Reached>,
    request: &Request,
    refused: &Refused,
    tell: &Tell,
) {
    let why = match refused {
        Refused::Unavailable => return,
        Refused::Lost => None,
        Refused::Unreached(failure) => Some(failure),
    };

    if !request.opens() {
        return;
    }

    let known = reached.entry(request.machine.clone()).or_default();
    known.open.keep(request);
    if !known.is_lost() {
        known.standing = Standing::Lost;
        tell(Notice::not_connected(&request.machine, why));
    }
}
