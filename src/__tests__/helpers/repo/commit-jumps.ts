import { fireEvent, screen } from "@testing-library/svelte";
import { TYPING_PAUSE_MS } from "../../../lib/graph/graph-search.svelte.js";
import { repliesShown } from "../replies-shown.js";
import type { RepoViewSelection } from "./repo-view-selection.js";

export async function pressBranch(): Promise<void> {
	await fireEvent.click(await screen.findByText("topic"));
	await repliesShown();
}

export function commitSearchField(): Promise<HTMLElement> {
	return screen.findByPlaceholderText("Search commits…");
}

export async function searchCommits(
	host: RepoViewSelection,
	query: string,
): Promise<void> {
	await host.emit("search-toggle", null);
	await fireEvent.input(await commitSearchField(), {
		target: { value: query },
	});
	await host.passes(TYPING_PAUSE_MS);
	await repliesShown();
}
