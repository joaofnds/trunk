import type { SharingState } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";

export const sharing = {
	state: () => safeInvoke("sharing_state"),
	turnOn: () => safeInvoke("sharing_turn_on"),
	turnOff: () => safeInvoke("sharing_turn_off"),
	openLoginItems: () => safeInvoke("sharing_open_login_items"),
};

type SharingTone = "on" | "off" | "attention" | "busy";

export type SharingStep = "read" | "turn-on" | "turn-off" | "open-login-items";

export type SharingFix =
	| { readonly label: string; readonly runs: SharingStep }
	| {
			readonly label: string;
			readonly runs: "copy-command";
			readonly command: string;
	  };

export interface SharingStanding {
	readonly tone: SharingTone;
	readonly sentence: string;
	readonly reasons: readonly string[];
	readonly fix: SharingFix | null;
	readonly details: readonly string[];
}

export interface Trouble {
	readonly step: SharingStep;
	readonly causes: readonly string[];
}

export const WHAT_SHARING_DOES =
	"For Macs signed in to Tailscale as you. Trunk doesn't need to be open here.";

const FINE_PRINT = [
	"Sharing needs HTTPS certificates on your tailnet, which publishes its machine names in a public certificate log.",
	"macOS asks before Trunk reads Documents, Desktop, Downloads or iCloud Drive. With nobody at this Mac to answer, opening a repository there waits or fails.",
] as const;

export function aboutSharing(state: SharingState): string[] {
	return [
		...FINE_PRINT,
		`Turning sharing off disconnects the Macs viewing this one, and cuts a push still running after ${state.cutAfterSeconds} seconds.`,
	];
}

const FAILED: Record<Trouble["step"], string> = {
	read: "Couldn't read how sharing stands.",
	"turn-on": "Sharing couldn't turn on.",
	"turn-off": "Sharing couldn't turn off completely.",
	"open-login-items": "System Settings didn't open.",
};

export function failed(trouble: Trouble): SharingStanding {
	return {
		...says("attention", FAILED[trouble.step]),
		fix: { label: "Try Again", runs: trouble.step },
		details: trouble.causes,
	};
}

export function standing(
	state: SharingState | null,
	underway: SharingStep | null,
): SharingStanding {
	if (state === null) return says("busy", "Reading how sharing stands…");

	if (underway === "turn-on") return says("busy", "Turning on…");

	if (underway === "turn-off") return says("busy", "Turning off…");

	switch (state.kind) {
		case "on":
			return says(
				"on",
				state.machine === null
					? "Your other Macs can open this Mac's repositories."
					: `Your other Macs see this Mac as ${state.machine.name}.`,
			);
		case "off":
			return says("off", "Sharing is off.");
		case "on-not-answering":
			return {
				...STOPPED,
				details: state.stopped === null ? [] : [asSentence(state.stopped)],
			};
		case "partly-on":
			return HALF_SET_UP;
		case "turned-off-in-login-items":
			return NOT_ALLOWED;
		case "blocked-by-mapping":
			return portMapped(state.port, state.mapping);
		case "blocked-by-squatter":
			return state.squatter === null ? PORT_TAKEN : held(state.squatter);
		case "unavailable":
			return {
				...says("attention", "This Mac can't share."),
				reasons: state.reasons.map(asSentence),
			};
		case "other-system":
			return says("off", "Sharing is available on macOS.");
	}
}

function says(
	tone: SharingStanding["tone"],
	sentence: string,
): SharingStanding {
	return { tone, sentence, reasons: [], fix: null, details: [] };
}

const STOPPED: SharingStanding = {
	...says(
		"attention",
		"Trunk's background service stopped. Restarting it usually fixes this.",
	),
	fix: { label: "Restart", runs: "turn-on" },
};

const HALF_SET_UP: SharingStanding = {
	...says(
		"attention",
		"Setup stopped partway. Finish it, or turn sharing off to clear it.",
	),
	fix: { label: "Finish Setup", runs: "turn-on" },
};

const NOT_ALLOWED: SharingStanding = {
	...says("attention", "Trunk isn't allowed to run in the background."),
	fix: { label: "Open Login Items…", runs: "open-login-items" },
};

function portMapped(port: number, mapping: string | null): SharingStanding {
	return {
		...says(
			"attention",
			"Another Tailscale Serve setup uses the port sharing needs.",
		),
		fix: {
			label: "Copy Command",
			runs: "copy-command",
			command: unmapCommand(port),
		},
		details: [
			mapping === null
				? `Tailscale Serve already maps port ${port}.`
				: `Tailscale Serve maps port ${port} to ${mapping}.`,
		],
	};
}

/** The port's root handler alone, since `off` without a path removes every
 *  handler the user has on the port. */
function unmapCommand(port: number): string {
	return `tailscale serve --https=${port} --set-path=/ off`;
}

const PORT_TAKEN = says(
	"attention",
	"Another program is using the port sharing needs.",
);

function held(path: string): SharingStanding {
	const name = path.split("/").at(-1) || path;

	return {
		...says(
			"attention",
			`Another program is using the port sharing needs: ${name}.`,
		),
		details: name === path ? [] : [`It runs from ${path}.`],
	};
}

function asSentence(clause: string): string {
	return `${clause.charAt(0).toUpperCase()}${clause.slice(1)}.`;
}
