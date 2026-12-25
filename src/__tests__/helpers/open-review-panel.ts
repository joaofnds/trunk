import { screen, within } from "@testing-library/svelte";
import { inShownTab } from "./in-shown-tab.js";

function reviewPanel(): HTMLElement {
	return inShownTab(screen.getAllByRole("region", { name: "Review threads" }));
}

export function reviewScroll(): HTMLElement {
	const body = reviewPanel().querySelector<HTMLElement>(".review-body");
	if (!body) throw new Error("the review has no scroll body");

	return body;
}

export function currentThread(): HTMLElement {
	return within(reviewPanel()).getByRole("article", { current: true });
}
