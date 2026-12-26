import type { Locator, Page } from "playwright";
import { DIFF_VIEWPORT } from "../../src/__tests__/helpers/diff-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { commentOnHunk, sendReplies } from "./inline-review-driver.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";
import { openUnstagedFile } from "./unstaged-file.js";

export function linkedReview(
	repo: RepoSpec,
	file: string,
	replies: number,
): Scene<ReviewPanelDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		const path = await app.openRepository(repo, signal);
		await openUnstagedFile(page, file, signal);
		await commentOnHunk(page.locator(DIFF_VIEWPORT), "Root comment", signal);
		const commit = await app.invoke<string>("head_oid", { path });
		const links = Array.from(
			{ length: replies },
			(_, index) => `Reply ${index + 1}, see ${commit}.`,
		);
		await sendReplies(app, path, links);
		await page
			.getByRole("button", { name: "Review", exact: true })
			.click({ signal });
		const panel = page.getByRole("region", { name: "Review threads" });
		await panel
			.getByRole("button", { name: /^Show \d+ earlier replies$/ })
			.click({ signal });
		await panel.getByText("Reply 1,").waitFor({ signal });

		return new ReviewPanelDriver(page, panel, commit, signal);
	};
}

class ReviewPanelDriver {
	constructor(
		private readonly page: Page,
		private readonly panel: Locator,
		private readonly commit: string,
		private readonly signal: AbortSignal,
	) {}

	private get scroller(): Locator {
		return this.panel.getByTestId("review-body");
	}

	async scrollToReply(reply: number): Promise<number> {
		await this.panel
			.getByText(`Reply ${reply},`)
			.evaluate((element) => element.scrollIntoView({ block: "center" }));
		await painted(this.page);

		return this.scrollTop();
	}

	scrollTop(): Promise<number> {
		return this.scroller.evaluate((scroller) => scroller.scrollTop);
	}

	async followCommitIn(reply: number): Promise<void> {
		await this.panel
			.locator("p", { hasText: `Reply ${reply},` })
			.getByRole("link", { name: this.commit })
			.click({ signal: this.signal });
		await this.panel.waitFor({ state: "hidden", signal: this.signal });
		await painted(this.page);
	}

	async goBack(): Promise<void> {
		await this.page.keyboard.press("Meta+[");
		await this.panel.waitFor({ signal: this.signal });
		await painted(this.page);
	}
}
