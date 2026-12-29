import { render, screen, within } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import HunkActions from "../../../components/diff/HunkActions.svelte";
import { added, changedFile, hunkOfLines, removed } from "../changed-file.js";
import { ALL_OPEN } from "./comment-offers.js";
import { hunksWith } from "./diff-hunks.js";

export const HUNK_PLACE = { path: "src/main.ts", hunkIndex: 0 };

/** Its hunk removes one line and adds one, as a link pointed elsewhere does. */
export const FILE = changedFile([
	hunkOfLines([removed("AGENTS.md", 1), added("README.md", 1)]),
]);

export function showHunkActions(
	overrides: Partial<ComponentProps<typeof HunkActions>> = {},
) {
	return render(HunkActions, {
		props: {
			file: FILE,
			place: HUNK_PLACE,
			diffKind: "unstaged",
			commentOffer: ALL_OPEN.hunk,
			hunks: hunksWith({}),
			...overrides,
		},
	});
}

export function actionsIn(group: string): (string | null)[] {
	const buttons = within(screen.getByRole("group", { name: group }));
	return buttons
		.getAllByRole("button")
		.map((button) => button.getAttribute("aria-label") ?? button.textContent);
}
