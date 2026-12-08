import type { Page } from "playwright";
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

const LONG_NAME =
	"December release and integration repositories for staging verification";

/** Where a place in the strip starts and ends, in CSS pixels. */
function extent(slot: Element) {
	const { top, bottom, left, right } = slot.getBoundingClientRect();
	return { top, bottom, left, right };
}

function paintedSlot(slot: Element) {
	const { left, right } = slot.getBoundingClientRect();
	const {
		backgroundColor,
		backgroundImage,
		backgroundPosition,
		backgroundSize,
	} = getComputedStyle(slot);
	return {
		left,
		right,
		fill: backgroundColor,
		rail: backgroundImage,
		railPosition: backgroundPosition,
		railSize: backgroundSize,
	};
}

function visibleOrder(slots: Element[]) {
	return slots
		.sort(
			(a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left,
		)
		.map((slot) => slot.getAttribute("data-id"));
}

async function whilePressed<T>(
	page: Page,
	x: number,
	y: number,
	act: () => Promise<T>,
): Promise<T> {
	await page.mouse.move(x, y);
	await page.mouse.down();
	try {
		return await act();
	} finally {
		await page.mouse.up();
	}
}

function wholeInStrip(item: Element) {
	const strip = item.closest('[role="tablist"]')?.getBoundingClientRect();
	const rect = item.getBoundingClientRect();
	return (
		strip !== undefined && rect.left >= strip.left && rect.right <= strip.right
	);
}

const suite = new SuiteHarness();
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
	async ({ folded }, context) => {
		const group = { ...work, folded, members: ["blank"] };

		const result = await harness.inspectTabStrip(
			REPO,
			{ groups: [group], blanks: ["blank"] },
			context,
			async (page) => {
				await page
					.getByRole("button", { name: /^work,/ })
					.click({ button: "right" });
				const name = page.getByRole("textbox", { name: "Group name" });
				await name.fill("release");
				await page.keyboard.down("Enter");
				await page.keyboard.down("Enter");
				await page.keyboard.up("Enter");
				const chip = page.getByRole("button", { name: /^release,/ });
				return {
					expanded: await chip.getAttribute("aria-expanded"),
					editorOpen: await name.isVisible(),
					focused: await chip.evaluate(
						(element) => element === document.activeElement,
					),
				};
			},
		);

		expect(result).toEqual({
			expanded: String(!folded),
			editorOpen: false,
			focused: true,
		});
	},
);

test("keeps the selected tab in view when a group before it expands", async (context) => {
	const members = Array.from({ length: 20 }, (_, index) => `member-${index}`);
	const group = { ...work, folded: true, members };

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: [...members, "after"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			await strip.getByRole("tab", { name: "New Tab" }).click();
			const chip = strip.getByRole("button", { name: /^work,/ });
			await chip.click();
			const after = strip.locator('[data-tab-id="after"]').getByRole("tab");
			return {
				expanded: await chip.getAttribute("aria-expanded"),
				selected: await after.getAttribute("aria-selected"),
				visible: await after.evaluate(wholeInStrip),
			};
		},
	);

	expect(result).toEqual({ expanded: "true", selected: "true", visible: true });
});

test("continues the group rail to the right of its chip after dragging it in place", async (context) => {
	const group = { ...work, folded: true, members: ["member"] };

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: ["outside", "member"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const chip = strip.getByRole("button", { name: /^work,/ });
			const bounds = await chip.boundingBox();
			if (!bounds) throw new Error("The group chip must be visible to drag.");
			const x = bounds.x + bounds.width / 2;
			const y = bounds.y + bounds.height / 2;

			await whilePressed(page, x, y, async () => {
				await page.mouse.move(x + 8, y);
				await page.mouse.move(x, y);
			});
			await chip.click();

			const header = await strip
				.locator(".strip-slot.head")
				.evaluate(paintedSlot);
			const member = await strip
				.locator('[data-id="member"]')
				.evaluate(paintedSlot);
			return {
				gap: member.left - header.right,
				continuousRail:
					header.rail !== "none" &&
					header.rail === member.rail &&
					header.railSize === "100% 2px" &&
					header.railSize === member.railSize &&
					header.railPosition === member.railPosition,
				slotFills: [header.fill, member.fill],
			};
		},
	);

	expect(result.gap).toBeCloseTo(0, 0);
	expect(result.continuousRail).toBe(true);
	expect(result.slotFills).toEqual(["rgba(0, 0, 0, 0)", "rgba(0, 0, 0, 0)"]);
});

test.for([
	{ action: "expands", folded: true },
	{ action: "collapses", folded: false },
])(
	"$action a group when the mouse moves slightly during a click",
	async ({ folded }, context) => {
		const group = { ...work, folded, members: ["member"] };

		const expanded = await harness.inspectTabStrip(
			REPO,
			{ groups: [group], blanks: ["member"] },
			context,
			async (page) => {
				const chip = page.getByRole("button", { name: /^work,/ });
				const bounds = await chip.boundingBox();
				if (!bounds)
					throw new Error("The group chip must be visible to click.");
				const x = bounds.x + bounds.width / 2;
				const y = bounds.y + bounds.height / 2;

				await whilePressed(page, x, y, () => page.mouse.move(x + 4, y));

				return chip.getAttribute("aria-expanded");
			},
		);

		expect(expanded).toBe(String(folded));
	},
);

test("keeps the selected tab and the group editor in place while renaming", async (context) => {
	const leading = Array.from({ length: 20 }, (_, index) => `tab-${index}`);
	const trailing = ["first", "second", "third", "fourth"];
	const group = { ...work, members: ["member"] };

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: [...leading, "member", ...trailing, "after"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const after = strip.locator('[data-tab-id="after"]').getByRole("tab");
			await after.click();
			await strip
				.getByRole("button", { name: /^work,/ })
				.click({ button: "right" });
			await page.getByRole("textbox", { name: "Group name" }).fill(LONG_NAME);
			const chip = await strip
				.getByRole("button", { name: `${LONG_NAME}, 1 tab` })
				.boundingBox();
			const editor = await page
				.getByRole("dialog", { name: "Edit group" })
				.boundingBox();
			return {
				selectedVisible: await after.evaluate(wholeInStrip),
				editorAligned:
					chip !== null && editor !== null && Math.abs(chip.x - editor.x) < 1,
			};
		},
	);

	expect(result).toEqual({ selectedVisible: true, editorAligned: true });
});

test.for([
	{ state: "expanded", folded: false },
	{ state: "folded", folded: true },
])(
	"keeps the selected tab in view when an $state group is dragged before it",
	async ({ folded }, context) => {
		const members = Array.from({ length: 20 }, (_, index) => `member-${index}`);
		const group = { ...work, members, folded };

		const result = await harness.inspectTabStrip(
			REPO,
			{ groups: [group], blanks: members },
			context,
			async (page) => {
				const strip = page.getByRole("tablist", { name: "Repository tabs" });
				const chip = strip.getByRole("button", { name: /^work,/ });
				const selected = strip.getByRole("tab", { selected: true });
				const from = await chip.boundingBox();
				const to = await selected.boundingBox();
				if (!from || !to)
					throw new Error(
						"The group and selected tab must be visible to drag.",
					);

				await whilePressed(
					page,
					from.x + from.width / 2,
					from.y + from.height / 2,
					() => page.mouse.move(to.x + 2, to.y + to.height / 2),
				);
				const selectedVisible = await selected.evaluate(wholeInStrip);
				if (folded) await chip.click();

				return {
					order: await strip.locator(".strip-slot").evaluateAll(visibleOrder),
					selectedVisible,
				};
			},
		);

		expect(result).toEqual({
			order: ["work", ...members, RESTORED_TAB_ID],
			selectedVisible: true,
		});
	},
);

test("keeps groups contiguous when another group opens during a drag", async (context) => {
	const run = {
		...work,
		id: "run",
		name: "RunSmith",
		folded: true,
		members: ["runner"],
	};
	const live = {
		...work,
		id: "live",
		name: "LiveFire",
		folded: true,
		members: ["api"],
	};

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [run, live], blanks: ["runner", "api", "after"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const chip = await strip
				.getByRole("button", { name: /^LiveFire,/ })
				.boundingBox();
			const after = await strip.locator('[data-id="after"]').boundingBox();
			if (!chip || !after)
				throw new Error("The group and destination must be visible.");
			const order = () =>
				strip.locator(".strip-slot").evaluateAll(visibleOrder);

			const preview = await whilePressed(
				page,
				chip.x + chip.width / 2,
				chip.y + chip.height / 2,
				async () => {
					await page.mouse.move(
						after.x + after.width / 2 + 2,
						after.y + after.height / 2,
					);
					const marker = page.locator(".tab-drop-marker");
					await marker.waitFor();
					const line = await marker.boundingBox();
					if (!line) throw new Error("The drop marker must be visible.");
					expect(line.x + line.width / 2).toBeCloseTo(after.x + after.width, 0);
					await page.keyboard.press("Meta+2");
					await marker.waitFor({ state: "detached" });
					return order();
				},
			);
			return { preview, released: await order() };
		},
	);

	const expected = [RESTORED_TAB_ID, "run", "runner", "live", "after"];
	expect(result).toEqual({ preview: expected, released: expected });
});

test("moves a folded group when the webview reports no buttons during the drag", async (context) => {
	const group = { ...work, folded: true, members: ["member"] };

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: ["member"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const chip = strip.getByRole("button", { name: /^work,/ });
			const from = await chip.boundingBox();
			const to = await strip.getByRole("tab", { selected: true }).boundingBox();
			if (!from || !to)
				throw new Error("The group and destination must be visible.");
			const layout = () =>
				strip.locator(".strip-slot").evaluateAll((slots) => {
					const positions = slots
						.map((slot) => {
							const { left, right } = slot.getBoundingClientRect();
							return { id: slot.getAttribute("data-id"), left, right };
						})
						.sort((a, b) => a.left - b.left);
					return {
						order: positions.map(({ id }) => id),
						separate: positions.every(
							(slot, index) =>
								index === 0 || positions[index - 1].right <= slot.left,
						),
					};
				});
			const startX = from.x + from.width / 2;
			const startY = from.y + from.height / 2;

			await whilePressed(page, startX, startY, async () => {
				// Preserve the real pointer gesture so WebKit grants capture.
				await strip.evaluate((element) => {
					const dragEvents = new AbortController();
					element.addEventListener(
						"pointermove",
						(event) => Object.defineProperty(event, "buttons", { value: 0 }),
						{ capture: true, signal: dragEvents.signal },
					);
					element.addEventListener("pointerup", () => dragEvents.abort(), {
						capture: true,
						once: true,
					});
				});
				await page.mouse.move(startX - 8, startY);
				await page.mouse.move(to.x + 2, to.y + to.height / 2);
			});
			const dropped = await layout();
			await chip.click();
			return { dropped, expanded: await layout() };
		},
	);

	expect(result).toEqual({
		dropped: { order: ["work", RESTORED_TAB_ID], separate: true },
		expanded: { order: ["work", "member", RESTORED_TAB_ID], separate: true },
	});
});

test("drops the group without restoring a tab closed during the drag", async (context) => {
	const group = { ...work, folded: true, members: ["member"] };

	const order = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: ["member", "after"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const chip = await strip
				.getByRole("button", { name: /^work,/ })
				.boundingBox();
			if (!chip) throw new Error("The group must be visible to drag.");

			await whilePressed(
				page,
				chip.x + chip.width / 2,
				chip.y + chip.height / 2,
				async () => {
					await page.mouse.move(
						chip.x + chip.width / 2 + 8,
						chip.y + chip.height / 2,
					);
					await page.keyboard.press("Meta+w");
					await strip
						.locator(`[data-id="${RESTORED_TAB_ID}"]`)
						.waitFor({ state: "detached" });
					const after = await strip.locator('[data-id="after"]').boundingBox();
					if (!after) throw new Error("The drop destination must be visible.");
					await page.mouse.move(
						after.x + after.width - 2,
						after.y + after.height / 2,
					);
				},
			);

			return strip.locator(".strip-slot").evaluateAll(visibleOrder);
		},
	);

	expect(order).toEqual(["after", "work"]);
});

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
	async ({ source, destination, order, members }, context) => {
		const group = { ...work, members: ["first", "second"] };

		const result = await harness.inspectTabStrip(
			REPO,
			{ groups: [group], blanks: ["first", "second", "outside"] },
			context,
			async (page) => {
				const strip = page.getByRole("tablist", { name: "Repository tabs" });
				const from = await strip.locator(`[data-id="${source}"]`).boundingBox();
				if (!from) throw new Error("The tab must be visible to drag.");

				await whilePressed(
					page,
					from.x + from.width / 2,
					from.y + from.height / 2,
					async () => {
						const to = await strip
							.locator(`[data-id="${destination}"]`)
							.boundingBox();
						if (!to) throw new Error("The drop destination must be visible.");
						await page.mouse.move(to.x + 2, to.y + to.height / 2);
					},
				);
				return {
					order: await strip.locator(".strip-slot").evaluateAll(visibleOrder),
					members: await strip
						.locator('.grouped[data-kind="tab"]')
						.evaluateAll(visibleOrder),
				};
			},
		);

		expect(result).toEqual({ order, members });
	},
);

test("cancels a group drag on Escape and accepts the next click", async (context) => {
	const group = { ...work, folded: true, members: ["member"] };

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: ["member"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const chip = strip.getByRole("button", { name: /^work,/ });
			const from = await chip.boundingBox();
			const to = await strip.getByRole("tab", { selected: true }).boundingBox();
			if (!from || !to)
				throw new Error("The group and destination must be visible.");

			await whilePressed(
				page,
				from.x + from.width / 2,
				from.y + from.height / 2,
				async () => {
					await page.mouse.move(to.x + 2, to.y + to.height / 2);
					await page.locator(".tab-drop-marker").waitFor();
					await page.keyboard.press("Escape");
				},
			);
			await chip.click();
			return strip.locator(".strip-slot").evaluateAll(visibleOrder);
		},
	);

	expect(result).toEqual([RESTORED_TAB_ID, "work", "member"]);
});

test("scrolls to hidden drop positions when a group is dragged to a strip edge", async (context) => {
	const group = { ...work, folded: true, members: ["member"] };
	const following = Array.from({ length: 40 }, (_, index) => `tab-${index}`);

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: ["member", ...following] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const track = await strip.boundingBox();
			const chip = await strip
				.getByRole("button", { name: /^work,/ })
				.boundingBox();
			if (!track || !chip)
				throw new Error("The strip and chip must be visible.");
			const before = await strip.evaluate((element) => element.scrollLeft);

			const scrolled = await whilePressed(
				page,
				chip.x + chip.width / 2,
				chip.y + chip.height / 2,
				async () => {
					await page.mouse.move(
						track.x + track.width - 2,
						chip.y + chip.height / 2,
					);
					await expect
						.poll(() => strip.evaluate((element) => element.scrollLeft))
						.toBeGreaterThan(before);
					return strip.evaluate((element) => element.scrollLeft);
				},
			);
			const order = await strip
				.locator(".strip-slot")
				.evaluateAll(visibleOrder);
			return { scrolled, position: order.indexOf("work") };
		},
	);

	expect(result.scrolled).toBeGreaterThan(0);
	expect(result.position).toBeGreaterThan(1);
});

test("truncates the group's long name without clipping the group control", async (context) => {
	const group = { ...work, name: LONG_NAME };

	const layout = await harness.inspectTabStrip(
		REPO,
		{ groups: [group] },
		context,
		async (page) => {
			const chip = page.getByRole("button", { name: `${LONG_NAME}, 1 tab` });
			return {
				visible: await chip.evaluate(wholeInStrip),
				title: await chip.getAttribute("title"),
				label: await chip.getByText(LONG_NAME).evaluate((label) => ({
					truncates: label.scrollWidth > label.clientWidth,
					ellipsis: getComputedStyle(label).textOverflow,
				})),
			};
		},
	);

	expect(layout).toEqual({
		visible: true,
		title: `Collapse ${LONG_NAME}`,
		label: { truncates: true, ellipsis: "ellipsis" },
	});
});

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

test("keeps a group chip's slot level with its tabs", async (context) => {
	const slots = await harness.inspectTabStrip(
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

	expect(slots.chip).toEqual(slots.tab);
});

test("leaves space between the rails of adjacent groups", async (context) => {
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

test("draws the selected tab the same way inside and outside a group", async (context) => {
	const group = { ...work, color: 1 } satisfies TabGroup;

	const paint = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: ["blank"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const selected = strip.getByRole("tab", { selected: true });
			const selectedPaint = () =>
				selected.evaluate((element) => {
					const tab = element.closest(".tab-item");
					if (!tab) throw new Error("The selected tab must have a frame.");

					const { backgroundColor, boxShadow } = getComputedStyle(tab);
					return { backgroundColor, boxShadow };
				});
			const grouped = await selectedPaint();

			await strip.getByRole("tab", { name: "New Tab" }).click();

			return { grouped, plain: await selectedPaint() };
		},
	);

	expect(paint.grouped).toEqual(paint.plain);
});
