import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { branchDialog } from "./branch-dialog-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

/** jsdom gives neither key what an engine gives it in a dialog. */
describe("the keys that answer the branch dialog", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test("creates the branch named on Enter", (context) =>
		harness.open(context, branchDialog, async (dialog) => {
			await dialog.name.fill("topic");

			await dialog.name.press("Enter");

			await dialog.branch("topic").waitFor({ signal: context.signal });
			expect(await dialog.isOpen()).toBe(false);
		}));

	test("stays open on Enter while the branch has no name", (context) =>
		harness.open(context, branchDialog, async (dialog) => {
			await dialog.name.fill("  ");

			await dialog.name.press("Enter");

			expect(await dialog.isOpen()).toBe(true);
		}));

	test("closes on Escape from the field", (context) =>
		harness.open(context, branchDialog, async (dialog) => {
			await dialog.name.fill("topic");

			await dialog.name.press("Escape");

			expect(await dialog.isOpen()).toBe(false);
			expect(await dialog.branch("topic").count()).toBe(0);
		}));
});
