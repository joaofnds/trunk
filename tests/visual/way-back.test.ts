import type { Locator } from "playwright";
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";

const FILE = "long.txt";
const DOCUMENT = "guide.md";
const LINES = 400;
const COMMITS = 80;

const linesOf = (commit: number): string =>
	Array.from(
		{ length: LINES },
		(_, line) => `line ${line + 1} of commit ${commit}\n`,
	).join("");

/** A history too tall for the window, each commit of which writes every line of
 *  one long file. The branch `old` is on the first. */
const LONG: RepoSpec = {
	steps: Array.from({ length: COMMITS }, (_, commit) => [
		{ step: "file" as const, path: FILE, content: linesOf(commit) },
		{ step: "commit" as const, message: `commit ${commit}` },
		...(commit === 0 ? [{ step: "branch" as const, name: "old" }] : []),
	]).flat(),
};

/** Two commits that each write every paragraph of one long document. */
const DOCUMENTED: RepoSpec = {
	steps: ["first", "second"].flatMap((draft) => [
		{
			step: "file" as const,
			path: DOCUMENT,
			content: Array.from(
				{ length: 120 },
				(_, paragraph) =>
					`Paragraph ${paragraph + 1} of the ${draft} draft.\n\n`,
			).join(""),
		},
		{ step: "commit" as const, message: `${draft} draft` },
	]),
};

describe("going back to a place that was scrolled", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test("finds the graph where it was when a branch was pressed", async (context) => {
		await harness.open(context, historyOf(LONG), async (reader) => {
			const left = await reader.scroll(reader.graph, 320);

			await reader.pressBranch("old");
			const reached = await reader.topOf(reader.graph);
			await reader.goBack();

			expect(reached).toBeGreaterThan(left);
			expect(await reader.topOf(reader.graph)).toBe(left);
		});
	});

	test("finds a diff at the line where a parent's link was followed", async (context) => {
		await harness.open(context, historyOf(LONG), async (reader) => {
			await reader.openFile("commit 70", FILE);
			await reader.scroll(reader.code, 3000);
			const left = await reader.topLine();

			await reader.followParent("line 1 of commit 68");
			await reader.goBack();

			await expect.poll(() => reader.topLine()).toBe(left);
		});
	});

	test("finds a rendered document where a parent's link was followed", async (context) => {
		await harness.open(context, historyOf(DOCUMENTED), async (reader) => {
			await reader.openFile("second draft", DOCUMENT);
			await reader.render();
			const left = await reader.scroll(reader.document, 900);

			await reader.followParent("Paragraph 1 of the first draft.");
			const reached = await reader.topOf(reader.document);
			await reader.goBack();

			expect(left).toBe(900);
			expect(reached).toBe(0);
			await expect.poll(() => reader.topOf(reader.document)).toBe(left);
		});
	});
});

function historyOf(repo: RepoSpec): Scene<HistoryReader> {
	return async (app, signal) => {
		await app.resize(1200, 800);
		await app.openRepository(repo, signal);
		await app.idle(signal);

		return new HistoryReader(app, signal);
	};
}

class HistoryReader {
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
			const line = [
				...viewport.querySelectorAll<HTMLElement>(".diff-line"),
			].find((drawn) => drawn.getBoundingClientRect().bottom > top);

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
