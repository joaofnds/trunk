import { screen } from "@testing-library/svelte";

export const buttonNames = () =>
	screen
		.getAllByRole("button")
		.map((button) => (button.textContent ?? "").trim());
