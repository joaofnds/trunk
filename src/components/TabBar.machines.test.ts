import { render, screen, within } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../lib/machine-connections.svelte.js";
import type { MachineGroup } from "../lib/machine-groups.js";
import type { TabGroup } from "../lib/tab-groups.js";
import type { TabInfo } from "../lib/tab-types.js";
import TabBar from "./TabBar.svelte";
import "../__tests__/helpers/tauri-mock";

function remote(folder: string, machine: string): TabInfo {
	return {
		id: `${folder}-${machine}`,
		repoPath: `tailnet://${machine}/home/me/${folder}`,
		repoName: `${folder} on ${machine}`,
		dirty: false,
	};
}

const trunk: TabInfo = {
	id: "trunk",
	repoPath: null,
	repoName: "trunk",
	dirty: false,
};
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

/** Draws the strip in a window whose every try at a machine never ends, and
 *  returns what takes a machine off the network. */
function renderStrip(
	tabs: readonly TabInfo[],
	groups: readonly TabGroup[],
	machines: readonly MachineGroup[] = [delta],
) {
	const connections = new MachineConnections(
		new FakeScheduler(),
		() => new Promise(() => {}),
	);
	render(TabBar, {
		props: {
			tabs,
			groups,
			closed: [],
			machines,
			activeTabId: trunk.id,
			onactivate: () => {},
			onclose: () => {},
			onnew: () => {},
			oncontextmenu: () => {},
			onauxclose: () => {},
			onarrange: () => {},
			onungroup: () => {},
			onfold: () => {},
			onclosegroup: () => {},
			onreopen: () => {},
			onclosedmenu: () => {},
		},
		context: new Map<symbol, unknown>([[MACHINE_CONNECTIONS, connections]]),
	});

	function lose(machine: string, needsAChange = false) {
		connections.heard({
			machine,
			connected: false,
			reason: "it could not be reached",
			needs_a_change: needsAChange,
		});
		flushSync();
	}
	function retry(machine: string) {
		connections.retry(machine);
		flushSync();
	}

	return { lose, retry };
}

beforeEach(() => {
	// jsdom draws no layout, so it has no scrollIntoView for the strip to call.
	Element.prototype.scrollIntoView = vi.fn();
});

function chip(name: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(`^${name},`) });
}

/** The glyph a chip leads with, or null when it has none. */
function chipGlyph(name: string): SVGElement | null {
	return chip(name).querySelector("svg");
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

const shownText = (element: HTMLElement) =>
	element.textContent?.trim().replace(/\s+/g, " ");

describe("TabBar", () => {
	describe("with a machine's group", () => {
		it("leads the chip with the Monitor glyph in its muted color while the machine is connected", () => {
			renderStrip([trunk, atlas, notes], [deltaTabs]);

			const glyph = chipGlyph("delta");
			expect(glyph).toHaveClass("lucide-monitor");
			expect(glyph).toHaveAttribute("aria-hidden", "true");
			expect(toneOf(glyph)).not.toHaveClass("text-warning");
			expect(toneOf(glyph)).not.toHaveClass("text-danger");
		});

		it("draws its tabs by their folders alone", () => {
			renderStrip([trunk, atlas, notes], [deltaTabs]);

			expect({
				text: shownText(tabShowing(atlas.id)),
				glyph: tabShowing(atlas.id).querySelector("svg.lucide-monitor"),
			}).toEqual({ text: "atlas", glyph: null });
		});

		it("keeps each tab's name and tooltip on its machine", () => {
			renderStrip([trunk, atlas, notes], [deltaTabs]);

			const item = tabShowing(atlas.id).closest<HTMLElement>(".tab-item");
			expect({
				name: tabShowing(atlas.id).getAttribute("aria-label"),
				title: item?.title,
			}).toEqual({
				name: "atlas on delta",
				title: "tailnet://delta/home/me/atlas",
			});
		});

		it("keeps the machine on a tab of another machine the user put in it", () => {
			const mixed = { ...deltaTabs, members: [atlas.id, web.id] };

			renderStrip([trunk, atlas, web], [mixed]);

			expect(shownText(tabShowing(web.id))).toBe("web echo");
		});

		it("colors the chip's glyph, and says so, while the machine is not connected", () => {
			const { lose } = renderStrip([trunk, atlas, notes], [deltaTabs]);

			lose("delta");

			expect({
				tone: toneOf(chipGlyph("delta"))?.className,
				name: chip("delta").getAttribute("aria-label"),
			}).toEqual({
				tone: expect.stringContaining("text-warning"),
				name: "delta, 2 tabs, Not connected to delta.",
			});
		});

		it("turns the spinner on the chip while a try asked for runs", () => {
			const { lose, retry } = renderStrip([trunk, atlas, notes], [deltaTabs]);
			lose("delta");

			retry("delta");

			expect(chipGlyph("delta")).toHaveClass(
				"lucide-loader-circle",
				"animate-spin",
			);
		});
	});

	describe("with a folded group", () => {
		it("shows no glyph while every machine of its tabs is connected", () => {
			renderStrip([trunk, atlas, web], [work], []);

			expect(chipGlyph("work")).toBeNull();
		});

		it("shows the Monitor glyph, and says so, while a machine of its tabs is not connected", () => {
			const { lose } = renderStrip([trunk, atlas, web], [work], []);

			lose("delta");

			expect({
				glyph: chipGlyph("work")?.classList.contains("lucide-monitor"),
				tone: toneOf(chipGlyph("work"))?.className,
				name: chip("work").getAttribute("aria-label"),
			}).toEqual({
				glyph: true,
				tone: expect.stringContaining("text-warning"),
				name: "work, 2 tabs, Not connected to delta.",
			});
		});

		it("colors the glyph in the worst tone among its machines", () => {
			const { lose } = renderStrip([trunk, atlas, web], [work], []);

			lose("delta");
			lose("echo", true);

			expect({
				tone: toneOf(chipGlyph("work"))?.className,
				name: chip("work").getAttribute("aria-label"),
			}).toEqual({
				tone: expect.stringContaining("text-danger"),
				name: "work, 2 tabs, Not connected to echo. Not connected to delta.",
			});
		});

		it("turns the spinner while a try at one of its machines runs", () => {
			const { lose, retry } = renderStrip([trunk, atlas, web], [work], []);
			lose("delta");
			lose("echo", true);

			retry("delta");

			expect(chipGlyph("work")).toHaveClass("lucide-loader-circle");
		});

		it("shows no glyph once it is open, where its tabs show their machines", () => {
			const { lose } = renderStrip(
				[trunk, atlas, web],
				[{ ...work, folded: false }],
				[],
			);

			lose("delta");

			expect(chipGlyph("work")).toBeNull();
		});
	});
});
