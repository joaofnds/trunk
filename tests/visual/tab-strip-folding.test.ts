import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { RESTORED_TAB_ID } from "./app-page.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf } from "./measure-element.js";
import type { TabStripDriver } from "./tab-strip-driver.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

const DIRECTIONS = [
	{ action: "expanding", folded: true, direction: 1 },
	{ action: "collapsing", folded: false, direction: -1 },
];

test.for(["no-preference", "reduce"] as const)(
	"keeps a group chip the width of its name while toggling with motion set to %s",
	(motion, context) =>
		harness.open(
			context,
			tabStrip({ groups: [workGroup()], blanks: ["after"] }),
			async (strip) => {
				await strip.useMotion(motion);
				const chip = strip.chip("work");
				const count = chip.getByText("1", { exact: true });

				await chip.click();
				await strip.settle();
				const folded = await extentOf(chip);
				const countShownFolded = await count.isVisible();
				await chip.click();
				await strip.settle();

				const unfolded = await extentOf(chip);
				const name = await extentOf(chip.getByText("work", { exact: true }));
				expect(countShownFolded).toBe(false);
				expect(await count.isVisible()).toBe(false);
				expect(unfolded.width).toBeCloseTo(folded.width);
				expect(unfolded.right - name.right).toBeCloseTo(
					name.left - unfolded.left,
					0,
				);
			},
		),
);

describe.for([
	{
		action: "expanding",
		direction: 1,
		prepare: (strip: TabStripDriver) => strip.fold("work"),
	},
	{
		action: "collapsing",
		direction: -1,
		prepare: (strip: TabStripDriver) => strip.settle(),
	},
])("$action a group", ({ direction, prepare }) => {
	const members = [RESTORED_TAB_ID, "second"];
	const view = {
		groups: [workGroup({ members })],
		blanks: ["second", "after"],
	};
	const openLabel = { visible: true, opacity: 1, textOverflow: "ellipsis" };

	const toggle = async (
		strip: TabStripDriver,
		motion: "reduce" | "no-preference",
	) => {
		await strip.tab("after").click();
		await prepare(strip);
		await strip.useMotion(motion);

		return strip.measureToggle(strip.slot("after"), members.length);
	};

	test("slides the next tab without resizing it or the chip", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			const toggled = await toggle(strip, "no-preference");

			const { resting, settled, samples } = toggled;
			const open = Math.max(resting.position, settled.position);
			const distance = (settled.position - resting.position) * direction;
			const traveled = (toggled.midway - resting.position) * direction;
			expect(distance).toBeGreaterThan(40);
			expect(traveled).toBeGreaterThan(5);
			expect(traveled).toBeLessThan(distance - 5);
			expect(Math.max(...samples.map((at) => at.position))).toBeLessThan(
				open + 0.5,
			);
			expect(
				furthest(samples.map((at) => at.neighborWidth - resting.neighborWidth)),
			).toBeLessThan(0.5);
			expect(
				furthest(samples.map((at) => at.chipWidth - resting.chipWidth)),
			).toBeLessThan(0.005);
			expect(settled.chipWidth).toBeCloseTo(resting.chipWidth);
			expect(settled.neighborWidth).toBeGreaterThanOrEqual(
				resting.neighborWidth - 0.5,
			);
		}));

	test("keeps the rail joined and ends within 200 milliseconds", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			const toggled = await toggle(strip, "no-preference");

			expect(toggled.animated).toBe(true);
			expect(toggled.railConnected).toBe(true);
			expect(toggled.duration).toBeLessThanOrEqual(200);
		}));

	test("reveals repository names through a soft edge", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			const { samples, openLabels } = await toggle(strip, "no-preference");

			const drawn = samples.flatMap(({ labels }) => labels);
			const shifts = samples.flatMap(({ labels }) =>
				labels.map(({ start }, index) => start - openLabels[index].start),
			);
			expect(drawn.some((label) => label.partial && label.softEdge)).toBe(true);
			expect(drawn.every((label) => label.opacity === 1)).toBe(true);
			expect(furthest(shifts)).toBeLessThan(0.5);
			expect(openLabels.map(lookOf), JSON.stringify(openLabels)).toEqual([
				openLabel,
				openLabel,
			]);
		}));

	test("moves the next tab at once with reduced motion", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			const toggled = await toggle(strip, "reduce");

			const { resting, settled, openLabels } = toggled;
			const drawn = toggled.samples.flatMap(({ labels }) => labels);
			const distance = (settled.position - resting.position) * direction;
			expect(distance).toBeGreaterThan(40);
			expect(toggled.animated).toBe(false);
			expect(toggled.midway).toBe(settled.position);
			expect(settled.chipWidth).toBeCloseTo(resting.chipWidth);
			expect(drawn.some((label) => label.partial && label.softEdge)).toBe(
				false,
			);
			expect(openLabels.map(lookOf), JSON.stringify(openLabels)).toEqual([
				openLabel,
				openLabel,
			]);
		}));

	function lookOf(label: {
		width: number;
		opacity: number;
		textOverflow: string;
	}) {
		const { width, opacity, textOverflow } = label;
		return { visible: width > 0, opacity, textOverflow };
	}
});

describe.for(DIRECTIONS)(
	"$action a group of checkouts",
	({ folded, direction }) => {
		const copies = ["apps/api", "runsmith/api"];
		const members = [...copies, "third", "fourth"];
		const view = {
			groups: [workGroup({ folded, members })],
			copies,
			blanks: ["third", "fourth", "after"],
		};

		const toggleAt = async (strip: TabStripDriver, width: number) => {
			await strip.resizeWindow(width);
			await strip.useMotion("no-preference");

			return strip.measureToggle(strip.slot("after"), members.length);
		};

		test.for([1400, 900])(
			"fits the distinguishing folders in a %s px window",
			(width, context) =>
				harness.open(context, tabStrip(view), async (strip) => {
					const { openLabels } = await toggleAt(strip, width);

					expect(openLabels).toHaveLength(members.length);
					expect(openLabels.flatMap(({ folder }) => folder ?? [])).toEqual([
						{ name: "apps", clipped: false },
						{ name: "runsmith", clipped: false },
					]);
					expect(
						Math.min(...openLabels.map((label) => label.width)),
					).toBeGreaterThan(0);
					expect(openLabels.some((label) => label.partial)).toBe(false);
				}),
		);

		test.for([1400, 900])(
			"moves the next tab one way and keeps the chip beside its preceding tab in a %s px window",
			(width, context) =>
				harness.open(context, tabStrip(view), async (strip) => {
					const { resting, settled, samples } = await toggleAt(strip, width);

					const traveled = [...samples, settled].map(
						({ position }) => (position - resting.position) * direction,
					);
					const distance = traveled[traveled.length - 1];
					const steps = traveled.map((at, i) => at - (traveled[i - 1] ?? 0));
					expect(distance).toBeGreaterThan(0);
					expect(traveled.some((at) => at > 1 && at < distance - 1)).toBe(true);
					expect(Math.min(...steps)).toBeGreaterThanOrEqual(-0.5);

					const anchors = samples.map(({ anchor }) => anchor);
					const ends = [resting.anchor, settled.anchor];
					expect(Math.min(...anchors)).toBeGreaterThanOrEqual(
						Math.min(...ends) - 0.5,
					);
					expect(Math.max(...anchors)).toBeLessThanOrEqual(
						Math.max(...ends) + 0.5,
					);
					expect(samples.every((at) => at.railStartsAtChip)).toBe(true);
				}),
		);

		test("holds the chip still in a window with room to spare", (context) =>
			harness.open(context, tabStrip(view), async (strip) => {
				const { resting, settled } = await toggleAt(strip, 1400);

				expect(settled.anchor).toBeCloseTo(resting.anchor, 0);
			}));
	},
);

describe.for(DIRECTIONS)("$action a group in a crowded strip", ({ folded }) => {
	const members = ["one", "two", "three"];
	const view = {
		groups: [workGroup({ members, folded })],
		blanks: ["before", ...members, "after", "last"],
	};

	const toggle = async (strip: TabStripDriver) => {
		await strip.useMotion("no-preference");
		await strip.resizeStrip(680);

		return strip.measureToggle(strip.slot("after"), members.length);
	};

	test("resizes the neighboring tabs along the way", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			const { resting, settled, samples } = await toggle(strip);

			const ends = [resting.neighborWidth, settled.neighborWidth];
			const [small, large] = [Math.min(...ends), Math.max(...ends)];
			const widths = samples.map((at) => at.neighborWidth);
			expect(
				widths.some((width) => width > small + 1 && width < large - 1),
			).toBe(true);
			expect(large).toBeLessThanOrEqual(160);
		}));

	test("holds the next tab still under a press and when the pointer leaves", (context) =>
		harness.open(context, tabStrip(view), async (strip) => {
			const { midway, pressed, settled } = await toggle(strip);
			await strip.leave();

			const released = await extentOf(strip.slot("after"));
			expect(pressed).toBeCloseTo(midway, 0);
			expect(released.left).toBeCloseTo(settled.position, 0);
		}));
});

test("keeps the viewed group still when the selected tab is scrolled out of view", (context) => {
	const members = ["first", "second", "third"];
	const before = Array.from({ length: 10 }, (_, index) => `before-${index}`);
	const after = Array.from({ length: 10 }, (_, index) => `after-${index}`);

	return harness.open(
		context,
		tabStrip({
			groups: [workGroup({ folded: true, members })],
			blanks: [...before, ...members, ...after],
		}),
		async (strip) => {
			await strip.scrollToStart(strip.chip("work"), 48);
			const selected = await extentOf(strip.selectedTab);
			expect(selected.right).toBeLessThanOrEqual(
				(await extentOf(strip.strip)).left,
			);

			const { resting, settled, samples } = await strip.measureToggle(
				strip.slot("after-0"),
				members.length,
			);

			expect(
				furthest(samples.map(({ anchor }) => anchor - resting.anchor)),
			).toBeLessThan(0.5);
			expect(settled.anchor).toBeCloseTo(resting.anchor, 0);
		},
	);
});

test("keeps the selected tab in view when a group before it expands", (context) => {
	const members = Array.from({ length: 20 }, (_, index) => `member-${index}`);

	return harness.open(
		context,
		tabStrip({
			groups: [workGroup({ folded: true, members })],
			blanks: [...members, "after"],
		}),
		async (strip) => {
			const after = strip.tab("after");
			await after.click();

			const { samples } = await strip.measureToggle(after, members.length);

			const overruns = samples.map(
				(at) => at.position + at.neighborWidth - at.stripRight,
			);
			expect(Math.max(...overruns)).toBeLessThanOrEqual(1);
			await expect.poll(() => strip.isWhole(after)).toBe(true);
			expect(await after.getAttribute("aria-selected")).toBe("true");
			expect(await strip.chip("work").getAttribute("aria-expanded")).toBe(
				"true",
			);
		},
	);
});

test("clears the group chip when its only tab closes during expansion", (context) =>
	harness.open(
		context,
		tabStrip({
			groups: [workGroup({ folded: true, members: ["only"] })],
			blanks: ["only"],
		}),
		async (strip) => {
			await strip.toggleAndHoldHalfway("work", 1);

			await strip.clickClose("only");

			await expect.poll(() => strip.order()).toEqual([RESTORED_TAB_ID]);
		},
	));

test("fits the expanded group on keyboard activation without a pointer exit", (context) => {
	const members = ["a", "b", "c"];

	return harness.open(
		context,
		tabStrip({
			groups: [workGroup({ folded: true, members })],
			blanks: members,
		}),
		async (strip) => {
			await strip.resizeStrip(580);

			await strip.chip("work").press("Enter");
			await strip.settle();

			expect(await strip.tabWidths()).toHaveLength(4);
			expect((await strip.scroll()).limit).toBe(0);
		},
	);
});

/** The largest of `offsets` whichever way it goes. */
function furthest(offsets: readonly number[]): number {
	return Math.max(...offsets.map(Math.abs));
}
