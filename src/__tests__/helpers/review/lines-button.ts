import { screen } from "@testing-library/svelte";

export function linesButton(): HTMLElement {
	return screen.getByRole("button", { name: "Lines 10–12" });
}
