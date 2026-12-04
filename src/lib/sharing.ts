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
	/** Every account that counts, when more than one does. */
	readonly accounts: readonly string[];
	/** What the sharing port maps to, when it blocks sharing. */
	readonly mapping: string | null;
	/** What holds the listener's port, when it blocks sharing. */
	readonly squatter: string | null;
	/** Why the listener stopped, when sharing is on and nothing answers. */
	readonly stopped: string | null;
	readonly canTurnOn: boolean;
	readonly canTurnOff: boolean;
	/** This Mac, on a Mac. */
	readonly machine: SharingMachine | null;
	/** How long a push still running when sharing turns off has before it is cut. */
	readonly cutAfterSeconds: number;
}

/** This Mac, as the Sharing section names it. */
export interface SharingMachine {
	/** Its name's first label on the tailnet, or its computer name off one. */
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

/** The loopback port the listener answers on, as the backend's
 *  `sharing::agent::LISTENER_PORT` is. */
export const LISTENER_PORT = 47811;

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
