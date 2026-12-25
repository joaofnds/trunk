import { screen } from "@testing-library/svelte";
import type { LineSide } from "../../lib/files/shown-file.js";

export function halvesOf(text: string): Record<LineSide, HTMLElement> {
	const [old, current] = screen
		.getAllByText(text)
		.map((shown) => shown.closest<HTMLElement>(".split-cell"));
	if (!old || !current) throw new Error(`"${text}" is not in both halves`);

	return { old, new: current };
}
