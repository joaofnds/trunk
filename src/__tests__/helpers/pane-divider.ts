import { screen } from "@testing-library/svelte";

export type Pane = "sidebar" | "detail pane";

export function paneDivider(pane: Pane): HTMLElement {
	return screen.getByRole("slider", { name: `Resize ${pane}` });
}

export function paneWidth(pane: Pane): number {
	return Number(paneDivider(pane).getAttribute("aria-valuenow"));
}
