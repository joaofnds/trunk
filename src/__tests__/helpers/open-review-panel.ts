import { screen, within } from "@testing-library/svelte";
import { inShownTab } from "./in-shown-tab.js";

function reviewPanel(): HTMLElement {
	return inShownTab(screen.getAllByRole("region", { name: "Review threads" }));
}

export function reviewScroll(): HTMLElement {
	return within(reviewPanel()).getByTestId("review-body");
}

export function currentThread(): HTMLElement {
	return within(reviewPanel()).getByRole("article", { current: true });
}
