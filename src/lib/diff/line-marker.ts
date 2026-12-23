import type { Thread } from "../command-replies.js";
import { mostUrgentTone } from "../review/review-filter.js";
import type { ReviewTone } from "../types.js";

/** The gutter pill on a line where threads start: how many, in which state. */
export interface LineMarker {
	readonly count: number;
	readonly tone: ReviewTone;
	readonly threads: readonly Thread[];
}

/** Two cells wide plus one for the gap: room for a count of up to 99. */
export const MARKER_CHARS = 3;

export function markerFor(threads: readonly Thread[]): LineMarker | null {
	const tone = mostUrgentTone(threads);
	return tone === null ? null : { count: threads.length, tone, threads };
}
