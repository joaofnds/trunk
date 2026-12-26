import { screen } from "@testing-library/svelte";

export function meter(): HTMLElement {
	return screen.getByRole("progressbar", { name: "Update download" });
}

export function arc(): SVGCircleElement {
	return meter().querySelectorAll("circle")[1] as SVGCircleElement;
}
