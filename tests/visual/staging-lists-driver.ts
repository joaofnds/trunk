import type { Locator } from "playwright";
import type { SpecStep } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { centerOf, extentOf, type Point } from "./measure-element.js";
import type { Scene } from "./scene.js";

const FILES = Array.from(
	{ length: 40 },
	(_, i) => `part-${String(i).padStart(2, "0")}.ts`,
);

const written = (content: string): SpecStep[] =>
	FILES.map((path) => ({ step: "file", path, content }));

/** Forty changed files, in a window that shows fewer than half of them. */
export function fortyChanged(): Scene<StagingListsDriver> {
	return async (app, signal) => {
		await app.resize(1280, 800);
		await app.openRepository(
			{
				steps: [
					...written("base\n"),
					{ step: "commit", message: "base" },
					...written("change\n"),
				],
			},
			signal,
		);

		return new StagingListsDriver(app, signal);
	};
}

class StagingListsDriver {
	readonly unstaged: Locator;
	readonly staged: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
	) {
		this.unstaged = app.page.getByTestId("staging-unstaged-section");
		this.staged = app.page.getByTestId("staging-staged-section");
	}

	/** Stages the last three files, which are out of sight. */
	async stageLastThree(): Promise<void> {
		const { page } = this.app;
		const filter = page.getByRole("textbox", { name: "Filter files" });

		await page
			.getByRole("button", { name: "Filter files" })
			.click({ signal: this.signal });
		await filter.fill("37.ts$ | 38.ts$ | 39.ts$", { signal: this.signal });

		await page
			.getByRole("button", { name: "Stage 3 Matches", exact: true })
			.click({ signal: this.signal });

		await filter.fill("", { signal: this.signal });
		await this.untilStaged(3);
	}

	async untilStaged(count: number): Promise<void> {
		await this.staged
			.getByRole("button", { name: `Staged files ${count}`, exact: true })
			.waitFor({ signal: this.signal });
		await this.app.idle(this.signal);
	}

	/** Presses the stage button of the lowest row a pointer can, and leaves the
	 *  pointer where it pressed. The mouse is moved by hand, since a locator would
	 *  scroll a row the list's edge cuts. */
	async stageLastRowInSight(): Promise<Point> {
		const { mouse } = this.app.page;
		const { bottom } = await extentOf(this.unstaged);
		const rows = await this.unstaged.getByTestId("staging-file").all();
		const centers = await Promise.all(rows.map(centerOf));
		const lowest = centers.filter(({ y }) => y < bottom).at(-1);
		if (lowest === undefined) throw new Error("no unstaged file is in sight");

		await mouse.move(lowest.x, lowest.y);
		const stage = this.unstaged.getByRole("button", { name: "Stage file" });
		const pressed = await centerOf(stage);
		await mouse.click(pressed.x, pressed.y);

		return pressed;
	}

	/** Opens the review page and comes back. */
	async visitReviews(): Promise<void> {
		const { page } = this.app;
		const reviews = page.getByRole("button", { name: "Review", exact: true });

		await reviews.click({ signal: this.signal });
		await this.unstaged.waitFor({ state: "hidden", signal: this.signal });

		await reviews.click({ signal: this.signal });
		await this.unstaged
			.getByText("Unstaged files")
			.waitFor({ signal: this.signal });

		await this.app.idle(this.signal);
	}

	async leave(): Promise<void> {
		await this.app.page.mouse.move(0, 0);
	}
}
