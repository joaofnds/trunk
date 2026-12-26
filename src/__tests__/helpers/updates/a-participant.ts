import type { UpdateParticipant } from "../../../lib/updates/updates-lifecycle.js";

export function aParticipant(
	flush: (token: string) => Promise<void>,
	generation = () => "1",
): UpdateParticipant {
	return {
		capture: () => ({ generation: generation(), blocker: null, flush }),
	};
}
