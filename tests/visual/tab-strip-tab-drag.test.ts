import { afterAll, beforeAll, expect, test } from "vitest";
import { RESTORED_TAB_ID } from "./app-page.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { centerOf, extentOf, type Point, paintOf } from "./measure-element.js";
import type { TabStripDriver } from "./tab-strip-driver.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test("moves a held tab with the pointer as its neighbor slides aside", (context) =>
	harness.open(
		context,
		tabStrip({ blanks: ["neighbor", "after"] }),
		async (strip) => {
			const held = strip.slot(RESTORED_TAB_ID);
			const neighbor = strip.slot("neighbor");
			const start = await extentOf(held);
			const next = await extentOf(neighbor);
			const { y } = await centerOf(held);
			const x = start.left + start.width * 0.3;
			const target = next.left + next.width * 0.6;

			await strip.whilePressed({ x, y }, async () => {
				await strip.movePointer({ x: x - 10, y });
				await expect
					.poll(async () => (await extentOf(held)).left)
					.toBeCloseTo(start.left - 10, 0);

				await strip.movePointer({ x: target, y });
				await expect
					.poll(async () => (await extentOf(held)).left)
					.toBeCloseTo(start.left + target - x, 0);
				await expect
					.poll(async () => (await extentOf(neighbor)).left)
					.toBeCloseTo(start.left, 0);
			});

			expect(await strip.order()).toEqual([
				"neighbor",
				RESTORED_TAB_ID,
				"after",
			]);
		},
	));

test("lifts a tab by its edge and leaves the group rail on the strip", (context) =>
	harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: ["member"] })],
			blanks: ["member", "neighbor", "after"],
		}),
		async (strip) => {
			const held = strip.slot("member");
			const neighbor = strip.slot("neighbor");
			const selected = strip.slot(RESTORED_TAB_ID).locator(".tab-item");
			const { fill } = await paintOf(selected);
			const { x } = await centerOf(held);
			const { top } = await extentOf(held);
			const next = await extentOf(neighbor);

			await strip.whilePressed({ x, y: top + 1 }, async () => {
				await strip.movePointer({
					x: next.left + next.width * 0.6,
					y: next.top + 1,
				});
				await expect
					.poll(async () => (await extentOf(neighbor)).left)
					.toBeLessThan(next.left - 1);

				expect((await paintOf(strip.slot("work"))).rail.image).not.toBe("none");
				expect((await paintOf(held)).rail.image).toBe("none");
				expect((await paintOf(held.locator(".tab-item"))).fill).toBe(fill);
			});
		},
	));

test.for([
	{
		action: "joins",
		source: "outside",
		destination: "second",
		order: [RESTORED_TAB_ID, "work", "first", "outside", "second"],
		members: ["first", "outside", "second"],
	},
	{
		action: "leaves",
		source: "first",
		destination: RESTORED_TAB_ID,
		order: ["first", RESTORED_TAB_ID, "work", "second", "outside"],
		members: ["second"],
	},
])(
	"$action a group according to where a tab is dropped",
	({ source, destination, order, members }, context) =>
		harness.open(
			context,
			tabStrip({
				groups: [workGroup({ members: ["first", "second"] })],
				blanks: ["first", "second", "outside"],
			}),
			async (strip) => {
				const from = await centerOf(strip.slot(source));

				await strip.whilePressed(from, async () => {
					const { left } = await extentOf(strip.slot(destination));
					await strip.movePointer({ x: left + 2, y: from.y });
				});

				expect(await strip.order()).toEqual(order);
				expect(await strip.groupedTabs()).toEqual(members);
			},
		),
);

test.for([
	{
		position: "head",
		source: "outside",
		grabbedAt: 0.5,
		member: "first",
		heldAt: 0.1,
		order: ["outside", "first", "second"],
	},
	{
		position: "middle",
		source: "outside",
		grabbedAt: 0.5,
		member: "second",
		heldAt: 0.1,
		order: ["first", "outside", "second"],
	},
	{
		position: "tail",
		source: "outside",
		grabbedAt: 0.1,
		member: "second",
		heldAt: 0.9,
		order: ["first", "second", "outside"],
	},
	{
		position: "tail when approaching from the left",
		source: RESTORED_TAB_ID,
		grabbedAt: 0.5,
		member: "second",
		heldAt: 0.9,
		order: ["first", "second", RESTORED_TAB_ID],
	},
])(
	"extends the group rail under a tab held at the $position",
	({ source, grabbedAt, member, heldAt, order }, context) =>
		harness.open(
			context,
			tabStrip({
				groups: [workGroup({ members: ["first", "second"] })],
				blanks: ["first", "second", "outside", "after"],
			}),
			async (strip) => {
				const groupRail = (await paintOf(strip.slot("work"))).rail.image;
				const tab = await extentOf(strip.slot(source));
				const { y } = await centerOf(strip.slot(source));
				const x = tab.left + tab.width * grabbedAt;
				const over = await extentOf(strip.slot(member));
				const shift = await groupShiftOnceLifted(strip, x);

				await strip.whilePressed({ x, y }, async () => {
					await strip.movePointer({
						x: over.left + over.width * heldAt + shift,
						y,
					});

					await expect
						.poll(() => railOffset(strip, ["work", ...order]))
						.toBeLessThan(2);
					const rail = await extentOf(strip.railPreview);
					const held = await extentOf(strip.tab(source));
					expect(
						Math.abs(rail.bottom - (await extentOf(strip.slot("work"))).bottom),
					).toBeLessThan(1);
					expect(rail.top - held.bottom).toBeCloseTo(2, 0);
					expect((await paintOf(strip.railPreview)).rail.image).toBe(groupRail);
					expect(await strip.groupedTabs()).not.toContain(source);
				});

				expect(await strip.groupedTabs()).toEqual(order);
			},
		),
);

test("reaches the head of a group with a wide tab dragged across an ungrouped tab", (context) =>
	harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: ["member"] })],
			blanks: ["before", "member", "after"],
		}),
		async (strip) => {
			await strip.widenTab(RESTORED_TAB_ID, 200);
			const { left } = await extentOf(strip.slot(RESTORED_TAB_ID));
			const { y } = await centerOf(strip.slot(RESTORED_TAB_ID));
			const before = await extentOf(strip.slot("before"));
			const member = await extentOf(strip.slot("member"));
			const x = left + 10;

			await strip.whilePressed({ x, y }, async () => {
				await strip.movePointer({ x: member.left + x - before.left, y });
				await strip.railPreview.waitFor();
			});

			expect(await strip.groupedTabs()).toEqual([RESTORED_TAB_ID, "member"]);
		},
	));

test.for([
	{
		gesture: "a tab dragged from the right moves past the group",
		source: "outside",
		retreat: (strip: TabStripDriver, past: Point) => strip.movePointer(past),
	},
	{
		gesture: "a tab dragged from the left moves past the group",
		source: RESTORED_TAB_ID,
		retreat: (strip: TabStripDriver, past: Point) => strip.movePointer(past),
	},
	{
		gesture: "Escape cancels the drag",
		source: "outside",
		retreat: (strip: TabStripDriver) => strip.press("Escape"),
	},
])("retracts the group rail when $gesture", ({ source, retreat }, context) =>
	harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: ["member"] })],
			blanks: ["member", "outside", "after"],
		}),
		async (strip) => {
			const from = await centerOf(strip.slot(source));
			const member = await extentOf(strip.slot("member"));
			const edge = member.right + (await groupShiftOnceLifted(strip, from.x));

			await strip.whilePressed(from, async () => {
				await strip.movePointer({ x: edge - member.width * 0.1, y: from.y });
				await strip.railPreview.waitFor();
				await retreat(strip, { x: edge + 18, y: from.y });
				await strip.railPreview.waitFor({ state: "detached" });
			});

			expect(await strip.groupedTabs()).toEqual(["member"]);
		},
	),
);

test("keeps a group member in place after a small drag at the trailing edge", (context) =>
	harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: ["first", "last"] })],
			blanks: ["first", "last", "after"],
		}),
		async (strip) => {
			const { x, y } = await centerOf(strip.slot("last"));

			await strip.whilePressed({ x, y }, async () => {
				await strip.movePointer({ x: x + 6, y });
				await strip.railPreview.waitFor();
			});

			expect(await strip.groupedTabs()).toEqual(["first", "last"]);
		},
	));

/** How far the group moves once the tab held at `x` leaves its place, which is
 *  nowhere for a tab from the group's right. */
async function groupShiftOnceLifted(
	strip: TabStripDriver,
	x: number,
): Promise<number> {
	const { left } = await extentOf(strip.slot("work"));
	return Math.min(0, x - left);
}

/** How far the drawn rail is from running under all of `ids`. */
async function railOffset(
	strip: TabStripDriver,
	ids: readonly string[],
): Promise<number> {
	const rail = await extentOf(strip.railPreview);
	const under = (await strip.places()).filter(({ id }) => ids.includes(id));
	const left = Math.min(...under.map((place) => place.left));
	const right = Math.max(...under.map((place) => place.right));

	return Math.max(Math.abs(rail.left - left), Math.abs(rail.right - right));
}
