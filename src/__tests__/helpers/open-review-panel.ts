import { screen, within } from "@testing-library/svelte";
import { inShownTab } from "./in-shown-tab.js";

function reviewPanel(): HTMLElement {
	return inShownTab(screen.getAllByRole("region", { name: "Review threads" }));
}

/** The element the shown review scrolls in. */
export function reviewScroll(): HTMLElement {
	const body = reviewPanel().querySelector<HTMLElement>(".review-body");
	if (!body) throw new Error("the review has no scroll body");

	return body;
}

/** The thread the shown review's keys act on. */
export function currentThread(): HTMLElement {
	return within(reviewPanel()).getByRole("article", { current: true });
}
