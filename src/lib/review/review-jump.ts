import type { Side, Thread } from "../command-replies.js";
import { threadLocation } from "./thread-location.js";

export interface ReviewJump {
	readonly commitOid: string | null;
	readonly path: string;
	readonly line: number;
	readonly side: Side;
}

export function reviewJumpFor(thread: Thread): ReviewJump | undefined {
	const location = threadLocation(thread);
	if (!location) return;

	return {
		commitOid: thread.anchor?.commit_oid ?? null,
		path: location.path,
		line: location.start,
		side: thread.anchor?.side ?? "New",
	};
}
