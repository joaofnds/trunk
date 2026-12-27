import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import CommitNotes from "../../../components/commit/CommitNotes.svelte";
import type { CommitReview } from "../../../lib/review/commit-review.js";
import { clockContext } from "../clock-context.js";
import { CommitReviewBuilder } from "../commit-review-builder.js";
import { press } from "../press-button.js";
import { repliesShown } from "../replies-shown.js";
import { writeIn } from "../write-in.js";

type Shown = Pick<ComponentProps<typeof CommitNotes>, "commitOid" | "review">;

export const NOTED_COMMIT = "abc123def456";

export class ShownCommitNotes {
	readonly #view;

	private constructor(readonly review: CommitReview) {
		this.#view = render(CommitNotes, {
			props: { repoPath: "/repo", commitOid: NOTED_COMMIT, review },
			context: clockContext(),
		});
	}

	static show(
		review: CommitReview = new CommitReviewBuilder().build(),
	): ShownCommitNotes {
		return new ShownCommitNotes(review);
	}

	get region(): HTMLElement {
		return screen.getByTestId("commit-notes");
	}

	/** Null where no note is being written, or a filter hides the one that is. */
	get composer(): HTMLElement | null {
		return screen.queryByRole("textbox", { name: "Comment" });
	}

	async write(text: string): Promise<void> {
		await press("Add Note");
		await writeIn("Comment", text);
	}

	async given(shown: Partial<Shown>): Promise<void> {
		await this.#view.rerender(shown);
		await repliesShown();
	}

	unmount(): void {
		this.#view.unmount();
	}
}
