import { safeInvoke } from "./invoke.js";
import type { Side, Thread } from "./types";

export type RightPaneMode = "panel" | "diff";

export interface ReviewPaneState {
	reviewActive: boolean;
	rightPaneMode: RightPaneMode;
}

export interface ReviewJump {
	readonly commitOid: string | null;
	readonly path: string;
	readonly startLine: number;
	readonly endLine: number;
	readonly side: Side;
}

export function reviewJumpFor(thread: Thread): ReviewJump | undefined {
	const { anchor, content_pin: pin } = thread;
	if (anchor) {
		return {
			commitOid: anchor.commit_oid,
			path: anchor.file_path,
			startLine: anchor.start_line,
			endLine: anchor.end_line,
			side: anchor.side,
		};
	}

	if (!pin) return;

	const startLine = thread.resolved_start_line ?? pin.start_line;

	return {
		commitOid: null,
		path: pin.file_path,
		startLine,
		endLine: startLine + (pin.end_line - pin.start_line),
		side: "New",
	};
}

export interface ReviewSessionManager {
	state: ReviewPaneState;
	setReviewActive(active: boolean): void;
	showPanel(): void;
	showDiff(): void;
	// Phase 72: calls `generate_review_doc` IPC and returns the markdown of the
	// threads `threadIds` names. State is untouched; the caller composes the
	// result (e.g. writeText for clipboard). Rejection propagates verbatim.
	generate(
		repoPath: string,
		reviewId: string,
		threadIds: readonly string[],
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
			// prior session in the same window lifetime (260531-l02e). The Toolbar
			// Review button reflects panel-vs-diff, so a stale 'diff' would make the
			// freshly-opened panel look inactive.
			if (active) state.rightPaneMode = "panel";
		},
		async generate(
			repoPath: string,
			reviewId: string,
			threadIds: readonly string[],
		): Promise<string> {
			return await safeInvoke<string>("generate_review_doc", {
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
