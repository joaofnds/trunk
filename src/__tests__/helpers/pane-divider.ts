import { screen } from "@testing-library/svelte";

type Pane = "sidebar" | "detail pane";

export function paneDivider(pane: Pane): HTMLElement {
	return screen.getByRole("slider", { name: `Resize ${pane}` });
}

/** The width the pane's divider reports, zero while the pane is collapsed. */
export function paneWidth(pane: Pane): number {
	return Number(paneDivider(pane).getAttribute("aria-valuenow"));
}
