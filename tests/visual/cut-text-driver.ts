import type { Locator, Page } from "playwright";
import { DIFF_VIEWPORT } from "../../src/__tests__/helpers/diff-parts.js";
import { EXCERPT_CODE } from "../../src/__tests__/helpers/thread-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { commentOnHunk } from "./inline-review-driver.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";
import { selectedText } from "./text-selection.js";
import { openUnstagedFile } from "./unstaged-file.js";

const FILE = "notes.txt";
const SUBJECT = "explain the change at length";
const BODY = Array.from({ length: 40 }, (_, line) => `Line ${line + 1}.`);

/** A line of code as a comment quotes it in the review panel. */
export function quotedCode(line: string): Scene<CutTextDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		const edited: RepoSpec = {
			steps: [
				{ step: "file", path: "base.txt", content: "base\n" },
				{ step: "commit", message: "base" },
				{ step: "file", path: FILE, content: `${line}\nsecond\n` },
			],
		};
		await app.openRepository(edited, signal);
		await openUnstagedFile(page, FILE, signal);
		await commentOnHunk(page.locator(DIFF_VIEWPORT), "Root comment", signal);
		await page
			.getByRole("button", { name: "Review", exact: true })
			.click({ signal });

		return new CutTextDriver(page, page.locator(EXCERPT_CODE).first(), signal);
	};
}

/** A commit message long enough for the detail pane to cut it. */
export const cutMessage: Scene<CutTextDriver> = async (app, signal) => {
	const { page } = app;
	await app.resize(1200, 800);
	const committed: RepoSpec = {
		steps: [
			{ step: "file", path: FILE, content: "base\n" },
			{ step: "commit", message: `${SUBJECT}\n\n${BODY.join("\n")}` },
		],
	};
	await app.openRepository(committed, signal);
	await page.getByRole("option", { name: SUBJECT }).click({ signal });
	const message = page.locator(
		'[data-testid="commit-body"][data-clamped="true"] [data-prose]',
	);
	await message.waitFor({ signal });

	return new CutTextDriver(page, message, signal);
};

class CutTextDriver {
	constructor(
		private readonly page: Page,
		private readonly text: Locator,
		private readonly signal: AbortSignal,
	) {}

	/** Selects the text's first word, extends the selection with the keys, and
	 *  says how far that slid the text and how much it selected. */
	async extendSelection(keys: readonly string[]) {
		await this.text.dblclick({
			position: { x: 8, y: 8 },
			signal: this.signal,
		});
		const before = await this.start();
		for (const key of keys) await this.page.keyboard.press(key);
		await painted(this.page);
		const after = await this.start();

		return {
			slid: { x: after.x - before.x, y: after.y - before.y },
			selected: await selectedText(this.page),
		};
	}

	private start() {
		return this.text.evaluate(
			(element) => {
				const letters = document.createRange();
				letters.selectNodeContents(element);
				const { x, y } = letters.getBoundingClientRect();

				return { x, y };
			},
			undefined,
			{ signal: this.signal },
		);
	}
}
