import { fireEvent, screen } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";
import type { ReviewPanelHost } from "../review-panel-host.js";

export function copyButton(): HTMLElement {
	return screen.getByRole("button", { name: /^Copy \d+ (?:shown )?threads?$/ });
}

export async function copyThreads(): Promise<void> {
	await fireEvent.click(copyButton());
	await repliesShown();
}

export function filterField(): HTMLElement {
	return screen.getByRole("textbox", { name: "Filter threads" });
}

export async function filterBy(text: string): Promise<void> {
	await fireEvent.input(filterField(), { target: { value: text } });
}

export async function openWithFilter(
	host: ReviewPanelHost,
	props: Parameters<ReviewPanelHost["open"]>[0] = {},
): Promise<void> {
	await host.open(props);
	await fireEvent.click(screen.getByRole("button", { name: "Filter threads" }));
}
