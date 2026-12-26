import type { Thread } from "../../../lib/command-replies.js";
import type { ReviewPanelHost } from "../review-panel-host.js";

export const LOOKING = { windowFocused: true };

export async function openLooking(
	host: ReviewPanelHost,
	...threads: readonly Thread[]
) {
	host.holdsOnMain(...threads);

	return host.open(LOOKING);
}

export function markedSeen(host: ReviewPanelHost): unknown[] {
	return host.sent("mark_replies_seen").flatMap(({ ids }) => ids);
}
