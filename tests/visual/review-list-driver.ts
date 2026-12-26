import type { Locator } from "playwright";
import { DIFF_VIEWPORT } from "../../src/__tests__/helpers/diff-parts.js";
import type { RepositoryReviews } from "../../src/lib/command-replies.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { commentOnHunk } from "./inline-review-driver.js";
import { wholenessOf } from "./measure-element.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

const FILE = "review.txt";
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "before\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "after\n" },
	],
};

/** The review list as narrow as the review lets it go, holding one review. */
export function narrowReviewList(title: string): Scene<ReviewListDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		const path = await app.openRepository(EDITED, signal, {
			prefs: { left_pane_width: 80 },
		});
		await openUnstagedFile(page, FILE, signal);
		await commentOnHunk(page.locator(DIFF_VIEWPORT), "Root comment", signal);
		const { active } = await app.invoke<RepositoryReviews>("read_reviews", {
			path,
		});
		await app.invoke("rename_review", {
			path,
			reviewId: active?.review_id,
			title,
		});
		await page
			.getByRole("button", { name: "Review", exact: true })
			.click({ signal });

		const list = page.getByRole("navigation", { name: "Reviews" });
		await list.getByText(title).waitFor({ signal });
		await app.idle(signal);
		return new ReviewListDriver(list, title, signal);
	};
}

class ReviewListDriver {
	readonly question: Locator;
	readonly title: Locator;

	constructor(
		readonly list: Locator,
		title: string,
		private readonly signal: AbortSignal,
	) {
		this.title = list.getByText(title, { exact: true });
		this.question = list.getByRole("group", { name: /^Delete / });
	}

	/** What the list shows of its one review at rest, beside its own button. */
	controls() {
		return wholenessOf(
			this.list
				.getByRole("button", { name: "New review" })
				.or(this.list.getByTestId("state-pill"))
				.or(this.list.locator("[data-tooltip*=' unresolved of ']")),
		);
	}

	async askToDelete(): Promise<void> {
		await this.list
			.getByRole("button", { name: /^Delete review / })
			.click({ signal: this.signal });
		await this.question.waitFor({ signal: this.signal });
	}

	answers() {
		return wholenessOf(this.question.getByRole("button"));
	}
}
