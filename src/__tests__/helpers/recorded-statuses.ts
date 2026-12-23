import { screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";

/** Every status the page comes to show from here on, in the order shown. */
export function recordStatuses(): string[] {
	const said: string[] = [];
	const observer = new MutationObserver(() => {
		for (const status of screen.queryAllByRole("status")) {
			const text = status.textContent?.trim() ?? "";
			if (said.at(-1) !== text) said.push(text);
		}
	});
	observer.observe(document.body, { subtree: true, childList: true });
	onTestFinished(() => observer.disconnect());

	return said;
}
