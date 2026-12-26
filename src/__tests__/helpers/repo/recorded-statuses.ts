import { screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";

/** What the page's status regions say. An empty one is mounted ahead of its
 *  first sentence and says nothing. */
export function statusesShown(): string[] {
	return screen
		.queryAllByRole("status")
		.map((status) => status.textContent.trim())
		.filter((text) => text !== "");
}

export function recordStatuses(): string[] {
	const said: string[] = [];
	const observer = new MutationObserver(() => {
		for (const text of statusesShown()) {
			if (said.at(-1) !== text) said.push(text);
		}
	});
	observer.observe(document.body, { subtree: true, childList: true });
	onTestFinished(() => observer.disconnect());

	return said;
}
