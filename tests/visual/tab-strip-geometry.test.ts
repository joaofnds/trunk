import { afterAll, beforeAll, expect, test } from "vitest";
import type { TabGroup } from "../../src/lib/tab-groups.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import {
	RESTORED_TAB_ID,
	SuiteHarness,
	type VisualHarness,
} from "./harness.js";

const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: "readme.md", content: "readme" },
		{ step: "commit", message: "Add readme" },
	],
};

const work: TabGroup = {
	id: "work",
	name: "work",
	color: 4,
	folded: false,
	members: [RESTORED_TAB_ID],
};

/** Where a place in the strip starts and ends, in CSS pixels. */
function extent(slot: Element) {
	const { top, bottom, left, right } = slot.getBoundingClientRect();
	return { top, bottom, left, right };
}

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test("leaves no room beside a short group chip before the group's first tab", async (context) => {
	const unnamed: TabGroup = {
		id: "unnamed",
		name: "",
		color: 0,
		folded: false,
		members: [RESTORED_TAB_ID],
	};

	const room = await harness.inspectTabStrip(
		REPO,
		{ groups: [unnamed] },
		context,
		(page) =>
			page.locator(".strip-slot.head").evaluate((slot) => {
				const chip = slot.firstElementChild;
				if (!chip) throw new Error("the group's slot holds no chip");
				const style = getComputedStyle(slot);
				const padding =
					Number.parseFloat(style.paddingLeft) +
					Number.parseFloat(style.paddingRight);
				return (
					slot.getBoundingClientRect().width -
					chip.getBoundingClientRect().width -
					padding
				);
			}),
	);

	expect(room).toBeCloseTo(0, 0);
});

test("draws a group's band as tall behind its chip as behind its tabs", async (context) => {
	const band = await harness.inspectTabStrip(
		REPO,
		{ groups: [work] },
		context,
		async (page) => {
			const [chip, tab] = await Promise.all(
				[".strip-slot.head", `.strip-slot[data-id="${RESTORED_TAB_ID}"]`].map(
					(slot) => page.locator(slot).evaluate(extent),
				),
			);
			return { chip: [chip.top, chip.bottom], tab: [tab.top, tab.bottom] };
		},
	);

	expect(band.chip).toEqual(band.tab);
});

test("parts the bands of two groups that meet", async (context) => {
	const site: TabGroup = {
		...work,
		id: "site",
		name: "site",
		color: 0,
		members: ["blank"],
	};

	const gap = await harness.inspectTabStrip(
		REPO,
		{ groups: [work, site], blanks: ["blank"] },
		context,
		async (page) => {
			const [ends, starts] = await Promise.all(
				[
					`.strip-slot[data-id="${RESTORED_TAB_ID}"]`,
					'.strip-slot[data-id="site"]',
				].map((slot) => page.locator(slot).evaluate(extent)),
			);
			return starts.left - ends.right;
		},
	);

	expect(gap).toBe(4);
});

test("deepens a group chip's tint under the pointer", async (context) => {
	const tints = await harness.inspectTabStrip(
		REPO,
		{ groups: [work] },
		context,
		async (page) => {
			const chip = page.getByRole("button", { name: /^work,/ });
			const tint = () =>
				chip.evaluate((element) => getComputedStyle(element).backgroundColor);
			const rest = await tint();
			await chip.hover();
			return { rest, hovered: await tint() };
		},
	);

	expect(tints.hovered).not.toBe(tints.rest);
});
