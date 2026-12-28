import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { hunksWith } from "../../__tests__/helpers/diff/diff-hunks.js";
import { FakeHunkCommands } from "../../__tests__/helpers/diff/fake-hunk-commands.js";
import { FakeSelectedLines } from "../../__tests__/helpers/diff/fake-selected-lines.js";
import {
	actionsIn,
	HUNK_PLACE,
	showHunkActions,
} from "../../__tests__/helpers/diff/shown-hunk-actions.js";
import HunkActions from "./HunkActions.svelte";

describe(HunkActions, () => {
	it.each([
		["unstaged", "Comment hunk", "text-accent"],
		["unstaged", "Discard hunk", "text-danger"],
		["unstaged", "Stage hunk", "text-success"],
		["staged", "Unstage hunk", "text-warning"],
	] as const)("paints the %s %s with %s", (diffKind, name, tone) => {
		showHunkActions({ diffKind });

		expect(
			screen.getByRole("button", { name }).querySelector("svg"),
		).toHaveClass(tone);
	});

	it.each([
		["unstaged", "Discard hunk", "text-danger"],
		["unstaged", "Stage hunk", "text-success"],
		["staged", "Unstage hunk", "text-warning"],
	] as const)(
		"holds the %s %s while a change is under way, and greys it only once that has taken a while",
		(diffKind, name, tone) => {
			const commands = new FakeHunkCommands(true);
			showHunkActions({ diffKind, hunks: hunksWith({ commands }) });

			const button = screen.getByRole("button", { name });
			expect(button).toBeDisabled();
			expect(button.querySelector("svg")).toHaveClass(
				tone,
				"animate-grey-late",
			);
		},
	);

	it("groups the comment apart when it covers more lines than the change does", () => {
		showHunkActions({
			hunks: hunksWith({
				selection: new FakeSelectedLines({ lines: [0, 1], changes: [1] }),
			}),
		});

		expect(actionsIn("2 lines actions")).toEqual(["Comment lines (2)"]);
		expect(actionsIn("1 line actions")).toEqual([
			"Discard lines (1)",
			"Stage lines (1)",
		]);
	});

	it("counts the lines the comment lands on, and the changed lines apart", () => {
		showHunkActions({
			hunks: hunksWith({
				selection: new FakeSelectedLines({ lines: [0, 1] }),
				commentCount: 1,
			}),
		});

		expect(actionsIn("1 line actions")).toEqual(["Comment lines (1)"]);
		expect(actionsIn("2 lines actions")).toEqual([
			"Discard lines (2)",
			"Stage lines (2)",
		]);
	});

	it.each([
		["unstaged", "Stage hunk", "stage"],
		["staged", "Unstage hunk", "unstage"],
	] as const)(
		"acts once on a double click of the %s %s",
		async (diffKind, name, command) => {
			const commands = new FakeHunkCommands();
			showHunkActions({ diffKind, hunks: hunksWith({ commands }) });
			const button = screen.getByRole("button", { name });

			await fireEvent.click(button, { detail: 1 });
			await fireEvent.click(button, { detail: 2 });

			expect(commands.asked).toEqual([
				{ command, part: "hunk", place: HUNK_PLACE },
			]);
		},
	);
});
