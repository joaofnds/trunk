import { screen, within } from "@testing-library/svelte";

export function foldButton(name: string): HTMLElement {
	return within(
		screen.getByRole("listitem", { name: "Commit aaaaaaa" }),
	).getByRole("button", { name });
}
