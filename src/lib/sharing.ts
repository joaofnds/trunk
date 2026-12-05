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

/** A step the Sharing section asks to be taken. */
export type SharingStep = "read" | "turn-on" | "turn-off" | "open-login-items";

/** The one fix the Sharing section offers beside its status: a step to take, or
 *  a command for the user to copy and run. */
export type SharingFix =
	| { readonly label: string; readonly runs: SharingStep }
	| {
			readonly label: string;
			readonly runs: "copy-command";
			readonly command: string;
	  };

/** What the Sharing section says about how sharing stands. */
export interface Standing {
	readonly tone: SharingTone;
	/** One sentence saying what the state means for the user. */
	readonly sentence: string;
	/** Why this Mac cannot share, a sentence each. */
	readonly reasons: readonly string[];
	/** The step that brings the state back, where one does. */
	readonly fix: SharingFix | null;
	/** The raw cause, for the user who asks for it. */
	readonly details: readonly string[];
}

/** A step of the Sharing section's that failed, and what failed in it. */
export interface Trouble {
	readonly step: SharingStep;
	readonly causes: readonly string[];
}

/** What sharing does, under its switch while it is off. */
export const WHAT_SHARING_DOES =
	"For Macs signed in to Tailscale as you. Trunk doesn't need to be open here.";

/** What turning sharing on costs, which the section keeps behind About. */
const FINE_PRINT = [
	"Sharing needs HTTPS certificates on your tailnet, which publishes its machine names in a public certificate log.",
	"macOS asks before Trunk reads Documents, Desktop, Downloads or iCloud Drive. With nobody at this Mac to answer, opening a repository there waits or fails.",
] as const;

/** What the section keeps behind About sharing for `state`. */
export function aboutSharing(state: SharingState): string[] {
	return [
		...FINE_PRINT,
		`Turning sharing off disconnects the Macs viewing this one, and cuts a push still running after ${state.cutAfterSeconds} seconds.`,
	];
}

const RESTART: SharingFix = { label: "Restart", runs: "turn-on" };
const FINISH: SharingFix = { label: "Finish Setup", runs: "turn-on" };
const OPEN_LOGIN_ITEMS: SharingFix = {
	label: "Open Login Items…",
	runs: "open-login-items",
};
const COPY_COMMAND: SharingFix = {
	label: "Copy Command",
	runs: "copy-command",
	command: UNMAP_COMMAND,
};

const FAILED: Record<Trouble["step"], string> = {
	read: "Couldn't read how sharing stands.",
	"turn-on": "Sharing couldn't turn on.",
	"turn-off": "Sharing couldn't turn off completely.",
	"open-login-items": "System Settings didn't open.",
};

/** How a failed step reads to the user: what failed, a step to try it again,
 *  and its causes behind Details. */
export function failed(trouble: Trouble): Standing {
	return {
		tone: "attention",
		sentence: FAILED[trouble.step],
		reasons: [],
		fix: { label: "Try Again", runs: trouble.step },
		details: trouble.causes,
	};
}

/** How `state` reads to the user, or how a Turn On or a Turn Off reads while it
 *  is `underway`. */
export function standing(
	state: SharingState,
	underway: SharingStep | null,
): Standing {
	const plain = { reasons: [], fix: null, details: [] };
	if (underway === "turn-on")
		return { ...plain, tone: "busy", sentence: "Turning on…" };
	if (underway === "turn-off")
		return { ...plain, tone: "busy", sentence: "Turning off…" };

	switch (state.kind) {
		case "on":
			return {
				...plain,
				tone: "on",
				sentence:
					state.machine === null
						? "Your other Macs can open this Mac's repositories."
						: `Your other Macs see this Mac as ${state.machine.name}.`,
			};
		case "off":
			return { ...plain, tone: "off", sentence: "Sharing is off." };
		case "on-not-answering":
			return {
				...plain,
				tone: "attention",
				sentence:
					"Trunk's background service stopped. Restarting it usually fixes this.",
				fix: RESTART,
				details: state.stopped === null ? [] : [asSentence(state.stopped)],
			};
		case "partly-on":
			return {
				...plain,
				tone: "attention",
				sentence:
					"Setup stopped partway. Finish it, or turn sharing off to clear it.",
				fix: FINISH,
			};
		case "turned-off-in-login-items":
			return {
				...plain,
				tone: "attention",
				sentence: "Trunk isn't allowed to run in the background.",
				fix: OPEN_LOGIN_ITEMS,
			};
		case "blocked-by-mapping":
			return {
				...plain,
				tone: "attention",
				sentence: "Another Tailscale Serve setup uses the port sharing needs.",
				fix: COPY_COMMAND,
				details: [
					state.mapping === null
						? `Tailscale Serve already maps port ${SHARING_PORT}.`
						: `Tailscale Serve maps port ${SHARING_PORT} to ${state.mapping}.`,
				],
			};
		case "blocked-by-squatter":
			if (state.squatter !== null) return held(state.squatter);
			return {
				...plain,
				tone: "attention",
				sentence: "Another program is using the port sharing needs.",
			};
		case "unavailable":
			return {
				...plain,
				tone: "attention",
				sentence: "This Mac can't share.",
				reasons: state.reasons.map(asSentence),
			};
		case "other-system":
			return {
				...plain,
				tone: "off",
				sentence: "Sharing is available on macOS.",
			};
	}
}

/** How the port reads while the program at `path` holds it: its name in the
 *  sentence, and where it runs from behind Details when the path says more. */
function held(path: string): Standing {
	const name = path.split("/").at(-1) || path;

	return {
		tone: "attention",
		sentence: `Another program is using the port sharing needs: ${name}.`,
		reasons: [],
		fix: null,
		details: name === path ? [] : [`It runs from ${path}.`],
	};
}

/** `clause` as a sentence of its own. */
function asSentence(clause: string): string {
	return `${clause.charAt(0).toUpperCase()}${clause.slice(1)}.`;
}
