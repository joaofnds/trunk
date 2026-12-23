use trunk_review::anchor::{Anchor, Side, Source};
use trunk_review::reviewdb::{drafts, stale};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::fixtures::comments::{draft, on_lines, submission};

/// Connect without ever blocking, so a full accept queue is reported rather
/// than waited on. `UnixStream::connect` sleeps instead on Linux.
///
/// The returned stream is held only to keep its slot in the queue occupied.
fn nonblocking_connect(path: &std::path::Path) -> std::io::Result<std::os::unix::net::UnixStream> {
    use std::os::fd::FromRawFd;

    // SAFETY: `socket` returns an owned descriptor or -1. On success it is
    // handed straight to `UnixStream`, which closes it on drop; on failure
    // there is nothing to close.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` is the descriptor just created and is not owned elsewhere.
    let stream = unsafe { std::os::unix::net::UnixStream::from_raw_fd(fd) };
    stream.set_nonblocking(true)?;

    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    addr.sun_family = libc::sa_family_t::try_from(libc::AF_UNIX).expect("AF_UNIX fits");
    let bytes = path.as_os_str().as_encoded_bytes();
    assert!(
        bytes.len() < std::mem::size_of_val(&addr.sun_path),
        "the subscriber's socket path does not fit in sockaddr_un",
    );
    for (slot, byte) in addr.sun_path.iter_mut().zip(bytes) {
        // The kernel wants the path's raw bytes back. A byte above 127 is a
        // reinterpretation here, not a narrowing, so a non-ASCII temp directory
        // still connects.
        *slot = byte.cast_signed();
    }

    // SAFETY: `addr` is a fully initialised `sockaddr_un` owned by this frame
    // and `fd` is still open, owned by `stream`.
    let rc = unsafe {
        libc::connect(
            fd,
            std::ptr::addr_of!(addr).cast::<libc::sockaddr>(),
            libc::socklen_t::try_from(std::mem::size_of::<libc::sockaddr_un>())
                .expect("the address size fits"),
        )
    };
    if rc == 0 {
        return Ok(stream);
    }
    Err(std::io::Error::last_os_error())
}

/// The event-driven counterpart of the poll (João 2026-08-31): the writer
/// rings a unix-socket doorbell, `store_revision` decides whether the wakeup
/// means anything. No timer anywhere in the production path, and none in
/// these tests either: `sync` blocks until every ring delivered so far has
/// been processed, so each assertion below is about what the subscriber did
/// rather than about how long the test was willing to wait.
#[test]
fn store_events_fire_on_a_foreign_commit() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &foreign,
        &canonical,
        submission("from another process"),
        1_000,
    )
    .unwrap();

    assert!(events.sync(), "the feed must still be live");
    assert!(
        matches!(
            events.try_recv(),
            Some(reviewdb::events::StoreEvent::Changed { .. }),
        ),
        "a foreign revision-bumping commit must produce an event",
    );
}

/// The listener's half of the contract, which the two tests above cannot
/// reach: they assert that a quiet write never rings, so the listener never
/// runs. Here the doorbell is rung with no write behind it at all. The
/// module's promise is that a coalesced or spurious ring is verified against
/// `store_meta.revision` and discarded, so nothing is announced.
#[test]
fn store_events_ignore_a_ring_with_no_commit_behind_it() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    reviewdb::events::ring(ctx.data_dir());

    assert!(events.sync(), "the feed must still be live");
    assert!(
        events.try_recv().is_none(),
        "a ring with no revision movement behind it must announce nothing",
    );
}

/// The other half of that promise: two bumping writes must leave the
/// subscriber announcing the revision it ended at, not the one it passed
/// through. The listener compares against `store_meta.revision` rather than
/// counting doorbells, so however the two rings interleave with the two
/// commits, what it reports is where the store actually is.
#[test]
fn store_events_announce_where_two_commits_left_the_store() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&foreign, &canonical, submission("first"), 1_000).unwrap();
    submit(&foreign, &canonical, submission("second"), 1_000).unwrap();

    assert!(events.sync(), "the feed must still be live");
    let revision = reviewdb::open(ctx.data_dir())
        .unwrap()
        .read(reviewdb::revision)
        .unwrap();

    // Drain: the two rings may arrive as two events or as one, depending on
    // whether the listener got to the first before the second landed. Both
    // are correct. What must hold is where the subscriber ends up.
    let mut last_seen = None;
    while let Some(event) = events.try_recv() {
        match event {
            reviewdb::events::StoreEvent::Changed { revision } => last_seen = Some(revision),
            reviewdb::events::StoreEvent::Refused => panic!("unexpected event: Refused"),
        }
    }

    assert_eq!(
        last_seen,
        Some(revision),
        "the last announced revision must be where the two commits left the store",
    );
    assert_eq!(
        events.baseline(),
        Some(revision),
        "and the subscriber must have accounted for it",
    );
}

/// A write can land between the subscriber starting up and its listener first
/// running. Here the socket is
/// bound before the baseline revision is read, so such a write is either
/// already in the baseline or queued in the socket backlog — never lost.
///
/// The assertion is the invariant, not the event. A test that accepted both
/// an event and no event would pass with the window reopened, because a lost
/// commit and a commit already in the baseline both show up as no event. What
/// separates them is the baseline itself: if nothing was announced, the
/// commit must already be inside it. `baseline` exposes that, so the two
/// cases are told apart rather than both waved through.
#[test]
fn store_events_survive_a_commit_racing_the_subscribe() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let before = reviewdb::open(ctx.data_dir())
        .unwrap()
        .read(reviewdb::revision)
        .unwrap();
    let foreign = reviewdb::open(ctx.data_dir()).unwrap();

    let writing = std::thread::spawn(move || {
        submit(&foreign, &canonical, submission("racing"), 1_000).unwrap();
    });
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();
    writing.join().unwrap();

    assert!(events.sync(), "the feed must still be live");
    let revision = reviewdb::open(ctx.data_dir())
        .unwrap()
        .read(reviewdb::revision)
        .unwrap();
    assert_ne!(
        revision, before,
        "the racing commit must have bumped the revision, or this test races nothing",
    );
    match events.try_recv() {
        // The commit landed after the baseline: it must have been announced.
        Some(reviewdb::events::StoreEvent::Changed { revision: seen }) => {
            assert_eq!(
                seen, revision,
                "the announced revision must be the current one"
            );
        }
        // Nothing was announced, so the only way the commit was not lost is
        // that the baseline already contained it. This is the arm that fails
        // when the socket binds after the baseline is read.
        None => {
            assert_eq!(
                events.baseline(),
                Some(revision),
                "a commit that produced no event must already be in the baseline",
            );
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

/// A peer that connects and never writes must not be able to stall the feed.
/// `identify` reads the connection to tell a barrier from a doorbell, and a
/// read with no deadline would park the listener thread forever: the loop
/// never reaches `accept` again, every later doorbell goes unread, and a
/// running watch goes deaf without erroring. The read therefore gives up,
/// and a peer that says nothing in time is treated as the doorbell it
/// most likely is.
#[test]
fn store_events_survive_a_peer_that_connects_and_says_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let socket = std::fs::read_dir(ctx.data_dir().join("w"))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().and_then(|e| e.to_str()) == Some("sock"))
        .expect("the subscriber's socket");
    // Held open for the rest of the test by scope alone: the listener must be
    // wedged on it while the commit below rings.
    let _mute = std::os::unix::net::UnixStream::connect(&socket).unwrap();

    // A real commit behind the mute peer. If the listener is stuck on it,
    // this doorbell is never processed and the event never arrives.
    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &foreign,
        &canonical,
        submission("behind a mute peer"),
        1_000,
    )
    .unwrap();

    // The barrier is the assertion everywhere else in this file, but here it
    // is the thing under test: a wedged listener never acknowledges, so a
    // bare `sync()` would hang instead of failing. Run it on its own thread
    // and give it a deadline, so the wedge is reported rather than waited on.
    let (done, settled) = std::sync::mpsc::channel();
    let barrier = std::thread::spawn(move || {
        let live = events.sync();
        let event = events.try_recv();
        let _ = done.send(());
        (live, event)
    });
    assert!(
        settled
            .recv_timeout(std::time::Duration::from_secs(10))
            .is_ok(),
        "a silent peer must not stall the listener: the feed stopped answering",
    );
    let (live, event) = barrier.join().unwrap();

    assert!(live, "the feed must still be live");
    assert!(
        matches!(event, Some(reviewdb::events::StoreEvent::Changed { .. })),
        "a commit behind a silent peer must still be announced",
    );
}

/// `ring` deletes the socket of a peer it cannot connect to, reading the
/// failure as a subscriber that died without cleaning up. But a listener that
/// is merely busy fails a connect too: a bound socket whose accept queue is
/// full turns one away. Deleting on that answer unbinds a live subscriber — no
/// later `ring` can find it, because `ring` lists the directory the entry was
/// just removed from, and the feed goes deaf with no error anywhere.
///
/// The backlog is filled deliberately rather than waited on: the pending
/// connections are the observable state that makes the next connect fail, so
/// the race is driven, not raced.
#[test]
fn store_events_survive_a_doorbell_that_cannot_connect() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let socket = std::fs::read_dir(ctx.data_dir().join("w"))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().and_then(|e| e.to_str()) == Some("sock"))
        .expect("the subscriber's socket");

    // Wedge the listener on a peer that says nothing, so it stops draining the
    // backlog, then fill the queue until a fresh connection can no longer be
    // completed. That is the state a writer's doorbell has to survive.
    //
    // Filled with connections that cannot block: on Linux a blocking connect to
    // a full backlog sleeps forever instead of refusing.
    let mute = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    let mut pending = Vec::new();
    loop {
        match nonblocking_connect(&socket) {
            Ok(stream) => pending.push(stream),
            Err(_) => break,
        }
        assert!(
            pending.len() < 10_000,
            "the accept queue never filled: this test can no longer create \
             the condition a doorbell has to survive",
        );
    }

    // A doorbell now meets a queue that will take no more. The subscriber is
    // alive, so its socket must still be there afterwards.
    reviewdb::events::ring(ctx.data_dir());

    assert!(
        socket.exists(),
        "a refused doorbell must not delete a live subscriber's socket: the \
         feed can never be rung again once the path is gone",
    );

    // And the feed must still work end to end once the wedge clears.
    drop(pending);
    drop(mute);
    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&foreign, &canonical, submission("after a refusal"), 1_000).unwrap();

    assert!(events.sync(), "the feed must still be live");
    assert!(
        matches!(
            events.try_recv(),
            Some(reviewdb::events::StoreEvent::Changed { .. })
        ),
        "a commit after a refused doorbell must still be announced",
    );
}

/// `sync` must wait out a full accept queue rather than call the feed dead.
///
/// The queue is left full when `sync` is called, so the race the doorbell test
/// above only sometimes hits is this test's whole subject.
#[test]
fn sync_waits_out_a_full_accept_queue_instead_of_reporting_a_dead_feed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let socket = std::fs::read_dir(ctx.data_dir().join("w"))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().and_then(|e| e.to_str()) == Some("sock"))
        .expect("the subscriber's socket");

    let mute = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    let mut pending = Vec::new();
    loop {
        match nonblocking_connect(&socket) {
            Ok(stream) => pending.push(stream),
            Err(_) => break,
        }
        assert!(pending.len() < 10_000, "the accept queue never filled");
    }
    // Do not re-probe to confirm the queue is full: the listener is live and
    // frees a slot as it drains, so a probe can find it open again.
    assert!(
        !pending.is_empty(),
        "the accept queue refused the first connection, so nothing was queued \
         and sync would not have to wait for anything",
    );

    // Release the wedge and go straight into sync, with the queue still full.
    // A sync that gives up on one refusal fails here; one that waits for the
    // listener to drain succeeds.
    drop(pending);
    drop(mute);
    assert!(
        events.sync(),
        "sync read a full accept queue as a dead feed: a busy listener refuses \
         exactly as an absent one does, so one refusal cannot decide it",
    );
}

/// `ring` must still reclaim a socket whose
/// subscriber died without dropping it. `Drop` removes the file on any
/// orderly exit, so only a crash leaves one — and a crashed owner's path
/// refuses connections exactly as a busy live one does. The pid in the name
/// is what tells them apart, so this test names a pid that cannot be running.
#[test]
fn store_events_reclaim_a_socket_whose_owner_is_gone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let ring_dir = ctx.data_dir().join("w");
    std::fs::create_dir_all(&ring_dir).unwrap();

    // A pid above the system's ceiling, so it is not merely free now but
    // cannot be running — `kill` answers ESRCH for it (pid 0 would not do:
    // it addresses the caller's process group and reports success). Bound
    // and leaked: the listener is dropped while the path stays, which is
    // what a crash leaves behind.
    let orphan = ring_dir.join("999999-0.sock");
    drop(std::os::unix::net::UnixListener::bind(&orphan).unwrap());
    assert!(
        orphan.exists(),
        "the leaked socket file is the precondition"
    );

    reviewdb::events::ring(ctx.data_dir());

    assert!(
        !orphan.exists(),
        "a socket whose owner is gone must be reclaimed, or every later ring \
         pays a failed connect for a subscriber that will never return",
    );
}

/// The bind-to-accept window `subscribe` documents rests on one
/// kernel property: a socket that is bound but not yet being accepted on still
/// completes an incoming connection, queueing it until the listener starts.
/// `subscribe`'s doc comment argues from that property, and nothing tied the
/// argument to an executable check until this test.
///
/// The window is stood up directly rather than raced for: a socket bound and
/// held with no thread ever accepting on it is exactly the state `subscribe`
/// is in between its bind and its `thread::spawn`. A doorbell arriving then
/// must be delivered, not refused, so `ring` never reaches the branch that
/// could unlink it.
///
/// This is not the busy-listener case above. There a thread accepts and is
/// merely behind, and the connection is genuinely refused; the pid check is
/// what saves the socket. Here nothing has ever accepted and the connect
/// succeeds outright, which is the stronger guarantee and the one the doc
/// comment claims.
#[test]
fn a_doorbell_is_queued_by_a_socket_that_is_bound_but_not_yet_accepting() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let ring_dir = ctx.data_dir().join("w");
    std::fs::create_dir_all(&ring_dir).unwrap();

    // A subscriber caught mid-`subscribe`: this process owns the pid in the
    // name, and the listener is bound and held without ever accepting.
    let socket = ring_dir.join(format!("{}-0.sock", std::process::id()));
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();

    std::os::unix::net::UnixStream::connect(&socket).expect(
        "a socket bound but not yet accepted on must queue a doorbell rather \
         than refuse it: `subscribe` reads the store and allocates between its \
         bind and its spawn, and the window is only harmless because a \
         doorbell landing in it is still delivered",
    );

    reviewdb::events::ring(ctx.data_dir());

    assert!(
        socket.exists(),
        "a doorbell arriving before the listener accepts must not unlink the \
         subscriber: it is mid-`subscribe`, and deleting its path makes every \
         later ring blind to a feed that is about to come up",
    );

    // The queued connection is really there to be taken, which is what makes
    // the window lossless rather than merely non-destructive.
    listener
        .set_nonblocking(true)
        .expect("the listener accepts a mode change");
    listener
        .accept()
        .expect("the doorbell queued during the window must still be waiting");
}

#[test]
fn store_events_stay_silent_for_a_draft_autosave() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    drafts::autosave(&foreign, &canonical, &draft("typing…", None), 1_000).unwrap();

    assert!(events.sync(), "the feed must still be live");
    assert!(
        events.try_recv().is_none(),
        "a draft autosave commits without bumping the revision — no event",
    );
}

/// The poll tests below drive the loop rather than waiting on it: the test
/// supplies the ticker, so `run_cycle` returns only once that cycle's work is
/// done and every assertion is about what the loop did, not about how fast the
/// scheduler got to it. The wall clock made these fail under `cargo mutants`,
/// which saturates the machine (João 2026-08-31).
#[test]
fn poll_announces_a_foreign_commit_on_the_next_cycle() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(ctx.data_dir(), ticker, move || {
        let _ = emitted.send(());
    });

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &foreign,
        &canonical,
        submission("from another process"),
        1_000,
    )
    .unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    changes
        .try_recv()
        .expect("a foreign revision-bumping commit must be announced");
}

#[test]
fn poll_started_before_the_stores_directory_exists_announces_the_first_commit() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let never_opened = ctx.data_dir().join("on-a-machine-trunk-never-ran-on");
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(&never_opened, ticker, move || {
        let _ = emitted.send(());
    });

    let foreign = reviewdb::open(&never_opened).unwrap();
    submit(
        &foreign,
        &canonical,
        submission("the first comment on this machine"),
        1_000,
    )
    .unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    changes
        .try_recv()
        .expect("the first commit to a store must be announced");
}

#[test]
fn poll_stays_silent_when_another_connection_only_creates_the_store() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let never_opened = ctx.data_dir().join("on-a-machine-trunk-never-ran-on");
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(&never_opened, ticker, move || {
        let _ = emitted.send(());
    });

    reviewdb::open(&never_opened).unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    assert_eq!(
        changes.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty),
        "an empty store holds nothing to read again"
    );
}

/// Pins the defect c625d134 fixed: the baseline must be read on the calling
/// thread, not the spawned one, or a foreign write landing before the spawned
/// thread is first scheduled is silently never announced. Asserts thread
/// identity rather than timing, so it cannot pass by winning a race.
#[test]
fn the_poll_baseline_is_read_on_the_calling_thread() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();

    let _poll = reviewdb::poll::spawn_ticked(ctx.data_dir(), ticker, || {});

    assert_eq!(
        driver.baseline_thread(),
        Some(std::thread::current().id()),
        "the baseline must be read on the calling thread, not the spawned one",
    );
}

#[test]
fn a_draft_write_triggers_no_emit() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(ctx.data_dir(), ticker, move || {
        let _ = emitted.send(());
    });

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    drafts::autosave(&foreign, &canonical, &draft("typing…", None), 1_000).unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    assert!(
        changes.try_recv().is_err(),
        "the draft autosave moves data_version but not the revision — no emit",
    );
}

#[test]
fn a_staleness_pass_that_moves_a_thread_announces_it() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut request = submission("this line is wrong");
    request.target = on_lines(Anchor {
        commit_oid: snapshot,
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    });
    submit(&store, &canonical, request, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    stale::recompute(&store, &canonical).unwrap();

    assert!(
        store.read(reviewdb::revision).unwrap() > before,
        "a thread that went stale must reach the panel and the CLI watcher",
    );
}
