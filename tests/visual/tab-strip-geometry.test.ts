import type { Page } from "playwright";
import { afterAll, beforeAll, expect, test } from "vitest";
import type { TabGroup } from "../../src/lib/tab-strip.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import {
	RESTORED_TAB_ID,
	SuiteHarness,
	type TabStripView,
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

async function captureColorLine(
	page: Page,
	clip: { x: number; y: number; width: number; height: number },
	signal: AbortSignal,
): Promise<string[]> {
	const capture = await page.screenshot({
		clip,
		scale: "css",
		signal,
	});

	return page.evaluate(async (png) => {
		const image = new Image();
		image.src = `data:image/png;base64,${png}`;
		await image.decode();

		const canvas = new OffscreenCanvas(image.width, image.height);
		const pixels = canvas.getContext("2d");
		if (!pixels) throw new Error("Cannot read the colors in the tab strip.");
		pixels.drawImage(image, 0, 0);
		const { data } = pixels.getImageData(0, 0, image.width, image.height);
		return Array.from({ length: data.length / 4 }, (_, i) =>
			data.subarray(i * 4, i * 4 + 4).join(","),
		);
	}, capture.toString("base64"));
}

function distanceFromCenter(element: Element, x: number) {
	const { left, width } = element.getBoundingClientRect();
	return Math.abs(left + width / 2 - x);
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

async function settleTabStripMotion(strip: Element) {
	await new Promise<void>((resolve) =>
		requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
	);
	await Promise.allSettled(
		strip.getAnimations({ subtree: true }).map(({ finished }) => finished),
	);
}

async function measureGroupToggle(neighbor: Element, memberCount: number) {
	const strip = neighbor.closest('[role="tablist"]');
	const chip = strip?.querySelector<HTMLButtonElement>("button[aria-expanded]");
	const head = chip?.closest(".strip-slot");
	if (!strip || !chip || !head)
		throw new Error("The group and following tab must be visible.");

	const left = () => neighbor.getBoundingClientRect().left;
	const start = left();
	const initialNeighborWidth = neighbor.getBoundingClientRect().width;
	const initialChipWidth = chip.getBoundingClientRect().width;
	const anchor = () => head.getBoundingClientRect().left;
	const initialAnchor = anchor();
	const expanding = chip.getAttribute("aria-expanded") === "false";
	const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
	const labels = () =>
		Array.from(
			strip.querySelectorAll(".grouped .tab-label > .tab-text"),
			(text) => {
				let opacity = 1;
				for (
					let node: Element | null = text;
					node && node !== strip;
					node = node.parentElement
				) {
					opacity *= Number(getComputedStyle(node).opacity);
				}
				const viewport = text.getBoundingClientRect();
				const range = document.createRange();
				range.selectNodeContents(text);
				const glyphs = range.getBoundingClientRect();
				const style = getComputedStyle(text);
				const folder = text.parentElement?.querySelector(
					".tab-parent > :first-child",
				);
				return {
					folder: folder && {
						name: folder.textContent,
						clipped: folder.scrollWidth > folder.clientWidth,
					},
					width: viewport.width,
					start: glyphs.left - viewport.left,
					textOverflow: style.textOverflow,
					partial: viewport.width > 0 && viewport.right < glyphs.right - 1,
					softEdge:
						style.maskImage.startsWith("linear-gradient(") &&
						/transparent|rgba\([^)]*,\s*0\)/.test(style.maskImage) &&
						style.textOverflow === "clip",
					opacity,
				};
			},
		);
	const before = labels();
	const held = new Map<Animation, number>();
	const listening = new AbortController();
	const started = Promise.withResolvers<void>();
	let membersStarted = 0;
	const pauseAtMidpoint = (animations: Animation[]) => {
		for (const animation of animations) {
			const duration = animation.effect?.getTiming().duration;
			if (held.has(animation) || typeof duration !== "number" || duration <= 0)
				continue;

			animation.pause();
			animation.currentTime = duration / 2;
			held.set(animation, duration);
		}
	};
	const holdMidpoint = (event: Event) => {
		const slot = event.target;
		if (
			!(slot instanceof Element) ||
			!slot.matches('[data-kind="tab"].grouped')
		)
			return;

		queueMicrotask(() => {
			pauseAtMidpoint(slot.getAnimations());
			membersStarted++;
			if (membersStarted === memberCount) started.resolve();
		});
	};
	const options = { capture: true, signal: listening.signal };
	strip.addEventListener(
		expanding ? "introstart" : "outrostart",
		holdMidpoint,
		options,
	);
	// The strip answers a new size from its own ResizeObserver. The browser tells
	// one made later last, so the strip has scrolled by the time this one hears.
	const nextPaint = () =>
		new Promise<void>((resolve) => {
			const sizes = new ResizeObserver(() => {
				sizes.disconnect();
				requestAnimationFrame(() => resolve());
			});
			sizes.observe(strip);
		});
	chip.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 1 }));
	const deadline = reducedMotion
		? undefined
		: setTimeout(() => {
				started.reject(
					new Error(
						`Started ${membersStarted} of ${memberCount} group tab animations.`,
					),
				);
			}, 5000);
	try {
		if (!reducedMotion) await started.promise;
		await nextPaint();
		if (!reducedMotion) {
			pauseAtMidpoint(chip.getAnimations({ subtree: true }));
			await nextPaint();
		}
	} finally {
		clearTimeout(deadline);
		listening.abort();
	}

	const midway = left();
	chip.dispatchEvent(
		new PointerEvent("pointerdown", {
			isPrimary: true,
			bubbles: true,
			pointerId: 91,
		}),
	);
	await nextPaint();
	const pressed = left();
	window.dispatchEvent(
		new PointerEvent("pointerup", {
			isPrimary: true,
			bubbles: true,
			pointerId: 91,
		}),
	);
	await nextPaint();
	const animated = strip.getAnimations({ subtree: true }).length > 0;
	const first = strip.querySelector('[data-kind="tab"].grouped');
	const railConnected =
		first !== null &&
		getComputedStyle(head).backgroundImage !== "none" &&
		Math.abs(
			head.getBoundingClientRect().right - first.getBoundingClientRect().left,
		) < 1;
	const duration = Math.max(0, ...held.values());
	const samples = [];
	for (const progress of [
		0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.825, 0.9, 0.95,
	]) {
		const elapsed = duration * (expanding ? progress : 1 - progress);
		for (const [animation, animationDuration] of held) {
			animation.currentTime = Math.min(elapsed, animationDuration);
		}
		await nextPaint();
		const rail = getComputedStyle(head);
		samples.push({
			progress,
			labels: labels(),
			position: left(),
			stripRight: strip.getBoundingClientRect().right,
			neighborWidth: neighbor.getBoundingClientRect().width,
			chipWidth: chip.getBoundingClientRect().width,
			anchor: anchor(),
			railStartsAtChip:
				rail.backgroundImage !== "none" &&
				rail.backgroundSize.startsWith("100%"),
		});
	}
	for (const animation of held.keys()) animation.finish();
	// A spinner's animation never ends, so the wait is for the ones that do.
	const ending = (animation: Animation) =>
		animation.effect?.getComputedTiming().iterations !== Infinity;
	while (strip.getAnimations({ subtree: true }).some(ending)) await nextPaint();
	return {
		start,
		midway,
		pressed,
		end: left(),
		settledNeighborWidth: neighbor.getBoundingClientRect().width,
		animated,
		railConnected,
		samples,
		initialAnchor,
		initialNeighborWidth,
		initialChipWidth,
		settledChipWidth: chip.getBoundingClientRect().width,
		finalAnchor: anchor(),
		openLabels: expanding ? labels() : before,
		duration,
	};
}

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test.for(["no-preference", "reduce"] as const)(
	"keeps a group chip the width of its name while toggling with motion set to %s",
	async (reducedMotion, context) => {
		await harness.inspectTabStrip(
			REPO,
			{ groups: [work], blanks: ["after"] },
			context,
			async (page) => {
				await page.emulateMedia({ reducedMotion });
				const strip = page.getByRole("tablist", { name: "Repository tabs" });
				const chip = strip.getByRole("button", { name: "work, 1 tab" });
				const name = chip.getByText("work", { exact: true });
				const count = chip.getByText("1", { exact: true });

				try {
					await chip.click();
					await strip.evaluate(settleTabStripMotion);
					const folded = await chip.evaluate(extent);
					expect(await count.isVisible()).toBe(false);

					await chip.click();
					await strip.evaluate(settleTabStripMotion);
					const expanded = await chip.evaluate(extent);
					const label = await name.evaluate(extent);

					expect(await count.isVisible()).toBe(false);
					expect(expanded.right - expanded.left).toBeCloseTo(
						folded.right - folded.left,
					);
					expect(expanded.right - label.right).toBeCloseTo(
						label.left - expanded.left,
						0,
					);
				} finally {
					await page.emulateMedia({ reducedMotion: null });
				}
			},
		);
	},
);

test.for([
	{
		action: "expanding",
		folded: true,
		direction: 1,
		motion: "no-preference",
		intermediates: true,
	},
	{
		action: "collapsing",
		folded: false,
		direction: -1,
		motion: "no-preference",
		intermediates: true,
	},
	{
		action: "expanding with reduced motion",
		folded: true,
		direction: 1,
		motion: "reduce",
		intermediates: false,
	},
	{
		action: "collapsing with reduced motion",
		folded: false,
		direction: -1,
		motion: "reduce",
		intermediates: false,
	},
] as const)(
	"reveals repository names through a soft edge when $action a group",
	async ({ folded, direction, motion, intermediates }, context) => {
		const {
			start,
			midway,
			end,
			animated,
			railConnected,
			samples,
			openLabels,
			initialNeighborWidth,
			settledNeighborWidth,
			initialChipWidth,
			settledChipWidth,
			duration,
		} = await harness.inspectTabStrip(
			REPO,
			{
				groups: [{ ...work, members: [RESTORED_TAB_ID, "second"] }],
				blanks: ["second", "after"],
			},
			context,
			async (page) => {
				const after = page.locator('[data-id="after"]');
				await after.getByRole("tab").click();
				await page.emulateMedia({ reducedMotion: "reduce" });
				try {
					if (folded)
						await page.getByRole("button", { name: /^work,/ }).click();
					await page.emulateMedia({ reducedMotion: motion });
					return await after.evaluate(measureGroupToggle, 2);
				} finally {
					await page.emulateMedia({ reducedMotion: null });
				}
			},
		);

		const distance = (end - start) * direction;
		expect(distance).toBeGreaterThan(40);
		const traveled = (midway - start) * direction;
		expect({
			animated,
			between: traveled > 5 && traveled < distance - 5,
			finishedOnFirstPaint: midway === end,
			connectedWhileMoving: !animated || railConnected,
		}).toEqual({
			animated: intermediates,
			between: intermediates,
			finishedOnFirstPaint: !intermediates,
			connectedWhileMoving: true,
		});
		const atRest = { visible: true, opacity: 1, textOverflow: "ellipsis" };
		expect(
			openLabels.map(({ width, opacity, textOverflow }) => ({
				visible: width > 0,
				opacity,
				textOverflow,
			})),
			`labels measured ${JSON.stringify(openLabels)}`,
		).toEqual([atRest, atRest]);
		const showsPartialNames = samples.some(({ labels }) =>
			labels.some(({ partial, softEdge }) => partial && softEdge),
		);
		expect(showsPartialNames).toBe(intermediates);
		expect(duration).toBeLessThanOrEqual(200);
		expect(settledChipWidth).toBeCloseTo(initialChipWidth);
		for (const { chipWidth } of samples)
			expect(chipWidth).toBeCloseTo(initialChipWidth);
		for (const { labels, position, neighborWidth } of samples) {
			expect(labels.every(({ opacity }) => opacity === 1)).toBe(true);
			expect(
				labels.every(
					({ start }, index) => Math.abs(start - openLabels[index].start) < 0.5,
				),
			).toBe(true);
			expect(neighborWidth).toBeCloseTo(initialNeighborWidth, 0);
			const opening = folded ? end : start;
			expect(position).toBeLessThan(opening + 0.5);
		}
		expect(settledNeighborWidth).toBeGreaterThanOrEqual(
			initialNeighborWidth - 0.5,
		);
	},
);

test.for([
	{ action: "expanding", folded: true, width: 1400 },
	{ action: "expanding", folded: true, width: 900 },
	{ action: "collapsing", folded: false, width: 1400 },
	{ action: "collapsing", folded: false, width: 900 },
])(
	"keeps the chip aligned with its preceding tab and fits the distinguishing folders when $action a group in a $width px window",
	async ({ folded, width }, context) => {
		const copies = ["apps/api", "runsmith/api"];
		const members = [...copies, "third", "fourth"];
		const result = await harness.inspectTabStrip(
			REPO,
			{
				groups: [{ ...work, folded, members }],
				copies,
				blanks: ["third", "fourth", "after"],
			},
			context,
			async (page) => {
				const viewport = page.viewportSize();
				if (!viewport) throw new Error("The strip needs a viewport.");
				await page.setViewportSize({ ...viewport, width });
				try {
					await page.emulateMedia({ reducedMotion: "no-preference" });
					return await page
						.locator('[data-id="after"]')
						.evaluate(measureGroupToggle, members.length);
				} finally {
					await page.emulateMedia({ reducedMotion: null });
					await page.setViewportSize(viewport);
				}
			},
		);

		const { initialAnchor, finalAnchor, start, end, samples } = result;
		expect(
			result.openLabels.map((label) => label.folder).filter(Boolean),
		).toEqual([
			{ name: "apps", clipped: false },
			{ name: "runsmith", clipped: false },
		]);
		expect(result.openLabels).toHaveLength(members.length);
		for (const label of result.openLabels) {
			expect(label.width).toBeGreaterThan(0);
			expect(label.partial).toBe(false);
		}
		const direction = folded ? 1 : -1;
		expect((end - start) * direction).toBeGreaterThan(0);
		expect(
			samples.some(
				({ position }) =>
					(position - start) * direction > 1 &&
					(end - position) * direction > 1,
			),
		).toBe(true);
		let previous = start;
		const frames = folded ? samples : samples.toReversed();
		for (const frame of frames) {
			expect(frame.anchor).toBeGreaterThanOrEqual(
				Math.min(initialAnchor, finalAnchor) - 0.5,
			);
			expect(frame.anchor).toBeLessThanOrEqual(
				Math.max(initialAnchor, finalAnchor) + 0.5,
			);
			expect(frame.railStartsAtChip).toBe(true);
			expect((frame.position - previous) * direction).toBeGreaterThanOrEqual(
				-0.5,
			);
			previous = frame.position;
		}
		if (width === 1400) expect(finalAnchor).toBeCloseTo(initialAnchor, 0);
		expect((end - previous) * direction).toBeGreaterThanOrEqual(-0.5);
	},
);

test("keeps the viewed group still when the selected tab is scrolled out of view", async (context) => {
	const before = Array.from({ length: 10 }, (_, index) => `before-${index}`);
	const after = Array.from({ length: 10 }, (_, index) => `after-${index}`);
	const members = ["first", "second", "third"];
	const result = await harness.inspectTabStrip(
		REPO,
		{
			groups: [{ ...work, folded: true, members }],
			blanks: [...before, ...members, ...after],
		},
		context,
		async (page) => {
			const chip = page.getByRole("button", { name: /^work,/ });
			await chip.evaluate((element) => {
				const strip = element.closest('[role="tablist"]');
				if (!strip) throw new Error("The group needs a tab strip.");
				const { left } = strip.getBoundingClientRect();
				strip.scrollLeft += element.getBoundingClientRect().left - left - 48;
				const selected = strip.querySelector('[aria-selected="true"]');
				if (!selected || selected.getBoundingClientRect().right > left) {
					throw new Error("The selected tab must be scrolled out of view.");
				}
			});
			return await page
				.locator('[data-id="after-0"]')
				.evaluate(measureGroupToggle, members.length);
		},
	);

	for (const { anchor } of result.samples) {
		expect(anchor).toBeCloseTo(result.initialAnchor, 0);
	}
	expect(result.finalAnchor).toBeCloseTo(result.initialAnchor, 0);
});

test("clears the group chip when its only tab closes during expansion", async (context) => {
	await harness.inspectTabStrip(
		REPO,
		{
			groups: [{ ...work, folded: true, members: ["only"] }],
			blanks: ["only"],
		},
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const chip = strip.getByRole("button", { name: /^work,/ });
			await chip.evaluate((button) => {
				const strip = button.closest('[role="tablist"]');
				return new Promise<void>((resolve, reject) => {
					strip?.addEventListener(
						"introstart",
						() => {
							queueMicrotask(() => {
								const close = strip.querySelector<HTMLButtonElement>(
									'[data-tab-id="only"] button[aria-label="Close tab"]',
								);
								if (!close) {
									reject(
										new Error("The entering tab must have a close button."),
									);
									return;
								}
								close.click();
								resolve();
							});
						},
						{ capture: true, once: true },
					);
					if (button instanceof HTMLButtonElement) button.click();
				});
			});

			await expect
				.poll(() => strip.locator('[data-id="work"], [data-id="only"]').count())
				.toBe(0);
		},
	);
});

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
			const after = strip.locator('[data-tab-id="after"]').getByRole("tab");
			const motion = await after.evaluate(measureGroupToggle, members.length);

			for (const frame of motion.samples) {
				expect(frame.position + frame.neighborWidth).toBeLessThanOrEqual(
					frame.stripRight + 1,
				);
			}
			await expect.poll(() => after.evaluate(wholeInStrip)).toBe(true);
			return {
				expanded: await chip.getAttribute("aria-expanded"),
				selected: await after.getAttribute("aria-selected"),
				visible: await after.evaluate(wholeInStrip),
			};
		},
	);

	expect(result).toEqual({ expanded: "true", selected: "true", visible: true });
});

const adjoiningGroups: TabStripView = {
	groups: [
		{ ...work, members: [RESTORED_TAB_ID, "front"] },
		{
			...work,
			id: "site",
			name: "site",
			color: 2,
			folded: true,
			members: ["other"],
		},
	],
	blanks: ["front", "other"],
};

async function pauseGroupToggle(chip: HTMLElement, movingTabs: number) {
	const row = chip.closest('[role="tablist"]');
	if (!row) throw new Error("Missing tab strip.");
	const paused = Promise.withResolvers<void>();
	const listening = new AbortController();
	const hold = ({ target }: Event) => {
		if (!(target instanceof Element) || !target.matches('[data-kind="tab"]'))
			return;
		queueMicrotask(() => {
			for (const animation of target.getAnimations()) {
				animation.pause();
				animation.currentTime =
					Number(animation.effect?.getTiming().duration) / 2;
			}
			if (--movingTabs === 0) paused.resolve();
		});
	};
	for (const event of ["introstart", "outrostart"]) {
		row.addEventListener(event, hold, {
			capture: true,
			signal: listening.signal,
		});
	}
	chip.click();
	await paused.promise;
	listening.abort();
}

test("paints one uninterrupted rail past the selected tab while folding and unfolding", async (context) => {
	await harness.inspectTabStrip(
		REPO,
		adjoiningGroups,
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			await page.emulateMedia({ reducedMotion: "no-preference" });
			try {
				for (const event of ["outrostart", "introstart"]) {
					await strip
						.getByRole("button", { name: /^work,/ })
						.evaluate(pauseGroupToggle, 1);
					const head = await strip.locator('[data-id="work"]').evaluate(extent);
					const selected = await strip
						.getByRole("tab", { selected: true })
						.evaluate(extent);
					const tail = await strip
						.locator('[data-id="front"]')
						.evaluate(extent);
					const next = await strip.locator('[data-id="site"]').evaluate(extent);
					expect(tail.right - tail.left).toBeGreaterThan(0);
					expect(tail.right - tail.left).toBeLessThan(
						selected.right - selected.left,
					);
					expect(next.left - tail.right).toBe(4);
					const x = Math.round((head.left + head.right) / 2);
					const colors = await captureColorLine(
						page,
						{
							x,
							y: Math.round(head.bottom) - 1,
							width: Math.floor(next.left) - x,
							height: 1,
						},
						context.signal,
					);
					const backdrop = colors.at(-1);
					const middleOfTail = Math.round((tail.left + tail.right) / 2);
					expect(colors.slice(0, middleOfTail - x), event).not.toContain(
						backdrop,
					);
					expect(tail.left).toBe(selected.right);
					await strip.locator('[data-id="front"]').evaluate((slot) => {
						for (const animation of slot.getAnimations()) animation.finish();
					});
					await strip.evaluate(settleTabStripMotion);
				}
			} finally {
				await page.emulateMedia({ reducedMotion: null });
			}
		},
	);
});

test("trades the retained tab for another group's tab without jumping or painting a close over the name", async (context) => {
	await harness.inspectTabStrip(
		REPO,
		adjoiningGroups,
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const site = strip.locator('[data-id="site"]');
			await page.emulateMedia({ reducedMotion: "reduce" });
			try {
				await strip.getByRole("button", { name: /^work,/ }).click();
				await strip.evaluate(settleTabStripMotion);
				const start = await site.evaluate(extent);
				const active = await strip
					.getByRole("tab", { selected: true })
					.evaluate(extent);
				await page.emulateMedia({ reducedMotion: "no-preference" });
				await site.getByRole("button").evaluate(pauseGroupToggle, 2);
				const middle = await site.evaluate(extent);
				const arriving = await strip
					.locator('[data-id="other"]')
					.evaluate(extent);
				expect(start.left - middle.left).toBeCloseTo(
					(active.right - active.left) / 2,
					0,
				);
				expect(arriving.right).toBeCloseTo(start.right, 0);
				const visibleCloses = await strip
					.locator(".tab-close")
					.evaluateAll(
						(buttons) =>
							buttons.filter((button) =>
								button.checkVisibility({ opacityProperty: true }),
							).length,
					);
				expect(visibleCloses).toBe(0);
			} finally {
				await page.emulateMedia({ reducedMotion: null });
			}
		},
	);
});

test("keeps a short right drag outside the group expanding to its left", async (context) => {
	const members = ["api", "front", "jobs"];
	await harness.inspectTabStrip(
		REPO,
		{
			groups: [{ ...work, members, folded: true }],
			blanks: [...members, "after"],
		},
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const after = strip.locator('[data-id="after"]');
			await after.getByRole("tab").click();
			await page.emulateMedia({ reducedMotion: "no-preference" });
			try {
				await strip
					.getByRole("button", { name: /^work,/ })
					.evaluate(pauseGroupToggle, members.length);
				const tab = await after.evaluate(extent);
				const x = (tab.left + tab.right) / 2;
				const y = (tab.top + tab.bottom) / 2;
				// Hand the running expansion back to the strip at the press.
				await strip.evaluate((row) => {
					window.addEventListener(
						"pointerdown",
						() => {
							for (const animation of row.getAnimations({ subtree: true }))
								animation.play();
						},
						{ capture: true, once: true },
					);
				});
				await whilePressed(page, x, y, async () => {
					await page.mouse.move(x + 10, y);
					await expect
						.poll(() => after.evaluate(distanceFromCenter, x + 10))
						.toBeLessThan(1);
				});
				await strip.evaluate(settleTabStripMotion);
				expect((await after.evaluate(extent)).left).toBeGreaterThan(tab.left);
				expect(
					await strip.locator(".strip-slot").evaluateAll(visibleOrder),
				).toEqual([RESTORED_TAB_ID, "work", ...members, "after"]);
				expect(
					await after.evaluate((slot) => slot.classList.contains("grouped")),
				).toBe(false);
			} finally {
				await page.emulateMedia({ reducedMotion: null });
			}
		},
	);
});

test("keeps the selected member joined to its chip when a drag interrupts a fold", async (context) => {
	await harness.inspectTabStrip(
		REPO,
		adjoiningGroups,
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const selected = strip.locator('[data-id="front"]');
			await selected.getByRole("tab").click();
			await page.emulateMedia({ reducedMotion: "no-preference" });
			try {
				await strip
					.getByRole("button", { name: /^work,/ })
					.evaluate(pauseGroupToggle, 1);
				const site = await strip.locator('[data-id="site"]').evaluate(extent);
				const x = (site.left + site.right) / 2;
				const y = (site.top + site.bottom) / 2;
				await whilePressed(page, x, y, async () => {
					await page.mouse.move(x + 10, y);
					const header = await strip
						.locator('[data-id="work"]')
						.evaluate(paintedSlot);
					const member = await selected.evaluate(paintedSlot);
					expect(member.left).toBe(header.right);
					expect(header.rail).toBe(member.rail);
				});
			} finally {
				await page.emulateMedia({ reducedMotion: null });
			}
		},
	);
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
			await strip.evaluate(settleTabStripMotion);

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

test("moves a held tab with the pointer as its neighbor slides aside", async (context) => {
	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [], blanks: ["neighbor", "after"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const source = strip.locator(`[data-id="${RESTORED_TAB_ID}"]`);
			const neighbor = strip.locator('[data-id="neighbor"]');
			const from = await source.boundingBox();
			const next = await neighbor.boundingBox();
			if (!from || !next) throw new Error("The tabs must be visible to drag.");

			const grabX = from.x + from.width * 0.3;
			const grabY = from.y + from.height / 2;
			const targetX = next.x + next.width * 0.6;
			await whilePressed(page, grabX, grabY, async () => {
				await page.mouse.move(grabX - 10, grabY);
				await expect
					.poll(async () => (await source.boundingBox())?.x)
					.toBeCloseTo(from.x - 10, 0);

				await page.mouse.move(targetX, grabY);
				await expect
					.poll(async () => ({
						underPointer: await source.evaluate(
							(slot, x) => Math.abs(slot.getBoundingClientRect().left - x) < 1,
							from.x + targetX - grabX,
						),
						madeRoom: await neighbor.evaluate(
							(slot, x) => Math.abs(slot.getBoundingClientRect().left - x) < 1,
							from.x,
						),
					}))
					.toEqual({ underPointer: true, madeRoom: true });
			});

			return strip.locator(".strip-slot").evaluateAll(visibleOrder);
		},
	);

	expect(result).toEqual(["neighbor", RESTORED_TAB_ID, "after"]);
});

test("lifts a tab by its edge and leaves the group rail on the strip", async (context) => {
	const preview = await harness.inspectTabStrip(
		REPO,
		{
			groups: [{ ...work, members: ["member"] }],
			blanks: ["member", "neighbor", "after"],
		},
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const chip = strip.locator('[data-id="work"]');
			const tab = strip.locator('[data-id="member"]');
			const neighbor = strip.locator('[data-id="neighbor"]');
			const active = strip.locator(`[data-id="${RESTORED_TAB_ID}"] .tab-item`);
			const activeFill = (await active.evaluate(paintedSlot)).fill;
			const from = await tab.boundingBox();
			const next = await neighbor.boundingBox();
			if (!from || !next) throw new Error("The tabs must be visible to drag.");

			return whilePressed(
				page,
				from.x + from.width / 2,
				from.y + 1,
				async () => {
					await page.mouse.move(next.x + next.width * 0.6, next.y + 1);
					await expect
						.poll(async () => (await neighbor.evaluate(extent)).left)
						.toBeLessThan(next.x - 1);
					return {
						groupRail: (await chip.evaluate(paintedSlot)).rail !== "none",
						heldRail: (await tab.evaluate(paintedSlot)).rail !== "none",
						heldFill:
							(await tab.locator(".tab-item").evaluate(paintedSlot)).fill ===
							activeFill,
					};
				},
			);
		},
	);

	expect(preview).toEqual({
		groupRail: true,
		heldRail: false,
		heldFill: true,
	});
});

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
	const expected = [RESTORED_TAB_ID, "run", "runner", "live", "after"];

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [run, live], blanks: ["runner", "api", "after"] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const draggedChip = strip.getByRole("button", { name: /^LiveFire,/ });
			const chip = await draggedChip.boundingBox();
			const afterSlot = strip.locator('[data-id="after"]');
			const after = await afterSlot.boundingBox();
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
					await expect
						.poll(async () => (await afterSlot.evaluate(extent)).left)
						.toBeLessThan(after.x - 1);
					await page.keyboard.press("Meta+2");
					await expect.poll(order).toEqual(expected);
					const x = after.x + after.width / 2 - 8;
					await page.mouse.move(x, after.y + after.height / 2);
					await expect
						.poll(() => draggedChip.evaluate(distanceFromCenter, x))
						.toBeLessThan(2);
					return order();
				},
			);
			return { preview, released: await order() };
		},
	);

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
					await strip.locator(".drag-source").waitFor({ state: "visible" });
					await page.keyboard.press("Meta+w");
					await strip
						.locator(`[data-id="${RESTORED_TAB_ID}"]`)
						.waitFor({ state: "detached" });
					const destination = await strip.boundingBox();
					if (!destination)
						throw new Error("The strip must be visible to drop.");
					await page.mouse.move(
						destination.x + destination.width - 2,
						chip.y + chip.height / 2,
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

test.for([
	{
		position: "head",
		sourceId: "outside",
		member: "first",
		grabFraction: 0.5,
		fraction: 0.1,
		order: ["outside", "first", "second"],
	},
	{
		position: "middle",
		sourceId: "outside",
		member: "second",
		grabFraction: 0.5,
		fraction: 0.1,
		order: ["first", "outside", "second"],
	},
	{
		position: "tail",
		sourceId: "outside",
		member: "second",
		grabFraction: 0.1,
		fraction: 0.9,
		order: ["first", "second", "outside"],
	},
	{
		position: "tail when approaching from the left",
		sourceId: RESTORED_TAB_ID,
		member: "second",
		grabFraction: 0.5,
		fraction: 0.9,
		order: ["first", "second", RESTORED_TAB_ID],
	},
])(
	"extends the group rail under a tab held at the $position",
	async ({ sourceId, member, grabFraction, fraction, order }, context) => {
		const members = await harness.inspectTabStrip(
			REPO,
			{
				groups: [{ ...work, members: ["first", "second"] }],
				blanks: ["first", "second", "outside", "after"],
			},
			context,
			async (page) => {
				const strip = page.getByRole("tablist", { name: "Repository tabs" });
				const source = strip.locator(`[data-id="${sourceId}"]`);
				const chip = strip.locator('[data-id="work"]');
				const groupRail = (await chip.evaluate(paintedSlot)).rail;
				const from = await source.boundingBox();
				const to = await strip.locator(`[data-id="${member}"]`).boundingBox();
				if (!from || !to) throw new Error("The tabs must be visible to drag.");

				const grab = from.width * grabFraction;
				const chipLeft = (await chip.evaluate(extent)).left;
				const approach =
					sourceId === RESTORED_TAB_ID ? from.x + grab - chipLeft : 0;
				await whilePressed(
					page,
					from.x + grab,
					from.y + from.height / 2,
					async () => {
						await page.mouse.move(
							to.x + to.width * fraction + approach,
							to.y + to.height / 2,
						);
						const preview = page.locator(".group-rail-preview");
						await expect
							.poll(async () => {
								const rail = await preview.boundingBox();
								const spans = await strip
									.locator(`.grouped, [data-id="${sourceId}"]`)
									.evaluateAll((slots) =>
										slots.map((slot) => {
											const { left, right, bottom } =
												slot.getBoundingClientRect();
											return { left, right, bottom };
										}),
									);
								const left = Math.min(...spans.map((span) => span.left));
								const right = Math.max(...spans.map((span) => span.right));
								return (
									rail !== null &&
									Math.abs(rail.x - left) < 2 &&
									Math.abs(rail.x + rail.width - right) < 2 &&
									Math.abs(rail.y + rail.height - spans[0].bottom) < 1
								);
							})
							.toBe(true);
						expect((await preview.evaluate(paintedSlot)).rail).toBe(groupRail);
						const rail = await preview.evaluate(extent);
						const held = await source.getByRole("tab").evaluate(extent);
						expect(rail.top - held.bottom).toBeCloseTo(2, 0);
						expect(
							await strip
								.locator('.grouped[data-kind="tab"]')
								.evaluateAll(visibleOrder),
						).not.toContain(sourceId);
					},
				);

				return strip
					.locator('.grouped[data-kind="tab"]')
					.evaluateAll(visibleOrder);
			},
		);

		expect(members).toEqual(order);
	},
);

test("reaches the head of a group with a wide tab dragged across an ungrouped tab", async (context) => {
	const members = await harness.inspectTabStrip(
		REPO,
		{
			groups: [{ ...work, members: ["member"] }],
			blanks: ["before", "member", "after"],
		},
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const source = strip.locator(`[data-id="${RESTORED_TAB_ID}"]`);
			await page.addStyleTag({
				content: `[data-id="${RESTORED_TAB_ID}"] { min-width: 200px; }`,
			});
			const from = await source.boundingBox();
			if (!from) throw new Error("The tab must be visible to drag.");

			const before = await strip.locator('[data-id="before"]').evaluate(extent);
			const member = await strip.locator('[data-id="member"]').evaluate(extent);
			const grabX = from.x + 10;
			const y = from.y + from.height / 2;
			await whilePressed(page, grabX, y, async () => {
				await page.mouse.move(member.left + grabX - before.left, y);
				await strip.locator(".group-rail-preview").waitFor();
			});

			return strip
				.locator('.grouped[data-kind="tab"]')
				.evaluateAll(visibleOrder);
		},
	);

	expect(members).toEqual([RESTORED_TAB_ID, "member"]);
});

test.for([
	{
		gesture: "a tab dragged from the right moves past the group",
		sourceId: "outside",
		retreat: (page: Page, x: number, y: number) => page.mouse.move(x, y),
	},
	{
		gesture: "a tab dragged from the left moves past the group",
		sourceId: RESTORED_TAB_ID,
		retreat: (page: Page, x: number, y: number) => page.mouse.move(x, y),
	},
	{
		gesture: "Escape cancels the drag",
		sourceId: "outside",
		retreat: (page: Page) => page.keyboard.press("Escape"),
	},
])(
	"retracts the group rail when $gesture",
	async ({ sourceId, retreat }, context) => {
		const members = await harness.inspectTabStrip(
			REPO,
			{
				groups: [{ ...work, members: ["member"] }],
				blanks: ["member", "outside", "after"],
			},
			context,
			async (page) => {
				const strip = page.getByRole("tablist", { name: "Repository tabs" });
				const from = await strip
					.locator(`[data-id="${sourceId}"]`)
					.boundingBox();
				const member = await strip.locator('[data-id="member"]').boundingBox();
				const chip = await strip.locator('[data-id="work"]').evaluate(extent);
				if (!from || !member)
					throw new Error("The tabs must be visible to drag.");

				const approach =
					sourceId === RESTORED_TAB_ID
						? from.x + from.width / 2 - chip.left
						: 0;
				const edge = member.x + member.width + approach;
				await whilePressed(
					page,
					from.x + from.width / 2,
					from.y + from.height / 2,
					async () => {
						const y = from.y + from.height / 2;
						await page.mouse.move(edge - member.width * 0.1, y);
						const preview = page.locator(".group-rail-preview");
						await preview.waitFor();
						await retreat(page, edge + 18, y);
						await preview.waitFor({ state: "detached" });
					},
				);

				return strip
					.locator('.grouped[data-kind="tab"]')
					.evaluateAll(visibleOrder);
			},
		);

		expect(members).toEqual(["member"]);
	},
);

test("keeps a group member in place after a small drag at the trailing edge", async (context) => {
	const members = await harness.inspectTabStrip(
		REPO,
		{
			groups: [{ ...work, members: ["first", "last"] }],
			blanks: ["first", "last", "after"],
		},
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const source = strip.locator('[data-id="last"]');
			const from = await source.boundingBox();
			if (!from) throw new Error("The tab must be visible to drag.");

			const x = from.x + from.width / 2;
			const y = from.y + from.height / 2;
			await whilePressed(page, x, y, async () => {
				await page.mouse.move(x + 6, y);
				await page.locator(".group-rail-preview").waitFor();
			});

			return strip
				.locator('.grouped[data-kind="tab"]')
				.evaluateAll(visibleOrder);
		},
	);

	expect(members).toEqual(["first", "last"]);
});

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
					const x = to.x + 2;
					await page.mouse.move(x, to.y + to.height / 2);
					await expect
						.poll(() => chip.evaluate(distanceFromCenter, x))
						.toBeLessThan(2);
					await page.keyboard.press("Escape");
				},
			);
			await chip.click();
			return strip.locator(".strip-slot").evaluateAll(visibleOrder);
		},
	);

	expect(result).toEqual([RESTORED_TAB_ID, "work", "member"]);
});

test("keeps a held group under the pointer while scrolling to the last drop position", async (context) => {
	const group = { ...work, folded: true, members: ["member"] };
	const following = Array.from({ length: 16 }, (_, index) => `tab-${index}`);

	const result = await harness.inspectTabStrip(
		REPO,
		{ groups: [group], blanks: ["member", ...following] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const track = await strip.boundingBox();
			const draggedChip = strip.getByRole("button", { name: /^work,/ });
			const chip = await draggedChip.boundingBox();
			if (!track || !chip)
				throw new Error("The strip and chip must be visible.");
			const limit = await strip.evaluate(
				(element) => element.scrollWidth - element.clientWidth,
			);
			expect(limit).toBeGreaterThan(0);
			const edge = track.x + track.width - 2;

			await whilePressed(
				page,
				chip.x + chip.width / 2,
				chip.y + chip.height / 2,
				async () => {
					await page.mouse.move(edge, chip.y + chip.height / 2);
					await expect
						.poll(() => strip.evaluate((element) => element.scrollLeft), {
							timeout: 3000,
						})
						.toBeCloseTo(limit, 0);
					await expect
						.poll(() => draggedChip.evaluate(distanceFromCenter, edge))
						.toBeLessThan(2);
				},
			);
			return strip.locator(".strip-slot").evaluateAll(visibleOrder);
		},
	);

	expect(result).toEqual([RESTORED_TAB_ID, ...following, "work"]);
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
		title: `Collapse ${LONG_NAME}, 1 tab`,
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

test("keeps space between group rails while the groups trade places", async (context) => {
	const site: TabGroup = {
		...work,
		id: "site",
		name: "site",
		color: 0,
		members: ["blank"],
	};

	const restingGap = await harness.inspectTabStrip(
		REPO,
		{ groups: [work, site], blanks: ["blank"] },
		context,
		async (page) => {
			const workChip = page.locator('.strip-slot[data-id="work"]');
			const workTab = page.locator(`.strip-slot[data-id="${RESTORED_TAB_ID}"]`);
			const siteChip = page.getByRole("button", { name: /^site,/ });
			const siteSlot = page.locator('.strip-slot[data-id="site"]');
			const siteTab = page.locator('.strip-slot[data-id="blank"]');
			const from = await siteChip.boundingBox();
			const start = await workChip.evaluate(extent);
			const siteStart = await siteSlot.evaluate(extent);
			const workEnd = await workTab.evaluate(extent);
			if (!from) throw new Error("The group must be visible to drag.");

			await whilePressed(
				page,
				from.x + from.width / 2,
				from.y + from.height / 2,
				async () => {
					const x = start.left + from.x - siteStart.left + from.width / 2;
					await page.mouse.move(x, from.y + from.height / 2);
					await expect
						.poll(async () => {
							const [head, tail] = await Promise.all([
								workChip.evaluate(extent),
								siteTab.evaluate(extent),
							]);
							return Math.abs(head.left - tail.right - 4);
						})
						.toBeLessThan(1.5);
					expect((await siteTab.evaluate(paintedSlot)).rail).not.toBe("none");
				},
			);

			return siteStart.left - workEnd.right;
		},
	);

	expect(restingGap).toBe(4);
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

test("draws a flat selected tab inside and outside a group", async (context) => {
	const group = { ...work, color: 1 } satisfies TabGroup;

	const paint = await harness.inspectTabStrip(
		REPO,
		{ groups: [group] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const selected = strip.getByRole("tab", { selected: true });
			const selectedPaint = () =>
				selected.evaluate((element) => {
					const tab = element.closest(".tab-item");
					if (!tab) throw new Error("The selected tab must have a frame.");

					const { backgroundColor, boxShadow } = getComputedStyle(tab);
					const layers = boxShadow.replace(/\([^)]*\)/g, "").split(",");
					const castsShadow = layers.some(
						(layer) => layer !== "none" && !layer.includes("inset"),
					);
					return { backgroundColor, castsShadow };
				});
			const grouped = await selectedPaint();

			await strip
				.getByRole("button", { name: /^work,/ })
				.click({ button: "right" });
			await page.getByRole("button", { name: "Ungroup", exact: true }).click();

			return { grouped, plain: await selectedPaint() };
		},
	);

	expect(paint.grouped).toEqual(paint.plain);
	expect(paint.grouped.castsShadow).toBe(false);
});

test("centers title bar controls in the visible space above the divider", async (context) => {
	const { colors, centerOffsets } = await harness.inspectTabStrip(
		REPO,
		{ groups: [] },
		context,
		async (page) => {
			const header = page.getByRole("banner");
			const band = await header.evaluate(extent);
			const strip = header.getByRole("tablist", { name: "Repository tabs" });
			const selected = await strip
				.getByRole("tab", { selected: true })
				.evaluate(extent);
			const controls = await Promise.all(
				["New tab", "Branch"].map((name) =>
					header.getByRole("button", { name, exact: true }).evaluate(extent),
				),
			);
			const colors = await captureColorLine(
				page,
				{
					width: 1,
					x: Math.floor((selected.left + selected.right) / 2),
					y: band.top,
					height: band.bottom - band.top,
				},
				context.signal,
			);
			return {
				colors,
				centerOffsets: controls.map(
					({ top, bottom }) =>
						(top + bottom - selected.top - selected.bottom) / 2,
				),
			};
		},
	);

	const [background] = colors;
	const content = colors.slice(0, -1);
	const above = content.findIndex((color) => color !== background);
	const below =
		content.length - 1 - content.findLastIndex((color) => color !== background);
	expect({
		above,
		below,
		centerOffsets,
		dividerVisible: colors.at(-1) !== background,
	}).toEqual({
		above: 8,
		below: 8,
		centerOffsets: [0, 0],
		dividerVisible: true,
	});
});

test("paints two pixels of clear space above the selected tab's group rail", async (context) => {
	const colors = await harness.inspectTabStrip(
		REPO,
		{ groups: [work] },
		context,
		async (page) => {
			const strip = page.getByRole("tablist", { name: "Repository tabs" });
			const selected = await strip
				.getByRole("tab", { selected: true })
				.evaluate(extent);
			return captureColorLine(
				page,
				{
					width: 1,
					x: Math.floor((selected.left + selected.right) / 2),
					y: Math.round(selected.bottom),
					height: 5,
				},
				context.signal,
			);
		},
	);

	const [gapTop, gapBottom, railTop, railBottom, backdrop] = colors;
	expect([gapTop, gapBottom]).toEqual([backdrop, backdrop]);
	expect(railTop).not.toBe(backdrop);
	expect(railBottom).not.toBe(backdrop);
});

test.for(["WWWWW", "🍀🍀🍀🍀🍀"])(
	"keeps five wide characters %s and the ellipsis beside the checkout folder",
	async (prefix, context) => {
		const copies = [
			`apps/${prefix}arehouse-WWWWWWW`,
			`ops/${prefix}arehouse-WWWWWWW`,
		];
		const room = await harness.inspectTabStrip(
			REPO,
			{
				groups: [{ ...work, members: copies }],
				copies,
				blanks: Array.from({ length: 12 }, (_, i) => String(i)),
			},
			context,
			(page) =>
				page.evaluate((prefix) => {
					const name = document.querySelector(
						".grouped .tab-label > .tab-text",
					);
					if (!name) throw new Error("Missing checkout name");

					const sample = document.createElement("span");
					sample.textContent = `${prefix}…`;
					document.body.append(sample);
					sample.style.font = getComputedStyle(name).font;
					const required = sample.getBoundingClientRect().width;
					sample.remove();

					const suffix = name.querySelector(".suffix");
					return {
						required,
						folderWidth:
							name.nextElementSibling?.getBoundingClientRect().width ?? 0,
						available: name.getBoundingClientRect().width,
						endEllipsis:
							getComputedStyle(name).textOverflow === "ellipsis" &&
							suffix &&
							getComputedStyle(suffix).display === "inline",
					};
				}, prefix),
		);

		expect(room.available).toBeGreaterThanOrEqual(room.required);
		expect(room.endEllipsis).toBe(true);
		expect(room.folderWidth).toBeGreaterThanOrEqual(24);
	},
);

test("shares space equally across grouped, ungrouped and blank tabs before scrolling", async (context) => {
	const copies = ["a", "checkout-with-a-long-name"];
	const widths = await harness.inspectTabStrip(
		REPO,
		{ groups: [{ ...work, members: copies }], copies, blanks: ["blank"] },
		context,
		(page) =>
			page.evaluate(() => {
				const strip = document.querySelector<HTMLElement>(".tab-bar");
				if (!strip) throw new Error("Missing strip");

				const measure = () =>
					Array.from(strip.querySelectorAll(".tab-item"), (tab) =>
						Math.round(tab.getBoundingClientRect().width),
					);
				const wide = measure();
				strip.style.width = "480px";
				const narrow = measure();
				strip.style.width = "320px";
				return {
					wide,
					narrow,
					crowded: measure(),
					scrolls: strip.scrollWidth > strip.clientWidth,
				};
			}),
	);

	expect(widths.wide).toEqual(Array(4).fill(widths.wide[0]));
	expect(widths.narrow).toEqual(Array(4).fill(widths.narrow[0]));
	expect(widths.crowded).toEqual(Array(4).fill(widths.crowded[0]));
	expect(widths.wide[0]).toBeGreaterThan(widths.narrow[0]);
	expect(widths.narrow[0]).toBeGreaterThan(widths.crowded[0]);
	expect(widths.scrolls).toBe(true);
});

test.for([
	{ kind: "ordinary", groups: [] },
	{ kind: "last grouped", groups: [{ ...work, members: ["first"] }] },
])(
	"keeps the next close under the pointer after closing the $kind tab until exit",
	async ({ groups }, context) => {
		const positions = await harness.inspectTabStrip(
			REPO,
			{ groups, blanks: ["first", "second", "third", "last"] },
			context,
			async (page) => {
				await page.emulateMedia({ reducedMotion: "no-preference" });
				try {
					return await page.evaluate(async () => {
						const strip = document.querySelector<HTMLElement>(".tab-bar");
						if (!strip) throw new Error("Missing strip");
						strip.style.width = "520px";

						const close = (id: string) => {
							const button = strip.querySelector<HTMLButtonElement>(
								`[data-id="${id}"] .tab-close button`,
							);
							if (!button) throw new Error(`Missing close on ${id}`);
							return button;
						};
						const left = (id: string) => close(id).getBoundingClientRect().left;
						const paint = () => new Promise(requestAnimationFrame);
						await paint();
						const start = left("first");
						close("first").dispatchEvent(
							new MouseEvent("click", { bubbles: true, detail: 1 }),
						);
						await paint();
						window.dispatchEvent(
							new KeyboardEvent("keydown", { key: "Shift" }),
						);
						await paint();
						const next = left("second");
						close("second").dispatchEvent(
							new MouseEvent("click", { bubbles: true, detail: 2 }),
						);
						await paint();
						const again = left("third");
						const width = () =>
							strip.querySelector(".tab-item")?.getBoundingClientRect().width ??
							0;
						const held = width();
						strip.dispatchEvent(new PointerEvent("pointerleave"));
						const motion = strip.getAnimations({ subtree: true });
						for (const animation of motion) {
							animation.pause();
							animation.currentTime =
								Number(animation.effect?.getTiming().duration) / 2;
						}
						await paint();
						const midway = width();
						const resumeAt = left("third");
						close("third").dispatchEvent(
							new MouseEvent("click", { bubbles: true, detail: 1 }),
						);
						await paint();
						for (const animation of motion) {
							if (animation.playState !== "idle") animation.finish();
						}
						await paint();
						const resumed = left("last");
						strip.dispatchEvent(new PointerEvent("pointerleave"));
						for (const animation of strip.getAnimations({ subtree: true }))
							animation.finish();
						await paint();

						return {
							start,
							next,
							again,
							held,
							midway,
							resumeAt,
							resumed,
							after: width(),
						};
					});
				} finally {
					await page.emulateMedia({ reducedMotion: null });
				}
			},
		);

		expect(positions.next).toBeCloseTo(positions.start, 0);
		expect(positions.again).toBeCloseTo(positions.start, 0);
		expect(positions.resumed).toBeCloseTo(positions.resumeAt, 0);
		expect(positions.midway).toBeGreaterThan(positions.held);
		expect(positions.after).toBeGreaterThan(positions.midway);
	},
);

test("keeps the scrolled end in place through a middle click on a background tab", async (context) => {
	const positions = await harness.inspectTabStrip(
		REPO,
		{ groups: [], blanks: Array.from({ length: 14 }, (_, i) => String(i)) },
		context,
		async (page) => {
			await page.emulateMedia({ reducedMotion: "no-preference" });
			try {
				return await page.evaluate(async () => {
					const strip = document.querySelector(".tab-bar");
					const tab = document.querySelector('[data-id="12"] [role="tab"]');
					const last = document.querySelector('[data-id="13"] [role="tab"]');
					if (!strip || !tab || !last) throw new Error("Missing end tabs");

					strip.scrollLeft = strip.scrollWidth;
					await new Promise(requestAnimationFrame);
					const start = tab.getBoundingClientRect().left;
					const scrolls = [strip.scrollLeft];
					tab.dispatchEvent(
						new MouseEvent("auxclick", { bubbles: true, button: 1 }),
					);
					await new Promise(requestAnimationFrame);
					const next = last.getBoundingClientRect().left;
					scrolls.push(strip.scrollLeft);
					strip.dispatchEvent(new PointerEvent("pointerleave"));
					const motion = strip.getAnimations({ subtree: true });
					for (const animation of motion) {
						animation.pause();
						animation.currentTime =
							Number(animation.effect?.getTiming().duration) / 2;
					}
					await new Promise(requestAnimationFrame);
					const midway = last.getBoundingClientRect().left;
					scrolls.push(strip.scrollLeft);
					for (const animation of motion) animation.finish();
					await new Promise(requestAnimationFrame);

					return {
						start,
						next,
						closed: !tab.isConnected,
						midway,
						after: last.getBoundingClientRect().left,
						lastVisible:
							last.getBoundingClientRect().right <=
							strip.getBoundingClientRect().right + 1,
						scrolls: [...scrolls, strip.scrollLeft],
					};
				});
			} finally {
				await page.emulateMedia({ reducedMotion: null });
			}
		},
	);

	expect(positions.closed).toBe(true);
	expect(positions.lastVisible, `measured ${JSON.stringify(positions)}`).toBe(
		true,
	);
	expect(positions.midway).toBeGreaterThan(positions.next);
	expect(positions.midway).toBeLessThan(positions.after);
	expect(positions.next).toBeCloseTo(positions.start, 0);
});

test("fits the expanded group on keyboard activation without a pointer exit", async (context) => {
	const members = ["a", "b", "c"];
	const fits = await harness.inspectTabStrip(
		REPO,
		{ groups: [{ ...work, folded: true, members }], blanks: members },
		context,
		(page) =>
			page.evaluate(async () => {
				const strip = document.querySelector<HTMLElement>(".tab-bar");
				const chip = strip?.querySelector<HTMLButtonElement>("[aria-expanded]");
				if (!strip || !chip) throw new Error("Missing group");
				strip.style.width = "580px";
				chip.focus();
				chip.click();
				await new Promise(requestAnimationFrame);
				await Promise.allSettled(
					strip.getAnimations({ subtree: true }).map((a) => a.finished),
				);

				return (
					strip.querySelectorAll(".tab-item").length === 4 &&
					strip.scrollWidth === strip.clientWidth
				);
			}),
	);
	expect(fits).toBe(true);
});

test("keeps the new tab button in place when closing the last blank repeatedly", async (context) => {
	const positions = await harness.inspectTabStrip(
		REPO,
		{ groups: [] },
		context,
		(page) =>
			page.evaluate(async () => {
				const strip = document.querySelector(".tab-bar");
				if (!strip) throw new Error("Missing strip");
				const close = async () => {
					const button = strip.querySelector(".tab-close button");
					if (!button) throw new Error("Missing close");

					button.dispatchEvent(
						new MouseEvent("click", { bubbles: true, detail: 1 }),
					);
					await new Promise(requestAnimationFrame);
					return strip.getBoundingClientRect().right;
				};

				return [await close(), await close(), await close()];
			}),
	);
	expect(positions).toEqual(Array(3).fill(positions[0]));
});

test("uses spare space beside a short folder to show the full repository name", async (context) => {
	const copies = ["apps/notifications-ui", "ops/notifications-ui"];

	const fits = await harness.inspectTabStrip(
		REPO,
		{ groups: [], copies },
		context,
		(page) =>
			page.evaluate(() => {
				const label = document.querySelector(".qualified .tab-text");
				if (!label) throw new Error("Missing repository name");

				return label.scrollWidth <= label.clientWidth;
			}),
	);

	expect(fits).toBe(true);
});

test.for([false, true])(
	"resizes neighboring tabs during the group motion and stays still on exit (folded=%s)",
	async (folded, context) => {
		const members = ["one", "two", "three"];
		const result = await harness.inspectTabStrip(
			REPO,
			{
				groups: [{ ...work, members, folded }],
				blanks: ["before", ...members, "after", "last"],
			},
			context,
			async (page) => {
				await page.emulateMedia({ reducedMotion: "no-preference" });
				try {
					await page.locator(".tab-bar").evaluate((strip) => {
						strip.style.width = "680px";
					});
					const after = page.locator('[data-id="after"]');
					const motion = await after.evaluate(
						measureGroupToggle,
						members.length,
					);
					const released = await after.evaluate(async (tab) => {
						tab
							.closest(".tab-bar")
							?.dispatchEvent(new PointerEvent("pointerleave"));
						await new Promise(requestAnimationFrame);
						return tab.getBoundingClientRect().left;
					});

					return { ...motion, released };
				} finally {
					await page.emulateMedia({ reducedMotion: null });
				}
			},
		);

		expect(result.pressed).toBeCloseTo(result.midway, 0);
		expect(result.released).toBeCloseTo(result.end, 0);
		const widths = result.samples.map((sample) => sample.neighborWidth);
		const small = Math.min(
			result.initialNeighborWidth,
			result.settledNeighborWidth,
		);
		const large = Math.max(
			result.initialNeighborWidth,
			result.settledNeighborWidth,
		);
		expect(widths.some((width) => width > small + 1 && width < large - 1)).toBe(
			true,
		);
		expect(large).toBeLessThanOrEqual(160);
	},
);

test("keeps the end of a long name visible when using a middle ellipsis", async (context) => {
	const copies = ["WWWWWarehouse-WWWWWWW"];

	const clipped = await harness.inspectTabStrip(
		REPO,
		{ groups: [], copies },
		context,
		(page) =>
			page.evaluate(() => {
				const end = document.querySelector(".suffix");
				if (!end) throw new Error("Missing repository ending");

				const range = document.createRange();
				range.selectNodeContents(end);

				return (
					range.getBoundingClientRect().right >
					end.getBoundingClientRect().right + 1
				);
			}),
	);

	expect(clipped).toBe(false);
});

test.for(["no-preference", "reduce"] as const)(
	"opens a new tab with motion set to %s",
	async (reducedMotion, context) => {
		const widths = await harness.inspectTabStrip(
			REPO,
			{ groups: [] },
			context,
			async (page) => {
				await page.emulateMedia({ reducedMotion });
				try {
					return await page.evaluate(async () => {
						const strip = document.querySelector(".tab-bar");
						const add = document.querySelector<HTMLButtonElement>(
							'[aria-label="New tab"]',
						);
						if (!strip || !add) throw new Error("Missing new tab button");

						const started = matchMedia("(prefers-reduced-motion: reduce)")
							.matches
							? new Promise(requestAnimationFrame)
							: new Promise<void>((resolve) => {
									strip.addEventListener(
										"introstart",
										() => queueMicrotask(resolve),
										{ capture: true, once: true },
									);
								});
						add.click();
						await started;
						const tab = strip.querySelectorAll(".tab-item")[1];
						const animations = strip.getAnimations({ subtree: true });
						for (const animation of animations) {
							animation.pause();
							animation.currentTime =
								Number(animation.effect?.getTiming().duration) / 2;
						}
						await new Promise(requestAnimationFrame);
						const midway = tab.getBoundingClientRect().width;
						for (const animation of animations) animation.finish();
						await new Promise(requestAnimationFrame);
						return { midway, end: tab.getBoundingClientRect().width };
					});
				} finally {
					await page.emulateMedia({ reducedMotion: null });
				}
			},
		);

		expect(widths.midway).toBeGreaterThan(0);
		expect(widths.midway < widths.end).toBe(reducedMotion === "no-preference");
	},
);
