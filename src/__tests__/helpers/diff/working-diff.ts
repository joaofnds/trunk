import { screen } from "@testing-library/svelte";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { showDiff } from "./shown-diff.js";

const HUNK_ACTIONS = ["Stage Hunk", "Discard Hunk", "Unstage Hunk"];

export function hunkActionsShown() {
	return HUNK_ACTIONS.filter((name) => screen.queryByRole("button", { name }));
}

export function showWorkingDiff(
	kind: "unstaged" | "staged",
	takesComments = true,
) {
	return showDiff({
		review: { takesComments },
		kind,
		repoPath: "/repo",
	});
}

export function sentLines(
	host: RepositoryReadHost,
	command: "stage_lines" | "unstage_lines" | "discard_lines",
): readonly number[] | undefined {
	return host.sent(command)[0]?.lineIndices;
}
