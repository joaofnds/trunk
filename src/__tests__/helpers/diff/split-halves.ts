import { screen, within } from "@testing-library/svelte";
import type { LineSide } from "../../../lib/files/shown-file.js";
import { SPLIT_HALF, SPLIT_ROW } from "../diff-parts.js";

export function halvesOf(text: string): Record<LineSide, HTMLElement> {
	const [old, current] = screen
		.getAllByText(text)
		.map((shown) => shown.closest<HTMLElement>(SPLIT_HALF));
	if (!old || !current) throw new Error(`"${text}" is not in both halves`);

	return { old, new: current };
}

export function splitRows() {
	return Array.from(document.querySelectorAll(SPLIT_ROW));
}

export function contextIn(side: LineSide): HTMLElement {
	return within(halvesOf("context before")[side]).getByText("context before");
}
