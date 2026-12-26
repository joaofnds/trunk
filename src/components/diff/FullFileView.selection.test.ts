import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { lineOf } from "../../__tests__/helpers/diff/diff-lines.js";
import { threadsWith } from "../../__tests__/helpers/diff/diff-threads.js";
import {
	commentAction,
	dragOver,
	numberOf,
	scrollToLine,
	selectedLines,
} from "../../__tests__/helpers/diff/full-file-selection.js";
import { composerOn } from "../../__tests__/helpers/diff/open-composer.js";
import { showFullFile } from "../../__tests__/helpers/diff/shown-full-file.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import FullFileView from "./FullFileView.svelte";

beforeEach(() => stubLayout({ width: 900, height: 400 }));

describe(FullFileView, () => {
	describe("line selection", () => {
		it("offers no comment while nothing is selected", () => {
			showFullFile();

			expect(commentAction()).toBeNull();
		});

		it("selects the line whose number is clicked", async () => {
			showFullFile();

			await fireEvent.click(numberOf("added one"));

			expect(selectedLines()).toEqual(["added one"]);
		});

		it("names the line a number selects", () => {
			showFullFile();

			expect(numberOf("added one")).toHaveAccessibleName(
				"Select added line 11",
			);
		});

		it("gives a removed line no number to select it by", () => {
			showFullFile();

			expect(
				within(lineOf("removed one")).queryByRole("button"),
			).not.toBeInTheDocument();
		});

		it("keeps the webview from selecting text on a press", async () => {
			showFullFile();

			const proceeds = await fireEvent.mouseDown(numberOf("added one"));

			expect(proceeds).toBe(false);
		});

		it("selects from the pressed line to the one the pointer reaches", async () => {
			const { commands } = showFullFile();

			await fireEvent.mouseDown(numberOf("added one"));
			await dragOver("added three");
			await fireEvent.mouseUp(window);
			await fireEvent.keyDown(window, { key: "c" });

			expect(commands.commented).toEqual([[1, 2, 3, 4]]);
		});

		// WebKit reports no held button on the hovers a scroll causes mid-drag.
		it("keeps the drag alive across a hover that reports no held button", async () => {
			showFullFile();

			await fireEvent.mouseDown(numberOf("added one"));
			await dragOver("added two", 0);
			await dragOver("added two");

			expect(selectedLines()).toEqual(["added one", "added two"]);
		});

		it("leaves the selection alone on a hover that reports no held button", async () => {
			showFullFile();

			await fireEvent.mouseDown(numberOf("added one"));
			await dragOver("added two", 0);

			expect(selectedLines()).toEqual(["added one"]);
		});

		it("stops a drag at the last line before a removed one", async () => {
			showFullFile();

			await fireEvent.mouseDown(numberOf("added one"));
			await dragOver("removed one");

			expect(selectedLines()).toEqual(["added one"]);
		});

		it("follows the pointer no further once the button is released", async () => {
			showFullFile();

			await fireEvent.mouseDown(numberOf("added one"));
			await fireEvent.mouseUp(window);
			await dragOver("added three");

			expect(selectedLines()).toEqual(["added one"]);
		});

		describe("in a file longer than the pane", () => {
			const longFile = changedFile([
				hunkWith(
					"@@ -1,3000 +1,3000 @@",
					Array.from({ length: 3000 }, (_, index) =>
						unchanged(`line ${index}`, index + 1),
					),
				),
			]);

			it("extends a selection past the lines a scroll took off screen", async () => {
				showFullFile({ file: longFile });

				await fireEvent.click(numberOf("line 10"));
				await scrollToLine(2500);
				await fireEvent.click(numberOf("line 2500"), { shiftKey: true });

				expect(commentAction()).toHaveAccessibleName("Comment on 2491 lines");
			});

			it("drags a selection past the lines a scroll took off screen", async () => {
				showFullFile({ file: longFile });

				await fireEvent.mouseDown(numberOf("line 10"));
				await scrollToLine(2500);
				await dragOver("line 2500");

				expect(commentAction()).toHaveAccessibleName("Comment on 2491 lines");
			});
		});
	});

	describe("comment on the selection", () => {
		it.each(["commit", "unstaged", "current_file"] as const)(
			"is offered in a %s diff",
			async (diffKind) => {
				showFullFile({ diffKind });

				await fireEvent.click(numberOf("added one"));

				expect(commentAction()).toHaveAccessibleName("Comment on 1 line");
			},
		);

		it("is offered while review threads are hidden", async () => {
			showFullFile({ threads: threadsWith({ filter: "none" }) });

			await fireEvent.click(numberOf("added one"));

			expect(commentAction()).toBeInTheDocument();
		});

		it("is withheld in a staged diff", async () => {
			showFullFile({ diffKind: "staged" });

			await fireEvent.click(numberOf("added one"));

			expect(commentAction()).toBeNull();
		});

		it("is withheld where the diff takes no comments", async () => {
			showFullFile({ takesComments: false });

			await fireEvent.click(numberOf("added one"));

			expect(commentAction()).toBeNull();
		});

		it("is withheld while a comment is being written", async () => {
			showFullFile({
				composer: composerOn(11),
			});

			await fireEvent.click(numberOf("added one"));

			expect(commentAction()).toBeNull();
		});

		it("is offered as soon as a press starts a selection", async () => {
			showFullFile();

			await fireEvent.mouseDown(numberOf("added one"));

			expect(commentAction()).toHaveAccessibleName("Comment on 1 line");
		});

		it("counts the lines of the new file a selection covers", async () => {
			showFullFile();
			await fireEvent.click(numberOf("added one"));

			await fireEvent.click(numberOf("added three"), { shiftKey: true });

			expect(commentAction()).toHaveAccessibleName("Comment on 3 lines");
		});

		it("sits on the last line selected", async () => {
			showFullFile();
			await fireEvent.click(numberOf("added one"));

			await fireEvent.click(numberOf("added three"), { shiftKey: true });

			expect(lineOf("added three")).toContainElement(commentAction());
		});

		it("opens on every line selected", async () => {
			const { commands } = showFullFile();
			await fireEvent.click(numberOf("added one"));
			await fireEvent.click(numberOf("added three"), { shiftKey: true });

			await fireEvent.click(
				screen.getByRole("button", { name: "Comment on 3 lines" }),
			);

			expect(commands.commented).toEqual([[1, 2, 3, 4]]);
		});

		it("follows a selection extended while it is being written", async () => {
			const { commands } = showFullFile();

			await fireEvent.click(numberOf("added one"));
			await fireEvent.click(numberOf("added three"), { shiftKey: true });

			expect(commands.stretched).toEqual([[1, 2, 3, 4]]);
		});

		describe("from the C key", () => {
			it("opens on the selection", async () => {
				const { commands } = showFullFile();
				await fireEvent.click(numberOf("added one"));

				await fireEvent.keyDown(window, { key: "c" });

				expect(commands.commented).toEqual([[1]]);
			});

			it("opens on nothing while the view is hidden", async () => {
				const { commands } = showFullFile({ keysActive: false });
				await fireEvent.click(numberOf("added one"));

				await fireEvent.keyDown(window, { key: "c" });

				expect(commands.commented).toEqual([]);
			});

			it("opens on nothing without a selection", async () => {
				const { commands } = showFullFile();

				await fireEvent.keyDown(window, { key: "c" });

				expect(commands.commented).toEqual([]);
			});

			it("waits for the release while a press is still dragging", async () => {
				const { commands } = showFullFile();
				await fireEvent.mouseDown(numberOf("added one"));

				await fireEvent.keyDown(window, { key: "c" });

				expect(commands.commented).toEqual([]);
			});
		});
	});
});
