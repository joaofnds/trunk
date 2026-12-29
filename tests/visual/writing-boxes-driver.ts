import type { Locator, Page } from "playwright";
import {
	DIFF_LINE,
	DIFF_VIEWPORT,
} from "../../src/__tests__/helpers/diff-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { commentOnHunk } from "./inline-review-driver.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";
import { openUnstagedFile } from "./unstaged-file.js";

const FILE = "notes.txt";
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "one\ntwo\nthree\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "one\nedited\nthree\n" },
	],
};

/** The staging panel's description, the reply under a comment, and a comment
 *  begun on the same hunk, all on one screen. */
export const writingBoxes: Scene<WritingBoxesDriver> = async (app, signal) => {
	const { page } = app;
	await app.resize(1200, 800);
	await app.openRepository(EDITED, signal);
	await openUnstagedFile(page, FILE, signal);
	const viewport = page.locator(DIFF_VIEWPORT);
	await commentOnHunk(viewport, "Root comment", signal);
	await viewport
		.getByRole("button", { name: "Comment hunk", exact: true })
		.click({ signal });
	await page
		.getByRole("textbox", { name: "Comment", exact: true })
		.waitFor({ signal });
	await app.idle(signal);

	return new WritingBoxesDriver(page, signal);
};

class WritingBoxesDriver {
	constructor(
		private readonly page: Page,
		private readonly signal: AbortSignal,
	) {}

	/** How far each empty box can be pushed sideways at a zoom of the page. CSS
	 *  zoom stands in for the webview's own, since WebKit lays a field out
	 *  through the same factor under both. */
	async sidewaysScroll(zoom: number) {
		await this.page.evaluate((zoom) => {
			document.documentElement.style.zoom = String(zoom);
		}, zoom);
		await painted(this.page);

		return this.page.locator("textarea").evaluateAll((areas) =>
			areas.map((area) => {
				area.scrollLeft = area.scrollWidth;
				const by = area.scrollLeft;
				area.scrollLeft = 0;

				return { name: area.ariaLabel, by };
			}),
		);
	}

	async heightHolding(name: string, lines: number) {
		const options = { signal: this.signal };
		const box = this.box(name);
		await box.fill(
			Array.from({ length: lines }, (_, line) => `Line ${line + 1}`).join("\n"),
			options,
		);
		await painted(this.page);

		return box.evaluate(
			({ clientHeight, scrollHeight }) => ({
				height: clientHeight,
				scrolls: scrollHeight > clientHeight,
			}),
			undefined,
			options,
		);
	}

	/** Types into the box a key at a time, so the webview follows the caret. */
	async write(name: string, lines: number) {
		const options = { signal: this.signal };
		await this.box(name).pressSequentially("Line\n".repeat(lines), options);
		await painted(this.page);
	}

	/** Between the comment's card and the first line of code under it. */
	gapUnderComment() {
		return this.page.getByTestId("composer-row").evaluate(
			(row, line) => {
				const { top, bottom } = row.getBoundingClientRect();
				const below = Array.from(document.querySelectorAll(line))
					.map((code) => code.getBoundingClientRect().top)
					.filter((lineTop) => lineTop > top);

				return Math.min(...below) - bottom;
			},
			DIFF_LINE,
			{ signal: this.signal },
		);
	}

	commentHeight(): Promise<number> {
		return this.page
			.getByTestId("comment-composer")
			.evaluate((card) => card.getBoundingClientRect().height, undefined, {
				signal: this.signal,
			});
	}

	async preview() {
		await this.page
			.getByTestId("comment-composer")
			.getByRole("button", { name: "Preview", exact: true })
			.click({ signal: this.signal });
		await this.page
			.getByRole("region", { name: "Comment preview" })
			.waitFor({ signal: this.signal });
		await painted(this.page);
	}

	submitInView() {
		return this.page.getByTestId("comment-submit").evaluate(
			(button) => {
				const { x, y, width, height } = button.getBoundingClientRect();
				const drawn = document.elementFromPoint(x + width / 2, y + height / 2);

				return drawn !== null && button.contains(drawn);
			},
			undefined,
			{ signal: this.signal },
		);
	}

	/** What the comment's card leaves free of its row on each side. */
	sidesOfCommentCard() {
		return this.page.getByTestId("composer-row").evaluate(
			(row) => {
				const card = row.querySelector("fieldset")?.getBoundingClientRect();
				if (!card) throw new Error("the row holds no comment card");

				const { left, right } = row.getBoundingClientRect();

				return { left: card.left - left, right: right - card.right };
			},
			undefined,
			{ signal: this.signal },
		);
	}

	restingHeight(name: string): Promise<number> {
		return this.box(name).evaluate(
			({ clientHeight }) => clientHeight,
			undefined,
			{ signal: this.signal },
		);
	}

	private box(name: string): Locator {
		return this.page.getByRole("textbox", { name, exact: true });
	}
}
