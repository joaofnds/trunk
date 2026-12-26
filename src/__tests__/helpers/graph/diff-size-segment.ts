import { screen } from "@testing-library/svelte";

export function diffSizeSegment(kind: "add" | "delete"): Element | null {
	return screen
		.getByTestId("diff-stat")
		.querySelector(`[data-diff-seg="${kind}"]`);
}
