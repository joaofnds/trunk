import { screen } from "@testing-library/svelte";

export function lineHistoryButton(): HTMLElement | null {
	return screen.queryByRole("button", { name: "Line History" });
}

export function fileHistoryButton(): HTMLElement {
	return screen.getByRole("button", { name: "File history" });
}
