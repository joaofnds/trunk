import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { rightOf, startOfWords } from "./measure-element.js";
import { rebaseEditor } from "./rebase-editor-driver.js";

describe("the rebase editor", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("starts its columns under its title", (context) =>
		harness.open(context, rebaseEditor(), async ({ title, columnName }) => {
			expect(await startOfWords(columnName)).toBe(await startOfWords(title));
		}));

	test("ends its header and its footer on one line", (context) =>
		harness.open(context, rebaseEditor(), async ({ reset, start }) => {
			expect(await rightOf(start)).toBe(await rightOf(reset));
		}));
});
