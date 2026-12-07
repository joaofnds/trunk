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
}

function renderStrip(groups: readonly TabGroup[], activeTabId = trunk.id) {
	const calls: Calls = { folded: [], arranged: [] };
	render(TabBar, {
		props: {
			tabs: [trunk, atlas, web, dotfiles],
			groups,
			activeTabId,
			onactivate: () => {},
			onclose: () => {},
			onnew: () => {},
			oncontextmenu: () => {},
			onauxclose: () => {},
			onarrange: (strip) => calls.arranged.push(strip),
			onfold: (id) => calls.folded.push(id),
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

		it("shows the group's name on its chip", () => {
			renderStrip([work]);

			expect(chipOf(/^work/)).toHaveTextContent(/^work$/);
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

		describe("when the group is folded", () => {
			const folded = { ...work, folded: true };

			it("shows its chip in place of its tabs", () => {
				renderStrip([folded]);

				expect(stripLabels()).toEqual(["trunk", "work, 2 tabs", "dotfiles"]);
			});

			it("shows on the chip how many tabs it holds", () => {
				renderStrip([folded]);

				expect(chipOf(/^work/)).toHaveTextContent(/^work\s*2$/);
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

			it("shows the count on the chip in place of a name", () => {
				renderStrip([unnamed]);

				expect(chipOf(/^Unnamed group/)).toHaveTextContent(/^1$/);
			});
		});
	});
});
