import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	removed,
} from "../../__tests__/helpers/changed-file.js";
import { hunksWith } from "../../__tests__/helpers/diff/diff-hunks.js";
import { gutterOf } from "../../__tests__/helpers/diff/diff-lines.js";
import { threadsWith } from "../../__tests__/helpers/diff/diff-threads.js";
import { FakeHunkCommands } from "../../__tests__/helpers/diff/fake-hunk-commands.js";
import { FakeSelectedLines } from "../../__tests__/helpers/diff/fake-selected-lines.js";
import { describeInlineThread } from "../../__tests__/helpers/diff/inline-thread-behavior.js";
import { describeLineCredit } from "../../__tests__/helpers/diff/line-credit-behavior.js";
import { numberedHunk } from "../../__tests__/helpers/diff/long-diff.js";
import {
	COMPOSER_TEXT,
	composerOn,
} from "../../__tests__/helpers/diff/open-composer.js";
import {
	HUNK_LAYOUTS,
	scrollRowsTo,
	selecting,
} from "../../__tests__/helpers/diff/shown-hunks.js";
import { markerColumnOn } from "../../__tests__/helpers/diff/thread-markers.js";
import { ENDING_NOTE } from "../../__tests__/helpers/diff-parts.js";
import { threadOn } from "../../__tests__/helpers/diff-row-fixture.js";
import { press } from "../../__tests__/helpers/press-button.js";

const long = changedFile([numberedHunk(1, 3000)]);

describe.each(HUNK_LAYOUTS)("hunks shown $layout", ({ show }) => {
	describeInlineThread((thread) =>
		show({ threads: threadsWith({ all: [thread] }) }),
	);
	describeLineCredit(show);

	it("mounts only the rows near the window of a long hunk", () => {
		show({ file: long });

		expect(screen.getAllByText(/^line \d+$/).length).toBeLessThan(200);
	});

	it("says at the line's end that its line ending changed", () => {
		show({
			file: changedFile([
				hunkWith("@@ -1 +1 @@", [
					removed("retries\n", 1),
					added("retries\r\n", 1),
				]),
			]),
		});

		const notes = Array.from(
			document.querySelectorAll<HTMLElement>(ENDING_NOTE),
			(note) => note.dataset.endingNote,
		);
		expect(notes).toEqual(["LF", "CRLF"]);
	});

	describe("while review threads are hidden", () => {
		it("still offers a comment on the whole hunk", () => {
			show({ threads: threadsWith({ filter: "none" }) });

			expect(
				screen.getByRole("button", { name: "Comment hunk" }),
			).toBeInTheDocument();
		});

		it("still offers a comment on the selected lines", () => {
			show({
				threads: threadsWith({ filter: "none" }),
				hunks: hunksWith({
					selection: new FakeSelectedLines({ lines: [0] }),
				}),
			});

			expect(
				screen.getByRole("button", { name: "Comment lines (1)" }),
			).toBeInTheDocument();
		});
	});

	describe("the handle beside a line", () => {
		it.each([
			["added one", "Select added line 11"],
			["removed one", "Select removed line 11"],
		])("names the line it selects beside %s", (text, name) => {
			show();

			expect(gutterOf(text)).toHaveAccessibleName(name);
		});

		it("selects its line after the reader scrolled to it", async () => {
			const lines = numberedHunk(1, 3000).lines.with(
				2500,
				added("far down", 2501),
			);
			const selection = new FakeSelectedLines();
			show({
				file: changedFile([hunkWith("@@ -1,3000 +1,3000 @@", lines)]),
				hunks: hunksWith({ selection }),
			});
			await scrollRowsTo(2500 * 18);

			await fireEvent.mouseDown(gutterOf("far down"));

			expect(selection.pressed).toEqual([
				{ hunkIndex: 0, lineIndex: 2500, lines },
			]);
		});
	});

	describe("the selection's actions", () => {
		it("comments on the selected lines", async () => {
			const commands = new FakeHunkCommands();
			show({ hunks: { ...selecting([0, 3]), commands } });

			await press("Comment on 2 Lines");

			expect(commands.asked).toMatchObject([
				{ command: "comment", part: "lines", place: { hunkIndex: 0 } },
			]);
		});

		it("lists the selected lines' history", async () => {
			const listed: string[] = [];
			show({
				hunks: selecting([3], { history: () => listed.push("history") }),
			});

			await press("Line History");

			expect(listed).toEqual(["history"]);
		});

		it("offers no history where the lines have none to list", () => {
			show({ hunks: selecting([3], { history: null }) });

			expect(screen.queryByRole("button", { name: "Line History" })).toBeNull();
		});

		it("offers no comment where the selection takes none", () => {
			show({
				hunks: selecting([3], { commentLineCount: null, history: () => {} }),
			});

			expect(screen.queryByRole("button", { name: /^Comment on/ })).toBeNull();
		});

		it("draws nothing where none is placed", () => {
			show({
				hunks: hunksWith({
					selection: new FakeSelectedLines({ lines: [3] }),
				}),
			});

			expect(screen.queryByRole("button", { name: /^Comment on/ })).toBeNull();
		});
	});

	describe("the column of thread counts", () => {
		it("stays on a line no thread hangs on, so the code stays aligned", () => {
			show({ threads: threadsWith({ all: [threadOn("t1", "New", 11)] }) });

			expect(markerColumnOn("removed one")).toBeInTheDocument();
		});

		it("stays while threads are hidden and comments withheld", () => {
			show({
				threads: threadsWith({
					all: [threadOn("t1", "New", 11)],
					filter: "none",
				}),
				commentOffer: { kind: "none" },
			});

			expect(markerColumnOn("removed one")).toBeInTheDocument();
		});

		it("stays on a merge, where a whole-file thread can show", () => {
			show({ commentOffer: { kind: "refused", reason: "a merge" } });

			expect(markerColumnOn("removed one")).toBeInTheDocument();
		});
	});

	describe("the open composer", () => {
		it("scrolls into view when it opens below the window", async () => {
			const view = show({ file: long });

			await view.rerender({ composer: composerOn(2500) });

			expect(screen.getByText(COMPOSER_TEXT)).toBeInTheDocument();
		});

		it("leaves the reader where they scrolled when it is rebuilt in place", async () => {
			const view = show({ file: long });
			await view.rerender({ composer: composerOn(2500) });
			await scrollRowsTo(0);

			await view.rerender({ composer: composerOn(2500) });

			expect(screen.queryByText(COMPOSER_TEXT)).toBeNull();
		});
	});
});
