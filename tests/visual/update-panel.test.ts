import { afterAll, beforeAll, expect, test } from "vitest";
import { VIEWPORT } from "./browser.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf } from "./measure-element.js";
import { updateFound } from "./update-panel-driver.js";

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test("walks from the update button through its panel and back with the keys", (context) =>
	harness.open(context, updateFound, async (update) => {
		await update.button.focus();

		const forward = [
			await update.focusAfter("Alt+Tab"),
			await update.focusAfter("Alt+Tab"),
			await update.focusAfter("Alt+Tab"),
		];
		const back = [
			await update.focusAfter("Alt+Shift+Tab"),
			await update.focusAfter("Alt+Shift+Tab"),
			await update.focusAfter("Alt+Shift+Tab"),
		];

		expect({ forward, back }).toEqual({
			forward: ["Download 2.0.0", "Update details", "Close"],
			back: ["Update details", "Download 2.0.0", "Download update 2.0.0"],
		});
		expect(await update.panel.isVisible()).toBe(true);
	}));

test("closes the update panel once the keys walk past its last control", (context) =>
	harness.open(context, updateFound, async (update) => {
		await update.button.focus();
		for (const _ of ["Download 2.0.0", "Update details", "Close"]) {
			await update.focusAfter("Alt+Tab");
		}

		await update.focusAfter("Alt+Tab");

		expect(await update.panel.isVisible()).toBe(false);
	}));

test("hangs the update panel under its button, inside the window", (context) =>
	harness.open(context, updateFound, async (update) => {
		await update.button.focus();

		await update.resize(VIEWPORT.width - 200, VIEWPORT.height);

		const button = await extentOf(update.button);
		const panel = await extentOf(update.panel);
		expect(panel.top).toBe(button.bottom);
		expect(panel.left).toBeLessThanOrEqual(button.left);
		expect(panel.right).toBeLessThanOrEqual(VIEWPORT.width - 200);
	}));
