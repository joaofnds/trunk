import type { Locator, Page } from "playwright";
import type { ReviewId } from "../../src/lib/command-replies.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { wholenessOf } from "./measure-element.js";
import type { Scene } from "./scene.js";

const MESSAGE = "base";
const COMMITTED: RepoSpec = {
	steps: [
		{ step: "file", path: "base.txt", content: "base\n" },
		{ step: "commit", message: MESSAGE },
	],
};

/** A note begun on a commit in a detail pane `width` pixels wide, while the review
 *  called `title` is the current one. */
export function commitNote(
	width: number,
	title: string,
): Scene<CommitNoteDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		const path = await app.openRepository(COMMITTED, signal, {
			prefs: { right_pane_width: width },
		});
		const reviewId = await app.invoke<ReviewId>("create_review", { path });
		await app.invoke("rename_review", { path, reviewId, title });

		await page.getByRole("option", { name: MESSAGE }).first().click({ signal });
		const notes = page.getByTestId("commit-notes");
		await notes.getByRole("button", { name: "Add note" }).click({ signal });
		await notes.getByText(title).waitFor({ signal });
		await app.idle(signal);

		return new CommitNoteDriver(page, notes, title, signal);
	};
}

class CommitNoteDriver {
	constructor(
		private readonly page: Page,
		readonly notes: Locator,
		private readonly title: string,
		private readonly signal: AbortSignal,
	) {}

	actions() {
		return wholenessOf(
			this.notes.getByTestId("comment-editor").getByRole("button"),
		);
	}

	async pointAtTitle(): Promise<string | null> {
		const { signal } = this;
		await this.notes.getByText(this.title).hover({ signal });
		const tooltip = this.page.getByRole("tooltip");
		await tooltip.waitFor({ signal });

		return tooltip.textContent({ signal });
	}
}
