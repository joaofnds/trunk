# Trunk installs its own updates, signed with one key

Trunk updates itself on every copy it can replace, Homebrew's included, with no setting to
turn on first. Every package is signed with one key, and the app trusts its public half.
[architecture/updater.md](../architecture/updater.md) says how it works and
[updater-release.md](../updater-release.md) how a release feeds it.

## A Homebrew copy updates itself too

Fork, Tower, GitKraken, Sublime Merge, GitHub Desktop, VS Code and Zed all update
themselves, and the Homebrew cask of each says `auto_updates true`
([formulae.brew.sh](https://formulae.brew.sh/api/cask/fork.json) serves that field for
each). Trunk's cask says the same once a macOS target is on. Homebrew then compares the
version inside the installed app with the cask's, and `brew upgrade` leaves alone an app
that has already updated itself. It still upgrades one that has not, so either route works.
The casks named after a version, `trunk@<version>`, hold only Homebrew to that version. A
copy installed from one is offered updates like any other.

The updater was first built behind a prompt that asked the user to say the copy was not
Homebrew's, which left out everyone who installed the cask.

Copies in the Nix store, in the folders nix-darwin and Home Manager copy apps into, and in
Snap or Flatpak stay out, because those tools put their own version back the next time they
run. So do copies running from a mounted disk image or from the folder macOS moves an unopened
download to, because neither is where the app will be next time.

## One signing key

Each platform and installer kind had a key of its own, so that a package could not be
passed off as one for another platform. The signer already signs the package's file name,
which names its platform, so the app checks that name and one key does the same work. Five
keys would all have to be kept safe, and losing any one would strand every copy on that
platform. Sparkle and Tauri both use one key per app.

The signature covers the version as well as the bytes, so an old release cannot be offered as a
new one. That leaves nothing for a checksum in the feed to add, so the feed holds none.

The feed itself is not signed. Someone who can change a release's files can hide an update, or
take the oldest macOS out of the feed so that a Mac too old for a release installs it. They
cannot make a copy install anything the release workflow did not sign.

## Why Tauri's own feed is not used

`tauri-action` can sign during the build and write the feed itself. That puts the private key
in the environment of all four builds, where the build script of every dependency can read it.
A key that leaks cannot be replaced from inside the app, so Trunk signs in a job of its own,
in a step that holds the key and runs nothing but the signer. That job restores no cache, and
signs only packages whose hash one of the builds recorded, so a file swapped on the draft in
between is refused.

An earlier step of the same job compiles the tool that writes the feed, so a hostile build
script among that tool's dependencies could still tamper with the signer. The builds carry the
same risk already, since such a script there could change Trunk itself.

## macOS copies are not notarized

Trunk has no Apple Developer membership, so its macOS builds are ad-hoc signed. They update
all the same. On macOS 27.3, Apple Silicon and Intel copies opened from `/Applications`
replaced themselves there and restarted without a permission prompt, and the new copy
passed `codesign --verify` and carried no quarantine mark for Gatekeeper to stop at.

## An update that did not take is not an emergency

On macOS and Linux an installer that fails puts the old copy back, so Trunk says why and
carries on with the download still ready. On Windows it runs after Trunk has quit. The next
launch says which version is running, whether or not the update took. Blocking work and asking
for a reinstall, which the updater did before, cost the user a working app to protect against a
state the installer already undoes. Trunk still stops when an updated version cannot open the saved data, because
carrying on would move that data aside.

## What this does not cover

- A lost or leaked private key means every user installs Trunk by hand once, since a copy
  trusts only the key it was built with.
- A network that reaches GitHub only through a proxy needs the manual route, and so does one
  that answers GitHub's name with a private address, as some VPNs and NAT64 networks do.
- An AppImage is replaced by writing the new file where the old one was, so a computer that
  loses power during that write is left with a broken file and needs a new download.
- Raising the Ubuntu version the AppImage is built on can leave a copy on an older
  distribution with an update that does not start. The feed names a minimum version for macOS
  alone.
