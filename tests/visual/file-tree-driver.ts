import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { byTooltip } from "./by-tooltip.js";
import type { Scene } from "./scene.js";
import { type RowPaint, rowPaint } from "./selected-row-paint.js";

export const PANE_WIDTH = 200;

export function fileTrees(
	repo: RepoSpec,
	paneWidth = PANE_WIDTH,
): Scene<FileTreeDriver> {
	return async (app, signal) => {
		await app.resize(1200, 600);
		await app.openRepository(repo, signal, {
			prefs: { right_pane_width: paneWidth, tree_view_enabled: true },
		});

		return new FileTreeDriver(app, signal);
	};
}

export type Control = "filter" | "field" | "close" | "bulk" | "mode";

class FileTreeDriver {
	readonly #controls: Record<Control, Locator>;
	readonly #expand: Locator;
	readonly #collapse: Locator;
	readonly #unstaged: Locator;
	readonly #staged: Locator;
	readonly #detail: Locator;
	readonly #tree: Locator;
	readonly #list: Locator;
	readonly #scroller: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
	) {
		const { page } = app;
		this.#controls = {
			filter: page.getByRole("button", { name: "Filter files" }),
			field: page.getByRole("textbox", { name: "Filter files" }),
			close: page.getByRole("button", { name: "Close filter files" }),
			bulk: page.getByRole("button", {
				name: /^(Expand|Collapse) all directories$/,
			}),
			mode: page.getByRole("switch", { name: "Tree view" }),
		};

		this.#expand = page.getByRole("button", { name: "Expand all directories" });
		this.#collapse = page.getByRole("button", {
			name: "Collapse all directories",
		});

		this.#unstaged = page.getByTestId("staging-unstaged-section");
		this.#staged = page.getByTestId("staging-staged-section");
		this.#detail = page.getByTestId("commit-detail");
		this.#tree = this.#detail.getByRole("tree");
		this.#list = this.#detail.getByRole("listbox");
		this.#scroller = page.getByTestId("commit-detail-content");
	}

	get #options() {
		return { signal: this.signal };
	}

	async unstagedShows(path: string): Promise<void> {
		await fileAt(this.#unstaged, path).waitFor(this.#options);
		await this.#collapse.waitFor(this.#options);
	}

	async unstagedCount(path: string): Promise<number> {
		return fileAt(this.#unstaged, path).count();
	}

	async unstagedWidth(): Promise<number | undefined> {
		return widthOf(this.#unstaged, this.signal);
	}

	async stageEverything(path: string): Promise<void> {
		await this.app.page
			.getByRole("button", { name: "Stage all changes" })
			.click(this.#options);
		await fileAt(this.#staged, path).waitFor(this.#options);
		await this.#collapse.waitFor(this.#options);
	}

	async stageTarget(
		path: string,
	): Promise<{ width: number; height: number } | null> {
		await fileAt(this.#unstaged, path).hover(this.#options);
		const box = await this.#unstaged
			.getByRole("button", { name: "Stage file" })
			.filter({ visible: true })
			.boundingBox(this.#options);

		return box && { width: box.width, height: box.height };
	}

	async stagedCanBeClicked(path: string): Promise<boolean> {
		return isHit(fileAt(this.#staged, path), this.signal);
	}

	async textCanBeClicked(text: string): Promise<boolean> {
		return isHit(this.app.page.getByText(text, { exact: true }), this.signal);
	}

	async tooltipTargetCanBeClicked(tooltip: string): Promise<boolean> {
		return isHit(byTooltip(this.app.page, tooltip), this.signal);
	}

	async openCommit(summary: string): Promise<void> {
		await this.#commit(summary).click(this.#options);
		await this.#tree.waitFor(this.#options);
	}

	async openClosedCommit(summary: string): Promise<void> {
		await this.openCommit(summary);
		await this.click("bulk");
		await this.waitForAllClosed();
	}

	async openCommitFinder(): Promise<void> {
		await this.app.emit("search-toggle");
		await this.app.page
			.getByRole("textbox", { name: "Search commits…" })
			.waitFor(this.#options);
	}

	async commitPaint(summary: string, accent: number): Promise<RowPaint> {
		return rowPaint(this.#commit(summary), accent, this.signal);
	}

	async filePaint(path: string, accent: number): Promise<RowPaint> {
		const row = this.#fileRow(path).locator("..");
		return rowPaint(row, accent, this.signal);
	}

	async focusTreeAt(path: string): Promise<void> {
		await this.#fileRow(path).click(this.#options);
		await this.#tree.focus(this.#options);
		await this.#fileRow(path)
			.and(this.#detail.getByRole("treeitem", { selected: true }))
			.waitFor(this.#options);
	}

	async focusCommitFilter(): Promise<void> {
		await this.#detail
			.getByRole("button", { name: "Filter files" })
			.focus(this.#options);
	}

	async detailWidth(): Promise<number | undefined> {
		return widthOf(this.#detail, this.signal);
	}

	/** How far down the window each control starts. */
	async tops(...controls: readonly Control[]): Promise<(number | undefined)[]> {
		return Promise.all(
			controls.map((control) => topOf(this.#controls[control], this.signal)),
		);
	}

	async directoryTop(name: string): Promise<number | undefined> {
		return topOf(this.#directory(name), this.signal);
	}

	async treeTop(): Promise<number | undefined> {
		return topOf(this.#tree, this.signal);
	}

	async waitForLineTotal(total: string): Promise<void> {
		await this.#detail.getByText(total).first().waitFor(this.#options);
	}

	async closeDirectory(name: string): Promise<void> {
		await this.#directory(name).click(this.#options);
		await this.#directory(name)
			.and(this.#detail.getByRole("treeitem", { expanded: false }))
			.waitFor(this.#options);
	}

	async scrollDetail(top: number): Promise<void> {
		await this.#scroller.evaluate(
			(pane, to) =>
				new Promise<void>((resolve) => {
					pane.scrollTop = to;
					requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
				}),
			top,
			this.#options,
		);
	}

	/** The pixels the pane can still scroll by, below what it shows and in all. */
	async detailScroll(): Promise<{ top: number; room: number }> {
		return this.#scroller.evaluate(
			(pane) => ({
				top: pane.scrollTop,
				room: pane.scrollHeight - pane.clientHeight,
			}),
			undefined,
			this.#options,
		);
	}

	async switchTo(view: "list" | "tree"): Promise<void> {
		await this.click("mode");
		const files = view === "list" ? this.#list : this.#tree;
		await files.waitFor(this.#options);
	}

	async openFile(path: string): Promise<void> {
		await fileAt(this.#detail, path).click(this.#options);
		await this.#diffOf(path).waitFor(this.#options);
	}

	async opensDiff(path: string): Promise<boolean> {
		const shown = await this.#diffOf(path).count();
		return shown === 1;
	}

	async commitShows(path: string): Promise<boolean> {
		const shown = await fileAt(this.#detail, path).count();
		return shown === 1;
	}

	async waitForCommitFile(path: string): Promise<void> {
		await fileAt(this.#detail, path).waitFor(this.#options);
	}

	async mountedRows(): Promise<number> {
		return this.#tree.getByRole("treeitem").count();
	}

	async cursor(): Promise<{ path: string | null; inView: boolean }> {
		const row = this.#tree.getByRole("treeitem", { selected: true });
		return {
			path: await row.getAttribute("data-path", this.#options),
			inView: await isHit(row, this.signal),
		};
	}

	async treeHasFocus(): Promise<boolean> {
		return isFocused(this.#tree, this.signal);
	}

	async click(control: Control): Promise<void> {
		await this.#controls[control].click(this.#options);
	}

	async focus(control: Control): Promise<void> {
		await this.#controls[control].focus(this.#options);
	}

	async hasFocus(control: Control): Promise<boolean> {
		return isFocused(this.#controls[control], this.signal);
	}

	async clickable(controls: readonly Control[]): Promise<Control[]> {
		const hits = await Promise.all(
			controls.map((control) => isHit(this.#controls[control], this.signal)),
		);
		return controls.filter((_, index) => hits[index]);
	}

	async filterFieldWidth(): Promise<number | undefined> {
		return widthOf(this.#controls.field, this.signal);
	}

	async filterBy(text: string): Promise<void> {
		await this.#controls.field.fill(text, this.#options);
	}

	async closeFilterFrom(control: Control): Promise<void> {
		await this.#controls[control].press("Escape", this.#options);
		await this.#controls.filter.waitFor(this.#options);
	}

	async press(...keys: readonly string[]): Promise<void> {
		for (const key of keys) await this.app.page.keyboard.press(key);
	}

	async waitForAllClosed(): Promise<void> {
		await this.#expand.waitFor(this.#options);
	}

	#commit(summary: string): Locator {
		return this.app.page.getByTestId("commit-row").filter({ hasText: summary });
	}

	#fileRow(path: string): Locator {
		return this.#detail
			.getByRole("treeitem")
			.filter({ has: byTooltip(this.app.page, path) });
	}

	#directory(name: string): Locator {
		return this.#detail
			.getByRole("treeitem", { name: new RegExp(`^${name}`) })
			.filter({ hasNot: this.app.page.locator("[data-path]") });
	}

	#diffOf(path: string): Locator {
		return this.app.page.locator(
			`[data-testid="diff-path"][data-path="${path}"]`,
		);
	}
}

function fileAt(list: Locator, path: string): Locator {
	return byTooltip(list, path);
}

async function topOf(
	locator: Locator,
	signal: AbortSignal,
): Promise<number | undefined> {
	const box = await locator.boundingBox({ signal });
	return box?.y;
}

async function widthOf(
	locator: Locator,
	signal: AbortSignal,
): Promise<number | undefined> {
	const box = await locator.boundingBox({ signal });
	return box?.width;
}

function isHit(locator: Locator, signal: AbortSignal): Promise<boolean> {
	return locator.evaluate(
		(element) => {
			const { left, top, width, height } = element.getBoundingClientRect();
			const hit = document.elementFromPoint(left + width / 2, top + height / 2);

			return element.contains(hit);
		},
		undefined,
		{ signal },
	);
}

function isFocused(locator: Locator, signal: AbortSignal): Promise<boolean> {
	return locator.evaluate(
		(element) => element === document.activeElement,
		undefined,
		{ signal },
	);
}
