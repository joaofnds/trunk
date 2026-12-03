# Machines reach each other through Tailscale Serve

Status: accepted 2026-12-03 (TRUNK-546), before any of it was built. João ruled four
things: Tailscale Serve is the one route and ssh goes, sharing is a per-machine
setting that answers with no window open, a machine lists the repositories its recent
picker lists, and only the user's own tailnet login is served. The rest of this record
was chosen without his direction and stays unsettled until he rules, named where it
appears: the socket the server listens on, the WebSocket, discovery by probing, and
what happens to the `ssh://` name.

It replaces two parts of
`2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`: the
section "The transport is the user's own ssh", and the bound "The server gives a
caller nothing an SSH login as that user did not already give", whose new bound is
under Trust below. Its section "When the connection ends" is amended under One server,
many viewers. The rest of that record stands, its three unsettled choices included:
the server is the Trunk installed on the repository's machine, both ends run the same
version, repository commands go to the server and app commands stay, what a server
sends is not trusted with the window, and the wire carries the messages in
`docs/architecture/serve-wire.md`.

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

**Sharing is a setting on each machine.** Turned on, it installs a login item that
runs `trunk serve` with no window, and adds one `tailscale serve --bg` mapping that
forwards a Trunk-only HTTPS port to that server. Turned off, it removes the mapping
and the login item and stops the server. Trunk touches only its own mapping and never
runs `tailscale serve reset`, which clears the user's other mappings. A machine that
agents work on rarely has a Trunk window open, so the server cannot depend on one
(João, 2026-12-03). The server runs inside the user's login session, so the keychain
and the agent socket a push or a signed commit needs are there, which an `sshd` login
did not promise. When the installed Trunk changes version, the server exits and the
login item starts the new one, so a viewer never meets a server older than the app
installed beside it.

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

That bound holds only if nothing on the sharing machine can reach the server without
passing through Serve. A server on the loopback interface does not hold it: any
process on the machine, another macOS account's included, can connect and write the
header itself, then commit, push and run the repository's hooks as the user. So the
server listens on a Unix socket in a directory only the user can open, and Serve
forwards to that socket. Tailscale's documentation says forwarding to a socket needs
root, and gives the instruction only for Linux and the open source build; whether the
Standalone and App Store apps can forward to a user's socket is the first thing the
build must observe. Where a variant cannot, sharing is not offered on it, rather than
falling back to loopback (unsettled: João has not ruled on a Mac with other accounts).

The listener answers only a WebSocket upgrade whose `Host` is the machine's own tailnet
name, and nothing else: no plain HTTP route and no CORS preflight. A browser cannot set
the login header on a WebSocket, so a web page on either machine has no request it can
forge.

**Discovery is Tailscale's machine list** (unsettled). The viewing Trunk reads the
tailnet's machines from the Tailscale client on its own machine, keeps the ones owned
by its own login, and asks each online one on the Trunk port whether a Trunk answers.
A peer owned by anyone else is never asked. Each machine shows as offline, online and
not sharing, or sharing, with its Trunk version. No registry: Tailscale already knows
every machine, and whether Trunk answers is the one fact it lacks.

**A machine lists the repositories its recent picker lists.** Choosing a machine shows
the repositories that machine's own Trunk lists when its recent picker opens (Cmd+R on
a Mac) (João, 2026-12-03), less the ones it opened on another machine. Those are app
preferences on that machine, which the server refuses today, so this is one new server
request that reads them. It is the one exception to "app commands stay", and it reads
and never writes. A repository an agent made on a machine where Trunk never opened it,
a fresh worktree for one, is not on that list (unsettled: how the user reaches it).

**Tabs say which machine.** A tab's title names the machine, "atlas on delta".
Grouping and colouring tabs by machine is TRUNK-552's to decide.

**One connection per machine, as now** (unsettled). It is a WebSocket through Serve
carrying the messages the stdio stream carries. The marker line that skipped a login
shell's output has nothing to skip and goes. The heartbeat stays, so a dead link is
noticed without waiting for the next click. The `ssh://` name, `TRUNK_SSH`, the
process-group handling of the ssh child and `just serve-ssh` go with ssh. What names a
repository on another machine instead is decided in the first build step, and the
glossary entry for a machine changes with it.

## One server, many viewers

An ssh-started server lived and died with one connection. This one serves every
viewer, so state the server keeps per process today becomes per connection or per
repository with a count of who uses it:

- What a connection opened is closed when it ends, and a repository two viewers have
  open stays open until both close it.
- What one viewer chooses for its own view, a hidden branch for one, stays with that
  viewer. Today the server keeps one hidden set per repository path.
- After a reconnect the window still opens the repository again and re-reads
  everything, but the server it reaches may be the same one. A fetch it started
  before the drop is still running, and is shown and cancellable from the new
  connection.
- A stuck connection must not hold the server or another viewer.

## What it costs

- Trunk reaches no machine without Tailscale. The users this was built for have it.
- Serve needs MagicDNS and HTTPS certificates on the tailnet
  (https://tailscale.com/kb/1312/serve). Turning HTTPS on publishes every machine name
  and the tailnet's DNS name to a public certificate log, and Tailscale advises
  against it where a name is sensitive (https://tailscale.com/kb/1153/enabling-https).
  Trunk says this before it turns sharing on, and says what is missing when sharing
  cannot start. `tailscale serve --http` serves without a certificate; whether it still
  sends the login header has not been observed.
- The server outlives every connection, and its state has to follow (One server, many
  viewers).
- A login item and a Serve mapping persist on the machine until sharing is turned off.

## Not yet observed

Each of these is proven by the first build step that depends on it, with Tailscale
running on two machines:

- That Serve forwards a WebSocket, adds the login header to the upgrade request, and
  can forward to a Unix socket from each Mac variant without root.
- That an app can read the machine list and owners, and add and remove its mapping,
  through the Tailscale CLI of the Standalone and App Store variants, and where that
  CLI is on each.
- How Trunk tells the user that HTTPS is off, given the CLI's own interactive prompt
  for it.
- What a round trip costs through Serve. The figures in the 2026-12-02 record were
  measured through a local `sshd`.

## What was ruled out

- **Keeping ssh**, for the setup cost above.
- **ssh beside Serve**, as a second route. Every connection behaviour would be built
  and tested twice. João chose one route (2026-12-03).
- **Tailscale SSH.** Tailscale's Mac apps cannot be its server.
- **A loopback listener**, for the local accounts under Trust.
- **A registry service**, for the reason under Discovery.
- **Pairing with a one-time token**, as T3 Code does. It is the answer for another
  person's machine, which is out of scope, and the login check needs none.
- **Making each Trunk its own tailnet machine** with Tailscale's embedded library. It
  is a Go library, a new dependency in a new language, and each Trunk would be a
  second machine in the user's machine list.
