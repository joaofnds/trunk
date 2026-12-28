import type { Page } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import { byTooltip } from "./by-tooltip.js";
import { extentOf, rightOf, startOfWords } from "./measure-element.js";
import type { Scene } from "./scene.js";

const WINDOW = { width: 1200, height: 800 };
const PANE_WIDTH = 360;
const SUMMARY = "base";
const FILE = "base.txt";
const ONE_COMMIT_AND_A_CHANGE: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "base\n" },
		{ step: "commit", message: SUMMARY },
		{ step: "file", path: FILE, content: "change\n" },
	],
};

/** The working tree's bars in the detail pane, which runs to the window's
 *  right edge. */
export function workingTreeBars(): Scene<PaneBarsDriver> {
	return async (app, signal) => {
		await app.resize(WINDOW.width, WINDOW.height);
		await app.openRepository(ONE_COMMIT_AND_A_CHANGE, signal, {
			prefs: { right_pane_width: PANE_WIDTH },
		});
		await app.page
			.getByRole("button", { name: "Stage all changes" })
			.waitFor({ signal });

		return new PaneBarsDriver(app.page, signal);
	};
}

export function commitBars(): Scene<PaneBarsDriver> {
	return async (app, signal) => {
		const bars = await workingTreeBars()(app, signal);
		await app.page
			.getByRole("option")
			.filter({ hasText: SUMMARY })
			.first()
			.click({ signal });
		await app.page
			.getByRole("button", { name: "Close commit detail" })
			.waitFor({ signal });

		return bars;
	};
}

class PaneBarsDriver {
	constructor(
		private readonly page: Page,
		private readonly signal: AbortSignal,
	) {}

	async topOfFiles(): Promise<number> {
		const { top } = await extentOf(byTooltip(this.page, FILE));

		return top;
	}

	async openFilter(): Promise<void> {
		const { signal } = this;
		await this.page
			.getByRole("button", { name: "Filter files", exact: true })
			.click({ signal });
		await this.page
			.getByRole("textbox", { name: "Filter files" })
			.waitFor({ signal });
	}

	async insetOf(words: string): Promise<number> {
		const left = await startOfWords(
			this.page.getByText(words, { exact: true }),
		);

		return left - (WINDOW.width - PANE_WIDTH);
	}

	async roomAfter(button: string): Promise<number> {
		const right = await rightOf(
			this.page.getByRole("button", { name: button }),
		);

		return WINDOW.width - right;
	}

	async roomAfterSwitch(name: string): Promise<number> {
		const right = await rightOf(this.page.getByRole("switch", { name }));

		return WINDOW.width - right;
	}
}
