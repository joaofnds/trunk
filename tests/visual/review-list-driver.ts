import type { Locator } from "playwright";
import { DIFF_VIEWPORT } from "../../src/__tests__/helpers/diff-parts.js";
import type { RepositoryReviews } from "../../src/lib/command-replies.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { commentOnHunk } from "./inline-review-driver.js";
import { centerOf, wholenessOf } from "./measure-element.js";
import { chooseFromMenu } from "./more-menu.js";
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
	readonly menuButton: Locator;
	readonly title: Locator;

	constructor(
		readonly list: Locator,
		title: string,
		private readonly signal: AbortSignal,
	) {
		this.title = list.getByText(title, { exact: true });
		this.question = list.getByRole("group", { name: /^Delete / });
		this.menuButton = list.getByRole("button", {
			name: /^More actions for review /,
		});
	}

	controls() {
		return wholenessOf(
			this.list
				.getByRole("button", { name: "New review" })
				.or(this.list.getByTestId("state-pill"))
				.or(this.list.locator("[data-tooltip*=' unresolved of ']")),
		);
	}

	/** How far down each part of the title's line has its middle. */
	async titleLine() {
		const title = await centerOf(this.title);
		const radio = await centerOf(
			this.list.getByRole("button", { name: /^Active review / }),
		);
		const menu = await centerOf(this.menuButton);

		return { title: title.y, radio: radio.y, menu: menu.y };
	}

	async askToDelete(): Promise<void> {
		await chooseFromMenu(this.menuButton, "Delete", this.signal);
		await this.question.waitFor({ signal: this.signal });
	}

	answers() {
		return wholenessOf(this.question.getByRole("button"));
	}
}
