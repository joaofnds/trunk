import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { RESTORED_TAB_ID } from "./app-page.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import {
	centerOf,
	distanceFromCenter,
	extentOf,
	leftOf,
	paintOf,
	railImageOf,
	rightOf,
} from "./measure-element.js";
import type { Place } from "./tab-strip-driver.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

/** A folded group of one tab, after the tab that is selected. */
const FOLDED = {
	groups: [workGroup({ folded: true, members: ["member"] })],
	blanks: ["member"],
};

test("continues the group rail to the right of its chip after dragging it in place", (context) =>
	harness.open(
		context,
		tabStrip({ ...FOLDED, blanks: ["outside", "member"] }),
		async (strip) => {
			const { x, y } = await centerOf(strip.chip("work"));
			await strip.whilePressed({ x, y }, async () => {
				await strip.movePointer({ x: x + 8, y });
				await strip.movePointer({ x, y });
			});

			await strip.chip("work").click();
			await strip.settle();

			const head = strip.groupHead;
			const member = strip.slot("member");
			const { fill, rail } = await paintOf(head);
			const railEnd = await rightOf(head);
			expect(await leftOf(member)).toBeCloseTo(railEnd, 0);
			expect(fill).toBe("rgba(0, 0, 0, 0)");
			expect(rail.image).not.toBe("none");
			expect(rail.size).toBe("100% 2px");
			expect(await paintOf(member)).toEqual({ fill, rail });
		},
	));

test.for([
	{ action: "expands", folded: true },
	{ action: "collapses", folded: false },
])(
	"$action a group when the mouse moves slightly during a click",
	({ folded }, context) =>
		harness.open(
			context,
			tabStrip({
				groups: [workGroup({ folded, members: ["member"] })],
				blanks: ["member"],
			}),
			async (strip) => {
				const chip = strip.chip("work");
				const { x, y } = await centerOf(chip);

				await strip.whilePressed({ x, y }, () =>
					strip.movePointer({ x: x + 4, y }),
				);

				expect(await chip.getAttribute("aria-expanded")).toBe(String(folded));
			},
		),
);

describe("dragging a group before the selected tab", () => {
	const members = Array.from({ length: 20 }, (_, index) => `member-${index}`);

	test.for([
		{
			state: "expanded",
			folded: false,
			order: ["work", ...members, RESTORED_TAB_ID],
		},
		{ state: "folded", folded: true, order: ["work", RESTORED_TAB_ID] },
	])(
		"keeps the selected tab in view when the group is $state",
		({ folded, order }, context) =>
			harness.open(
				context,
				tabStrip({ groups: [workGroup({ members, folded })], blanks: members }),
				async (strip) => {
					const from = await centerOf(strip.chip("work"));
					const { left } = await extentOf(strip.selectedTab);

					await strip.whilePressed(from, () =>
						strip.movePointer({ x: left + 2, y: from.y }),
					);

					expect(await strip.isWhole(strip.selectedTab)).toBe(true);
					expect(await strip.order()).toEqual(order);
				},
			),
	);

	test("moves every tab of a folded group", (context) =>
		harness.open(
			context,
			tabStrip({
				groups: [workGroup({ members, folded: true })],
				blanks: members,
			}),
			async (strip) => {
				const from = await centerOf(strip.chip("work"));
				const { left } = await extentOf(strip.selectedTab);

				await strip.whilePressed(from, () =>
					strip.movePointer({ x: left + 2, y: from.y }),
				);
				await strip.chip("work").click();

				expect(await strip.order()).toEqual([
					"work",
					...members,
					RESTORED_TAB_ID,
				]);
			},
		));
});

test("moves a folded group when the webview reports no buttons during the drag", (context) =>
	harness.open(context, tabStrip(FOLDED), async (strip) => {
		const { x, y } = await centerOf(strip.chip("work"));
		const { left } = await extentOf(strip.selectedTab);

		await strip.whilePressed({ x, y }, async () => {
			await strip.reportNoButtonsUntilRelease();
			await strip.movePointer({ x: x - 8, y });
			await strip.movePointer({ x: left + 2, y });
		});
		const dropped = await strip.places();
		await strip.chip("work").click();
		const expanded = await strip.places();

		expect(dropped.map(({ id }) => id)).toEqual(["work", RESTORED_TAB_ID]);
		expect(overlaps(dropped)).toEqual([]);
		expect(expanded.map(({ id }) => id)).toEqual([
			"work",
			"member",
			RESTORED_TAB_ID,
		]);
		expect(overlaps(expanded)).toEqual([]);
	}));

test("keeps groups contiguous when another group opens during a drag", (context) => {
	const order = [RESTORED_TAB_ID, "run", "runner", "live", "after"];

	return harness.open(
		context,
		tabStrip({
			groups: [
				workGroup({
					id: "run",
					name: "RunSmith",
					folded: true,
					members: ["runner"],
				}),
				workGroup({
					id: "live",
					name: "LiveFire",
					folded: true,
					members: ["api"],
				}),
			],
			blanks: ["runner", "api", "after"],
		}),
		async (strip) => {
			const held = strip.chip("LiveFire");
			const after = strip.slot("after");
			const { left } = await extentOf(after);
			const { x, y } = await centerOf(after);

			await strip.whilePressed(await centerOf(held), async () => {
				await strip.movePointer({ x: x + 2, y });
				await expect.poll(() => leftOf(after)).toBeLessThan(left - 1);
				await strip.press("Meta+2");
				await expect.poll(() => strip.order()).toEqual(order);
				await strip.movePointer({ x: x - 8, y });
				await expect
					.poll(() => distanceFromCenter(held, x - 8))
					.toBeLessThan(2);
				expect(await strip.order()).toEqual(order);
			});

			expect(await strip.order()).toEqual(order);
		},
	);
});

test("drops the group without restoring a tab closed during the drag", (context) =>
	harness.open(
		context,
		tabStrip({ ...FOLDED, blanks: ["member", "after"] }),
		async (strip) => {
			const { x, y } = await centerOf(strip.chip("work"));

			await strip.whilePressed({ x, y }, async () => {
				await strip.movePointer({ x: x + 8, y });
				await strip.strip.locator(".drag-source").waitFor();
				await strip.press("Meta+w");
				await strip.slot(RESTORED_TAB_ID).waitFor({ state: "detached" });
				const { right } = await extentOf(strip.strip);
				await strip.movePointer({ x: right - 2, y });
			});

			expect(await strip.order()).toEqual(["after", "work"]);
		},
	));

test("cancels a group drag on Escape and accepts the next click", (context) =>
	harness.open(context, tabStrip(FOLDED), async (strip) => {
		const chip = strip.chip("work");
		const from = await centerOf(chip);
		const selectedLeft = await leftOf(strip.selectedTab);
		const x = selectedLeft + 2;

		await strip.whilePressed(from, async () => {
			await strip.movePointer({ x, y: from.y });
			await expect.poll(() => distanceFromCenter(chip, x)).toBeLessThan(2);
			await strip.press("Escape");
		});
		await chip.click();

		expect(await strip.order()).toEqual([RESTORED_TAB_ID, "work", "member"]);
	}));

test("keeps a held group under the pointer while scrolling to the last drop position", (context) => {
	const following = Array.from({ length: 16 }, (_, index) => `tab-${index}`);

	return harness.open(
		context,
		tabStrip({ ...FOLDED, blanks: ["member", ...following] }),
		async (strip) => {
			const chip = strip.chip("work");
			const from = await centerOf(chip);
			const stripRight = await rightOf(strip.strip);
			const x = stripRight - 2;
			const { limit } = await strip.scroll();
			expect(limit).toBeGreaterThan(0);

			await strip.whilePressed(from, async () => {
				await strip.movePointer({ x, y: from.y });
				await expect
					.poll(() => strip.scrolledTo(), { timeout: 3000 })
					.toBeCloseTo(limit, 0);
				await expect.poll(() => distanceFromCenter(chip, x)).toBeLessThan(2);
			});

			expect(await strip.order()).toEqual([
				RESTORED_TAB_ID,
				...following,
				"work",
			]);
		},
	);
});

test("keeps space between group rails while the groups trade places", (context) =>
	harness.open(
		context,
		tabStrip({
			groups: [
				workGroup(),
				workGroup({ id: "site", name: "site", color: 0, members: ["blank"] }),
			],
			blanks: ["blank"],
		}),
		async (strip) => {
			const lastOfSite = strip.slot("blank");
			const from = await centerOf(strip.chip("site"));
			const { left: workLeft } = await extentOf(strip.slot("work"));
			const { right: workRight } = await extentOf(strip.slot(RESTORED_TAB_ID));
			const { left: siteLeft } = await extentOf(strip.slot("site"));
			const gap = async () => {
				const siteEnd = await rightOf(lastOfSite);
				const workStart = await leftOf(strip.slot("work"));
				return workStart - siteEnd;
			};
			expect(siteLeft - workRight).toBe(4);

			await strip.whilePressed(from, async () => {
				await strip.movePointer({ x: from.x - siteLeft + workLeft, y: from.y });

				await expect
					.poll(async () => {
						const between = await gap();
						return Math.abs(between - 4);
					})
					.toBeLessThan(1.5);
				expect(await railImageOf(lastOfSite)).not.toBe("none");
			});
		},
	));

/** The ids of the places that start before the one to their left ends. */
function overlaps(places: readonly Place[]): string[] {
	return places
		.filter(({ left }, index) => index > 0 && left < places[index - 1].right)
		.map(({ id }) => id);
}
