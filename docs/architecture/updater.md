# Desktop updates

Trunk uses Tauri's updater verifier and native installer behind its own download
and lifecycle coordinator. GitHub Releases hosts the feed and the packages.
[updater-release.md](../updater-release.md) says how a release fills them and how a
target is turned on, and
[the decision record](../decisions/2026-12-26-trunk-installs-its-own-updates.md) why it
works this way.

A copy that cannot install updates still finds them. It asks GitHub for the latest
public release and links to that release's page, which needs no feed and no key.

## Which copies install updates

`src-tauri/src/updates/installation.rs` works out the target from the running
executable's architecture and the bundle marker Tauri writes into it, and
`src-tauri/updater-targets.json` lists the targets that are turned on. A Homebrew copy
installs updates as a copied one does. Debug and drive builds, unknown package types,
mounted or translocated applications, applications inside Homebrew's own Caskroom and
Cellar folders, and copies that Nix, nix-darwin, Home Manager, Snap or Flatpak put in
place do not. The path checks cannot recognize every tool that manages an installation.

On macOS, a window started through a link first starts again from the program the link
leads to (`src-tauri/src/desktop/start.rs`), because Tauri neither updates nor restarts an
app it reached through one. Homebrew's `trunk` command is such a link.

Release checks run after 15 seconds and every four hours while running.
A failed check gets at most three exponential retries with jitter. Checks pause
while downloading, while a downloaded update waits for installation, during
preparation, and during recovery. Resuming preserves the remaining check delay.
Background failures do not open the panel or show a notification; explicit checks
show errors in the panel.

The existing title bar shows an update icon after the repository controls only when an
update is available, downloading, or ready to restart. Idle and automatic checks add no
window controls. The icon stays in the same app-level location across repositories,
reviews, and interactive rebase, without adding a row or reducing content height. On a
copy that cannot install updates, clicking the icon opens the matching GitHub release in
the default browser. On one that can, the icon downloads the signed package, opens
progress and cancellation controls, or requests a restart. Hovering or focusing the icon
opens a compact anchored panel with the current state and its actions, even when release
notes are absent. Update details opens the matching GitHub release in the default
browser; release notes are not rendered inside Trunk. The panel follows its button in
the page, so Tab goes from the button into it and on to what comes after, and Escape
closes it. A completed download changes the button to its restart state without opening
a panel or showing a notification.

Check for Updates in the native menu starts a check immediately in manual, idle,
available, or ready state, on every copy. Other states open their anchored panel,
including download cancellation and recovery. An explicit menu request or an explicit
check error can reveal the control outside its usual actionable states. Restart requires
confirmation inside that panel, naming the exact downloaded version before draft
preparation begins. A changed version invalidates that confirmation. Updates use no
modal dialog. A downloaded update stays in memory until quit; checking again, including
a failed check, preserves it. There is no automatic installation or downgrade.

This interaction follows T3 Code's sidebar updater at commit
`c2e54e3ac9c8c0d5ceaf7df5acd4f4374fa19b6f`, adapted to Trunk's existing title bar,
icon button, and installation safeguards.

## Trust and bounded downloads

Manual release discovery requests the fixed GitHub API endpoint for this
repository's latest release. It accepts only a newer canonical stable version
tag, constructs the release-page link from that version, and never creates an
installable candidate from this response. The installer feed's trust rules remain
separate from release notices.

The app holds one public key, `plugins.updater.pubkey`, and the feed cannot choose
another. The signature covers the package's bytes, its file name and the version it was
released as, so an altered package, one built for another platform and an older release
offered under a newer number are all refused. The feed carries no checksum, which would add
nothing to that. On macOS the feed also names the oldest version the release runs on, and a
Mac below it says so and keeps the version it has. The feed itself is not signed, so that
name is advice and not protection.

When the feed serves a release this copy cannot take, the check falls back to the public
release notice, which links to the release's page.

The downloader allows HTTPS GitHub release endpoints and the official release
asset hosts. It validates each redirect, pins resolved public addresses, disables
proxies, and limits redirects to five. Corporate proxy-only networks therefore
need the manual update route. Metadata is limited to 256 KiB and 30 seconds;
artifacts to 128 MiB and 300 seconds. The limits cover streamed bytes and the whole
request, including resolution and redirects. Cancellation retains ownership until
the request settles. Network errors do not expose signed asset URLs.

The signature, the signed name and the signed version are checked when the download ends
and again before installing. Release notes are plain text.

## Preparing to restart

The Rust activity gate admits ordinary commands and independent workers while
open. A command's lease follows its real blocking work, even if its IPC caller
is cancelled. Preparation closes admission at once and then waits, off the main
thread, for the leases admitted before it to settle, so background work the user
never sees delays the restart rather than refusing it. Aborting or exiting ends
that wait. No flush is admitted until every earlier lease has settled. Startup
recovery still closes admission only when nothing is running. An ordinary read
also needs admission because opening preferences or
review data can migrate or quarantine files.

An editor whose full state cannot be restored refuses the restart at the click,
with a reason. Otherwise the frontend first waits for its pending IPC, and for
any native dialog still waiting on the user's answer, while Trunk stays usable.
A running push stays cancellable, a confirmed action reaches the backend before
the freeze, and the panel offers to cancel the restart. Native dialogs go
through `src/lib/dialog.ts`, and a lint rule refuses a direct plugin import.
Once nothing is pending the frontend freezes input everywhere but in the update
control, opens the panel, and captures each participant's draft generation. The
backend then issues a preparation token and waits for the work it admitted
earlier, which lasts as long as that hidden work runs. The panel offers to cancel
through that wait too.
Cancelling aborts the token and reopens Trunk with no draft flushed.
Only preferences and review-draft persistence commands may carry that token
through the closed gate. Flushes must finish and generations must still match
before installation starts. Commit draft updates serialize their whole-map
read/modify/write. A supported review composer saves its recovery context.

Native Quit and closing the main window participate in the gate. An accepted
exit prevents a later preparation. A preparation still waiting on earlier work
ends and lets the exit through. Once that earlier work has settled, preparation
and installation prevent a normal exit until the new copy is in place. Before
replacement, a checked window-state save runs on the main
thread, and the version being installed is recorded outside the application bundle.
Aborting reopens admission, invalidates repository caches, and refreshes
repositories and reviews after frontend input resumes.

On macOS a small shell opens the new copy once the old one has ended and Launch Services
no longer lists it (`src-tauri/src/updates/relaunch.rs`). Tauri's own restart opens it while
the old one is still quitting, and the Dock then shows Trunk twice
([tauri#16449](https://github.com/tauri-apps/tauri/issues/16449)). A copy that stays listed
after it ended is waited for no longer than about ten seconds.

The external review CLI remains a separate process. It can update the shared
review database while GUI admission is closed. SQLite and the existing schema
compatibility checks govern that coexistence; the updater does not acquire a
machine-wide lock over CLI work or external Git commands.

## When an update does not take

`trunk-updater.json` holds the version an installer was started for, and nothing once a
launch has settled it. A malformed or oversized record is kept and stops updating.

When an installer fails on macOS or Linux it puts the old copy back, so the panel says why,
work goes on and the download stays ready to try again. When macOS could not put the old
copy back either, the message says where it is. On Windows the installer runs after Trunk
has quit, so the next launch is the first to know how it went. Only an installer that
succeeds opens Trunk again.

A launch that finds a recorded version first checks that the preferences parse and that
the review database opens, before normal startup could quarantine either. Read-only
SQLite access may create WAL bookkeeping files. It does not migrate, quarantine or
change stored review data. When both open, Trunk clears the record and says that it was
updated, or that the version was not installed and which one is still running. When one
does not, it keeps the record, blocks work that could move that data aside, and advises
recovering the data or going back to the version that could read it. Nothing rolls back
on its own.

## What the tests cover

The Rust and window suites cover the coordinator, the signature check, bounded reads,
admission and cancellation, saved drafts and the feed. None of them replaces an installed
app, so a target is turned on only after the check in
[updater-release.md](../updater-release.md#before-adding-a-target).
