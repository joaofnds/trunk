import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import { fileOf } from "../app/histories/file-of.js";
import type { AppPage } from "./app-page.js";
import { extentOf } from "./measure-element.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";
import { SMALLEST_WINDOW } from "./smallest-window.js";
import { openUnstagedFile } from "./unstaged-file.js";

const FILE = "src/sweep.ts";
const COMMIT = "base";

/** The first word searched for sits in the topmost line of the diff, and the
 *  second one well below it. */
const FOUND_AT_THE_TOP: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "" },
		{ step: "commit", message: COMMIT },
		{
			step: "file",
			path: FILE,
			content: fileOf([
				"const first = haystack.needle;",
				...Array.from({ length: 20 }, (_, i) => `const line${i} = ${i};`),
			]),
		},
	],
};

export const findInDiff: Scene<FindBarDriver> = async (app, signal) => {
	const { page } = app;
	await app.resize(SMALLEST_WINDOW.width, SMALLEST_WINDOW.height);
	await app.openRepository(FOUND_AT_THE_TOP, signal);
	await openUnstagedFile(page, FILE, signal);
	await page.getByTestId("diff-viewport").waitFor({ signal });

	return new FindBarDriver(app, "Find in diff…", signal);
};

export const searchCommits: Scene<FindBarDriver> = async (app, signal) => {
	await app.openRepository(FOUND_AT_THE_TOP, signal);
	await app.page
		.getByRole("option", { name: COMMIT })
		.first()
		.waitFor({ signal });

	return new FindBarDriver(app, "Search commits…", signal);
};

class FindBarDriver {
	readonly bar: Locator;
	readonly match: Locator;
	readonly commit: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly placeholder: string,
		private readonly signal: AbortSignal,
	) {
		this.bar = app.page.getByRole("search");
		this.match = app.page.locator("mark");
		this.commit = app.page.getByRole("option", { name: COMMIT }).first();
	}

	async open(): Promise<void> {
		await this.app.emit("search-toggle");
		await this.bar.waitFor({ signal: this.signal });
	}

	async find(text: string): Promise<void> {
		await this.app.page
			.getByPlaceholder(this.placeholder)
			.fill(text, { signal: this.signal });
		await this.match.waitFor({ signal: this.signal });
		await painted(this.app.page);
	}

	async coversTheMatch(): Promise<boolean> {
		const bar = await extentOf(this.bar);
		const match = await extentOf(this.match);

		return (
			bar.top < match.bottom &&
			match.top < bar.bottom &&
			bar.left < match.right &&
			match.left < bar.right
		);
	}
}
