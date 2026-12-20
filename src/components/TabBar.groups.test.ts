import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { TabGroup, TabStrip } from "../lib/tab-groups.js";
import type { TabInfo } from "../lib/tab-types.js";
import TabBar from "./TabBar.svelte";
import "../__tests__/helpers/tauri-mock";

function tab(name: string): TabInfo {
	return { id: name, repoPath: null, repoName: name, dirty: false };
}

const trunk = tab("trunk");
const atlas = tab("atlas");
const web = tab("web");
const dotfiles = tab("dotfiles");

const work: TabGroup = {
	id: "work",
	name: "work",
	color: 3,
	folded: false,
	members: [atlas.id, web.id],
};

interface Calls {
	folded: string[];
	arranged: TabStrip<TabInfo>[];
	ungrouped: string[];
}

function renderStrip(
	groups: readonly TabGroup[],
	activeTabId = trunk.id,
	editing: string | null = null,
) {
	const calls: Calls = { folded: [], arranged: [], ungrouped: [] };
	render(TabBar, {
		props: {
			tabs: [trunk, atlas, web, dotfiles],
			groups,
			closed: [],
			activeTabId,
			editing,
			onactivate: () => {},
			onclose: () => {},
			onnew: () => {},
			oncontextmenu: () => {},
			onauxclose: () => {},
			onarrange: (strip) => calls.arranged.push(strip),
			machines: [],
			onungroup: (id) => calls.ungrouped.push(id),
			onfold: (id) => calls.folded.push(id),
			onclosegroup: () => {},
			onreopen: () => {},
			onclosedmenu: () => {},
		},
	});
	return calls;
}

/** The strip's tabs and chips in the order it draws them. */
function stripLabels(): string[] {
	const list = screen.getByRole("tablist", { name: "Repository tabs" });
	const items = list.querySelectorAll<HTMLElement>(
		'[role="tab"], button[aria-expanded]',
	);
	return [...items].map(
		(item) => item.getAttribute("aria-label") ?? item.textContent?.trim() ?? "",
	);
}

function chipOf(name: RegExp): HTMLElement {
	return screen.getByRole("button", { name });
}

beforeEach(() => {
	Element.prototype.scrollIntoView = vi.fn();
});

describe("TabBar", () => {
	describe("with a tab group", () => {
		it("heads the group's tabs with its chip", () => {
			renderStrip([work]);

			expect(stripLabels()).toEqual([
				"trunk",
				"work, 2 tabs",
				"atlas",
				"web",
				"dotfiles",
			]);
		});

		it("says the chip's group is open", () => {
			renderStrip([work]);

			expect(chipOf(/^work/)).toHaveAttribute("aria-expanded", "true");
		});

		it("asks to fold the group on a click of its chip", async () => {
			const calls = renderStrip([work]);

			await fireEvent.click(chipOf(/^work/));

			expect(calls.folded).toEqual(["work"]);
		});

		it("draws each place in the group in the group's color", () => {
			renderStrip([work]);

			const slots = [chipOf(/^work/), screen.getByRole("tab", { name: "web" })]
				.map((element) => element.closest<HTMLElement>(".strip-slot"))
				.map((slot) => slot?.style.getPropertyValue("--lane"));

			expect(slots).toEqual(["var(--lane-3)", "var(--lane-3)"]);
		});

		it("leaves a tab outside every group uncolored", () => {
			renderStrip([work]);

			const slot = screen
				.getByRole("tab", { name: "trunk" })
				.closest<HTMLElement>(".strip-slot");

			expect(slot?.style.getPropertyValue("--lane")).toBe("");
		});

		describe("its editor", () => {
			function editor(): HTMLElement | null {
				return screen.queryByRole("dialog", { name: "Edit group" });
			}

			it("opens on a right-click of the chip", async () => {
				renderStrip([work]);

				await fireEvent.contextMenu(chipOf(/^work/));

				expect(editor()).not.toBeNull();
			});

			it("opens for the group the strip is told to edit", () => {
				renderStrip([work], trunk.id, "work");

				expect(editor()).not.toBeNull();
			});

			it("stays shut until asked", () => {
				renderStrip([work]);

				expect(editor()).toBeNull();
			});

			it("renames the group", async () => {
				const calls = renderStrip([work], trunk.id, "work");

				await fireEvent.input(
					screen.getByRole("textbox", { name: "Group name" }),
					{ target: { value: "web" } },
				);

				expect(calls.arranged.map(({ groups }) => groups)).toEqual([
					[{ ...work, name: "web" }],
				]);
			});

			it("recolors the group", async () => {
				const calls = renderStrip([work], trunk.id, "work");

				await fireEvent.click(screen.getByRole("button", { name: "Green" }));

				expect(calls.arranged.map(({ groups }) => groups)).toEqual([
					[{ ...work, color: 4 }],
				]);
			});

			it("asks to ungroup the group", async () => {
				const calls = renderStrip([work], trunk.id, "work");

				await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));

				expect(calls.ungrouped).toEqual(["work"]);
			});

			it("shuts on Ungroup", async () => {
				renderStrip([work], trunk.id, "work");

				await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));

				expect(editor()).toBeNull();
			});

			it("hands the focus to the selected tab on Ungroup", async () => {
				renderStrip([work], trunk.id, "work");

				await fireEvent.click(screen.getByRole("button", { name: "Ungroup" }));

				expect(document.activeElement).toBe(
					screen.getByRole("tab", { name: "trunk" }),
				);
			});

			it("shuts on Escape", async () => {
				renderStrip([work], trunk.id, "work");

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
				const calls = renderStrip([work]);
				const tab = screen.getByRole("tab", { name });
				tab.focus();

				await fireEvent.keyDown(tab, { key, metaKey: true, shiftKey: true });

				expect(
					calls.arranged.map(({ tabs, groups }) => ({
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

			it("shows its chip in place of its tabs", () => {
				renderStrip([folded]);

				expect(stripLabels()).toEqual(["trunk", "work, 2 tabs", "dotfiles"]);
			});

			it("keeps the count in the tooltip and accessible name only", () => {
				renderStrip([folded]);

				const chip = chipOf(/^work/);
				expect(chip).toHaveTextContent(/^work$/);
				expect(chip).toHaveAttribute("title", "Expand work, 2 tabs");
				expect(chip).toHaveAccessibleName("work, 2 tabs");
			});

			it("says the chip's group is folded", () => {
				renderStrip([folded]);

				expect(chipOf(/^work/)).toHaveAttribute("aria-expanded", "false");
			});
		});

		describe("when the group has no name", () => {
			const unnamed = { ...work, name: "", members: [atlas.id] };

			it("names its chip for an unnamed group of so many tabs", () => {
				renderStrip([unnamed]);

				expect(chipOf(/^Unnamed group/)).toHaveAccessibleName(
					"Unnamed group, 1 tab",
				);
			});

			it("gives the chip a label even without a name", () => {
				renderStrip([unnamed]);

				expect(chipOf(/^Unnamed group/)).toHaveTextContent(/^Unnamed group$/);
			});
		});
	});
});
