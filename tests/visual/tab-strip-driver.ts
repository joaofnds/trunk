import type { JSHandle, Locator, Page } from "playwright";
import type { TabGroup } from "../../src/lib/tabs/tab-strip.js";
import { ONE_COMMIT } from "../app/drivers/one-commit.js";
import type { RestoredWindow } from "./app-page.js";
import { type Clip, captureColorLine } from "./color-line.js";
import { leftOf, type Point } from "./measure-element.js";
import "./page/bindings.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";

interface TabStripView extends Omit<RestoredWindow, "prefs"> {
	readonly groups?: readonly TabGroup[];
}

export function tabStrip({
	groups = [],
	...tabs
}: TabStripView): Scene<TabStripDriver> {
	return async (app, signal) => {
		await app.openRepository(ONE_COMMIT, signal, {
			prefs: { tab_groups: { groups } },
			...tabs,
		});

		return new TabStripDriver(app.page, signal);
	};
}

export interface Place {
	readonly id: string;
	readonly inGroup: boolean;
	readonly left: number;
	readonly right: number;
	readonly bottom: number;
}

export class TabStripDriver {
	readonly header: Locator;
	readonly strip: Locator;
	readonly selectedTab: Locator;
	readonly groupHead: Locator;
	readonly newTab: Locator;
	readonly railPreview: Locator;
	readonly groupName: Locator;
	readonly groupEditor: Locator;
	readonly moveRight: Locator;

	constructor(
		private readonly page: Page,
		private readonly signal: AbortSignal,
	) {
		this.header = page.getByRole("banner");
		this.strip = page.getByRole("tablist", { name: "Repository tabs" });
		this.selectedTab = this.strip.getByRole("tab", { selected: true });
		this.groupHead = this.strip.locator('[data-kind="chip"]');
		this.newTab = page.getByRole("button", { name: "New tab", exact: true });
		this.railPreview = page.getByTestId("group-rail-preview");
		this.groupName = page.getByRole("textbox", { name: "Group name" });
		this.groupEditor = page.getByRole("dialog", { name: "Edit group" });
		this.moveRight = page.getByRole("button", { name: "Move Right" });
	}

	/** The title bar's buttons outside the strip, in the order they stand. */
	titleBarButtons() {
		return this.header.getByRole("button").evaluateAll((buttons) =>
			buttons
				.filter((button) => button.closest('[role="tablist"]') === null)
				.map((button) => {
					const { left, right } = button.getBoundingClientRect();
					return { name: button.ariaLabel, left, right };
				}),
		);
	}

	slot(id: string): Locator {
		return this.strip.locator(`[data-id="${id}"]`);
	}

	tab(id: string): Locator {
		return this.slot(id).getByRole("tab");
	}

	chip(group: string): Locator {
		return this.strip.getByRole("button", { name: new RegExp(`^${group},`) });
	}

	useMotion(reducedMotion: "reduce" | "no-preference"): Promise<void> {
		return this.page.emulateMedia({ reducedMotion });
	}

	async resizeWindow(width: number): Promise<void> {
		const viewport = this.page.viewportSize();
		if (!viewport) throw new Error("The strip needs a viewport.");

		await this.page.setViewportSize({ ...viewport, width });
	}

	async resizeStrip(width: number): Promise<void> {
		await this.strip.evaluate((strip, width) => {
			strip.style.width = `${width}px`;
		}, width);
		await this.nextFrame();
	}

	async widenTab(tab: string, width: number): Promise<void> {
		await this.page.addStyleTag({
			content: `[data-id="${tab}"] { min-width: ${width}px; }`,
		});
	}

	async order(): Promise<string[]> {
		const places = await this.places();
		return places.map(({ id }) => id);
	}

	async groupedTabs(): Promise<string[]> {
		const places = await this.places();
		return places.filter(({ inGroup }) => inGroup).map(({ id }) => id);
	}

	async places(): Promise<Place[]> {
		const places = await this.strip
			.locator("[data-slot-key]")
			.evaluateAll((slots) =>
				slots.map((slot) => {
					const { left, right, bottom } = slot.getBoundingClientRect();
					return {
						id: slot.getAttribute("data-id") ?? "",
						inGroup: slot.matches('[data-group][data-kind="tab"]'),
						left,
						right,
						bottom,
					};
				}),
			);

		return places.sort((a, b) => a.left - b.left);
	}

	async rename(group: string, name: string): Promise<void> {
		await this.openGroupEditor(group);
		await this.groupName.fill(name);
		await this.settle();
	}

	openGroupEditor(group: string): Promise<void> {
		return this.chip(group).click({ button: "right" });
	}

	async ungroup(group: string): Promise<void> {
		await this.openGroupEditor(group);
		await this.page
			.getByRole("button", { name: "Ungroup", exact: true })
			.click();
	}

	press(key: string): Promise<void> {
		return this.page.keyboard.press(key);
	}

	async holdKey(key: string): Promise<void> {
		await this.page.keyboard.down(key);
		await this.page.keyboard.down(key);
		await this.page.keyboard.up(key);
	}

	/** Presses the pointer at `from`, runs `act`, lets go and waits for the strip
	 *  to come to rest. A slot still sliding out of the way is drawn over the one
	 *  that was dropped, so an order read before that can name them either way. */
	async whilePressed(from: Point, act: () => Promise<void>): Promise<void> {
		await this.movePointer(from);
		await this.page.mouse.down();
		try {
			await act();
		} finally {
			await this.page.mouse.up();
		}
		await this.settle();
	}

	/** Reports no pressed buttons to the strip until the pointer is let go, as some
	 *  webviews do. The gesture stays real, so WebKit grants its capture. */
	async reportNoButtonsUntilRelease(): Promise<void> {
		await this.strip.evaluate((strip) => {
			const listening = new AbortController();
			strip.addEventListener(
				"pointermove",
				(event) => Object.defineProperty(event, "buttons", { value: 0 }),
				{ capture: true, signal: listening.signal },
			);
			strip.addEventListener("pointerup", () => listening.abort(), {
				capture: true,
				once: true,
			});
		});
	}

	movePointer({ x, y }: Point): Promise<void> {
		return this.page.mouse.move(x, y);
	}

	/** Clicks the close button of `tab` where it stands, as the `clicks`th click of a
	 *  run, and draws the result. The pointer is never moved over the strip. */
	async clickClose(tab: string, clicks = 1): Promise<void> {
		await this.closeButton(tab).dispatchEvent("click", {
			bubbles: true,
			detail: clicks,
		});
		await this.nextFrame();
	}

	async middleClick(tab: string): Promise<void> {
		await this.tab(tab).dispatchEvent("auxclick", { bubbles: true, button: 1 });
		await this.nextFrame();
	}

	closeButtonLeft(tab: string): Promise<number> {
		return leftOf(this.closeButton(tab));
	}

	visibleCloses(): Promise<number> {
		return this.strip
			.locator("[data-tab-close]")
			.evaluateAll(
				(buttons) =>
					buttons.filter((button) =>
						button.checkVisibility({ opacityProperty: true }),
					).length,
			);
	}

	private closeButton(tab: string): Locator {
		return this.slot(tab).locator("[data-tab-close] button");
	}

	async leaveAndHoldHalfway(): Promise<HeldMotion> {
		const motion = await this.strip.evaluateHandle((strip) => {
			strip.dispatchEvent(new PointerEvent("pointerleave"));
			const motions = strip.getAnimations({ subtree: true });
			for (const motion of motions) {
				motion.pause();
				motion.currentTime = Number(motion.effect?.getTiming().duration) / 2;
			}
			return motions;
		});
		await this.nextFrame();

		return new HeldMotion(motion, () => this.nextFrame());
	}

	async leave(): Promise<void> {
		await this.strip.dispatchEvent("pointerleave");
		await this.nextFrame();
	}

	measureToggle(neighbor: Locator, movingTabs: number) {
		return neighbor.evaluate(
			(element, movingTabs) =>
				window.__trunkGroupToggle.measure(element, movingTabs),
			movingTabs,
		);
	}

	/** Folds `group` at once. The strip opens a group that holds the selected tab
	 *  when it loads, so a test cannot start with one folded. */
	async fold(group: string): Promise<void> {
		await this.useMotion("reduce");
		await this.chip(group).click();
		await this.settle();
	}

	toggleAndHoldHalfway(group: string, movingTabs: number): Promise<void> {
		return this.clickAndHoldTabs(this.chip(group), movingTabs);
	}

	async openTabAndHoldHalfway(): Promise<string> {
		return this.idOfTabAddedBy(() => this.clickAndHoldTabs(this.newTab, 1));
	}

	async openTab(): Promise<string> {
		return this.idOfTabAddedBy(async () => {
			await this.newTab.click();
			await this.nextFrame();
		});
	}

	private async idOfTabAddedBy(add: () => Promise<void>): Promise<string> {
		const before = await this.order();
		await add();
		const after = await this.order();
		const added = after.find((id) => !before.includes(id));
		if (added === undefined) throw new Error("No tab was added to the strip.");

		return added;
	}

	private clickAndHoldTabs(button: Locator, movingTabs: number): Promise<void> {
		return button.evaluate(
			(button, movingTabs) =>
				window.__trunkGroupToggle.clickAndHoldTabs(button, movingTabs),
			movingTabs,
		);
	}

	resumeMotionAtNextPress(): Promise<void> {
		return this.strip.evaluate((strip) => {
			const resume = () => {
				for (const motion of strip.getAnimations({ subtree: true })) {
					motion.play();
				}
			};
			window.addEventListener("pointerdown", resume, {
				capture: true,
				once: true,
			});
		});
	}

	finishMotionOf(tab: string): Promise<void> {
		return this.slot(tab).evaluate((slot) => {
			for (const motion of slot.getAnimations()) motion.finish();
		});
	}

	async settle(): Promise<void> {
		await painted(this.page);
		await this.strip.evaluate(async (strip) => {
			await Promise.allSettled(
				strip
					.getAnimations({ subtree: true })
					.filter(({ playState }) => playState === "running")
					.map(({ finished }) => finished),
			);
		});
	}

	async nextFrame(): Promise<void> {
		await this.page.evaluate(() => new Promise(requestAnimationFrame));
	}

	colors(line: Clip): Promise<string[]> {
		return captureColorLine(this.page, line, this.signal);
	}

	async tabWidths(): Promise<number[]> {
		return this.strip
			.locator("[data-tab-id]")
			.evaluateAll((tabs) =>
				tabs.map((tab) => Math.round(tab.getBoundingClientRect().width)),
			);
	}

	scroll(): Promise<{ at: number; limit: number }> {
		return this.strip.evaluate((strip) => ({
			at: strip.scrollLeft,
			limit: strip.scrollWidth - strip.clientWidth,
		}));
	}

	async scrolledTo(): Promise<number> {
		const scroll = await this.scroll();
		return scroll.at;
	}

	async scrollLimit(): Promise<number> {
		const scroll = await this.scroll();
		return scroll.limit;
	}

	async scrollToStart(item: Locator, gap: number): Promise<void> {
		await item.evaluate((item, gap) => {
			const strip = item.closest('[role="tablist"]');
			if (!strip) throw new Error("The item must be in the tab strip.");

			strip.scrollLeft +=
				item.getBoundingClientRect().left -
				strip.getBoundingClientRect().left -
				gap;
		}, gap);
		await this.nextFrame();
	}

	async scrollToEnd(): Promise<void> {
		await this.strip.evaluate((strip) => {
			strip.scrollLeft = strip.scrollWidth;
		});
		await this.nextFrame();
	}

	isWhole(item: Locator): Promise<boolean> {
		return item.evaluate((item) => {
			const strip = item.closest('[role="tablist"]')?.getBoundingClientRect();
			const { left, right } = item.getBoundingClientRect();
			return strip !== undefined && left >= strip.left && right <= strip.right;
		});
	}
}

class HeldMotion {
	constructor(
		private readonly motions: JSHandle<readonly Animation[]>,
		private readonly nextFrame: () => Promise<void>,
	) {}

	async finish(): Promise<void> {
		await this.motions.evaluate((motions) => {
			for (const motion of motions) {
				if (motion.playState !== "idle") motion.finish();
			}
		});
		await this.nextFrame();
	}
}
