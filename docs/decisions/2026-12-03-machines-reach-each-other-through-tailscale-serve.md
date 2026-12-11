# Machines reach each other through Tailscale Serve

Status: accepted 2026-12-03 (TRUNK-546), before any of it was built. João ruled four
things: Tailscale Serve is the one route and ssh goes, sharing is a per-machine
setting that answers with no window open, a machine lists the repositories its recent
picker lists, and only the user's own tailnet login is served. He then ruled that a Mac
with more than one account does not share, that the system's service accounts do not
count toward it, that a machine's folders can be browsed for a repository its Trunk
never opened, that every device with the owner's login is let in with no pairing, and
that a tagged device and a device signed in with another person's login stay refused
(2026-12-05).
The rest of this record was chosen without his direction and stays unsettled until he
rules. Named where they appear: the WebSocket, discovery by probing, what happens to the
`ssh://` name, which accounts a person signs in to the account rule counts, and the
secret that guards the loopback port.

It replaces two parts of
`2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`: the
section "The transport is the user's own ssh", and the bound "The server gives a
caller nothing an SSH login as that user did not already give", whose new bound is
under Trust below. Its section "When the connection ends" is amended under One
listener, a session per connection. The rest of that record stands, its three unsettled choices included:
the server is the Trunk installed on the repository's machine, both ends run the same
version, repository commands go to the server and app commands stay, what a server
sends is not trusted with the window, and the wire carries the messages in
`docs/architecture/serve-wire.md`. Sharing makes the same version at both ends harder
to keep, and nothing enforces it yet (What it costs).

The user runs coding agents on several of their own machines joined by Tailscale. From
whichever one they sit at, they review the code agents write on the others. João's
case: three Macs, T3 Code sessions on each.

## Why not ssh

Reaching another machine through the user's `ssh` needs every machine to accept SSH
logins. Tailscale's documentation says only its open source `tailscaled` build can be
a Tailscale SSH server on macOS, and its App Store and Standalone apps cannot
(https://tailscale.com/kb/1193/ssh, https://tailscale.com/docs/concepts/macos-variants).
So each Mac needs Remote Login turned on, and each viewing machine's key in every other
machine's `authorized_keys`: six entries for three machines. That is setup outside
Trunk that Trunk cannot do, and a missing entry surfaces only as ssh's own last line
of error.

## The decision

**Sharing is a setting on each machine.** Turned on, it installs a LaunchAgent in the
user's login session that runs `trunk serve --port 47811` with no window, listening on
`127.0.0.1:47811`, and adds one `tailscale serve --bg` mapping that forwards a
Trunk-only HTTPS port, 47801, to that listener. launchd starts the agent at login and
again whenever the listener fails, a crash among them, no more often than every ten
seconds. Every stop the listener means, told to or because the Mac may not share,
exits 0 and writes why to a last-exit line the Settings dialog shows, and launchd
leaves it stopped, so a reason that holds cannot start it again in a loop. Turn On
first unmaps the port and stops a listener launchd runs, and waits until launchd no
longer has the job, so it writes the secret and the agent, and removes the last-exit
line an earlier run left, only once no listener of its can read or write them. The
dialog so never shows an old reason as the new one, and the secret the mapping
carries is the one the listener read. A listener on the port that launchd does not
run, such as one started by hand, is one the dialog names, and Turn On is not offered
until it ends. Sharing reads as on only when Serve maps the port behind the secret on
disk. Turned off, it removes the mapping, stops the listener, and
once launchd no longer has the job, which it keeps until the listener's process has
ended, removes the agent, the secret and the last-exit line, so the line the
listener writes as it ends goes with them. Turn On and Turn Off run one at a time
within one Trunk, whichever of its windows asks. Two Trunks running at once, the
released app and a development build, are not held to that, and a development build
offers Turn Off wherever a piece of sharing exists. Trunk touches only its own
mapping, the `/` handler on 47801, which it removes with `--set-path=/` since `off`
without it removes every handler on the port (Tailscale 1.106.4,
`cmd/tailscale/cli/serve_v2.go`, `removeWebServe`), and never runs
`tailscale serve reset`, which clears the user's other mappings. A machine that
agents work on rarely has a Trunk window open, so the server cannot depend on one
(João, 2026-12-03). The server runs inside the user's login session, where the
keychain and the agent socket a push or a signed commit needs are expected to be,
which an `sshd` login did not promise. That a push and a signed commit work from it is
not yet observed. When the installed Trunk is replaced, the listener notices at the
next upgrade from the owner, refuses it with `503`, ends its sessions, waiting thirty
seconds at most, and replaces its own process with the new binary. So a new
connection never meets a server older than the app installed beside it, while a
session started before the update runs the old binary until it ends. Only a Trunk
installed in `/Applications` or `~/Applications` under the released identifier offers
sharing, so a development build never writes the agent. When that Trunk starts and
finds an agent naming a program that no longer exists, as after the app was moved, it
points the agent at itself, and it leaves an agent naming a program still there alone,
so a second copy of Trunk cannot take sharing over.

**Trust is the tailnet login.** Tailscale Serve adds `Tailscale-User-Login` to every
request it forwards from the tailnet and strips any copy the caller sent
(https://tailscale.com/kb/1312/serve). The server answers a request only when that
login is the one its own machine is signed in to Tailscale with, decoded as RFC 2047
where Tailscale encodes it. There is no pairing and no token. A tagged device sends no
login and is refused, and a tagged machine has no login of its own, so it cannot
share. Opening a repository on another person's machine is out of scope (João,
2026-12-03). The new bound: a caller gets what the user could do sitting at the
sharing machine, and the callers are every device signed in with the user's tailnet
login, a phone included.

That bound holds only if nothing on the sharing machine can reach the server except
as another machine through Serve. There are two other routes. Through Serve, a process
on the sharing machine can dial the machine's own Serve name and arrive with the
owner's login, so the listener lets a connection in only when `X-Forwarded-For`, which
Serve replaces with the real source, carries exactly one address and that address is
none of this machine's tailnet addresses, and the viewing Trunk refuses a name of its
own machine before it dials. Directly, the listener is on the loopback
interface, where any process on the machine can connect and write every header itself:
a process of another account, a system service account such as Nix's `_nixbld`
builders, and a container the user runs, which reaches the Mac's loopback through
`host.docker.internal` (observed 2026-12-04 with Docker Desktop).

So the listener admits only a request whose path starts with a secret. Turn On writes a
fresh one, 256 random bits in hex, to `sharing-secret` beside the last-exit line in the
released build's data directory, or the folder `TRUNK_DATA_DIR` names, which the agent
passes on to the listener, readable by the user alone, and maps 47801 to
`http://127.0.0.1:47811/<secret>`. Serve keeps a target's path in front of every
request it forwards, so a request for `/` arrives as `/<secret>/` (observed
2026-12-04). The listener reads the file when it starts, compares the path's first
segment with it in constant time before it reads any header, and answers `404` to a
request without it. Only a head that is no complete HTTP request is answered before
that, with `400`. With no file, or one it cannot read, it admits nothing.
It never writes the secret to its output or its last-exit line. Turn Off deletes the
file.

On a Mac with another account a person signs in to, a process of that account could
read the secret from Turn On's arguments, or hold the listener's port, as the
residuals below say, and then commit, push and run the repository's hooks as the
user, so Trunk does not offer sharing there either (João, 2026-12-03). The listener
counts the accounts when it starts and again at every upgrade from the owner, about
10 ms of `dscl` each (`/usr/bin/time -p`, three runs, 2026-12-04). When more than one
counts it refuses, or refuses the upgrade with `503`, and ends, saying why in its
last-exit line.

Which accounts a person signs in to was chosen in shaping, by an advisor's reading
checked against this Mac's records, and João has not ruled on it. The account rule
counts an account with a UID of 500 or more or with a password, and the Guest account
when the login window offers it. It leaves out the system's service accounts, such as
Nix's `_nixbld` builders (João, 2026-12-05). That accepts what the secret does not keep
out: a process of a service account can read the secret from `ps` during Turn On, or
hold the listener's port while the listener is not on it, as the residuals below say.
Counting them instead would stop every Mac with Nix's builders from sharing. The rule
reads only the accounts the Mac keeps itself, so a Mac whose search path, the one in
effect or the custom one, names a directory server's node besides `/Local/Default` does
not share either, since whose accounts sign in there cannot be counted (TRUNK-546.6
review, 2026-12-04).

Naming the process at the other end of a connection was tried first and did not
survive being built: a Trunk signed ad hoc, as releases are, that forks `netstat` or
reads the `pcblist` sysctl sees no sockets at all (observed 2026-12-04, macOS 27.2.1).
`lsof` does not name it either, since run as the user it lists only the user's own
sockets, and the other end is Tailscale's network extension, which runs as root
(`lsof -nP -iTCP -sTCP:LISTEN` named only the user's processes while root ran that
extension, observed 2026-12-04).

These routes stay open whatever the checks:

- **The secret in transit.** Turn On passes the target to `tailscale serve` as an
  argument, and macOS lets any account read another's arguments with `ps`, so a
  process of another account or a service account polling `ps` during Turn On can
  read the secret (observed 2026-12-04). It is good until the next Turn On.
- **The secret at rest.** A container the user runs with their home directory mounted
  can read the file, as can any process that runs as the user.
- **Every device with the owner's login.** Any process on any device signed in with
  the user's login, a container on the viewing machine included, is admitted, since
  Tailscale names the device's login and not the program. Closing this needs pairing
  each viewer with the sharing machine, and João ruled that sharing needs none: the
  devices on his tailnet are the ones that may connect (2026-12-05).
- **A port squatter.** While Trunk's listener is not on 47811, after a crash or before
  the user logs in, any local process can bind that port, and Serve then forwards
  viewers' connections to it with the owner's login and the secret. The Settings
  dialog names the program holding the port and does not turn sharing on. A viewer
  that authenticated the server would close this, and none does.
- **The same-user proof.** `/Library/Tailscale/sameuserproof-*` is readable by the admin
  group, so an admin could use tailscaled's local API as the owner. An admin can
  already `sudo`, and on a one-account Mac the admin is the owner.
- **Eight connections at a time.** The listener reads the heads of at most eight
  connections at once and gives each ten seconds. Any process on the machine, a
  container through `host.docker.internal` included, can hold all eight by opening
  connections and sending nothing, renewing them every ten seconds, and viewers are
  turned away while it does. It costs availability and nothing else.
- **A router of the owner's.** A device signed in with the owner's login that routes
  other traffic into the tailnet, such as a subnet router, forwards it as its own, so
  that traffic would arrive with the owner's login. The bound's callers would then
  include whatever can send through such a device. This is inference from how
  Tailscale's subnet routers translate addresses, and has not been observed.

A Unix socket only the user can open would close the loopback route without a
secret, and Serve accepts one as a target, but the Standalone app's tailscaled cannot
reach it. Its network extension runs in the App Sandbox, which lets it open files only under `/Library/Tailscale/` and
root's group containers, and connecting to a socket in a user's directory fails with
"operation not permitted" whatever the socket's permissions (observed 2026-12-03,
Tailscale 1.106.3).

The listener answers only a WebSocket upgrade whose `Host` is the machine's own tailnet
name, and nothing else: no plain HTTP route, no CORS preflight, and no upgrade that
carries an `Origin`. A page open in a browser on any of the user's devices can open a
WebSocket to the machine's Serve name, and Serve adds the user's login to it, because
the request does come from the user's device. A browser sends `Origin` on every
WebSocket it opens (RFC 6455, section 4.1) and Trunk's own viewer sends none, so the
listener refuses any upgrade that carries one.

**Discovery is Tailscale's machine list** (unsettled). The viewing Trunk reads the
tailnet's machines from the Tailscale client on its own machine, keeps the ones owned
by its own login (the client's status lists each machine's owner), and asks each online
one but itself on the Trunk port whether a Trunk answers, since its own listener and
its own viewer both refuse a connection to itself.
A peer owned by anyone else is never asked. Each machine shows as offline, online and
not sharing, or sharing, with its Trunk version. No registry: Tailscale already knows
every machine, and whether Trunk answers is the one fact it lacks.

**A machine lists the repositories its recent picker lists.** Choosing a machine shows
the repositories that machine's own Trunk lists when its recent picker opens (Cmd+R on
a Mac) (João, 2026-12-03), less the ones it opened on another machine. Those are app
preferences on that machine, which the server refuses today, so this is one new server
request that reads them, `recent_repositories`. A repository Trunk never opened on that
machine, a worktree an agent made there for one, is reached by browsing that machine's
folders, as the Open dialog browses this one's (João, 2026-12-03). A second request,
`folder_entries`, lists a folder's subfolders for that. Those two are the only exceptions
to "app commands stay", and both read and never write. Neither acts on a repository, so
both sit in the machine command set rather than the repository set:
`recent_repositories` takes no repository at all (commit 59856add), and reaching
`folder_entries` by a `tailnet://` name would mean naming a folder as a repository
(commit 81ed1632).

**Tabs say which machine.** A tab's title names the machine, "atlas on delta".
Grouping and colouring tabs by machine is TRUNK-552's to decide.

**One connection per machine, as now** (unsettled). It is a WebSocket through Serve
carrying the messages the stdio stream carries. The marker line that skipped a login
shell's output has nothing to skip and goes. The heartbeat stays, so a dead link is
noticed without waiting for the next click. The `ssh://` name, `TRUNK_SSH`, the
process-group handling of the ssh child and `just serve-ssh` go with ssh. A repository
on another machine is named `tailnet://<machine><path>` (unsettled). Trunk runs the first
Tailscale client it finds of `/Applications/Tailscale.app/Contents/MacOS/tailscale`,
`/usr/local/bin/tailscale` and `/opt/homebrew/bin/tailscale`, and `TRUNK_TAILSCALE`
names another. It runs the client with `TAILSCALE_BE_CLI=1`. Without it, the client
inside Tailscale.app started from anything but a shell, a Trunk opened from the Finder
or the listener launchd starts, opens the Tailscale app, prints "The Tailscale GUI
failed to start" and exits 0 (observed 2026-12-04, Tailscale 1.106.4).

## One listener, a session per connection

An ssh-started server lived and died with one connection. The listener outlives every
connection, and for each one it lets in it starts a `trunk serve` session of its own,
which ends when that connection does. So what a session keeps stays per connection, as
it did over ssh:

- What a connection opened is closed when it ends.
- What one viewer chooses for its own view, a hidden branch for one, stays with that
  viewer.
- A stuck connection holds no other viewer, and the listener ends every session when
  it is told to stop.
- Two viewers of one repository are two processes, each with its own watcher.
- After a reconnect the window opens the repository again in a new session. A fetch
  the old session started is not shown in the new one.

One server holding every viewer's state was ruled out. Each command would have to
know which connection sent it and each repository count who has it open, to gain only
the fetch shown across a reconnect.

## What it costs

- Trunk reaches no machine without Tailscale. The users this was built for have it.
- Serve needs MagicDNS and HTTPS certificates on the tailnet
  (https://tailscale.com/kb/1312/serve). Turning HTTPS on publishes every machine name
  and the tailnet's DNS name to a public certificate log, and Tailscale advises
  against it where a name is sensitive (https://tailscale.com/kb/1153/enabling-https).
  Trunk says this before it turns sharing on, and says what is missing when sharing
  cannot start. `tailscale serve --http` serves without a certificate; whether it still
  sends the login header has not been observed.
- The listener outlives every connection, and a session per connection costs a
  process for each viewer (One listener, a session per connection).
- A LaunchAgent and a Serve mapping persist on the machine until sharing is turned off.
- After a restart the machine answers nothing until the user logs in, since the agent
  runs in the login session.
- A sharing Mac with no window open does not update itself, since the updater runs in
  a window, while the viewers do. The viewer does not compare versions yet, so builds
  that differ can misread each other: a viewer and a server on either side of
  5393c285, which changed how rendered markup is sent, cannot show each other's
  comments and rendered Markdown. TRUNK-554 makes the viewer say which end is older,
  and it must land before the first release that contains `serve`.
- macOS asks before an app reads a repository under Documents, Desktop, Downloads or
  iCloud Drive. On a sharing Mac nobody may be there to answer, so a viewer opening
  one waits or fails. The Settings dialog says so.
- An app moved to the Bin leaves the agent and the mapping behind, and the viewer sees
  the machine as not answering until Turn Off runs from a Trunk installed again.

## Observed

On one Mac running the Standalone app, Tailscale 1.106.3, with a request from that Mac
to its own Serve name (2026-12-03):

- Serve forwards a WebSocket upgrade to a loopback server and carries frames both
  ways. The upgrade request carries `Tailscale-User-Login`, and a copy the caller sent
  is replaced with the real login. `Tailscale-User-Name` arrives RFC 2047 encoded.
- `Host` is the machine's tailnet name with the Serve port.
- The CLI, run as the user with no root, adds a `--bg` mapping on its own HTTPS port
  beside an existing one and removes only that port's mapping with `off`. The
  Standalone app's CLI is `/Applications/Tailscale.app/Contents/MacOS/tailscale`, and
  `/usr/local/bin/tailscale` is a shell script that runs it.

From a second Mac on the same home network, both on the Standalone app 1.106.3, with
`tailscale ping` reporting a direct path at 6 to 17 ms:

- The plain request and the upgrade arrived with the real login, a forged copy
  replaced, and the second Mac's tailnet address in `X-Forwarded-For`.
- Opening the WebSocket took 45 to 119 ms. On an open connection, a 100-byte message
  and its echo took 9.2 to 9.4 ms at the median of each of three runs of 50, and
  11.6 ms at worst.
  A 1 MiB message and its echo took 68 to 160 ms. The scripts were Python with no
  tuning, so these bound the transport from above.

Sharing, with the release build in `/Applications` on two Macs on the same home
network, Tailscale 1.106.4 (2026-12-04):

- With sharing turned on through the Settings dialog and no Trunk window open, the
  listener ran with launchd as its parent on `127.0.0.1:47811`, Serve mapped 47801 to
  it beside an existing mapping on 443, and the second Mac opened a repository on the
  first and showed its history.
- After Turn Off, `tailscale serve status --json` was what it had been before Turn On,
  nothing listened on 47811 or 47801, `launchctl print` exited 113 for the label, and
  the agent, the secret and the last-exit line were gone.

## Not yet observed

Each of these is proven by the first build step that depends on it:

- A push and a signed commit from a session the listener started.
- What Login Items shows for the agent, which carries no team identifier, and whether
  its entry goes after Turn Off.
- What happens when macOS asks to read a repository under Documents on a sharing Mac
  nobody is at.
- What `launchctl bootstrap` does with a label the user turned off in Login Items.
- A Mac whose search path names a directory server, which the account rule refuses.
- A link between two networks, where Tailscale may relay.
- What `X-Forwarded-For` carries for a request that reaches the machine over IPv6.
- Whether a standard, non-admin account can run the Standalone app's CLI. Until then
  the Settings dialog shows the CLI's refusal as a reason this Mac cannot share.
- The App Store variant: where its CLI is, and whether its sandbox allows the same.
- How Trunk tells the user that HTTPS is off, given the CLI's own interactive prompt
  for it.

## What was ruled out

- **Keeping ssh**, for the setup cost above.
- **ssh beside Serve**, as a second route. Every connection behaviour would be built
  and tested twice. João chose one route (2026-12-03).
- **Tailscale SSH.** Tailscale's Mac apps cannot be its server.
- **A Unix socket**, which the Standalone app's sandbox cannot reach (under Trust).
- **A registry service**, for the reason under Discovery.
- **Pairing with a one-time token**, as T3 Code does. It is the answer for another
  person's machine, which is out of scope, and the login check needs none.
- **Making each Trunk its own tailnet machine** with Tailscale's embedded library. It
  is a Go library, a new dependency in a new language, and each Trunk would be a
  second machine in the user's machine list.
