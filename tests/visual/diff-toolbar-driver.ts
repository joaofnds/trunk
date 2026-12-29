import type { Locator, Page } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import { fileOf } from "../app/histories/file-of.js";
import { byTooltip } from "./by-tooltip.js";
import { centerOf, wholenessOf } from "./measure-element.js";
import type { Scene } from "./scene.js";
import { SMALLEST_WINDOW } from "./smallest-window.js";

const FILE = "docs/getting-started.md";
const COMMIT = "Reword two steps";

/** Two hunks of a Markdown file, committed and changed again, so its diff
 *  offers every view and the pager. */
const REWORDED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: guide("first") },
		{ step: "commit", message: "Add a guide" },
		{ step: "file", path: FILE, content: guide("second") },
		{ step: "commit", message: COMMIT },
		{ step: "file", path: FILE, content: guide("third") },
	],
};

type OpenedFrom = "unstaged files" | "staged files" | "a commit";

export function narrowDiffToolbar(from: OpenedFrom): Scene<DiffToolbarDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(SMALLEST_WINDOW.width, SMALLEST_WINDOW.height);
		await app.openRepository(REWORDED, signal);
		await OPENERS[from](page, signal);

		const toolbar = page.getByTestId("diff-toolbar");
		await toolbar.getByTestId("path-leaf").waitFor({ signal });
		await app.idle(signal);

		return new DiffToolbarDriver(toolbar, signal);
	};
}

const OPENERS: Readonly<
	Record<OpenedFrom, (page: Page, signal: AbortSignal) => Promise<void>>
> = {
	"unstaged files": (page, signal) =>
		byTooltip(page.getByTestId("staging-unstaged-section"), FILE).click({
			signal,
		}),
	"staged files": async (page, signal) => {
		await page
			.getByRole("button", { name: "Stage all changes" })
			.click({ signal });
		await byTooltip(page.getByTestId("staging-staged-section"), FILE).click({
			signal,
		});
	},
	"a commit": async (page, signal) => {
		await page.getByRole("option", { name: COMMIT }).first().click({ signal });
		await byTooltip(page, FILE).first().click({ signal });
	},
};

class DiffToolbarDriver {
	constructor(
		readonly toolbar: Locator,
		private readonly signal: AbortSignal,
	) {}

	/** The name the toolbar shows, followed by what is drawn of it where it is cut. */
	fileName(): Promise<string | null> {
		return this.toolbar.getByTestId("path-leaf").textContent();
	}

	/** Where the file's name is before the file has a comment and after. */
	async nameOnceCommented() {
		const options = { signal: this.signal };
		const page = this.toolbar.page();
		const name = this.toolbar.getByTestId("path-leaf");
		const uncommented = await centerOf(name);

		await this.toolbar
			.getByRole("button", { name: "Comment file" })
			.click(options);
		await page
			.getByRole("textbox", { name: "Comment", exact: true })
			.fill("Split this guide.", options);
		await page
			.getByRole("button", { name: "Add Comment", exact: true })
			.click(options);
		await this.toolbar.getByTestId("comment-badge").waitFor(options);
		const commented = await centerOf(name);

		return { uncommented, commented };
	}

	buttons() {
		return wholenessOf(this.toolbar.getByRole("button"));
	}

	async buttonLines(): Promise<number[]> {
		const buttons = await this.toolbar.getByRole("button").all();
		const centers = await Promise.all(buttons.map(centerOf));

		return Array.from(new Set(centers.map(({ y }) => y)));
	}
}

function guide(edition: string): string {
	const steps = Array.from({ length: 30 }, (_, i) => `${i + 1}. Step ${i + 1}`);
	return fileOf(
		steps.with(2, `3. The ${edition} way`).with(25, `26. The ${edition} end`),
	);
}
