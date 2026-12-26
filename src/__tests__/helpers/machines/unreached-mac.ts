import type { Recent } from "../../../lib/command-replies.js";

export function unreached(reason: string, why = "why"): Recent {
	return { kind: "unreached", reason, why } as Recent;
}
