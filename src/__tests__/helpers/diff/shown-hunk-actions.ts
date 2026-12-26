import { render, screen, within } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import HunkActions from "../../../components/diff/HunkActions.svelte";
import { hunksWith } from "./diff-hunks.js";

export const HUNK_PLACE = { path: "src/main.ts", hunkIndex: 0 };

export function showHunkActions(
	overrides: Partial<ComponentProps<typeof HunkActions>> = {},
) {
	return render(HunkActions, {
		props: {
			place: HUNK_PLACE,
			diffKind: "unstaged",
			takesComments: true,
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
