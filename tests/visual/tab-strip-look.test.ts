import { afterAll, beforeAll, expect, test } from "vitest";
import { RESTORED_TAB_ID } from "./app-page.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf, isCutShort, styleOf } from "./measure-element.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test("truncates the group's long name without clipping the group control", (context) => {
	const name =
		"December release and integration repositories for staging verification";

	return harness.open(
		context,
		tabStrip({ groups: [workGroup({ name })] }),
		async (strip) => {
			const chip = strip.chip(name);
			const label = chip.getByText(name);

			expect(await strip.isWhole(chip)).toBe(true);
			expect(await chip.getAttribute("title")).toBe(`Collapse ${name}, 1 tab`);
			expect(await isCutShort(label)).toBe(true);
			expect(await styleOf(label, "text-overflow")).toBe("ellipsis");
		},
	);
});

test("leaves no room beside a short group chip before the group's first tab", (context) =>
	harness.open(
		context,
		tabStrip({ groups: [workGroup({ name: "" })] }),
		async (strip) => {
			const slot = await extentOf(strip.groupHead);
			const chip = await extentOf(strip.groupHead.getByRole("button"));
			const paddingLeft = await styleOf(strip.groupHead, "padding-left");
			const paddingRight = await styleOf(strip.groupHead, "padding-right");

			const padding =
				Number.parseFloat(paddingLeft) + Number.parseFloat(paddingRight);
			expect(slot.width - chip.width).toBeCloseTo(padding, 0);
		},
	));

test("keeps a group chip's slot level with its tabs", (context) =>
	harness.open(context, tabStrip({ groups: [workGroup()] }), async (strip) => {
		const chip = await extentOf(strip.groupHead);
		const tab = await extentOf(strip.slot(RESTORED_TAB_ID));

		expect([chip.top, chip.bottom]).toEqual([tab.top, tab.bottom]);
	}));

test("deepens a group chip's tint under the pointer", (context) =>
	harness.open(context, tabStrip({ groups: [workGroup()] }), async (strip) => {
		const chip = strip.chip("work");
		const resting = await styleOf(chip, "background-color");

		await chip.hover();

		expect(await styleOf(chip, "background-color")).not.toBe(resting);
	}));

test("draws a flat selected tab inside and outside a group", (context) =>
	harness.open(
		context,
		tabStrip({ groups: [workGroup({ color: 1 })] }),
		async (strip) => {
			const tab = strip.slot(RESTORED_TAB_ID).locator(".tab-item");
			const look = async () => ({
				fill: await styleOf(tab, "background-color"),
				castsShadow: castsShadow(await styleOf(tab, "box-shadow")),
			});

			const grouped = await look();
			await strip.ungroup("work");
			const alone = await look();

			expect(grouped.castsShadow).toBe(false);
			expect(alone).toEqual(grouped);
		},
	));

test("centers title bar controls in the visible space above the divider", (context) =>
	harness.open(context, tabStrip({}), async (strip) => {
		const band = await extentOf(strip.header);
		const selected = await extentOf(strip.selectedTab);
		const newTab = await extentOf(strip.newTab);
		const branch = await extentOf(
			strip.header.getByRole("button", { name: "Branch", exact: true }),
		);

		const colors = await strip.colors({
			width: 1,
			x: Math.floor((selected.left + selected.right) / 2),
			y: band.top,
			height: band.height,
		});

		const [background] = colors;
		const space = colors.slice(0, -1);
		const drawn = (color: string) => color !== background;
		expect(space.findIndex(drawn)).toBe(8);
		expect(space.toReversed().findIndex(drawn)).toBe(8);
		expect(colors.at(-1)).not.toBe(background);
		expect(newTab.top + newTab.bottom).toBe(selected.top + selected.bottom);
		expect(branch.top + branch.bottom).toBe(selected.top + selected.bottom);
	}));

test("paints two pixels of clear space above the selected tab's group rail", (context) =>
	harness.open(context, tabStrip({ groups: [workGroup()] }), async (strip) => {
		const selected = await extentOf(strip.selectedTab);

		const [gapTop, gapBottom, railTop, railBottom, backdrop] =
			await strip.colors({
				width: 1,
				x: Math.floor((selected.left + selected.right) / 2),
				y: Math.round(selected.bottom),
				height: 5,
			});

		expect([gapTop, gapBottom]).toEqual([backdrop, backdrop]);
		expect(railTop).not.toBe(backdrop);
		expect(railBottom).not.toBe(backdrop);
	}));

/** Whether a computed `box-shadow` draws anything outside its box. */
function castsShadow(boxShadow: string): boolean {
	return boxShadow
		.replace(/\([^)]*\)/g, "")
		.split(",")
		.some((layer) => layer !== "none" && !layer.includes("inset"));
}
