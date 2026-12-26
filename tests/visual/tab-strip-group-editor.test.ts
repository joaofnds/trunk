import { afterAll, beforeAll, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf } from "./measure-element.js";
import { tabStrip } from "./tab-strip-driver.js";
import { workGroup } from "./work-group.js";

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test.for([
	{ state: "open", folded: false },
	{ state: "folded", folded: true },
])(
	"preserves the $state state when Enter accepts a group name",
	({ folded }, context) =>
		harness.open(
			context,
			tabStrip({
				groups: [workGroup({ folded, members: ["blank"] })],
				blanks: ["blank"],
			}),
			async (strip) => {
				await strip.rename("work", "release");
				await strip.holdKey("Enter");

				const chip = strip.chip("release");
				expect(await chip.getAttribute("aria-expanded")).toBe(String(!folded));
				expect(await strip.groupName.isVisible()).toBe(false);
				expect(
					await chip.evaluate((chip) => chip === document.activeElement),
				).toBe(true);
			},
		),
);

test("moves a group from its chip with the keys and keeps the focus there", (context) =>
	harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: ["one", "two"] })],
			blanks: ["one", "two", "after"],
		}),
		async (strip) => {
			const before = await strip.order();
			const chip = strip.chip("work");
			await chip.focus();

			await strip.press("Control+Shift+ArrowRight");

			expect({
				order: await strip.order(),
				focused: await chip.evaluate((chip) => chip === document.activeElement),
			}).toEqual({
				order: [before[0], "after", ...before.slice(1, -1)],
				focused: true,
			});
		},
	));

test("moves a group to the strip's end and back with the keys in its editor", (context) =>
	harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: ["one", "two"] })],
			blanks: ["one", "two", "after"],
		}),
		async (strip) => {
			const before = await strip.order();
			await strip.openGroupEditor("work");
			await strip.moveRight.focus();

			await strip.press("Space");
			await strip.press("Space");
			const atTheEnd = {
				order: await strip.order(),
				chip: await extentOf(strip.chip("work")),
				editor: await extentOf(strip.groupEditor),
				focused: await strip.moveRight.evaluate(
					(button) => button === document.activeElement,
				),
			};
			await strip.press("Shift+Tab");
			await strip.press("Space");

			expect(atTheEnd.order).toEqual([
				before[0],
				"after",
				...before.slice(1, -1),
			]);
			expect(Math.abs(atTheEnd.chip.left - atTheEnd.editor.left)).toBeLessThan(
				1,
			);
			expect(atTheEnd.focused).toBe(true);
			expect(await strip.order()).toEqual(before);
		},
	));

test("keeps the selected tab and the group editor in place while renaming", (context) => {
	const name = "December release and integration repositories for staging";
	const leading = Array.from({ length: 20 }, (_, index) => `tab-${index}`);
	const trailing = ["first", "second", "third", "fourth"];

	return harness.open(
		context,
		tabStrip({
			groups: [workGroup({ members: ["member"] })],
			blanks: [...leading, "member", ...trailing, "after"],
		}),
		async (strip) => {
			const after = strip.tab("after");
			await after.click();

			await strip.rename("work", name);

			const chip = await extentOf(strip.chip(name));
			const editor = await extentOf(strip.groupEditor);
			expect(await strip.isWhole(after)).toBe(true);
			expect(Math.abs(chip.left - editor.left)).toBeLessThan(1);
		},
	);
});
