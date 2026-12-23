import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { HistoryReader } from "./history-reader.js";
import type { Scene } from "./scene.js";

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
