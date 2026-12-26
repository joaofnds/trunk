import type { SharingKind, SharingState } from "../../lib/command-replies.js";

type Shared = Omit<SharingState, "sharing">;

export const SHARING_KINDS = {
	"other-system": { kind: "other-system" },
	unavailable: {
		kind: "unavailable",
		reasons: ["MagicDNS is off for this tailnet"],
	},
	"blocked-by-mapping": {
		kind: "blocked-by-mapping",
		port: 47801,
		mapping: "http://127.0.0.1:3000",
	},
	"blocked-by-squatter": { kind: "blocked-by-squatter", squatter: "node" },
	"turned-off-in-login-items": { kind: "turned-off-in-login-items" },
	off: { kind: "off" },
	on: { kind: "on" },
	"on-not-answering": {
		kind: "on-not-answering",
		stopped: "the listener stopped",
	},
	"partly-on": { kind: "partly-on" },
} as const satisfies Record<SharingKind["kind"], SharingKind>;

export function aSharingState(
	sharing: SharingKind = { kind: "off" },
	shared: Partial<Shared> = {},
): SharingState {
	return {
		sharing,
		canTurnOn: true,
		canTurnOff: false,
		machine: { name: "delta" },
		cutAfterSeconds: 30,
		...shared,
	};
}
