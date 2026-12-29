import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { hunksWith } from "../../__tests__/helpers/diff/diff-hunks.js";
import { FakeHunkCommands } from "../../__tests__/helpers/diff/fake-hunk-commands.js";
import { FakeSelectedLines } from "../../__tests__/helpers/diff/fake-selected-lines.js";
import {
	actionsIn,
	FILE,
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
			const commands = new FakeHunkCommands({ busy: true });
			showHunkActions({ diffKind, hunks: hunksWith({ commands }) });

			const button = screen.getByRole("button", { name });
			expect(button).toBeDisabled();
			expect(button.querySelector("svg")).toHaveClass(
				tone,
				"animate-grey-late",
			);
		},
	);

	describe("with a change git takes only whole", () => {
		const changedType = { ...FILE, status: "Typechange" } as const;
		const submodule = { ...FILE, new_mode: "Submodule" } as const;

		it.each([
			{
				file: changedType,
				diffKind: "unstaged",
				name: "Stage hunk",
				reason: "A file that changed type can only be staged whole",
			},
			{
				file: changedType,
				diffKind: "unstaged",
				name: "Discard hunk",
				reason: "A file that changed type can only be discarded whole",
			},
			{
				file: changedType,
				diffKind: "staged",
				name: "Unstage hunk",
				reason: "A file that changed type can only be unstaged whole",
			},
			{
				file: submodule,
				diffKind: "unstaged",
				name: "Stage hunk",
				reason: "A submodule can only be staged whole",
			},
			{
				file: { ...FILE, old_mode: "Submodule", new_mode: null },
				diffKind: "staged",
				name: "Unstage hunk",
				reason: "A submodule can only be unstaged whole",
			},
		] as const)(
			"offers no $name, since $reason",
			async ({ file, diffKind, name, reason }) => {
				const commands = new FakeHunkCommands();
				showHunkActions({ file, diffKind, hunks: hunksWith({ commands }) });
				const button = screen.getByRole("button", { name });

				await fireEvent.click(button);

				expect(button).toHaveAccessibleDescription(reason);
				expect(commands.asked).toEqual([]);
			},
		);

		it("still offers the comment", () => {
			showHunkActions({ file: changedType });

			expect(
				screen.getByRole("button", { name: "Comment hunk" }),
			).toHaveAccessibleDescription("");
		});
	});

	describe("with a symbolic link pointed elsewhere", () => {
		const link = { ...FILE, old_mode: "Link", new_mode: "Link" } as const;

		it("offers no part of it", () => {
			showHunkActions({
				file: link,
				hunks: hunksWith({ selection: new FakeSelectedLines({ lines: [1] }) }),
			});

			expect(
				screen.getByRole("button", { name: "Stage lines (1)" }),
			).toHaveAccessibleDescription("A symbolic link can only be staged whole");
		});

		it.each([
			{ what: "the hunk", lines: [], name: "Stage hunk" },
			{ what: "every line of it", lines: [0, 1], name: "Stage lines (2)" },
		])("offers $what", ({ lines, name }) => {
			showHunkActions({
				file: link,
				hunks: hunksWith({ selection: new FakeSelectedLines({ lines }) }),
			});

			expect(screen.getByRole("button", { name })).toHaveAccessibleDescription(
				"",
			);
		});
	});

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
				commentLineCount: 1,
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
