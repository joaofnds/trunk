import type { AppPage } from "./app-page.js";
import type { Scene } from "./scene.js";
import { settled } from "./settle.js";

export interface GraphView {
	/** Sizes the graph column as a user dragging it would, in CSS pixels. */
	readonly graphColumnWidth?: number;
	/** Pans the graph column sideways by this many CSS pixels, as a sideways
	 *  swipe over it would. */
	readonly pan?: number;
}

/** The commit list of the fixture `repository`, opened the way a restored tab is. */
export function commitGraph(
	repository: string,
	{ graphColumnWidth, pan }: GraphView = {},
): Scene<CommitGraphDriver> {
	return async (app, signal) => {
		const widths = `column_user_widths:${app.fixture(repository)}`;
		await app.openRepository(repository, signal, {
			prefs:
				graphColumnWidth === undefined
					? {}
					: { [widths]: { graph: graphColumnWidth } },
		});

		const graph = new CommitGraphDriver(app, signal);
		if (pan !== undefined) await graph.pan(pan);
		return graph;
	};
}

class CommitGraphDriver {
	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
	) {}

	/**
	 * The graph column, taken once nothing is owed by the host and two frames have
	 * painted, repeated until two in a row are identical. A stored column width
	 * arrives by a round trip after the first rails draw, so the first capture
	 * can precede it, which is also why the column is measured on every attempt.
	 */
	capture(): Promise<Buffer> {
		return settled(async () => {
			await this.app.idle(this.signal);
			return this.app.page.screenshot({
				clip: await this.app.page.evaluate(graphColumn),
				animations: "disabled",
				signal: this.signal,
			});
		});
	}

	/** A sideways wheel over the graph column. The pointer then rests in the
	 *  window's corner, since the row under it draws a hover into the column.
	 *
	 *  The stored column width arrives after the first rows draw. A wheel before
	 *  it is clamped to the fitted width's range, which is 0 for an uncapped fit. */
	async pan(by: number): Promise<void> {
		await this.capture();
		const { mouse } = this.app.page;
		const column = await this.app.page.evaluate(graphColumn);

		await mouse.move(column.x + column.width / 2, column.y + column.height / 2);
		await mouse.wheel(by, 0);
		await mouse.move(0, 0);
	}

	/** Points at and presses the corner of the diff cell of the commit called
	 *  `subject`, whose bar is much smaller than the cell. */
	async pressDiffCellCorner(subject: string) {
		const { page } = this.app;
		const options = { signal: this.signal };
		const row = page.getByTestId("commit-row").filter({ hasText: subject });
		const cell = row.getByTestId("diff-stat");
		await cell.getByTestId("diff-stat-bar").waitFor(options);
		const { cornersHit, x, y } = await cell.evaluate(
			diffCellCorner,
			undefined,
			options,
		);

		await page.mouse.move(x, y);
		const label = await page.locator(".tooltip-pop-shown").textContent(options);
		await page.mouse.click(x, y);
		await row.and(page.locator('[aria-selected="true"]')).waitFor(options);
		return { cornersHit, label };
	}
}

/** Runs in the page: the bottom right corner of a commit's diff cell, and
 *  whether the pointer reaches the cell in each of its corners. */
function diffCellCorner(cell: Element) {
	const header = cell
		.closest('[role="listbox"]')
		?.querySelector("[data-testid=column-header] > [data-column=diff]");
	const row = cell.closest('[role="option"]');
	if (!header || !row) throw new Error("diff column or commit row missing");

	const { left, right } = header.getBoundingClientRect();
	const { top, bottom } = row.getBoundingClientRect();
	const cornersHit = [left + 1, right - 1].every((x) =>
		[top + 1, bottom - 1].every((y) =>
			cell.contains(document.elementFromPoint(x, y)),
		),
	);
	return { cornersHit, x: right - 1, y: bottom - 1 };
}

/**
 * The graph column of the commit list: as wide as its header cell, from the top
 * of the first commit row to the bottom of the last. Nothing outside it is
 * captured, so a change to another column, to the header, or to the chrome
 * around the list leaves every capture as it was. The line from each ref pill
 * to its dot is the exception, since it runs into the graph column.
 */
function graphColumn(): {
	x: number;
	y: number;
	width: number;
	height: number;
} {
	const cell = document.querySelector(
		"[data-testid=column-header] > [data-column=graph]",
	);
	const list = document.querySelector(".virtual-list-viewport");
	const rows = document.querySelectorAll("[data-testid=commit-row]");
	if (cell === null || list === null || rows.length === 0) {
		throw new Error("the commit list or its graph column is not on the page");
	}
	if (list.scrollHeight > list.clientHeight) {
		throw new Error(
			"the commit list scrolls, so its last rows would go uncaptured: raise VIEWPORT's height",
		);
	}

	const column = cell.getBoundingClientRect();
	const first = rows[0].getBoundingClientRect();
	const last = rows[rows.length - 1].getBoundingClientRect();
	return {
		x: column.left,
		y: first.top,
		width: column.width,
		height: last.bottom - first.top,
	};
}
