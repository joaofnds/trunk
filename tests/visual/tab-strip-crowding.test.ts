import { afterAll, beforeAll, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf } from "./measure-element.js";
import { SMALLEST_WINDOW } from "./smallest-window.js";
import { tabStrip } from "./tab-strip-driver.js";

const WINDOW_BUTTONS = 78;

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test.for([SMALLEST_WINDOW.width, 1204])(
	"keeps every title bar button whole beside a crowded strip in a %s px window",
	(width, context) =>
		harness.open(
			context,
			tabStrip({ blanks: Array.from({ length: 12 }, (_, i) => String(i)) }),
			async (strip) => {
				await strip.resizeWindow(width);
				await strip.settle();

				const { left, right } = await extentOf(strip.strip);
				const buttons = await strip.titleBarButtons();
				const edges = [
					WINDOW_BUTTONS,
					left,
					right,
					...buttons.flatMap((button) => [button.left, button.right]),
					width,
				];

				expect(await strip.scrollLimit()).toBeGreaterThan(0);
				expect(buttons.map(({ name }) => name)).toEqual(
					expect.arrayContaining(["New tab", "Push", "Review"]),
				);
				expect(edges).toEqual(edges.toSorted((a, b) => a - b));
			},
		),
);
