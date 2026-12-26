import { screen } from "@testing-library/svelte";
import type { LineSide } from "../../../lib/files/shown-file.js";
import { SPLIT_HALF } from "../diff-parts.js";

export function halvesOf(text: string): Record<LineSide, HTMLElement> {
	const [old, current] = screen
		.getAllByText(text)
		.map((shown) => shown.closest<HTMLElement>(SPLIT_HALF));
	if (!old || !current) throw new Error(`"${text}" is not in both halves`);

	return { old, new: current };
}
