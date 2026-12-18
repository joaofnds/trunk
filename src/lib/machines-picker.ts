// What the recent picker lists of the user's other Macs (#272): how each one
// stands, and the run of items the keys move through.

import { Fzf, type FzfResultItem } from "fzf";
import { isTrunkError } from "./invoke.js";
import { folderName } from "./path.js";
import { displayPositions } from "./path-filter.js";
import { matchRecents } from "./recent-filter.js";
import { relativeLabel } from "./relative-time.js";
import type { RecentRepo } from "./store.js";
import type { StatusDotTone } from "./ui/StatusDot.svelte";

/** A Mac signed in with this Mac's login, as `list_macs` answers it. */
export interface Mac {
	name: string;
	online: boolean;
	/** When the tailnet last saw it, as Tailscale writes the time, for a Mac
	 *  that is offline. */
	last_seen: string | null;
}

/** The user's other Macs, or why this Mac lists none. */
export type Macs =
	| { kind: "no_tailscale" }
	| { kind: "off"; why: string }
	| { kind: "tagged" }
	| { kind: "no_magic_dns" }
	| { kind: "listed"; macs: readonly Mac[]; https: boolean };

/** What kept a Mac from being reached. */
export type Unreached =
	| "not_sharing"
	| "no_answer"
	| "other_version"
	| "full"
	| "busy"
	| "not_serving"
	| "broken_sharing"
	| "other";

/** A repository a Mac lists as recent: `name` is how the window opens it,
 *  `tailnet://<machine><path>`, and `path` is where it is on that Mac. */
export interface RepositoryThere {
	name: string;
	path: string;
}

/** What `machine_recent_repositories` answers. */
export type Recent =
	| {
			kind: "sharing";
			repositories: readonly RepositoryThere[];
			dropped: number;
	  }
	| { kind: "not_connected" }
	| { kind: "unavailable" }
	| { kind: "unreached"; reason: Unreached; why: string }
	| { kind: "failed"; why: string };

/** A subfolder of a folder on a Mac: `name` is how the window opens it,
 *  `tailnet://<machine><path>`, and `modified` when it last changed, in seconds
 *  since the Unix epoch. */
export interface EntryThere {
	name: string;
	path: string;
	repository: boolean;
	/** Whether Finder hides it there. */
	hidden: boolean;
	modified: number;
}

/** What `machine_folder` answers: the folder at `path`, named `name` as the
 *  window opens it when it is a `repository`, with its subfolders newest first. */
export type FolderThere =
	| {
			kind: "listed";
			name: string;
			path: string;
			repository: boolean;
			entries: readonly EntryThere[];
			dropped: number;
	  }
	| { kind: "not_connected" }
	| { kind: "unavailable" }
	| { kind: "unreached"; reason: Unreached; why: string }
	| { kind: "failed"; why: string };

/** How a Mac stands, as its row shows it. */
export interface Standing {
	label: string;
	tone: StatusDotTone;
	/** What the user does about it, or what else there is to know. */
	advice?: string;
	/** Whether choosing it lists its repositories. */
	sharing: boolean;
	/** Whether choosing it tries to connect again. */
	reconnects?: boolean;
}

/** What the picker shows: this Mac's recent repositories with the Macs, a
 *  Mac's recent repositories, or the folders on a Mac, as the path in the
 *  field names them. */
export type View =
	| { kind: "all" }
	| { kind: "machine"; machine: string }
	| { kind: "folder"; machine: string };

export type Item =
	| { kind: "section"; label: string }
	| { kind: "notice"; text: string }
	/** A recent repository, with where the search's letters are in the path
	 *  it shows. */
	| { kind: "local"; repo: RecentRepo; marks: readonly number[] }
	| { kind: "mac"; mac: Mac }
	| { kind: "there"; repo: RepositoryThere; marks: readonly number[] }
	| { kind: "browse"; machine: string }
	/** The folder listed, which is a repository the window opens as `name`. */
	| { kind: "here"; name: string }
	| { kind: "up"; path: string }
	/** A subfolder, with where the filter's letters are in its name. */
	| { kind: "entry"; entry: EntryThere; marks: readonly number[] };

/** What each reason a Mac could not be reached reads as, and what to do. The
 *  ones with no advice say why in the words the Mac's failure carries. */
const UNREACHED: Record<
	Unreached,
	{ label: string; tone: StatusDotTone; advice?: string }
> = {
	not_sharing: {
		label: "Not sharing",
		tone: "attention",
		advice: "Turn on Sharing in Trunk's Settings there",
	},
	no_answer: {
		label: "Did not answer",
		tone: "fault",
		advice: "It may be asleep, or a firewall drops the connection",
	},
	other_version: { label: "Another version", tone: "fault" },
	full: {
		label: "Full",
		tone: "attention",
		advice: "It serves as many windows as it can. Close one of them",
	},
	busy: {
		label: "Can't take it now",
		tone: "attention",
		advice:
			"Trunk there may be updating or stopping. If it lasts, Trunk's Settings there says why",
	},
	not_serving: {
		label: "Not serving",
		tone: "fault",
		advice:
			"Sharing is set up there, but its listener is not running. Trunk's Settings there says why",
	},
	broken_sharing: {
		label: "Sharing is broken",
		tone: "fault",
		advice: "Turn Sharing off and on again in Trunk's Settings there",
	},
	other: { label: "Can't reach", tone: "fault" },
};

/** What the picker says of a Mac, or of one of its folders, while this Mac
 *  has no Tailscale to reach it through. */
const NO_TAILSCALE = {
	label: "Can't reach",
	advice: "Tailscale is not installed here",
};

/** `words` as the start of a line. */
function sentence(words: string): string {
	return words.charAt(0).toUpperCase() + words.slice(1);
}

/** How `mac` stands, given what it answered when asked for its recent
 *  repositories, `undefined` while no answer has come. */
export function standingOf(
	mac: Mac,
	recent: Recent | undefined,
	nowMinute: number,
): Standing {
	if (!mac.online) {
		const seen = mac.last_seen
			? relativeLabel(Math.floor(Date.parse(mac.last_seen) / 1000), nowMinute)
			: "";
		return {
			label: seen ? `Offline · seen ${seen}` : "Offline",
			tone: "off",
			sharing: false,
		};
	}

	switch (recent?.kind) {
		case undefined:
			return { label: "Asking…", tone: "busy", sharing: false };
		case "sharing":
			return {
				label: "Sharing",
				tone: "on",
				sharing: true,
				...(recent.dropped > 0 && {
					advice: leftOut(recent.dropped),
				}),
			};
		case "not_connected":
			return {
				label: "Not connected",
				tone: "fault",
				advice: "Choose it to reconnect",
				sharing: false,
				reconnects: true,
			};
		case "unavailable":
			return { ...NO_TAILSCALE, tone: "fault", sharing: false };
		case "unreached": {
			const { label, tone, advice } = UNREACHED[recent.reason];
			return {
				label,
				tone,
				advice: advice ?? sentence(recent.why),
				sharing: false,
			};
		}
		case "failed":
			return {
				label: "Can't list",
				tone: "fault",
				advice: sentence(recent.why),
				sharing: false,
			};
	}
}

/** What the picker says of the Macs as a whole: why it lists none, or what
 *  keeps them from sharing. `null` when there is nothing to say, as on a Mac
 *  with no Tailscale, where Macs are not a thing the user set up. */
export function macsNotice(macs: Macs): string | null {
	switch (macs.kind) {
		case "no_tailscale":
			return null;
		case "off":
			return sentence(macs.why);
		case "tagged":
			return "This Mac is tagged in Tailscale, so no Mac is its own";
		case "no_magic_dns":
			return "MagicDNS is off for the tailnet, so no Mac can be reached by name. Turn it on in Tailscale's admin console";
		case "listed":
			return macs.https
				? null
				: "HTTPS certificates may be off for the tailnet, and no Mac can share without them";
	}
}

function matches(words: string, query: string): boolean {
	return words.toLowerCase().includes(query.trim().toLowerCase());
}

/** `count` of a thing, as "1 entry" or "2 entries". */
function counted(count: number, one: string, many: string): string {
	return `${count} ${count === 1 ? one : many}`;
}

/** What it says of the entries a Mac listed that were left out. */
function leftOut(dropped: number): string {
	return `${counted(dropped, "entry", "entries")} it listed ${dropped === 1 ? "was" : "were"} left out`;
}

/** The Macs section of the first view: each Mac the search matches, then what
 *  there is to say of them, which only an empty search shows. */
function machineSection(macs: Macs | null, query: string): Item[] {
	if (macs === null) return [];
	const listed: Item[] =
		macs.kind === "listed"
			? macs.macs
					.filter((mac) => matches(mac.name, query))
					.map((mac) => ({ kind: "mac", mac }))
			: [];
	const notice = query.trim() === "" ? macsNotice(macs) : null;
	const items: Item[] = notice
		? [...listed, { kind: "notice", text: notice }]
		: listed;

	return items.length ? [{ kind: "section", label: "Machines" }, ...items] : [];
}

/** The run of items the picker lists in `view` for `query`: this Mac's recent
 *  repositories with the Macs below them, matched on the path `shownPath`
 *  writes for each, or a chosen Mac's recent repositories. */
export function pickerItems(
	view: Exclude<View, { kind: "folder" }>,
	query: string,
	recents: readonly RecentRepo[],
	shownPath: (path: string) => string,
	macs: Macs | null,
	asked: Readonly<Record<string, Recent>>,
): Item[] {
	if (view.kind === "machine") {
		const recent = asked[view.machine];
		const repositories =
			recent?.kind === "sharing"
				? matchRecents(recent.repositories, (repo) => repo.path, query)
				: [];
		const header: Item = {
			kind: "section",
			label: `Recent on ${view.machine}`,
		};
		const browse: Item = { kind: "browse", machine: view.machine };
		if (recent?.kind === "sharing" && recent.repositories.length === 0)
			return [
				header,
				{ kind: "notice", text: "Trunk there has opened no repository yet" },
				browse,
			];
		return [
			header,
			...repositories.map(
				({ repo, marks }): Item => ({
					kind: "there",
					repo,
					marks,
				}),
			),
			browse,
		];
	}

	const machines = machineSection(macs, query);
	const locals: Item[] = matchRecents(
		recents,
		(repo) => shownPath(repo.path),
		query,
	).map(({ repo, marks }) => ({ kind: "local", repo, marks }));
	if (machines.length === 0) return locals;

	return locals.length
		? [{ kind: "section", label: "Recent" }, ...locals, ...machines]
		: machines;
}

/** The folder that holds `path`, `/` for a folder in the root. */
function parentOf(path: string): string {
	const trimmed = path.replace(/\/+$/, "");
	return trimmed.slice(0, trimmed.lastIndexOf("/")) || "/";
}

/** The path a folder field holds: the folder it names, as typed, and what
 *  follows its last slash, which filters that folder's subfolders. */
export interface FieldPath {
	folder: string;
	filter: string;
}

/** What the folder field's `value` names, `null` where it starts from neither
 *  home nor the root. */
export function fieldPath(value: string): FieldPath | null {
	if (value === "~") return { folder: "~", filter: "" };
	if (!value.startsWith("/") && !value.startsWith("~/")) return null;

	const cut = value.lastIndexOf("/");
	return { folder: value.slice(0, cut) || "/", filter: value.slice(cut + 1) };
}

/** What an empty search lists under the subfolders of `folder` it shows. */
function folderNotices(
	folder: Extract<FolderThere, { kind: "listed" }>,
	shown: number,
): Item[] {
	const notices: Item[] = [];
	const hidden = folder.entries.length - shown;
	if (shown === 0)
		notices.push({
			kind: "notice",
			text:
				hidden > 0
					? `${counted(hidden, "hidden folder", "hidden folders")}. Type . or press ⌘⇧. to show ${hidden === 1 ? "it" : "them"}`
					: "No folders here",
		});
	if (folder.dropped > 0)
		notices.push({ kind: "notice", text: leftOut(folder.dropped) });

	return notices;
}

/** The subfolders among `entries` whose names hold the letters of `filter`
 *  in order: the name it spells first, then as fzf ranks them, which puts a
 *  name the filter starts above one it starts a word of, and the newest first
 *  among those fzf scores alike. */
function matching(entries: readonly EntryThere[], filter: string): Item[] {
	const wanted = filter.toLowerCase();
	const nameOf = (result: FzfResultItem<EntryThere>) =>
		folderName(result.item.path).toLowerCase();
	const finder = new Fzf(entries, {
		selector: (entry) => folderName(entry.path),
		fuzzy: "v2",
		casing: "smart-case",
		normalize: true,
		tiebreakers: [
			(a, b) => Number(nameOf(b) === wanted) - Number(nameOf(a) === wanted),
			(a, b) => b.item.modified - a.item.modified,
		],
	});

	return finder.find(filter).map(({ item, positions }) => ({
		kind: "entry",
		entry: item,
		marks: displayPositions(folderName(item.path), positions),
	}));
}

/** The run of items the picker lists for the path in the folder `field` and
 *  the `folder` it names: with no filter, the folder itself where it is a
 *  repository, the way up and its subfolders, hidden ones only once
 *  `showHidden`; with one, the subfolders it matches, hidden ones too once it
 *  starts with a dot. */
export function fieldItems(
	field: FieldPath | null,
	folder: FolderThere | undefined,
	showHidden: boolean,
): Item[] {
	if (field === null)
		return [{ kind: "notice", text: "Type a path that starts with ~/ or /" }];
	if (folder === undefined)
		return [{ kind: "notice", text: "Listing folders…" }];
	if (folder.kind !== "listed") return [];

	const { filter } = field;
	const shown = folder.entries.filter(
		(entry) => showHidden || filter.startsWith(".") || !entry.hidden,
	);
	if (filter !== "") {
		const matched = matching(shown, filter);
		return matched.length
			? matched
			: [
					{
						kind: "notice",
						text: `No folder matching "${filter}" in ${field.folder}`,
					},
				];
	}

	return [
		...(folder.repository
			? [{ kind: "here", name: folder.name } as const]
			: []),
		...(folder.path === "/"
			? []
			: [{ kind: "up", path: parentOf(folder.path) } as const]),
		...shown.map((entry): Item => ({ kind: "entry", entry, marks: [] })),
		...folderNotices(folder, shown.length),
	];
}

/** What the folder field holds once the picker goes into the folder at
 *  `path`, with `~` for the Mac's `home`. */
export function fieldValueFor(path: string, home: string | undefined): string {
	const shown = shownPath(path, home);
	return shown.endsWith("/") ? shown : `${shown}/`;
}

/** What Tab makes of the folder field's `value` on `entry`: the path of a
 *  subfolder, to list it, or the name of a repository, for Enter to open. */
export function completion(
	value: string,
	entry: EntryThere,
	home: string | undefined,
): string {
	if (!entry.repository) return fieldValueFor(entry.path, home);

	const folder =
		value === "~" ? "~/" : value.slice(0, value.lastIndexOf("/") + 1);
	return folder + folderName(entry.path);
}

/** A question to a Mac that failed with `error` before the Mac answered it. */
export function failedWith(error: unknown): { kind: "failed"; why: string } {
	return {
		kind: "failed",
		why: isTrunkError(error) ? error.message : String(error),
	};
}

/** Why a Mac could not list `folder`, `null` when it did or has not answered. */
export function folderFailure(folder: FolderThere | undefined): string | null {
	switch (folder?.kind) {
		case undefined:
		case "listed":
			return null;
		case "failed":
			return sentence(folder.why);
		case "not_connected":
			return "Not connected. Go back and choose the Mac to reconnect";
		case "unavailable":
			return `${NO_TAILSCALE.label}. ${NO_TAILSCALE.advice}`;
		case "unreached": {
			const { label, advice } = UNREACHED[folder.reason];
			return `${label}. ${advice ?? sentence(folder.why)}`;
		}
	}
}

/** What the picker's search field and list are called in `view`, with
 *  `shownFolder` the folder a folder view lists, as the picker shows it. */
export function viewLabels(
	view: View,
	shownFolder: string,
): { search: string; placeholder: string; list: string } {
	switch (view.kind) {
		case "folder":
			return {
				search: `Search folders on ${view.machine}`,
				placeholder: "Type a path, like ~/code/",
				list: `Folders in ${shownFolder} on ${view.machine}`,
			};
		case "machine":
			return {
				search: `Search ${view.machine}`,
				placeholder: `Search ${view.machine}`,
				list: `Recent repositories on ${view.machine}`,
			};
		case "all":
			return {
				search: "Search recent repositories",
				placeholder: "Search recent repositories",
				list: "Recent repositories",
			};
	}
}

/** `path` as the picker shows it, with `~` for the Mac's `home`. */
export function shownPath(path: string, home: string | undefined): string {
	if (home === undefined) return path;
	if (path === home) return "~";
	return path.startsWith(`${home}/`) ? `~${path.slice(home.length)}` : path;
}
