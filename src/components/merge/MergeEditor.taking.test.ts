import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	conflictRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import {
	click,
	heading,
	line,
	output,
	RESET,
	SAVE,
	TAKE_ALL_CURRENT,
} from "../../__tests__/helpers/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge-editor-host.js";
import {
	sidesOf,
	THREE_CURRENT,
	THREE_INCOMING,
	THREE_LINES,
} from "../../__tests__/helpers/merge-sides.js";
import { press } from "../../__tests__/helpers/press-button.js";
import MergeEditor from "./MergeEditor.svelte";

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
	host.holds(THREE_LINES);
});

describe(MergeEditor, () => {
	describe("taking lines of a conflict", () => {
		beforeEach(async () => {
			await host.open();
		});

		it("opens with neither side taken", () => {
			expect(heading("current")).toHaveAttribute("aria-pressed", "false");
			expect(heading("incoming")).toHaveAttribute("aria-pressed", "false");
			expect(output()).toHaveValue("first\nlast\n");
		});

		it("takes the line that is clicked", async () => {
			await click(line("theirs two"));

			expect(output()).toHaveValue("first\ntheirs two\nlast\n");
		});

		it("says which lines are taken", async () => {
			await click(line("theirs two"));

			expect(line("theirs two")).toHaveAttribute("aria-pressed", "true");
			expect(line("theirs one")).toHaveAttribute("aria-pressed", "false");
		});

		it("draws a line at full strength only once it is taken", async () => {
			await click(line("theirs two"));

			expect(line("theirs two").closest(".merge-line")).toHaveClass("taken");
			expect(line("theirs one").closest(".merge-line")).not.toHaveClass(
				"taken",
			);
		});

		it("takes the run of lines between a click and a shift click", async () => {
			await click(line("theirs one"));

			await click(line("theirs three"), { shiftKey: true, detail: 1 });

			expect(output()).toHaveValue(THREE_INCOMING);
		});

		it("takes one line when a key press with Shift held activates it", async () => {
			await click(line("theirs one"));

			await click(line("theirs three"), { shiftKey: true, detail: 0 });

			expect(output()).toHaveValue("first\ntheirs one\ntheirs three\nlast\n");
		});

		it("takes one line for a shift click in a file opened after the click", async () => {
			await click(line("theirs one"));
			await host.showFile("src/other.ts");

			await click(line("theirs three"), { shiftKey: true, detail: 1 });

			expect(output()).toHaveValue("first\ntheirs three\nlast\n");
		});

		it("takes one line for a shift click after Reset", async () => {
			await click(line("theirs one"));
			await press(RESET);

			await click(line("theirs three"), { shiftKey: true, detail: 1 });

			expect(output()).toHaveValue("first\ntheirs three\nlast\n");
		});

		it("returns the conflict to unresolved on reset", async () => {
			await click(heading("incoming"));

			await press(RESET);

			expect(output()).toHaveValue("first\nlast\n");
			expect(screen.getByText("1 conflict left")).toBeVisible();
		});
	});

	describe("taking a side of a conflict", () => {
		beforeEach(async () => {
			await host.open();
		});

		it("takes every line of the side whose heading is clicked", async () => {
			await click(heading("incoming"));

			expect(output()).toHaveValue(THREE_INCOMING);
			expect(heading("incoming")).toHaveAttribute("aria-pressed", "true");
		});

		it("marks a heading mixed while only some of its lines are taken", async () => {
			await click(line("theirs two"));

			expect(heading("incoming")).toHaveAttribute("aria-pressed", "mixed");
		});

		it("shows how much of each side is taken", async () => {
			await click(line("theirs two"));
			await click(heading("current"));

			expect(within(heading("current")).getByText("Taken")).toBeVisible();
			expect(
				within(heading("incoming")).getByText(/1 of 3\s+lines/),
			).toBeVisible();
		});

		it("says a side is unresolved while neither is taken", () => {
			expect(within(heading("current")).getByText("Unresolved")).toBeVisible();
		});

		it("says a side was not taken once the other resolves the conflict", async () => {
			await click(heading("current"));

			expect(within(heading("incoming")).getByText("Not taken")).toBeVisible();
		});

		it("takes the rest of a side once some of it is taken", async () => {
			await click(line("ours two"));

			await press("Take Rest of Current for conflict 1");

			expect(output()).toHaveValue(THREE_CURRENT);
		});

		it("names the side whose rest each Take Rest takes", async () => {
			await click(line("ours two"));
			await click(line("theirs two"));

			expect(
				screen
					.getAllByRole("button", { name: /^Take Rest of/ })
					.map((button) => button.getAttribute("aria-label")),
			).toEqual([
				"Take Rest of Current for conflict 1",
				"Take Rest of Incoming for conflict 1",
			]);
		});

		it("removes a side once all of it is taken", async () => {
			await press("Take Incoming for conflict 1");
			await click(line("ours two"));

			await press("Remove Incoming from conflict 1");

			expect(output()).toHaveValue("first\nours two\nlast\n");
		});
	});

	describe("counting the conflicts left", () => {
		beforeEach(async () => {
			await host.open();
		});

		it("counts them in the warning color", () => {
			expect(screen.getByText("1 conflict left")).toHaveClass("text-warning");
		});

		it("says every conflict is resolved once each has a side taken", async () => {
			await click(heading("current"));

			expect(screen.getByText("All resolved")).toHaveClass("text-success");
			expect(screen.queryByText(/left$/)).toBeNull();
		});
	});

	describe("when one side deleted the conflicting lines", () => {
		beforeEach(async () => {
			host.holds(sidesOf(mergedRegion("a"), conflictRegion([], ["B"])));
			await host.open();
		});

		it("resolves the conflict to the deletion when that side is taken", async () => {
			await click(heading("current"));

			expect(heading("current")).toHaveAttribute("aria-pressed", "true");
			expect(output()).toHaveValue("a");
			expect(screen.getByRole("button", { name: SAVE })).toBeEnabled();
		});

		it("resolves the conflict to the deletion when all of that side is taken", async () => {
			await press(TAKE_ALL_CURRENT);

			expect(screen.getByRole("button", { name: SAVE })).toBeEnabled();
		});
	});

	it("offers neither side of a file with no conflict in it", async () => {
		host.holds(sidesOf(mergedRegion("already resolved")));

		await host.open();

		expect(
			screen.getByRole("button", { name: "Take All Current" }),
		).toBeDisabled();
		expect(
			screen.getByRole("button", { name: "Take All Incoming" }),
		).toBeDisabled();
		expect(output()).toHaveValue("already resolved");
	});
});
