import type { Side, Thread } from "../command-replies";
import type { ReviewId, ThreadId } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import { threadLocation } from "./thread-location.js";

export type RightPaneMode = "panel" | "diff";

export interface ReviewPaneState {
	reviewActive: boolean;
	rightPaneMode: RightPaneMode;
}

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

export interface ReviewSessionManager {
	state: ReviewPaneState;
	setReviewActive(active: boolean): void;
	showPanel(): void;
	showDiff(): void;
	// Calls the `generate_review_doc` IPC and returns the markdown of the
	// threads `threadIds` names. State is untouched; the caller composes the
	// result (e.g. writeText for clipboard). Rejection propagates verbatim.
	generate(
		repoPath: string,
		reviewId: ReviewId,
		threadIds: readonly ThreadId[],
	): Promise<string>;
}

export function createReviewSession(): ReviewSessionManager {
	const state: ReviewPaneState = $state({
		reviewActive: false,
		rightPaneMode: "panel" as RightPaneMode,
	});

	return {
		state,
		setReviewActive(active: boolean) {
			state.reviewActive = active;
			// Entering review always lands on the panel, never a stale 'diff' from a
			// prior session in the same window lifetime. The Toolbar
			// Review button reflects panel-vs-diff, so a stale 'diff' would make the
			// freshly-opened panel look inactive.
			if (active) state.rightPaneMode = "panel";
		},
		async generate(
			repoPath: string,
			reviewId: ReviewId,
			threadIds: readonly ThreadId[],
		): Promise<string> {
			return await safeInvoke("generate_review_doc", {
				path: repoPath,
				reviewId,
				threadIds,
			});
		},
		showPanel() {
			state.rightPaneMode = "panel";
		},
		showDiff() {
			state.rightPaneMode = "diff";
		},
	};
}
