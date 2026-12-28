# A closed tab group keeps its place in the strip

Date: 2026-12-07. Status: accepted.

## The problem

Close Group closes every repository in a tab group and keeps the group, so it can be
reopened under the same name and color with the same repositories. The kept group has to
live somewhere the user can find it, and Trunk has no bookmarks bar or tab list menu to
hold it. Two further questions follow: what reopening does with a repository that will
not open, and where a kept group goes when the tabs around it move.

## What the established clients do

Among the Git clients `AGENTS.md` names, only GitKraken groups repository tabs, and only
on its own terms: since 12.4.1 it puts a repository's worktree tabs together in the tab
bar, behind a setting on by default, with no groups of the user's and nothing to close
([GitKraken Desktop interface](https://help.gitkraken.com/gitkraken-desktop/interface/),
[release notes](https://help.gitkraken.com/gitkraken-desktop/current/)). Fork's users ask
for what Trunk builds here: tabs grouped by project
([fork-dev/Tracker#2712](https://github.com/fork-dev/Tracker/issues/2712)) and a saved
group of tabs to open again by name
([fork-dev/TrackerWin#617](https://github.com/fork-dev/TrackerWin/issues/617)). Fork
answers the second with workspaces, a separate list of repositories rather than a place
in the strip. The browsers are the closer prior art:

- **Chrome.** Close Group takes the group off the tab strip and saves it to the left end
  of the bookmarks bar, from where a click reopens it with its name and color; More >
  Tab groups lists it too. Ungroup and Delete group do not save it
  ([uncluttr, "Chrome Tab Groups Disappeared? Here's Where They Went"](https://www.uncluttr.net/blog/chrome-tab-groups-disappeared)).
  The same page exists because users lose closed groups: a hidden bookmarks bar, a
  disabled "Show tab groups" setting, or the bar's overflow menu each hide them.
- **Firefox.** Save and close group takes the group off the tab bar and lists it under
  the List all tabs menu, where a click reopens it
  ([Mozilla Support, "Tab groups in Firefox"](https://support.mozilla.org/en-US/kb/tab-groups),
  read from a search excerpt because the page did not load for a fetch;
  [Mozilla Connect discussion](https://connect.mozilla.org/t5/discussions/help-shape-the-future-of-tab-groups-in-firefox/m-p/89104),
  where a user reports that the menu is missing in vertical tabs mode, which makes
  saved groups hard to get back).

Both browsers move a closed group out of the strip, and both draw complaints that users
cannot find it afterwards.

## Decisions

### 1. The closed group stays where it stood, as a hollow chip

A closed group stays in the strip as a chip in its lane color: the ring the open chip
has, with no fill and no band. A click reopens the group, and a right-click opens a menu
with Reopen Group and Forget Group. João chose this look (S-a) on 2026-12-07 from live
prototypes, over a chip in a menu and a list in a popover, accepting that each closed
group takes a chip's width in the strip. Keeping the chip in place avoids the complaints
above, since there is no second place to look.

### 2. The chip keeps its place while the tabs around it move

The chip names the item it follows: a tab, another closed chip, or the strip's start.
When that item leaves, by a drag, a move or a close, the chip follows the item before
it, so it stays where it is rather than travelling with a tab. A tab dropped just
before the chip lands before it, Move Left or Right steps an ungrouped tab over it, and
the chip itself does not drag. João chose "stays in place" on 2026-12-07.

### 3. A repository that fails to reopen leaves the group

A repository that cannot be opened, on reopen or at launch, closes with the usual toast
and leaves the group. When it was the group's last open tab, the group closes instead
and keeps every tab that failed, in the group's order, so a group none of whose
repositories open stays closed with all of them. This overrides the shaping's first
proposal, which kept a failed repository in the group's list. João chose "Drop it" on
2026-12-07. The browsers offer no precedent here, since a URL always opens. A repository
on a machine that is not connected has not failed. It keeps its tab and its place in the
group, and opens once the machine is connected.

### 4. Bulk closes keep the groups they empty

Close All and Close Others close each group they empty whole, so it stays as a closed
chip, folded groups included. A group they leave a tab in stays open around that tab. A
single tab's close leaves its group as before, and the group goes when its last tab does.
A blank tab holds no repository to reopen, so no closed group keeps one.

## Reversing

The closed groups are saved under the `tab_groups` key beside the open groups, as
`closed`, each with its name, color, the item it follows and its saved tabs. Moving them
out of the strip later needs no migration of that key, only a different place to draw
them.
