import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { vi } from "vitest";
import type { Thread, ThreadState } from "../../lib/command-replies.js";
import { fileDiff, type RepoViewHost } from "./repo-view-host.js";
import { aReview } from "./review-fixture.js";
import { aSessionCommit } from "./session-commit-fixture.js";
import { aThread } from "./thread-fixture.js";

export const ACTIVE = { id: "r1", title: "Active one", note: "active note" };
export const OTHER = { id: "r2", title: "Other one", note: "other note" };

/** Two reviews, each with a thread on the one line `first` changes. `ACTIVE` is
 *  the active one. */
export class TwoReviews {
	constructor(
		host: RepoViewHost,
		{
			otherArchived = false,
			state = "open",
		}: { otherArchived?: boolean; state?: ThreadState } = {},
	) {
		const counts = { thread_count: 1, unresolved_count: 1 };
		const thread = ({ id, note }: typeof ACTIVE): Thread =>
			aThread({
				id: `t-${id}`,
				review_id: id,
				text: note,
				state,
				anchor: {
					commit_oid: "first",
					file_path: "first.txt",
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 1,
				},
			});
		host.seedCommit("first");
		host.seedResponse("diff_commit_file", [fileDiff("first")]);
		host.seedResponse("list_reviews", [
			aReview({ id: ACTIVE.id, title: ACTIVE.title, ...counts }),
			aReview({
				id: OTHER.id,
				title: OTHER.title,
				archived: otherArchived,
				...counts,
			}),
		]);
		host.seedResponse("get_active_review", ACTIVE.id);
		host.seedResponse("list_session_commits", [
			aSessionCommit({ oid: "first" }),
		]);
		host.answers("list_threads", ({ reviewId }) => [
			thread(reviewId === OTHER.id ? OTHER : ACTIVE),
		]);
	}

	async show({ title }: typeof ACTIVE): Promise<void> {
		await fireEvent.click(await screen.findByText(title));
		await this.settle();
	}

	/** Focuses the shown review's only thread with J and opens its code with Enter. */
	async openThread(): Promise<void> {
		await screen.findByRole("button", { name: "Line 1" });
		await fireEvent.keyDown(window, { key: "j" });
		await this.settle();
		await fireEvent.keyDown(window, { key: "Enter" });
		await this.settle();
	}

	/** The thread an open diff draws. The panel's own cards are hidden behind it. */
	async cardInTheDiff(): Promise<HTMLElement> {
		await screen.findByRole("button", { name: "Close diff" });

		return screen.getByRole("article");
	}

	async settle(): Promise<void> {
		await vi.dynamicImportSettled();
		await tick();
	}
}
