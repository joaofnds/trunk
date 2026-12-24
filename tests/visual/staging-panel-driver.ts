import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { VIEWPORT } from "./browser.js";
import type { Scene } from "./scene.js";
import { settled } from "./settle.js";

/** Glyphs differ between machines by more than the tolerance, and the advance
 *  widths that size a footer's buttons do not, so a footer's text draws clear. */
const CLEAR_TEXT =
	"* { color: transparent !important; caret-color: transparent !important; } ::placeholder { color: transparent !important; }";

interface StagingPanelView {
	/** Sizes the detail pane as a user dragging it would, in CSS pixels. */
	readonly width: number;
	readonly windowHeight?: number;
	/** Rebases the repository onto this branch through the app's own command
	 *  once it is open, for a repository the fixtures build unstopped. */
	readonly rebaseOnto?: string;
}

/** The staging panel of `repo`, a fixture by its name or a repository to build. */
export function stagingPanel(
	repo: string | RepoSpec,
	{ width, windowHeight = VIEWPORT.height, rebaseOnto }: StagingPanelView,
): Scene<StagingPanelDriver> {
	return async (app, signal) => {
		await app.resize(VIEWPORT.width, windowHeight);
		const path = await app.openRepository(repo, signal, {
			prefs: { right_pane_width: width },
		});
		if (rebaseOnto !== undefined) {
			await app.invoke("rebase_branch", { path, ontoBranch: rebaseOnto });
		}

		return new StagingPanelDriver(app, signal);
	};
}

class StagingPanelDriver {
	private readonly modes: Locator;
	private readonly submit: Locator;
	private readonly staged: Locator;
	private readonly filter: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
	) {
		const { page } = app;
		this.modes = page.getByRole("tablist", { name: "Commit mode" });
		this.submit = page.getByTestId("commit-form-submit");
		this.staged = page.getByTestId("staging-staged-section");
		this.filter = page.getByRole("textbox", { name: "Filter files" });
	}

	/** The footer whose `data-testid` is `footer`. It is what the capture waits
	 *  for, since a rebase the command stops draws it only once the graph it
	 *  rebuilt reaches the page. */
	async captureFooter(footer: string): Promise<Buffer> {
		const { signal } = this;
		const shown = this.app.page.getByTestId(footer);
		await shown.waitFor({ signal });

		return settled(async () => {
			await this.app.idle(signal);
			return shown.screenshot({
				animations: "disabled",
				style: CLEAR_TEXT,
				signal,
			});
		});
	}

	async width(): Promise<number | undefined> {
		const section = this.app.page.getByTestId("staging-unstaged-section");
		const box = await section.boundingBox({ signal: this.signal });
		return box?.width;
	}

	async chooseMode(name: string): Promise<void> {
		const { signal } = this;
		const mode = this.modes.getByRole("tab", { name });
		await mode.click({ signal });
		await mode
			.and(this.modes.getByRole("tab", { selected: true }))
			.waitFor({ signal });
	}

	async commitWithoutSubject(): Promise<void> {
		const { signal } = this;
		await this.submit.click({ signal });
		await this.app.page
			.getByText("Subject is required", { exact: true })
			.waitFor({ signal });
	}

	/** Where each commit mode and the button that commits are drawn. */
	commitTargets() {
		const { signal } = this;
		const modes = ["Commit", "Amend", "Stash"].map((name) =>
			this.modes.getByRole("tab", { name }),
		);
		return Promise.all(
			[...modes, this.submit].map((target) => target.boundingBox({ signal })),
		);
	}

	async modesSitAboveSubject(): Promise<boolean> {
		const { signal } = this;
		const subject = this.app.page.getByTestId("commit-form-subject");
		const modes = await this.modes.boundingBox({ signal });
		const field = await subject.boundingBox({ signal });
		return (
			modes !== null && field !== null && modes.y + modes.height <= field.y
		);
	}

	async openFilter(): Promise<void> {
		await this.app.page
			.getByRole("button", { name: "Filter files" })
			.click({ signal: this.signal });
	}

	filterBy(pattern: string): Promise<void> {
		return this.filter.fill(pattern, { signal: this.signal });
	}

	press(action: string): Promise<void> {
		return this.app.page
			.getByRole("button", { name: action, exact: true })
			.click({ signal: this.signal });
	}

	/** The row of `file` among the staged files. */
	stagedFile(file: string): Locator {
		return this.staged.getByTitle(file, { exact: true });
	}

	/** Presses the staged section's header just right of its button `action`. */
	async pressPast(action: string): Promise<void> {
		const { x, y } = await this.stagedAction(action).evaluate(
			(button) => {
				const { right, top, height } = button.getBoundingClientRect();
				return { x: right + 1, y: top + height / 2 };
			},
			undefined,
			{ signal: this.signal },
		);

		await this.app.page.mouse.click(x, y);
	}

	/** Whether the staged section's title and its button `action` are whole. */
	async stagedHeader(action: string) {
		const options = { signal: this.signal };
		const title = this.staged.getByText("Staged files", { exact: true });

		return {
			titleFits: await title.evaluate(
				({ scrollWidth, clientWidth }) => scrollWidth <= clientWidth,
				undefined,
				options,
			),
			actionShows: await this.stagedAction(action).evaluate(
				isUncovered,
				undefined,
				options,
			),
		};
	}

	private stagedAction(name: string): Locator {
		return this.staged.getByRole("button", { name });
	}
}

/** Runs in the page: whether nothing covers the top or the bottom of `element`. */
function isUncovered(element: Element): boolean {
	const { left, right, top, bottom } = element.getBoundingClientRect();
	const x = (left + right) / 2;
	return [top + 1, bottom - 1].every((y) =>
		element.contains(document.elementFromPoint(x, y)),
	);
}
