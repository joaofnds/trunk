import { afterAll, beforeAll, expect, test } from "vitest";
import { RESTORED_TAB_ID } from "./app-page.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import {
	centerOf,
	distanceFromCenter,
	extentOf,
	leftOf,
	railImageOf,
	rightOf,
} from "./measure-element.js";
import type { TabStripDriver } from "./tab-strip-driver.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

/** The group of the selected tab, beside a folded one. */
const ADJOINING = {
	groups: [
		workGroup({ members: [RESTORED_TAB_ID, "front"] }),
		workGroup({
			id: "site",
			name: "site",
			color: 2,
			folded: true,
			members: ["other"],
		}),
	],
	blanks: ["front", "other"],
};

test.for([
	{
		action: "folding",
		prepare: (strip: TabStripDriver) => strip.settle(),
	},
	{
		action: "unfolding",
		prepare: (strip: TabStripDriver) => strip.fold("work"),
	},
])(
	"paints one uninterrupted rail past the selected tab while $action",
	({ prepare }, context) =>
		harness.open(context, tabStrip(ADJOINING), async (strip) => {
			await prepare(strip);
			await strip.useMotion("no-preference");

			await strip.toggleAndHoldHalfway("work", 1);

			const head = await extentOf(strip.slot("work"));
			const selected = await extentOf(strip.selectedTab);
			const tail = await extentOf(strip.slot("front"));
			const next = await extentOf(strip.slot("site"));
			expect(tail.left).toBe(selected.right);
			expect(tail.width).toBeGreaterThan(0);
			expect(tail.width).toBeLessThan(selected.width);
			expect(next.left - tail.right).toBe(4);

			const x = Math.round((head.left + head.right) / 2);
			const colors = await strip.colors({
				x,
				y: Math.round(head.bottom) - 1,
				width: Math.floor(next.left) - x,
				height: 1,
			});
			const middleOfTail = Math.round((tail.left + tail.right) / 2);
			expect(colors.slice(0, middleOfTail - x)).not.toContain(colors.at(-1));
		}),
);

test("trades the retained tab for another group's tab without jumping", (context) =>
	harness.open(context, tabStrip(ADJOINING), async (strip) => {
		await strip.fold("work");
		await strip.useMotion("no-preference");
		const start = await extentOf(strip.slot("site"));
		const retained = await extentOf(strip.selectedTab);

		await strip.toggleAndHoldHalfway("site", 2);

		const middle = await extentOf(strip.slot("site"));
		const arriving = await extentOf(strip.slot("other"));
		expect(start.left - middle.left).toBeCloseTo(retained.width / 2, 0);
		expect(arriving.right).toBeCloseTo(start.right, 0);
	}));

test("paints no close button over the names of tabs trading places", (context) =>
	harness.open(context, tabStrip(ADJOINING), async (strip) => {
		await strip.fold("work");
		await strip.useMotion("no-preference");

		await strip.toggleAndHoldHalfway("site", 2);

		expect(await strip.visibleCloses()).toBe(0);
	}));

test("keeps a short right drag outside the group expanding to its left", (context) => {
	const members = ["api", "front", "jobs"];

	return harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members, folded: true })],
			blanks: [...members, "after"],
		}),
		async (strip) => {
			const after = strip.slot("after");
			await strip.tab("after").click();
			await strip.useMotion("no-preference");
			await strip.toggleAndHoldHalfway("work", members.length);
			const { left } = await extentOf(after);
			const { x, y } = await centerOf(after);
			await strip.resumeMotionAtNextPress();

			await strip.whilePressed({ x, y }, async () => {
				await strip.movePointer({ x: x + 10, y });
				await expect
					.poll(() => distanceFromCenter(after, x + 10))
					.toBeLessThan(1);
			});
			await strip.settle();

			expect(await leftOf(after)).toBeGreaterThan(left);
			expect(await strip.order()).toEqual([
				RESTORED_TAB_ID,
				"work",
				...members,
				"after",
			]);
			expect(await strip.groupedTabs()).toEqual(members);
		},
	);
});

test("keeps the selected member joined to its chip when a drag interrupts a fold", (context) =>
	harness.open(context, tabStrip(ADJOINING), async (strip) => {
		await strip.tab("front").click();
		await strip.useMotion("no-preference");
		await strip.toggleAndHoldHalfway("work", 1);
		const { x, y } = await centerOf(strip.slot("site"));

		await strip.whilePressed({ x, y }, async () => {
			await strip.movePointer({ x: x + 10, y });

			const head = strip.slot("work");
			const member = strip.slot("front");
			const railEnd = await rightOf(head);
			const railImage = await railImageOf(head);
			expect(await leftOf(member)).toBe(railEnd);
			expect(await railImageOf(member)).toBe(railImage);
		});
	}));
