import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { treeHidingWhitespace } from "./file-marks-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

describe("the hidden whitespace mark, once its row shows a stage button", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("stays where it was on a file", (context) =>
		harness.open(context, treeHidingWhitespace(), async (tree) => {
			const { atRest, pointed } = await tree.markUnderPointer(tree.file);

			expect(pointed).toEqual(atRest);
		}));

	test("stays where it was on a folded directory", (context) =>
		harness.open(context, treeHidingWhitespace(), async (tree) => {
			await tree.foldDirectory();

			const { atRest, pointed } = await tree.markUnderPointer(tree.directory);

			expect(pointed).toEqual(atRest);
		}));
});
