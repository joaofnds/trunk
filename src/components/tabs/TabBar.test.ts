import { screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { onceChosen, wideSpans } from "../../__tests__/helpers/font-layout.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	closeOf,
	itemOf,
	tabNamed,
	tabTexts,
} from "../../__tests__/helpers/tab-strip-parts.js";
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

	it.each([
		{
			source: "its repository's path",
			tab: aTab("lone", { repoPath: "/path/to/lone" }),
			name: "lone",
			title: "/path/to/lone",
		},
		{
			source: "its name where it has no repository",
			tab: aTab("orphan", { repoPath: null }),
			name: "orphan",
			title: "orphan",
		},
		{
			source: '"New Tab" where it has neither',
			tab: aTab("", { repoPath: null }),
			name: "New Tab",
			title: "New Tab",
		},
	])("titles a tab with $source", async ({ tab, name, title }) => {
		await ShownTabStrip.show({ tabs: [tab] });

		expect(tabNamed(name)).toHaveAttribute("data-tooltip", title);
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
