import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	aTab,
	chipOf,
	ShownTabStrip,
	tabNamed,
} from "../../__tests__/helpers/shown-tab-strip.js";
import { writeIn } from "../../__tests__/helpers/write-in.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import TabBar from "./TabBar.svelte";

const tabs = ["trunk", "atlas", "web", "dotfiles"].map((name) => aTab(name));

const work: TabGroup = {
	id: "work",
	name: "work",
	color: 3,
	folded: false,
	members: ["atlas", "web"],
};

/** The strip's tabs and chips in the order it draws them. */
function labelsIn({ list }: ShownTabStrip): string[] {
	const items = list.querySelectorAll<HTMLElement>(
		'[role="tab"], button[aria-expanded]',
	);
	return Array.from(items).map(
		(item) => item.getAttribute("aria-label") ?? item.textContent?.trim() ?? "",
	);
}

/** The color of the group a tab or chip sits in, or nothing outside one. */
function laneOf(element: HTMLElement): string | undefined {
	return element
		.closest<HTMLElement>(".strip-slot")
		?.style.getPropertyValue("--lane");
}

function showGroup(group: TabGroup, editing: string | null = null) {
	return ShownTabStrip.show({ tabs, groups: [group], editing });
}

describe(TabBar, () => {
	describe("with a tab group", () => {
		it("heads the group's tabs with its chip", async () => {
			const strip = await showGroup(work);

			expect(labelsIn(strip)).toEqual([
				"trunk",
				"work, 2 tabs",
				"atlas",
				"web",
				"dotfiles",
			]);
		});

		it("says the chip's group is open", async () => {
			await showGroup(work);

			expect(chipOf("work")).toHaveAttribute("aria-expanded", "true");
		});

		it("asks to fold the group on a click of its chip", async () => {
			const strip = await showGroup(work);

			await fireEvent.click(chipOf("work"));

			expect(strip.folded).toEqual(["work"]);
		});

		it("draws each place in the group in the group's color", async () => {
			await showGroup(work);

			expect(laneOf(chipOf("work"))).toBe("var(--lane-3)");
			expect(laneOf(tabNamed("web"))).toBe("var(--lane-3)");
		});

		it("leaves a tab outside every group uncolored", async () => {
			await showGroup(work);

			expect(laneOf(tabNamed("trunk"))).toBe("");
		});

		describe("its editor", () => {
			function editor(): HTMLElement | null {
				return screen.queryByRole("dialog", { name: "Edit group" });
			}

			it("opens on a right-click of the chip", async () => {
				await showGroup(work);

				await fireEvent.contextMenu(chipOf("work"));

				expect(editor()).not.toBeNull();
			});

			it("opens for the group the strip is told to edit", async () => {
				await showGroup(work, "work");

				expect(editor()).not.toBeNull();
			});

			it("stays shut until asked", async () => {
				await showGroup(work);

				expect(editor()).toBeNull();
			});

			it("renames the group", async () => {
				const strip = await showGroup(work, "work");

				await writeIn("Group name", "web");

				expect(strip.arranged.map(({ groups }) => groups)).toEqual([
					[{ ...work, name: "web" }],
				]);
			});

			it("recolors the group", async () => {
				const strip = await showGroup(work, "work");

				await press("Green");

				expect(strip.arranged.map(({ groups }) => groups)).toEqual([
					[{ ...work, color: 4 }],
				]);
			});

			it.each([
				{ button: "Move Left", to: ["atlas", "web", "trunk", "dotfiles"] },
				{ button: "Move Right", to: ["trunk", "dotfiles", "atlas", "web"] },
			])(
				"takes the group one place over on $button and stays open",
				async ({ button, to }) => {
					const strip = await showGroup(work, "work");

					await press(button);

					expect(strip.arrangedOrders).toEqual([to]);
					expect(strip.arranged[0].groups).toEqual([work]);
					expect(editor()).not.toBeNull();
				},
			);

			it("offers only the moves the group can make", async () => {
				await showGroup({ ...work, members: ["trunk", "atlas"] }, "work");

				expect(
					screen.getByRole("button", { name: "Move Left" }),
				).toHaveAttribute("aria-disabled", "true");
				expect(
					screen.getByRole("button", { name: "Move Right" }),
				).toHaveAttribute("aria-disabled", "false");
			});

			it("asks to ungroup the group", async () => {
				const strip = await showGroup(work, "work");

				await press("Ungroup");

				expect(strip.ungrouped).toEqual(["work"]);
			});

			it("shuts on Ungroup", async () => {
				await showGroup(work, "work");

				await press("Ungroup");

				expect(editor()).toBeNull();
			});

			it("hands the focus to the selected tab on Ungroup", async () => {
				await showGroup(work, "work");

				await press("Ungroup");

				expect(tabNamed("trunk")).toHaveFocus();
			});

			it("shuts on Escape", async () => {
				await showGroup(work, "work");

				await fireEvent.keyDown(window, { key: "Escape" });

				expect(editor()).toBeNull();
			});
		});

		it.each([
			{ edge: "first", name: "atlas", key: "ArrowLeft", stays: "web" },
			{ edge: "last", name: "web", key: "ArrowRight", stays: "atlas" },
		])(
			"takes the group's $edge tab out of it in place on Cmd+Shift+$key",
			async ({ name, key, stays }) => {
				const strip = await showGroup(work);
				tabNamed(name).focus();

				await fireEvent.keyDown(tabNamed(name), {
					key,
					metaKey: true,
					shiftKey: true,
				});

				expect(
					strip.arranged.map(({ tabs, groups }) => ({
						tabs: tabs.map(({ id }) => id),
						groups,
					})),
				).toEqual([
					{
						tabs: ["trunk", "atlas", "web", "dotfiles"],
						groups: [{ ...work, members: [stays] }],
					},
				]);
			},
		);

		describe("when the group is folded", () => {
			const folded = { ...work, folded: true };

			it("shows its chip in place of its tabs", async () => {
				const strip = await showGroup(folded);

				expect(labelsIn(strip)).toEqual(["trunk", "work, 2 tabs", "dotfiles"]);
			});

			it("keeps the count in the tooltip and accessible name only", async () => {
				await showGroup(folded);

				const chip = chipOf("work");
				expect(chip).toHaveTextContent(/^work$/);
				expect(chip).toHaveAttribute("title", "Expand work, 2 tabs");
				expect(chip).toHaveAccessibleName("work, 2 tabs");
			});

			it("says the chip's group is folded", async () => {
				await showGroup(folded);

				expect(chipOf("work")).toHaveAttribute("aria-expanded", "false");
			});
		});

		describe("when the group has no name", () => {
			const unnamed = { ...work, name: "", members: ["atlas"] };

			it("names its chip for an unnamed group of so many tabs", async () => {
				await showGroup(unnamed);

				expect(chipOf("Unnamed group")).toHaveAccessibleName(
					"Unnamed group, 1 tab",
				);
			});

			it("gives the chip a label even without a name", async () => {
				await showGroup(unnamed);

				expect(chipOf("Unnamed group")).toHaveTextContent(/^Unnamed group$/);
			});
		});
	});
});
