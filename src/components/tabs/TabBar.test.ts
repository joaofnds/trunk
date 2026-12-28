import { screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	onceChosen,
	onceZoomed,
	wideSpans,
} from "../../__tests__/helpers/font-layout.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import { zoomPageTo } from "../../__tests__/helpers/page-zoom.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	closeOf,
	itemOf,
	tabNamed,
	tabTexts,
} from "../../__tests__/helpers/tab-strip-parts.js";
import { dividedTabs } from "../../__tests__/helpers/tabs/divided-tabs.js";
import {
	aTab,
	ShownTabStrip,
} from "../../__tests__/helpers/tabs/shown-tab-strip.js";
import TabBar from "./TabBar.svelte";

const tabs = [aTab("trunk"), aTab("other")];

describe(TabBar, () => {
	it("draws a tab for each repository, the open one selected", async () => {
		await ShownTabStrip.show({ tabs });

		expect(tabTexts()).toEqual(["trunk", "other"]);
		expect(screen.getByRole("tab", { selected: true })).toBe(tabNamed("trunk"));
	});

	it("frames the open repository's tab alone", async () => {
		await ShownTabStrip.show({ tabs });

		expect(itemOf("trunk")).toHaveClass("active");
		expect(itemOf("other")).not.toHaveClass("active");
	});

	it("divides two tabs side by side, neither of them open nor a group's chip between", async () => {
		await ShownTabStrip.show({
			tabs: ["a", "b", "open", "c", "d", "e"].map((name) => aTab(name)),
			activeTabId: "open",
			groups: [{ id: "g", name: "", color: 0, folded: false, members: ["d"] }],
		});

		expect(tabTexts()).toEqual(["a", "b", "open", "c", "d", "e"]);
		expect(dividedTabs()).toEqual(["b", "e"]);
	});

	it("dots the tab with uncommitted changes in the place its close takes", async () => {
		const { list } = await ShownTabStrip.show({
			tabs,
			isDirty: (id) => id === "other",
		});

		const dots = within(list).getAllByTestId("dirty-dot");

		expect(dots.map((dot) => dot.parentElement)).toEqual([
			closeOf("other").closest("[data-tab-close]")?.parentElement,
		]);
	});

	it("says a tab's repository has uncommitted changes, by name and under the pointer", async () => {
		await ShownTabStrip.show({ tabs, isDirty: (id) => id === "other" });

		const [clean, changed] = screen.getAllByRole("tab");
		expect(clean).toHaveAccessibleName("trunk");
		expect(clean).toHaveAttribute("data-tooltip", tabs[0].repoPath);
		expect(changed).toHaveAccessibleName("other, uncommitted changes");
		expect(changed).toHaveAttribute(
			"data-tooltip",
			`${tabs[1].repoPath}\nUncommitted changes`,
		);
	});

	it("keeps each close beside its tab, not inside it", async () => {
		await ShownTabStrip.show({ tabs });

		expect(tabNamed("other")).not.toContainElement(closeOf("other"));
	});

	it("draws the close and new-tab controls as ghost icon buttons", async () => {
		await ShownTabStrip.show({ tabs });

		expect(closeOf("trunk")).toHaveClass("w-control-xs", "bg-transparent");
		expect(screen.getByRole("button", { name: "New tab" })).toHaveClass(
			"w-control",
			"bg-transparent",
		);
	});

	it("gives its tabs room for their names once the interface font widens", async () => {
		stubLayout({
			width: 100,
			measure: onceChosen("interface", wideSpans(200)),
		});
		const { list } = await ShownTabStrip.show({ tabs });

		await drawPageIn({ interface: "Wide" });

		expect(list.style.getPropertyValue("--tab-label-width")).toBe("201px");
	});

	it("gives its tabs room for their names once the zoom draws them wider", async () => {
		stubLayout({ width: 100, measure: onceZoomed(wideSpans(200)) });
		const { list } = await ShownTabStrip.show({ tabs });

		await zoomPageTo(0.8);

		expect(list.style.getPropertyValue("--tab-label-width")).toBe("201px");
	});

	it("leaves a new tab without a tooltip, which could only repeat its name", async () => {
		await ShownTabStrip.show({ tabs: [aTab("New Tab", { repoPath: null })] });

		expect(tooltipOver(tabNamed("New Tab"))).toBeNull();
	});

	describe("the new-tab button", () => {
		it("opens a new tab", async () => {
			const strip = await ShownTabStrip.show({ tabs });

			await press("New tab");

			expect(strip.newTabs).toBe(1);
		});

		it("stays outside the list of tabs", async () => {
			const { list } = await ShownTabStrip.show({ tabs });

			expect(
				within(list).queryByRole("button", { name: "New tab" }),
			).toBeNull();
		});
	});
});
