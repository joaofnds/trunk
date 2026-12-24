import type { Locator } from "playwright";
import type { AppPage } from "./app-page.js";
import { painted } from "./settle.js";

export class HistoryReader {
	readonly graph: Locator;
	readonly code: Locator;
	readonly document: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
	) {
		this.graph = app.page.locator(".virtual-list-viewport").first();
		this.code = app.page.locator(".exact-virtual-viewport").first();
		this.document = app.page.locator(".rendered-diff");
	}

	/** Scrolls `list` down to `top`, and answers how far down it went. */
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

	/** Presses the branch, and waits for the graph to stop on its commit. */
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
		await this.app.page
			.getByTestId("commit-detail")
			.getByTitle(file, { exact: true })
			.click({ signal: this.signal });
		await this.code.waitFor({ signal: this.signal });
		await this.settled();
	}

	/** Shows the Markdown file as a document, and waits for its paragraphs. */
	async render(): Promise<void> {
		await this.app.page
			.getByTitle("Show rendered markdown", { exact: true })
			.click({ signal: this.signal });
		await this.document
			.getByText(/^Paragraph 1 of the/)
			.first()
			.waitFor({ signal: this.signal });
		await this.settled();
	}

	/** The text of the line of code at the top of the diff, whole or cut off. */
	topLine(): Promise<string | null> {
		return this.code.evaluate((viewport) => {
			const { top } = viewport.getBoundingClientRect();
			const line = Array.from(
				viewport.querySelectorAll<HTMLElement>(".diff-line"),
			).find((drawn) => drawn.getBoundingClientRect().bottom > top);

			return line?.querySelector(".diff-line-content")?.textContent ?? null;
		});
	}

	/** Follows the link to the commit's parent, and waits for its diff to show
	 *  `text`. */
	async followParent(text: string): Promise<void> {
		await this.app.page
			.getByTitle(/^Go to parent/)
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
