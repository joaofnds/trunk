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
			// Entering review always lands on the panel. A stale 'diff' would make it look
			// inactive in the toolbar.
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
