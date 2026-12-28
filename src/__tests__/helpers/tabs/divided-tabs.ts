import { within } from "@testing-library/svelte";
import { textOf } from "../shown-text.js";
import { tabStrip } from "../tab-strip-parts.js";

/** The tabs with a line between them and the tab before. */
export function dividedTabs(): string[] {
	return within(tabStrip())
		.getAllByRole("tab")
		.filter((tab) => tab.closest("[data-divided]"))
		.map(textOf);
}
