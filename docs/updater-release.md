# Feeding the in-app updater

A stable release carries `latest.json`, the feed that installed copies read to find, download
and check their next version. [architecture/updater.md](architecture/updater.md) says what
the app does with it, and
[the decision record](decisions/2026-12-26-trunk-installs-its-own-updates.md) why there is one
key and why Trunk signs in a job of its own.

Two files turn updates on:

- `src-tauri/updater-targets.json` lists the targets that update in the app. A copy built for
  any other target points its user at the release page.
- `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` is the public half of the signing
  key. The private half is the `UPDATER_KEY` secret of the GitHub repository.

| Target | Updates from |
|---|---|
| `darwin-aarch64` | `Trunk_<version>_aarch64.app.tar.gz` |
| `darwin-x86_64` | `Trunk_<version>_x64.app.tar.gz` |
| `linux-x86_64-appimage` | `Trunk_<version>_amd64.AppImage` |
| `windows-x86_64-nsis` | `Trunk_<version>_x64-setup.exe` |
| `windows-x86_64-msi` | `Trunk_<version>_x64_en-US.msi` |

While a macOS target is in the file, the cask that `scripts/homebrew-cask.sh` writes says
`auto_updates true`, and a test holds the two together. A user can tell Homebrew to leave apps
that update themselves alone, so a cask that said it with no macOS target would keep that user on
an old version.

A target added to the file reaches users one release late. The release that adds it teaches
copies to update, and the release after that is the first they can install from inside the
app.

## What the release workflow does

Each build records the hashes of the packages it made, and the workflow's `publish` job refuses
a draft that holds any other package. Before that, once every build has uploaded its files to the
draft, the `updater-feed` job takes three steps of `scripts/updater-feed.sh`:

1. `download` fetches the package of each target in the file from the draft, and refuses one
   that no build of this run recorded.
2. `sign` signs each for the release's version. It is the only step that holds the key.
3. `publish` has the `trunk-update-release` tool check each signature the way the app will and
   write the feed, and adds that to the draft.

A missing package, a missing or wrong key, and a package larger than the 128 MiB the app
downloads each fail the job, which leaves the release a draft. A re-run signs again and
replaces the feed, unless the release is published by then, since installed copies already
read its feed. A pre-release gets no feed, because GitHub never serves one as the latest
release.

The feed holds a version and, for each target, the package's address and signature. For macOS
it also holds the oldest macOS the release runs on, taken from `minimumSystemVersion`. Raising
that version leaves older Macs on the version they have, even where a release in between would
still run on them, because a copy only ever looks at the latest release.

## The signing key

Make a key and give it to the repository with:

```sh
mise exec -- bun tauri signer generate -p '' -w ~/trunk-updater.key
gh secret set UPDATER_KEY < ~/trunk-updater.key
```

Then put the contents of `~/trunk-updater.key.pub` in `plugins.updater.pubkey`, store
`~/trunk-updater.key` somewhere safe, and delete both files. Keep them out of the repository
folder, where a commit could pick them up.

GitHub never shows a secret again, so that stored copy is the only one that can sign from
anywhere else. A copy of Trunk trusts only the key it was built with. If the key is lost or
leaks, make a new one and release with it, and every user installs that release by hand. Say
so in its notes: older copies refuse it as not signed for them, and do not suggest installing
it by hand, because a release that someone tampered with looks the same to them.

## Before adding a target

Update a real copy of that target from one version to the next, and check that it restarts
as the new version in the same place, with its tabs and its commit draft, and that it says
"Trunk was updated to" the new version. On macOS, keep Trunk in the Dock first and check
that it still has one icon there. Then do it once more with the old version started through
a link to the program inside the app, which is what Homebrew's `trunk` command is. Then give
it a package that is signed and broken, and check that the old version keeps working and
says why. On Windows Trunk has quit by then and nothing opens it again, so open the old
version yourself, and check that it has its tabs and its commit draft and says that the new
version is not installed.
