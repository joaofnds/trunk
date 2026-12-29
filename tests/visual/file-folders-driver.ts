import type { Locator, Page } from "playwright";
import type { RepoSpec, SpecStep } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import type { Scene } from "./scene.js";

const ROWS = 28;

/** A name for each row, one letter longer than the last. */
const NAMES = Array.from(
	{ length: ROWS },
	(_, row) => `${"n".repeat(5 + row)}.ts`,
);

const FOLDER = "src/components/review";

function changedIn(folder: string, names: readonly string[]): RepoSpec {
	const written = (content: string): readonly SpecStep[] =>
		names.map((name) => ({ step: "file", path: `${folder}/${name}`, content }));

	return {
		steps: [
			...written("base\n"),
			{ step: "commit", message: "base" },
			...written("change\n"),
		],
	};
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
	return changedFiles(FOLDER, NAMES);
}

/** A file in a folder of hyphens beside letters a font sets closer to them. The page
 *  draws the letters after a hyphen apart from it, so the name takes more room than one
 *  text of the same letters. */
export function hyphenatedFolder(): Scene<FileFoldersDriver> {
	return changedFiles("T-T-T-T", ["note.ts"]);
}

function changedFiles(
	folder: string,
	names: readonly string[],
): Scene<FileFoldersDriver> {
	return async (app, signal) => {
		await app.openRepository(changedIn(folder, names), signal);
		const section = app.page.getByTestId("staging-unstaged-section");
		const last = section.getByTestId("staging-file").nth(names.length - 1);
		await last.waitFor({ signal });

		return new FileFoldersDriver(app, section, signal);
	};
}

class FileFoldersDriver {
	private readonly page: Page;

	constructor(
		private readonly app: AppPage,
		private readonly section: Locator,
		private readonly signal: AbortSignal,
	) {
		this.page = app.page;
	}

	private rows(): Locator {
		return this.section.getByTestId("staging-file");
	}

	/** How wide each row draws its folder, from the shortest name to the longest,
	 *  and 0 where the row leaves it out. */
	widths(): Promise<readonly number[]> {
		return this.rows().evaluateAll((rows) =>
			rows.map((row) => {
				const folder = row.querySelector('[data-testid="path-directory"]');
				if (!folder) throw new Error("a row has no folder");

				const { top, width } = folder.getBoundingClientRect();

				return top < row.getBoundingClientRect().bottom ? width : 0;
			}),
		);
	}

	/** What each row draws of its folder, from the shortest name to the longest, with a
	 *  "|" where it loses letters, and nothing where the row leaves it out. */
	folders(): Promise<readonly string[]> {
		return this.rows().evaluateAll(drawnFolders);
	}

	/** The same, each row under the pointer as it is read. */
	async foldersUnderPointer(): Promise<readonly string[]> {
		const signal = this.signal;
		const rows = await this.rows().all();
		const drawn: string[] = [];

		for (const row of rows) {
			await row.hover({ signal });
			drawn.push(...(await row.evaluateAll(drawnFolders)));
		}

		return drawn;
	}

	/** The width of the folder the diff's header shows, and of its whole text. */
	async inDiffHeader(row: number): Promise<{ shown: number; whole: number }> {
		const signal = this.signal;
		await this.rows().nth(row).click({ signal });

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

	/** What the diff's header draws of a row's folder while it is narrow, as wide panes
	 *  beside it make it, and once it has room to spare. */
	async inDiffHeaderAsItGrows(row: number): Promise<readonly string[]> {
		const signal = this.signal;
		await this.rows().nth(row).click({ signal });
		await this.app.resize(592, 480);
		await this.app.idle(signal);
		const header = this.page.getByTestId("diff-toolbar");
		const narrow = await header.evaluateAll(drawnFolders);

		await this.app.resize(1600, 800);
		await this.app.idle(signal);
		const wide = await header.evaluateAll(drawnFolders);

		return [...narrow, ...wide];
	}

	/** What the tooltip over a row's path says. */
	async tooltipOver(row: number): Promise<string | null> {
		const signal = this.signal;
		await this.rows().nth(row).getByTestId("path-leaf").hover({ signal });

		return this.page.getByRole("tooltip").textContent({ signal });
	}
}

/** Runs in the page. */
function drawnFolders(rows: readonly Element[]): string[] {
	return rows.map((row) => {
		const folder = row.querySelector('[data-testid="path-directory"]');
		if (!folder) throw new Error("a row has no folder");

		const box = folder.getBoundingClientRect();
		if (box.top >= row.getBoundingClientRect().bottom) return "";

		const drawn = document.createRange();
		drawn.selectNodeContents(folder);
		const dropped = folder.querySelector('[data-testid="path-dropped"]');
		if (dropped) drawn.setStartAfter(dropped);
		const cut = drawn.getBoundingClientRect().width > box.width;

		return `${cut ? "|" : ""}${drawn.toString().trim()}`;
	});
}
