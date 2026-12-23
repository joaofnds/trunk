import { within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	aTab,
	chipOf,
	ShownTabStrip,
	textOf,
} from "../../__tests__/helpers/shown-tab-strip.js";
import type { MachineGroup } from "../../lib/tabs/machine-groups.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import TabBar from "./TabBar.svelte";

function remote(folder: string, machine: string): TabInfo {
	return aTab(`${folder}-${machine}`, {
		repoPath: `tailnet://${machine}/home/me/${folder}`,
		repoName: `${folder} on ${machine}`,
	});
}

const trunk = aTab("trunk");
const atlas = remote("atlas", "delta");
const notes = remote("notes", "delta");
const web = remote("web", "echo");

const deltaTabs: TabGroup = {
	id: "delta-tabs",
	name: "delta",
	color: 4,
	folded: false,
	members: [atlas.id, notes.id],
};
const delta: MachineGroup = { machine: "delta", group: "delta-tabs", color: 4 };

/** A project group of the user's over a tab on delta and one on echo. */
const work: TabGroup = {
	id: "work",
	name: "work",
	color: 2,
	folded: true,
	members: [atlas.id, web.id],
};

const onDelta = {
	tabs: [trunk, atlas, notes],
	groups: [deltaTabs],
	machines: [delta],
};
const onTwoMachines = { tabs: [trunk, atlas, web], groups: [work] };

/** The glyph a chip leads with, or null when it has none. */
function chipGlyph(name: string): SVGElement | null {
	return chipOf(name).querySelector("svg");
}

/** What colors a glyph: the span nearest around it. */
function toneOf(glyph: SVGElement | null): Element | null | undefined {
	return glyph?.closest("span");
}

function tabShowing(id: string): HTMLElement {
	const item = document.querySelector<HTMLElement>(`[data-tab-id="${id}"]`);
	if (item === null) throw new Error(`no tab ${id}`);

	return within(item).getByRole("tab");
}

describe(TabBar, () => {
	describe("with a machine's group", () => {
		it("leads the chip with the Monitor glyph in its muted color while the machine is connected", async () => {
			await ShownTabStrip.show(onDelta);

			const glyph = chipGlyph("delta");
			expect(glyph).toHaveClass("lucide-monitor");
			expect(glyph).toHaveAttribute("aria-hidden", "true");
			expect(toneOf(glyph)).not.toHaveClass("text-warning");
			expect(toneOf(glyph)).not.toHaveClass("text-danger");
		});

		it("draws its tabs by their folders alone", async () => {
			await ShownTabStrip.show(onDelta);

			expect({
				text: textOf(tabShowing(atlas.id)),
				glyph: tabShowing(atlas.id).querySelector("svg.lucide-monitor"),
			}).toEqual({ text: "atlas", glyph: null });
		});

		it("keeps each tab's name and tooltip on its machine", async () => {
			await ShownTabStrip.show(onDelta);

			const item = tabShowing(atlas.id).closest<HTMLElement>(".tab-item");
			expect({
				name: tabShowing(atlas.id).getAttribute("aria-label"),
				title: item?.title,
			}).toEqual({
				name: "atlas on delta",
				title: "tailnet://delta/home/me/atlas",
			});
		});

		it("keeps the machine on a tab of another machine the user put in it", async () => {
			const mixed = { ...deltaTabs, members: [atlas.id, web.id] };

			await ShownTabStrip.show({
				tabs: [trunk, atlas, web],
				groups: [mixed],
				machines: [delta],
			});

			expect(textOf(tabShowing(web.id))).toBe("web echo");
		});

		it("colors the chip's glyph, and says so, while the machine is not connected", async () => {
			const strip = await ShownTabStrip.show(onDelta);

			strip.lose("delta");

			expect({
				tone: toneOf(chipGlyph("delta"))?.className,
				name: chipOf("delta").getAttribute("aria-label"),
			}).toEqual({
				tone: expect.stringContaining("text-warning"),
				name: "delta, 2 tabs, Not connected to delta.",
			});
		});

		it("turns the spinner on the chip while a try asked for runs", async () => {
			const strip = await ShownTabStrip.show(onDelta);
			strip.lose("delta");

			strip.retry("delta");

			expect(chipGlyph("delta")).toHaveClass(
				"lucide-loader-circle",
				"animate-spin",
			);
		});
	});

	describe("with a folded group", () => {
		it("shows no glyph while every machine of its tabs is connected", async () => {
			await ShownTabStrip.show(onTwoMachines);

			expect(chipGlyph("work")).toBeNull();
		});

		it("shows the Monitor glyph, and says so, while a machine of its tabs is not connected", async () => {
			const strip = await ShownTabStrip.show(onTwoMachines);

			strip.lose("delta");

			expect({
				glyph: chipGlyph("work")?.classList.contains("lucide-monitor"),
				tone: toneOf(chipGlyph("work"))?.className,
				name: chipOf("work").getAttribute("aria-label"),
			}).toEqual({
				glyph: true,
				tone: expect.stringContaining("text-warning"),
				name: "work, 2 tabs, Not connected to delta.",
			});
		});

		it("colors the glyph in the worst tone among its machines", async () => {
			const strip = await ShownTabStrip.show(onTwoMachines);

			strip.lose("delta");
			strip.lose("echo", { needsAChange: true });

			expect({
				tone: toneOf(chipGlyph("work"))?.className,
				name: chipOf("work").getAttribute("aria-label"),
			}).toEqual({
				tone: expect.stringContaining("text-danger"),
				name: "work, 2 tabs, Not connected to echo. Not connected to delta.",
			});
		});

		it("turns the spinner while a try at one of its machines runs", async () => {
			const strip = await ShownTabStrip.show(onTwoMachines);
			strip.lose("delta");
			strip.lose("echo", { needsAChange: true });

			strip.retry("delta");

			expect(chipGlyph("work")).toHaveClass("lucide-loader-circle");
		});

		it("shows no glyph once it is open, where its tabs show their machines", async () => {
			const strip = await ShownTabStrip.show({
				...onTwoMachines,
				groups: [{ ...work, folded: false }],
			});

			strip.lose("delta");

			expect(chipGlyph("work")).toBeNull();
		});
	});
});
