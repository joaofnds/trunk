import type { Locator, Page } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import { fileOf } from "../app/histories/file-of.js";
import { byTooltip } from "./by-tooltip.js";
import type { Scene } from "./scene.js";

const NARROWEST_WINDOW = 720;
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
		await app.resize(NARROWEST_WINDOW, 800);
		await app.openRepository(REWORDED, signal);
		await OPENERS[from](page, signal);

		const toolbar = page.getByTestId("diff-toolbar");
		await toolbar.getByTestId("path-leaf").waitFor({ signal });
		await app.idle(signal);
		return new DiffToolbarDriver(toolbar);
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
	readonly fileName: Locator;

	constructor(readonly toolbar: Locator) {
		this.fileName = toolbar.getByTestId("path-leaf");
	}

	/** Every button by name, with whether all of it can be seen and pressed. */
	buttons() {
		return this.toolbar.getByRole("button").evaluateAll((buttons) =>
			buttons.map((button) => {
				const { left, right, top, bottom } = button.getBoundingClientRect();
				const corners = [
					[left + 2, top + 2],
					[right - 2, top + 2],
					[left + 2, bottom - 2],
					[right - 2, bottom - 2],
				];
				return {
					name: button.ariaLabel,
					whole: corners.every(([x, y]) =>
						button.contains(document.elementFromPoint(x, y)),
					),
				};
			}),
		);
	}
}

function guide(edition: string): string {
	const steps = Array.from({ length: 30 }, (_, i) => `${i + 1}. Step ${i + 1}`);
	return fileOf(
		steps.with(2, `3. The ${edition} way`).with(25, `26. The ${edition} end`),
	);
}
