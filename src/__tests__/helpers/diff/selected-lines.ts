import { screen } from "@testing-library/svelte";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { showCommitDiff } from "./shown-diff.js";

export async function showCommitSideBySide(host: RepositoryReadHost) {
	host.preferences.set("diff_layout_mode", "split");
	await showCommitDiff();
}

export function commentedLineCount(): number {
	const action = screen.queryByRole("button", { name: /^Comment lines \(/ });

	return Number(action?.getAttribute("aria-label")?.match(/\d+/)?.[0] ?? 0);
}

export function cellsOf(text: string): HTMLElement[] {
	return screen
		.getAllByText(text)
		.map((element) => element.closest("[data-line-index]") as HTMLElement);
}
