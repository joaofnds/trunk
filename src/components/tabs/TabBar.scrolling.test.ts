import { fireEvent, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { FakeIntersectionObserver } from "../../__tests__/helpers/fake-intersection-observer.js";
import { reportWidthOf } from "../../__tests__/helpers/fake-resize-observer.js";
import {
	restoreLayout,
	setLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { nextFrame } from "../../__tests__/helpers/next-frame.js";
import {
	aTab,
	closeOf,
	itemOf,
	ShownTabStrip,
} from "../../__tests__/helpers/shown-tab-strip.js";
import { trackScrollActivity } from "../../lib/scroll/scrollbar-activity.js";
import { THUMB_CLASS } from "../../lib/scroll/scrollbar-thumb.js";
import TabBar from "./TabBar.svelte";

const tabs = [aTab("trunk"), aTab("other")];

function isTheStrip(element: Element): boolean {
	return element.getAttribute("role") === "tablist";
}

async function scrolledTo(shown: Record<string, number>): Promise<void> {
	for (const [name, ratio] of Object.entries(shown))
		FakeIntersectionObserver.reveal(itemOf(name), ratio);
	await tick();
}

describe(TabBar, () => {
	describe("scrolling the strip", () => {
		it.each([
			{ deltaX: 0, deltaY: 40 },
			{ deltaX: 20, deltaY: -40 },
			{ deltaX: 40, deltaY: 0 },
		])(
			"leaves a wheel turn of ($deltaX, $deltaY) to the webview",
			async (delta) => {
				const { list } = await ShownTabStrip.show({ tabs });
				list.scrollLeft = 100;

				const webviewScroll = await fireEvent.wheel(list, delta);

				expect(webviewScroll).toBe(true);
				expect(list.scrollLeft).toBe(100);
			},
		);

		it("paints no scrollbar thumb over the tabs", async () => {
			onTestFinished(trackScrollActivity(new FakeScheduler()));
			const { list } = await ShownTabStrip.show({ tabs });
			Object.defineProperty(list, "scrollWidth", { value: 1000 });
			Object.defineProperty(list, "clientWidth", { value: 200 });

			await fireEvent.scroll(list, { target: { scrollLeft: 100 } });

			expect(document.querySelector(`.${THUMB_CLASS}`)).toBeNull();
		});

		it("keeps its place between two wide tabs when neither fits", async () => {
			stubLayout({ width: 200 });
			onTestFinished(restoreLayout);
			const { list } = await ShownTabStrip.show({ tabs });
			setLayout(itemOf("trunk").parentElement as HTMLElement, { left: -100 });
			setLayout(itemOf("other").parentElement as HTMLElement, { left: 100 });
			await scrolledTo({ trunk: 0.9, other: 0.1 });

			await fireEvent.scroll(list, { target: { scrollLeft: 100 } });
			await scrolledTo({ trunk: 0.5, other: 0.5 });
			await nextFrame();

			expect(list.scrollLeft).toBe(100);
		});
	});

	describe("a tab cut by the strip's edge", () => {
		it("stays visible without its close", async () => {
			await ShownTabStrip.show({ tabs });

			await scrolledTo({ other: 0.99 });

			expect(itemOf("other")).toBeVisible();
			expect(within(itemOf("other")).queryByRole("button")).toBeNull();
		});

		it("gets its close back once it scrolls whole", async () => {
			await ShownTabStrip.show({ tabs });
			await scrolledTo({ other: 0.4 });

			await scrolledTo({ other: 1 });

			expect(closeOf("other")).toBeInTheDocument();
		});

		it.each([
			{ end: "last", shown: { trunk: 1, other: 0.4 }, fade: "fade-end" },
			{ end: "first", shown: { trunk: 0.4, other: 1 }, fade: "fade-start" },
		])("fades only the strip's $end end", async ({ shown, fade }) => {
			const { list } = await ShownTabStrip.show({ tabs });

			await scrolledTo(shown);

			const fades = [...list.classList].filter((name) =>
				name.startsWith("fade-"),
			);
			expect(fades).toEqual([fade]);
		});
	});

	it("keeps only the new-tab action beside an overflowing strip", async () => {
		reportWidthOf(isTheStrip, 180);
		const { list } = await ShownTabStrip.show({ tabs });
		Object.defineProperty(list, "clientWidth", { value: 180 });
		Object.defineProperty(list, "scrollWidth", { value: 240 });
		await nextFrame();

		const beside = screen
			.getAllByRole("button")
			.filter((button) => !list.contains(button));

		expect(beside).toEqual([screen.getByRole("button", { name: "New tab" })]);
	});

	describe("bringing the selected tab into view", () => {
		it("follows the selection to another tab", async () => {
			const strip = await ShownTabStrip.show({ tabs });

			const revealed = await strip.revealedBy(() =>
				strip.given({ activeTabId: "other" }),
			);

			expect(revealed).toEqual([itemOf("other")]);
		});

		it("follows the selection after a close that was refused", async () => {
			stubLayout({ width: 140 });
			onTestFinished(restoreLayout);
			const strip = await ShownTabStrip.show({ tabs });
			await fireEvent.click(closeOf("other"), { detail: 1 });

			const revealed = await strip.revealedBy(() =>
				strip.given({ activeTabId: "other" }),
			);

			expect(revealed).toEqual([itemOf("other")]);
		});

		it("follows the strip as it narrows", async () => {
			const width = reportWidthOf(isTheStrip, 600);
			const strip = await ShownTabStrip.show({ tabs, activeTabId: "other" });

			const revealed = await strip.revealedBy(() => width.resize(300));

			expect(revealed).toEqual([itemOf("other")]);
		});

		it("follows the tab as it widens", async () => {
			const width = reportWidthOf(
				(element) => element.matches(".tab-item.active"),
				80,
			);
			const strip = await ShownTabStrip.show({ tabs, activeTabId: "other" });

			const revealed = await strip.revealedBy(() => width.resize(140));

			expect(revealed).toEqual([itemOf("other")]);
		});
	});
});
