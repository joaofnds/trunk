import type {
	FolderThere,
	Mac,
	Macs,
	Recent,
	Unreached,
} from "../command-replies.js";
import { isTrunkError } from "../invoke.js";
import { relativeLabel } from "../relative-time.js";
import type { StatusDotTone } from "../ui/StatusDot.svelte";

/** How a Mac stands, as its row shows it. */
export interface MacStanding {
	readonly label: string;
	readonly tone: StatusDotTone;
	/** What the user does about it, or what else there is to know. */
	readonly advice?: string;
	/** Whether choosing it lists its repositories. */
	readonly sharing: boolean;
	/** Whether choosing it tries to connect again. */
	readonly reconnects?: boolean;
}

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

/** How `mac` stands, given what it answered when asked for its recent
 *  repositories, `undefined` while no answer has come. */
export function standingOf(
	mac: Mac,
	recent: Recent | undefined,
	nowMinute: number,
): MacStanding {
	if (!mac.online) {
		return {
			label: offlineLabel(mac.last_seen, nowMinute),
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
				...(recent.dropped > 0 && { advice: leftOut(recent.dropped) }),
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
		case "unreached":
			return {
				advice: sentence(recent.why),
				...UNREACHED[recent.reason],
				sharing: false,
			};
		case "failed":
			return {
				label: "Can't list",
				tone: "fault",
				advice: sentence(recent.why),
				sharing: false,
			};
	}
}

function offlineLabel(lastSeen: string | null, nowMinute: number): string {
	const seen =
		lastSeen &&
		relativeLabel(Math.floor(Date.parse(lastSeen) / 1000), { nowMinute });
	return seen ? `Offline · seen ${seen}` : "Offline";
}

/** What it says of the entries a Mac listed that were left out. */
export function leftOut(dropped: number): string {
	return dropped === 1
		? "1 entry it listed was left out"
		: `${dropped} entries it listed were left out`;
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
			const { label, advice = sentence(folder.why) } = UNREACHED[folder.reason];
			return `${label}. ${advice}`;
		}
	}
}

/** A question to a Mac that failed with `error` before the Mac answered it. */
export function failedWith(error: unknown): { kind: "failed"; why: string } {
	return {
		kind: "failed",
		why: isTrunkError(error) ? error.message : String(error),
	};
}

/** `words` as the start of a line. */
function sentence(words: string): string {
	return words.charAt(0).toUpperCase() + words.slice(1);
}
