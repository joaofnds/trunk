import type { SharingState } from "../../lib/sharing.js";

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
		mapping: null,
		squatter: null,
		stopped: null,
		canTurnOn: true,
		canTurnOff: false,
		machine: { name: "delta", tailnetName: "delta.tail1234.ts.net" },
		cutAfterSeconds: 30,
		...changes,
	};
}
