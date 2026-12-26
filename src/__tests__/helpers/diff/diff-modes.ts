import type { DiffModes } from "../../../lib/diff/view-modes.svelte.js";

export function modesWith(overrides: Partial<DiffModes>): DiffModes {
	return {
		content: "hunk",
		layout: "inline",
		render: "source",
		chooseContent: () => {},
		chooseLayout: () => {},
		chooseRender: () => {},
		...overrides,
	};
}
