import type { Locator } from "playwright";
import {
	DIFF_VIEWPORT,
	RENDERED_DIFF,
} from "../../src/__tests__/helpers/diff-parts.js";
import { LIST_VIEWPORT } from "../../src/__tests__/helpers/list-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { byTooltip } from "./by-tooltip.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";

class HistoryReader {
	readonly graph: Locator;
	readonly code: Locator;
	readonly document: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
	) {
		this.graph = app.page.locator(LIST_VIEWPORT).first();
		this.code = app.page.locator(DIFF_VIEWPORT).first();
		this.document = app.page.locator(RENDERED_DIFF);
	}

	async scroll(list: Locator, top: number): Promise<number> {
		await list.evaluate((element, to) => {
			element.scrollTop = to;
		}, top);
		await this.settled();

		return this.topOf(list);
	}

	topOf(list: Locator): Promise<number> {
		return list.evaluate((element) => element.scrollTop);
	}

	async pressBranch(name: string): Promise<void> {
		await this.app.page
			.getByTestId("branch-row")
			.filter({ hasText: name })
			.getByRole("button")
			.first()
			.click({ signal: this.signal });
		await this.app.page
			.getByTestId("commit-row")
			.filter({ hasText: /commit 0\b/ })
			.waitFor({ signal: this.signal });
		await this.graph.evaluate(
			(element) =>
				new Promise<void>((resolve) => {
					let last = -1;
					const check = () => {
						if (element.scrollTop === last) resolve();
						last = element.scrollTop;
						requestAnimationFrame(check);
					};
					check();
				}),
		);
	}

	async openFile(summary: string, file: string): Promise<void> {
		await this.app.page
			.getByTestId("commit-row")
			.filter({ hasText: summary })
			.click({ signal: this.signal });
		await byTooltip(this.app.page.getByTestId("commit-detail"), file).click({
			signal: this.signal,
		});
		await this.code.waitFor({ signal: this.signal });
		await this.settled();
	}

	async render(): Promise<void> {
		await this.app.page
			.getByRole("button", { name: "Show rendered markdown", exact: true })
			.click({ signal: this.signal });
		await this.document
			.getByText(/^Paragraph 1 of the/)
			.first()
			.waitFor({ signal: this.signal });
		await this.settled();
	}

	topLine(): Promise<string | null> {
		return this.code.evaluate((viewport) => {
			const { top } = viewport.getBoundingClientRect();
			const line = Array.from(
				viewport.querySelectorAll<HTMLElement>("[data-diff-line]"),
			).find((drawn) => drawn.getBoundingClientRect().bottom > top);

			return line?.querySelector("[data-code-line]")?.textContent ?? null;
		});
	}

	async followParent(text: string): Promise<void> {
		await this.app.page
			.locator('[data-tooltip^="Go to parent"]')
			.click({ signal: this.signal });
		await this.app.page
			.getByText(text, { exact: true })
			.first()
			.waitFor({ state: "attached", signal: this.signal });
		await this.settled();
	}

	async goBack(): Promise<void> {
		await this.app.page.keyboard.press("Meta+[");
		await this.settled();
	}

	private async settled(): Promise<void> {
		await this.app.idle(this.signal);
		await painted(this.app.page);
	}
}

const LINES = 400;

export const commitLines = (commit: number): string =>
	Array.from(
		{ length: LINES },
		(_, line) => `line ${line + 1} of commit ${commit}\n`,
	).join("");

export function historyOf(repo: RepoSpec): Scene<HistoryReader> {
	return async (app, signal) => {
		await app.resize(1200, 800);
		await app.openRepository(repo, signal);
		await app.idle(signal);

		return new HistoryReader(app, signal);
	};
}
