import { afterAll, beforeAll, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import {
	isCutShort,
	overrunOf,
	styleOf,
	widthOf,
	widthOfText,
} from "./measure-element.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test.for(["WWWWW", "🍀🍀🍀🍀🍀"])(
	"keeps five wide characters %s and the ellipsis beside the checkout folder",
	(prefix, context) => {
		const copies = [
			`apps/${prefix}arehouse-WWWWWWW`,
			`ops/${prefix}arehouse-WWWWWWW`,
		];

		return harness.open(
			context,
			tabStrip({
				groups: [workGroup({ members: copies })],
				copies,
				blanks: Array.from({ length: 12 }, (_, i) => String(i)),
			}),
			async (strip) => {
				const label = strip.slot(copies[0]).getByTestId("tab-label");
				const name = label.getByTestId("tab-name");
				const folder = label.getByTestId("tab-qualifiers");

				const shortest = await widthOfText(name, `${prefix}…`);
				expect(await widthOf(name)).toBeGreaterThanOrEqual(shortest);
				expect(await styleOf(name, "text-overflow")).toBe("ellipsis");
				expect(
					await styleOf(name.getByTestId("tab-name-ending"), "display"),
				).toBe("inline");
				expect(await widthOf(folder)).toBeGreaterThanOrEqual(24);
			},
		);
	},
);

test("shares space equally across grouped, ungrouped and blank tabs before scrolling", (context) => {
	const copies = ["a", "checkout-with-a-long-name"];

	return harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: copies })],
			copies,
			blanks: ["blank"],
		}),
		async (strip) => {
			const wide = await strip.tabWidths();
			await strip.resizeStrip(480);
			const narrow = await strip.tabWidths();
			await strip.resizeStrip(320);
			const crowded = await strip.tabWidths();

			expect(wide).toEqual(new Array<number>(4).fill(wide[0]));
			expect(narrow).toEqual(new Array<number>(4).fill(narrow[0]));
			expect(crowded).toEqual(new Array<number>(4).fill(crowded[0]));
			expect(wide[0]).toBeGreaterThan(narrow[0]);
			expect(narrow[0]).toBeGreaterThan(crowded[0]);
			expect(await strip.scrollLimit()).toBeGreaterThan(0);
		},
	);
});

test("uses spare space beside a short folder to show the full repository name", (context) =>
	harness.open(
		context,
		tabStrip({ copies: ["apps/notifications-ui", "ops/notifications-ui"] }),
		async (strip) => {
			const name = strip.slot("apps/notifications-ui").getByTestId("tab-name");

			expect(await isCutShort(name)).toBe(false);
		},
	));

test("keeps the end of a long name visible when using a middle ellipsis", (context) =>
	harness.open(
		context,
		tabStrip({ copies: ["WWWWWarehouse-WWWWWWW"] }),
		async (strip) => {
			const ending = strip.strip.getByTestId("tab-name-ending");

			expect(await overrunOf(ending)).toBeLessThanOrEqual(1);
		},
	));
