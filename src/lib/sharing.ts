import { safeInvoke } from "./invoke.js";

/** How sharing stands on this Mac, as the backend reads it. */
export type SharingKind =
	| "other-system"
	| "unavailable"
	| "blocked-by-mapping"
	| "blocked-by-squatter"
	| "turned-off-in-login-items"
	| "off"
	| "on"
	| "on-not-answering"
	| "partly-on";

export interface SharingState {
	readonly kind: SharingKind;
	/** Why this Mac cannot share, each one. */
	readonly reasons: readonly string[];
	/** What the sharing port maps to, when it blocks sharing. */
	readonly mapping: string | null;
	/** What holds the listener's port, when it blocks sharing. */
	readonly squatter: string | null;
	/** Why the listener stopped, when sharing is on and nothing answers. */
	readonly stopped: string | null;
	readonly canTurnOn: boolean;
	readonly canTurnOff: boolean;
	/** This Mac, on a Mac that Tailscale or its network names. */
	readonly machine: SharingMachine | null;
	/** How long a push still running when sharing turns off has before it is cut. */
	readonly cutAfterSeconds: number;
}

/** This Mac, as the Sharing section names it. */
export interface SharingMachine {
	/** The first label of its name on the tailnet, or its host name off one. */
	readonly name: string;
	/** The name another machine opens it by, when Tailscale says it. */
	readonly tailnetName: string | null;
}

export interface TurnedOff {
	readonly state: SharingState;
	/** Each piece Turn Off could not remove, and why. */
	readonly left: readonly string[];
}

/** The HTTPS port Serve maps to a sharing Mac's listener, as the backend's
 *  `serve::SERVE_PORT` is. */
export const SHARING_PORT = 47801;

/** The command that removes a mapping of the sharing port that is not Trunk's:
 *  the port's root handler alone, the one sharing needs, since `off` without a
 *  path removes every handler the user has on the port. */
export const UNMAP_COMMAND = `tailscale serve --https=${SHARING_PORT} --set-path=/ off`;

export const sharing = {
	state: () => safeInvoke<SharingState>("sharing_state"),
	turnOn: () => safeInvoke<SharingState>("sharing_turn_on"),
	turnOff: () => safeInvoke<TurnedOff>("sharing_turn_off"),
	openLoginItems: () => safeInvoke<void>("sharing_open_login_items"),
};

/** Whether a state works, rests, needs the user, or is on its way. */
export type SharingTone = "on" | "off" | "attention" | "busy";

/** The step the Sharing section offers to bring a state that went wrong back:
 *  starting the listener again, or putting in the pieces that are missing. */
export type SharingFix = "restart" | "finish";

/** What the Sharing section says about how sharing stands. */
export interface Standing {
	readonly tone: SharingTone;
	/** One or two words, for a status. */
	readonly short: string;
	/** One sentence saying what the state means for the user. */
	readonly sentence: string;
	/** Why this Mac cannot share, a sentence each. */
	readonly blockers: readonly string[];
	/** The command the user runs to clear the block, where one does. */
	readonly command: string | null;
	/** Whether the fix is in Login Items. */
	readonly loginItems: boolean;
	/** The step that brings the state back, where one does. */
	readonly fix: SharingFix | null;
}

/** What sharing does, as the switch that turns it on says. */
export const WHAT_SHARING_DOES =
	"Your other machines signed in to Tailscale as you can open this Mac's repositories, with no Trunk window open here.";

/** What turning sharing on costs, which the section keeps behind About. */
export const FINE_PRINT = [
	"Sharing needs HTTPS certificates on your tailnet, which publishes its machine names in a public certificate log.",
	"macOS asks before Trunk reads Documents, Desktop, Downloads or iCloud Drive. With nobody at this Mac to answer, opening a repository there waits or fails.",
] as const;

/** What turning sharing off does to the machines viewing this Mac. */
export function turnOffWarning(state: SharingState): string {
	return `Machines viewing this Mac's repositories disconnect, and a push still running after ${state.cutAfterSeconds} seconds is cut.`;
}

/** How `state` reads to the user, or how a Turn On under way reads while
 *  `turningOn`. */
export function standing(state: SharingState, turningOn: boolean): Standing {
	const plain = {
		blockers: blockers(state),
		command: null,
		loginItems: false,
		fix: null,
	};
	if (turningOn) {
		return {
			...plain,
			tone: "busy",
			short: "Turning on…",
			sentence: "Starting the listener and asking Tailscale to publish it.",
		};
	}

	switch (state.kind) {
		case "on":
			return {
				...plain,
				tone: "on",
				short: "On",
				sentence: whereOthersOpen(state.machine?.tailnetName ?? null),
			};
		case "off":
			return {
				...plain,
				tone: "off",
				short: "Off",
				sentence: WHAT_SHARING_DOES,
			};
		case "on-not-answering":
			return {
				...plain,
				fix: "restart",
				tone: "attention",
				short: "Not answering",
				sentence:
					state.stopped === null
						? "Sharing is on, but nothing answers."
						: `Sharing is on, but nothing answers: ${state.stopped}.`,
			};
		case "partly-on":
			return {
				...plain,
				fix: "finish",
				tone: "attention",
				short: "Partly on",
				sentence:
					"Part of sharing is set up and part is missing, so other machines cannot reach this Mac. Turn it on to finish, or off to clear what is left.",
			};
		case "turned-off-in-login-items":
			return {
				...plain,
				loginItems: true,
				tone: "attention",
				short: "Off in Login Items",
				sentence:
					"Trunk's background item is turned off in System Settings, so nothing answers. Turn it back on there.",
			};
		case "blocked-by-mapping":
			return {
				...plain,
				command: UNMAP_COMMAND,
				tone: "off",
				short: "Port in use",
				sentence:
					state.mapping === null
						? `Port ${SHARING_PORT} is already mapped by Tailscale Serve. Remove that mapping to share.`
						: `Port ${SHARING_PORT} is already mapped by Tailscale Serve to ${state.mapping}. Remove that mapping to share.`,
			};
		case "blocked-by-squatter":
			return {
				...plain,
				tone: "off",
				short: "Port in use",
				sentence: `${state.squatter ?? "Another program"} holds the port sharing listens on. Quit it to share.`,
			};
		case "unavailable":
			return {
				...plain,
				tone: "off",
				short: "Unavailable",
				sentence:
					state.reasons.length === 1
						? "This Mac cannot share yet."
						: `This Mac cannot share yet, for ${state.reasons.length} reasons.`,
			};
		case "other-system":
			return {
				...plain,
				tone: "off",
				short: "macOS only",
				sentence: "Sharing is available on macOS.",
			};
	}
}

/** Where a sharing Mac's other machines open it, at `tailnetName` when
 *  Tailscale gave it. */
function whereOthersOpen(tailnetName: string | null): string {
	return tailnetName === null
		? "Your other machines can open this Mac's repositories."
		: `Your other machines open this Mac's repositories at ${tailnetName}.`;
}

/** Why `state` keeps this Mac from sharing, a sentence each. */
function blockers(state: SharingState): string[] {
	return state.reasons.map(
		(reason) => `${reason.charAt(0).toUpperCase()}${reason.slice(1)}.`,
	);
}
