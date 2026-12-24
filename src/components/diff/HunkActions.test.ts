import { fireEvent, render, screen, within } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { describe, expect, it } from "vitest";
import { hunksWith } from "../../__tests__/helpers/diff-hunks.js";
import { FakeHunkCommands } from "../../__tests__/helpers/fake-hunk-commands.js";
import { FakeSelectedLines } from "../../__tests__/helpers/fake-selected-lines.js";
import HunkActions from "./HunkActions.svelte";

const place = { path: "src/main.ts", hunkIndex: 0 };

function showActions(
	overrides: Partial<ComponentProps<typeof HunkActions>> = {},
) {
	return render(HunkActions, {
		props: {
			place,
			diffKind: "unstaged",
			takesComments: true,
			hunks: hunksWith({}),
			...overrides,
		},
	});
}

function actionsIn(group: string): (string | null)[] {
	const buttons = within(screen.getByRole("group", { name: group }));
	return buttons
		.getAllByRole("button")
		.map((button) => button.getAttribute("aria-label") ?? button.textContent);
}

describe(HunkActions, () => {
	it.each([
		["unstaged", "Comment Hunk", "text-accent"],
		["unstaged", "Discard Hunk", "text-danger"],
		["unstaged", "Stage Hunk", "text-success"],
		["staged", "Unstage Hunk", "text-warning"],
	] as const)("paints the %s %s with %s", (diffKind, name, tone) => {
		showActions({ diffKind });

		expect(
			screen.getByRole("button", { name }).querySelector("svg"),
		).toHaveClass(tone);
	});

	it("groups the comment apart when it covers more lines than the change does", () => {
		showActions({
			hunks: hunksWith({
				selection: new FakeSelectedLines({ lines: [0, 1], changes: [1] }),
			}),
		});

		expect(actionsIn("2 lines actions")).toEqual(["Comment Lines (2)"]);
		expect(actionsIn("1 line actions")).toEqual([
			"Discard Lines (1)",
			"Stage Lines (1)",
		]);
	});

	// Staging takes the hunk out of the list, so the next hunk's button moves under
	// the pointer before a double click's second click arrives.
	it.each([
		["unstaged", "Stage Hunk", "stage"],
		["staged", "Unstage Hunk", "unstage"],
	] as const)(
		"acts once on a double click of the %s %s",
		async (diffKind, name, command) => {
			const commands = new FakeHunkCommands();
			showActions({ diffKind, hunks: hunksWith({ commands }) });
			const button = screen.getByRole("button", { name });

			await fireEvent.click(button, { detail: 1 });
			await fireEvent.click(button, { detail: 2 });

			expect(commands.asked).toEqual([{ command, part: "hunk", place }]);
		},
	);
});
