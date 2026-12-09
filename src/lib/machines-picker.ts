// What the recent picker lists of the user's other Macs (#272): how each one
// stands, and the run of items the keys move through.

import { folderName } from "./path.js";
import { filterRecents } from "./recent-filter.js";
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

export type View = { kind: "all" } | { kind: "machine"; machine: string };

export type Item =
	| { kind: "section"; label: string }
	| { kind: "notice"; text: string }
	| { kind: "local"; repo: RecentRepo }
	| { kind: "mac"; mac: Mac }
	| { kind: "there"; repo: RepositoryThere };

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
					advice: `${recent.dropped} ${recent.dropped === 1 ? "entry" : "entries"} it listed ${recent.dropped === 1 ? "was" : "were"} left out`,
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
			return {
				label: "Can't reach",
				tone: "fault",
				advice: "Tailscale is not installed here",
				sharing: false,
			};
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
 *  repositories with the Macs below them, or a chosen Mac's recent
 *  repositories. */
export function pickerItems(
	view: View,
	query: string,
	recents: readonly RecentRepo[],
	macs: Macs | null,
	asked: Readonly<Record<string, Recent>>,
): Item[] {
	if (view.kind === "machine") {
		const recent = asked[view.machine];
		const repositories =
			recent?.kind === "sharing"
				? recent.repositories.filter((repo) =>
						matches(`${folderName(repo.path)} ${repo.path}`, query),
					)
				: [];
		const header: Item = {
			kind: "section",
			label: `Recent on ${view.machine}`,
		};
		if (recent?.kind === "sharing" && recent.repositories.length === 0)
			return [
				header,
				{ kind: "notice", text: "Trunk there has opened no repository yet" },
			];
		return [
			header,
			...repositories.map((repo): Item => ({ kind: "there", repo })),
		];
	}

	const machines = machineSection(macs, query);
	const locals: Item[] = filterRecents([...recents], query).map((repo) => ({
		kind: "local",
		repo,
	}));
	if (machines.length === 0) return locals;

	return locals.length
		? [{ kind: "section", label: "Recent" }, ...locals, ...machines]
		: machines;
}
