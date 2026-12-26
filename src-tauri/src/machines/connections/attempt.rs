use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError, mpsc};

use super::Connections;
use crate::machines::connection::{Connection, Reported};
use crate::machines::notice::{Notice, Tell};
use crate::machines::open_repositories::{Hidden, OpenRepositories, reopen};
use crate::machines::reach::Failure;
use crate::machines::reached::{Locked, Reached, Trying};
use crate::machines::{Name, Settings};

/// A try at connecting to a machine, which is being tried until this is over. A
/// try that stops in a panic is over too, so nothing waits for ever for it. It
/// borrows nothing, so the thread that begins a try can leave it to another.
pub(super) struct Try {
    connections: Arc<Connections>,
    pub(super) machine: String,
    number: u64,
    open: OpenRepositories,
    over: bool,
}

impl Try {
    /// The try is over, said under the hold of the lock in which its caller kept
    /// what it made, so that nothing that waited for it finds the machine before
    /// that.
    fn ends_under(mut self, reached: &mut HashMap<String, Reached>) {
        self.end(reached);
        self.over = true;
    }

    fn end(&self, reached: &mut HashMap<String, Reached>) {
        if let Some(known) = reached.get_mut(&self.machine) {
            known.trying = None;
        }
        self.connections.tried.notify_all();
    }
}

impl Drop for Try {
    fn drop(&mut self) {
        if self.over {
            return;
        }

        let mut reached = self
            .connections
            .reached
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.end(&mut reached);
    }
}

impl Connections {
    /// Try once to connect to `machine`, which is known, and keep the connection
    /// when one is made. The lock on the machines is let go while the connection is
    /// waited for and taken again before this returns, and the machine is being
    /// tried between the two.
    pub(super) fn attempt<'a>(
        self: &'a Arc<Self>,
        mut reached: Locked<'a>,
        settings: &Settings,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Failure>) {
        let trying = self.begins_a_try(&mut reached, machine);
        drop(reached);

        self.makes(trying, settings, tell)
    }

    pub(super) fn begins_a_try(
        self: &Arc<Self>,
        reached: &mut HashMap<String, Reached>,
        machine: &str,
    ) -> Try {
        let known = reached
            .get_mut(machine)
            .expect("a machine is known before it is tried");
        let number = self.tries.fetch_add(1, Ordering::Relaxed);
        known.trying = Some(Trying::Unanswered(number));

        Try {
            connections: Arc::clone(self),
            machine: machine.to_owned(),
            number,
            open: known.open.clone(),
            over: false,
        }
    }

    pub(super) fn makes<'a>(
        self: &'a Arc<Self>,
        trying: Try,
        settings: &Settings,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Failure>) {
        let made = self.connect(settings, &trying, tell);

        let mut reached = self.reached.lock().unwrap();
        if let Ok(connection) = &made {
            reached
                .get_mut(&trying.machine)
                .expect("a machine stays known while it is tried")
                .last_connection = Some(Arc::clone(connection));
        }
        trying.ends_under(&mut reached);

        (reached, made)
    }

    /// A new connection to the machine of `trying` that has opened each repository
    /// the window has open there and told `tell` its server was replaced, and that
    /// the machine is connected when `tell` was told it is not. When it ends it is
    /// made again, by its own thread, so a tab hears of a machine it can no longer
    /// reach with no request. The deadline says when the try is out of grace, and
    /// the try is given up when the deadline says it has had its time.
    fn connect(
        self: &Arc<Self>,
        settings: &Settings,
        trying: &Try,
        tell: &Tell,
    ) -> Result<Arc<Connection>, Failure> {
        let machine = trying.machine.as_str();
        let named = machine.to_owned();
        let open = trying.open.clone();
        let relay = tell.clone();
        let reported = move |reported| match reported {
            Reported::Change(change) => {
                if let Some(change) = open.as_the_window_names_it(&named, change) {
                    relay(Notice::Repository(change));
                }
            }
            Reported::ReviewsWritten => relay(Notice::Reviews),
        };
        let (connections, lost, told) = (Arc::clone(self), machine.to_owned(), tell.clone());
        let ended = move || connections.replace(&lost, &told);
        let (connections, waited_for, told) = (Arc::clone(self), machine.to_owned(), tell.clone());
        let number = trying.number;
        let out_of_grace = move || connections.out_of_grace(&waited_for, number, &told);

        let connection = Arc::new(Connection::start(
            settings,
            machine,
            &self.deadline,
            Box::new(out_of_grace),
            reported,
            ended,
        )?);
        let (opened, was_not_connected) = self.open_where_a_server_answered(machine);
        let replaces_a_server = !opened.is_empty();
        for (path, hidden) in opened {
            let name = Name {
                machine,
                path: &path,
            };
            self.opens_again(&connection, &name, hidden, tell);
        }
        if replaces_a_server {
            tell(Notice::Reviews);
        }
        if was_not_connected {
            tell(Notice::connected(machine));
        }

        Ok(connection)
    }

    /// Open the repository `name` on `connection`, waiting no longer than the deadline
    /// says, and tell `tell` its server was replaced. A repository that opens after that
    /// is told of again, since its tab has meanwhile found it not open.
    fn opens_again(
        &self,
        connection: &Arc<Connection>,
        name: &Name<'_>,
        hidden: Hidden,
        tell: &Tell,
    ) {
        let (opened, waited_for) = mpsc::channel();
        let given_up = opened.clone();
        self.deadline.opens(Box::new(move || {
            let _ = given_up.send(());
        }));

        let path = name.path.to_owned();
        let late = Notice::server_replaced(name);
        let (connection, told) = (Arc::clone(connection), tell.clone());
        std::thread::Builder::new()
            .name("machine-reopening".into())
            .spawn(move || {
                reopen(&connection, &path, hidden);
                if opened.send(()).is_err() && !connection.has_ended() {
                    told(late);
                }
            })
            .expect("start the thread that opens a repository again");

        let _ = waited_for.recv();
        // Until this is dropped an opening still counts as in time, so one that ends while
        // the window is being told would never be told of.
        drop(waited_for);

        tell(Notice::server_replaced(name));
    }

    /// The repositories the window has open on `machine`, whose new server has just
    /// sent its first message, and whether the window was told the machine is not
    /// connected. From this hold of the lock on, the machine is no longer one that
    /// is not connected, so a request for it waits for the try to be over and is
    /// sent on the new connection: a command the window makes when it hears a
    /// server was replaced is not rejected, and a repository closed after this,
    /// which the new server is asked to open, is closed there. One closed before
    /// this is not among those returned. The try is out of grace too late to say
    /// anything from here on.
    fn open_where_a_server_answered(&self, machine: &str) -> (BTreeMap<String, Hidden>, bool) {
        let mut reached = self.reached.lock().unwrap();
        let known = reached
            .get_mut(machine)
            .expect("a machine stays known while it is tried");
        let was_not_connected = std::mem::take(&mut known.lost);
        known.trying = Some(Trying::Answered);
        let open = known.open.all();
        drop(reached);

        (open, was_not_connected)
    }

    /// The try numbered `number` at `machine` has gone on for longer than goes
    /// unsaid. When it keeps the window waiting, the machine is not connected from
    /// now on, as after a try that failed: `tell` is told so, with no reason since
    /// the try may yet be answered, and each request that waited for the try is
    /// rejected. All under one hold of the lock, so no request made once the
    /// window was told waits. A try that is over, or that a server has answered,
    /// is none that keeps the window waiting.
    fn out_of_grace(&self, machine: &str, number: u64, tell: &Tell) {
        let mut reached = self.reached.lock().unwrap();
        let Some(known) = reached.get_mut(machine) else {
            return;
        };

        if !known.is_kept_waiting_by(number) {
            return;
        }

        known.lost = true;
        tell(Notice::not_connected(machine, None));
        drop(reached);
        self.tried.notify_all();
    }
}
