import type { SharingState } from "../../lib/command-replies.js";

/**
 * How sharing stands on a Mac that can share and has it off, named `delta` on
 * its tailnet, with `changes`, so a test states only the fields it is about.
 */
export function aSharingState(
	changes: Partial<SharingState> = {},
): SharingState {
	return {
		kind: "off",
		reasons: [],
		port: 47801,
		mapping: null,
		squatter: null,
		stopped: null,
		canTurnOn: true,
		canTurnOff: false,
		machine: { name: "delta" },
		cutAfterSeconds: 30,
		...changes,
	};
}
