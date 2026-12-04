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
	kind: SharingKind;
	/** Why this Mac cannot share, each one. */
	reasons: string[];
	/** Every account that counts, when more than one does. */
	accounts: string[];
	/** What the sharing port maps to, when it blocks sharing. */
	mapping: string | null;
	/** What holds the listener's port, when it blocks sharing. */
	squatter: string | null;
	/** Why the listener stopped, when sharing is on and nothing answers. */
	stopped: string | null;
	canTurnOn: boolean;
	canTurnOff: boolean;
}

export interface TurnedOff {
	state: SharingState;
	/** Each piece Turn Off could not remove, and why. */
	left: string[];
}

/** The HTTPS port Serve maps to a sharing Mac's listener, as the backend's
 *  `serve::SERVE_PORT` is. */
export const SHARING_PORT = 47801;

/** The loopback port the listener answers on, as the backend's
 *  `sharing::agent::LISTENER_PORT` is. */
export const LISTENER_PORT = 47811;

/** The command that removes a mapping of the sharing port that is not Trunk's. */
export const UNMAP_COMMAND = `tailscale serve --https=${SHARING_PORT} off`;

export const sharing = {
	state: () => safeInvoke<SharingState>("sharing_state"),
	turnOn: () => safeInvoke<SharingState>("sharing_turn_on"),
	turnOff: () => safeInvoke<TurnedOff>("sharing_turn_off"),
	openLoginItems: () => safeInvoke<void>("sharing_open_login_items"),
};
