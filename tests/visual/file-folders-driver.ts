import type { Locator, Page } from "playwright";
import type { RepoSpec, SpecStep } from "../app/harness/host-client.js";
import type { Scene } from "./scene.js";

const ROWS = 28;

/** A name for each row, one letter longer than the last. */
const NAMES = Array.from(
	{ length: ROWS },
	(_, row) => `${"n".repeat(10 + row)}.ts`,
);

const FOLDER = "src/components/review";

const CHANGED: RepoSpec = {
	steps: [
		...NAMES.map((name) => written(name, "base\n")),
		{ step: "commit", message: "base" },
		...NAMES.map((name) => written(name, "change\n")),
	],
};

function written(name: string, content: string): SpecStep {
	return { step: "file", path: `${FOLDER}/${name}`, content };
}

const LAST_ROW = ROWS - 1;

/** The row whose name is too long to leave its folder any room. */
export const LONGEST = {
	row: LAST_ROW,
	path: `${FOLDER}/${NAMES[LAST_ROW]}`,
};

/** Files of one folder whose names leave it less room from row to row, until they
 *  leave it none. */
export function lengtheningNames(): Scene<FileFoldersDriver> {
	return async (app, signal) => {
		await app.openRepository(CHANGED, signal);
		const section = app.page.getByTestId("staging-unstaged-section");
		await section.getByTestId("staging-file").nth(LAST_ROW).waitFor({ signal });

		return new FileFoldersDriver(app.page, section, signal);
	};
}

class FileFoldersDriver {
	constructor(
		private readonly page: Page,
		private readonly section: Locator,
		private readonly signal: AbortSignal,
	) {}

	/** How wide each row draws its folder, from the shortest name to the longest,
	 *  and 0 where the row leaves it out. */
	widths(): Promise<readonly number[]> {
		return this.section.getByTestId("staging-file").evaluateAll((rows) =>
			rows.map((row) => {
				const folder = row.querySelector('[data-testid="path-directory"]');
				if (!folder) throw new Error("a row has no folder");

				const { top, width } = folder.getBoundingClientRect();
				return top < row.getBoundingClientRect().bottom ? width : 0;
			}),
		);
	}

	/** The width of the folder the diff's header shows, and of its whole text. */
	async inDiffHeader(row: number): Promise<{ shown: number; whole: number }> {
		const signal = this.signal;
		await this.section.getByTestId("staging-file").nth(row).click({ signal });

		return this.page
			.getByTestId("diff-path")
			.getByTestId("path-directory")
			.evaluate((folder) => {
				const text = document.createRange();
				text.selectNodeContents(folder);
				return {
					shown: folder.getBoundingClientRect().width,
					whole: text.getBoundingClientRect().width,
				};
			});
	}

	/** What the tooltip over a row's path says. */
	async tooltipOver(row: number): Promise<string | null> {
		const signal = this.signal;
		await this.section
			.getByTestId("staging-file")
			.nth(row)
			.getByTestId("path-leaf")
			.hover({ signal });

		return this.page.getByRole("tooltip").textContent({ signal });
	}
}
