# Each machine gets a tab group the user can overrule

Date: 2026-12-08. Status: accepted.

## The problem

A window can hold repositories from several machines, and their tabs mix with the local
ones. A remote tab names its machine on its label ("atlas" plus the Monitor glyph and
"delta"), so a strip with many remote tabs repeats the machine name on each of them, and
nothing keeps one machine's repositories together. Tab groups (TRUNK-552) can hold them,
which raises four questions: whether Trunk groups them by itself, what happens when the
user rearranges what Trunk made, where the machine's name and connection show, and what a
folded group says when a machine behind it drops off.

## What the established clients do

- **GitKraken.** "Automatically group worktree tabs together", in Preferences > UI
  Customization, is on by default. With it on, two or more open tabs of one repository
  (the repository and its worktrees) are grouped in the tab bar, and a group ends when
  fewer than two of its tabs are open. The docs give no way to take one tab out of a
  group short of turning the setting off
  ([GitKraken Desktop interface](https://help.gitkraken.com/gitkraken-desktop/interface/),
  [Preferences](https://support.gitkraken.com/start-here/preferences/), read 2026-12-08).
- **Chrome.** A tab opened from a grouped tab joins that group, and Chrome has no
  setting to stop it. Users who did not want the group are left ungrouping tabs by hand
  ([openai/codex#64389](https://github.com/openai/codex/issues/64389), 2026-11-27, read
  2026-12-08).
- **VS Code.** Remote - SSH gives each host its own window, and the window names the
  host once, in its title as `[SSH: hostname]`, rather than on each editor tab
  ([Remote Development using SSH](https://code.visualstudio.com/docs/remote/ssh), read
  2026-12-08).
- **Zed.** An SSH project opens in a window of its own. This comes from a third-party
  pull request's testing notes
  ([openchamber/openchamber#7386](https://github.com/openchamber/openchamber/pull/7386)),
  not Zed's docs, so it is unconfirmed.
- **Not checked.** Fork, Tower, Sublime Merge and GitHub Desktop are believed, from
  memory, to open no repository on another machine, so they have nothing to compare.
  JetBrains Gateway was not checked.

GitKraken shows that an automatic group, on by default behind a setting, is accepted.
GitKraken and Chrome together show the complaint to avoid: an automatic group the user
cannot step out of, one tab at a time.

## Decisions

### 1. Trunk makes a machine's group when the first repository on it opens

Opening a repository on a machine puts its tab at the end of that machine's group. The
group is made on first use and named after the machine. A folded group unfolds, and a
closed one reopens whole with the new tab at its end. "Group each machine's tabs", in
Settings > Tabs, is on by default as GitKraken's setting is. Turned off, it makes no new
group and leaves the groups already made. João agreed to the automatic group on
2026-12-07.

### 2. The user's arrangement wins

A tab the user moves out of its machine's group stays out the next time it opens, and
moving it back ends that. Ungrouping a machine's group stops Trunk making one for that
machine. The color the user gives a machine's group is the one its next group takes, and
a group the user makes skips the colors machines keep. This answers the complaints
above: each automatic placement can be overruled for one tab or one machine, with no need
to turn off the whole feature. João agreed on 2026-12-07.

### 3. The chip names the machine once

The chip of a machine's group leads with the Monitor glyph, muted while the machine is
connected (M-a, João's pick on 2026-12-07). Its tabs drop the glyph and the machine name
from their labels, as VS Code names the host once per window. Their accessible names and
tooltips keep "atlas on delta", because a screen reader that moves from tab to tab never
reads the chip. A tab of another machine that the user put in the group keeps its own
machine on its label.

### 4. A folded chip takes over its tabs' connection signs

A folded group hides its tabs, and with them each tab's sign that its machine is not
connected. A folded chip, a project group's as well as a machine's, shows the Monitor
glyph in the worst tone among its machines: the spinner while a try is under way, then
red for a machine that needs a change, then amber. It also lists each machine's standing
in its accessible name and tooltip. An open project group's chip shows nothing, since its
tabs show it.

### 5. Tabs saved before the change are gathered once

The first launch after the upgrade, with the setting on, gathers the remote tabs that no
group holds into one group per machine, made where that machine's first tab stands. Later
launches leave the strip as saved. I settled this, since without it the feature would do
nothing for the tabs a user already has.

## Reversing

What Trunk remembers about machines, meaning the group it made for each, each machine's
color, the machines the user ungrouped and the repositories the user moved out, is saved
as `machines` under the `tab_groups` key, beside the groups rather than on them. Dropping
the feature means removing the placement on open and the gather at first launch, and
ignoring that value. The groups Trunk made stay as ordinary groups the user can ungroup.
