import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf, leftOf, rightOf } from "./measure-element.js";
import type { TabStripDriver } from "./tab-strip-driver.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

describe.for([
	{ kind: "an ordinary tab", groups: [] },
	{ kind: "a group's last tab", groups: [workGroup({ members: ["first"] })] },
])("closing $kind", ({ groups }) => {
	const view = { groups, blanks: ["first", "second", "third", "last"] };

	const crowd = async (strip: TabStripDriver) => {
		await strip.useMotion("no-preference");
		await strip.resizeStrip(520);
	};

	test("keeps the next close under the pointer until it leaves", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			await crowd(strip);
			const start = await strip.closeButtonLeft("first");

			await strip.clickClose("first");
			await strip.press("Shift");
			const next = await strip.closeButtonLeft("second");
			await strip.clickClose("second", 2);
			const again = await strip.closeButtonLeft("third");

			expect(next).toBeCloseTo(start, 0);
			expect(again).toBeCloseTo(start, 0);
		}));

	test("grows the tabs once the pointer leaves, and holds them at the next close", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			await crowd(strip);
			await strip.clickClose("first");
			await strip.clickClose("second", 2);
			const [held] = await strip.tabWidths();

			const growing = await strip.leaveAndHoldHalfway();
			const [midway] = await strip.tabWidths();
			const pointer = await strip.closeButtonLeft("third");
			await strip.clickClose("third");
			await growing.finish();
			const next = await strip.closeButtonLeft("last");
			const growingAgain = await strip.leaveAndHoldHalfway();
			await growingAgain.finish();
			const [released] = await strip.tabWidths();

			expect(midway).toBeGreaterThan(held);
			expect(next).toBeCloseTo(pointer, 0);
			expect(released).toBeGreaterThan(midway);
		}));
});

test("keeps the scrolled end in place through a middle click on a background tab", (context) =>
	harness.open(
		context,
		tabStrip({ blanks: Array.from({ length: 14 }, (_, i) => String(i)) }),
		async (strip) => {
			await strip.useMotion("no-preference");
			await strip.scrollToEnd();
			const last = strip.tab("13");
			const start = await leftOf(strip.tab("12"));
			const scrolls = [await strip.scroll()];

			await strip.middleClick("12");
			const next = await leftOf(last);
			scrolls.push(await strip.scroll());
			const settling = await strip.leaveAndHoldHalfway();
			const midway = await leftOf(last);
			scrolls.push(await strip.scroll());
			await settling.finish();
			const after = await extentOf(last);
			const end = await rightOf(strip.strip);
			scrolls.push(await strip.scroll());

			const measured = { start, next, midway, after, end, scrolls };
			expect(await strip.order()).not.toContain("12");
			expect(
				after.right,
				`measured ${JSON.stringify(measured)}`,
			).toBeLessThanOrEqual(end + 1);
			expect(midway).toBeGreaterThan(next);
			expect(midway).toBeLessThan(after.left);
			expect(next).toBeCloseTo(start, 0);
		},
	));

test("keeps the new tab button in place when closing the last blank repeatedly", (context) =>
	harness.open(context, tabStrip({}), async (strip) => {
		const closeOnlyTab = async () => {
			const [only] = await strip.order();
			await strip.clickClose(only);

			return leftOf(strip.newTab);
		};

		const first = await closeOnlyTab();
		const second = await closeOnlyTab();
		const third = await closeOnlyTab();

		expect([second, third]).toEqual([first, first]);
	}));

test("grows a new tab into its place", (context) =>
	harness.open(context, tabStrip({}), async (strip) => {
		await strip.useMotion("no-preference");

		const opened = await strip.openTabAndHoldHalfway();
		const midway = await extentOf(strip.slot(opened));
		await strip.finishMotionOf(opened);
		await strip.settle();

		const settled = await extentOf(strip.slot(opened));
		expect(midway.width).toBeGreaterThan(0);
		expect(midway.width).toBeLessThan(settled.width);
	}));

test("opens a new tab at its full width with reduced motion", (context) =>
	harness.open(context, tabStrip({}), async (strip) => {
		await strip.useMotion("reduce");

		const opened = await strip.openTab();
		const drawn = await extentOf(strip.slot(opened));
		await strip.settle();

		expect(drawn.width).toBeGreaterThan(0);
		expect(drawn).toEqual(await extentOf(strip.slot(opened)));
	}));
