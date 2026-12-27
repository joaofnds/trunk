import { screen, within } from "@testing-library/svelte";
import type { ThreadFilter } from "../../../lib/review/review-filter.js";
import {
	type ReviewFilter,
	THREAD_PRESETS,
} from "../../../lib/review/review-filter.js";
import type { ReviewPanelHost } from "../review-panel-host.js";

export async function openUnder(
	host: ReviewPanelHost,
	asked: ThreadFilter[],
	threadFilter: ThreadFilter,
): Promise<void> {
	await host.open({
		threadFilter,
		onthreadfilterchange: (filter) => asked.push(filter),
	});
}

export function pressedStates(
	buttons: readonly HTMLElement[],
): [string, boolean][] {
	return buttons.map((button) => [
		button.getAttribute("aria-label") ?? "",
		button.getAttribute("aria-pressed") === "true",
	]);
}

export function stateTallies(): HTMLElement[] {
	return within(
		screen.getByRole("list", { name: "Show threads by state" }),
	).getAllByRole("button");
}

export function stateTally(name: string): HTMLElement {
	return screen.getByRole("button", { name: `${name} threads` });
}

export function preset(label: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(`^${label} ?\\d`) });
}

export function pressedPresets(): string[] {
	return ["All", "Needs Me", "Settled"].filter(
		(label) => preset(label).getAttribute("aria-pressed") === "true",
	);
}

export function presetFilter(
	id: (typeof THREAD_PRESETS)[number]["id"],
): ReviewFilter {
	const found = THREAD_PRESETS.find((candidate) => candidate.id === id);
	if (!found) throw new Error(`no preset ${id}`);

	return found.filter;
}
