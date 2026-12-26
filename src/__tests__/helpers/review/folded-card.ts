import { screen } from "@testing-library/svelte";
import { expect } from "vitest";

export function headerBackground(): Element {
	const background = document.querySelector("[data-fold-hit-area]");
	if (!background) throw new Error("no header folds the card");

	return background;
}

export function expectFolded() {
	expect(screen.getByRole("button", { name: "Expand thread" })).toHaveAttribute(
		"aria-expanded",
		"false",
	);
	expect(
		screen.queryByRole("textbox", { name: "Reply" }),
	).not.toBeInTheDocument();
}
