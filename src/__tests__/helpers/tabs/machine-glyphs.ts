import { within } from "@testing-library/svelte";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import { chipOf, tabNamed } from "../tab-strip-parts.js";
import { aTab } from "./shown-tab-strip.js";

export function chipGlyph(name: string): SVGElement | null {
	return chipOf(name).querySelector("svg");
}

export function toneOf(glyph: SVGElement | null): Element | null | undefined {
	return glyph?.closest("span");
}

export function tabWithId(id: string): HTMLElement {
	const item = document.querySelector<HTMLElement>(`[data-tab-id="${id}"]`);
	if (item === null) throw new Error(`no tab ${id}`);

	return within(item).getByRole("tab");
}

export const ATLAS = /^atlas on delta/;

export function glyphShown() {
	const glyph = within(tabNamed(ATLAS)).getByText("delta").querySelector("svg");
	return {
		icon: glyph?.getAttribute("class") ?? "",
		tone: glyph?.closest("span")?.className ?? "",
	};
}

export function tabOnMachine(folder: string, machine: string): TabInfo {
	return aTab(`${folder}-${machine}`, {
		repoPath: `tailnet://${machine}/home/me/${folder}`,
		repoName: `${folder} on ${machine}`,
	});
}
