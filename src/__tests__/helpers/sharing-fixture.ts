import type { SharingState } from "../../lib/command-replies.js";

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
