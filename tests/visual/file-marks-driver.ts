import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import { centerOf } from "./measure-element.js";
import type { Scene } from "./scene.js";

const RESPACED_AND_REWRITTEN: RepoSpec = {
	steps: [
		{ step: "file", path: "src/app.ts", content: "one\ntwo\nthree\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "src/app.ts", content: "one  \ntwo\nfour\n" },
	],
};

export function treeHidingWhitespace(): Scene<FileMarksDriver> {
	return async (app, signal) => {
		await app.openRepository(RESPACED_AND_REWRITTEN, signal, {
			prefs: { tree_view_enabled: true, diff_ignore_whitespace: true },
		});
		const section = app.page.getByTestId("staging-unstaged-section");
		const driver = new FileMarksDriver(section, signal);
		await driver.mark.waitFor({ signal });

		return driver;
	};
}

class FileMarksDriver {
	readonly file: Locator;
	readonly directory: Locator;
	readonly mark: Locator;

	constructor(
		private readonly section: Locator,
		private readonly signal: AbortSignal,
	) {
		this.file = section.getByTestId("staging-file");
		this.directory = section.getByRole("treeitem", { name: /^src/ });
		this.mark = section.getByRole("img", { name: /whitespace change/ });
	}

	async foldDirectory(): Promise<void> {
		await this.directory.click({ signal: this.signal });
		await this.file.waitFor({ state: "detached", signal: this.signal });
		await this.section.page().mouse.move(0, 0);
	}

	/** Where the mark is before the pointer reaches its row and after. */
	async markUnderPointer(row: Locator) {
		const atRest = await centerOf(this.mark);
		await row.hover({ signal: this.signal });
		await this.section
			.getByRole("button", { name: /^Stage (file|directory)$/ })
			.waitFor({ signal: this.signal });
		const pointed = await centerOf(this.mark);

		return { atRest, pointed };
	}
}
