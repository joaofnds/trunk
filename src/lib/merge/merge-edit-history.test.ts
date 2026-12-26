import { describe, expect, it } from "vitest";
import {
	afterTwoEdits,
	original,
} from "../../__tests__/helpers/merge/edited-twice.js";
import { editedOutput, MergeEditHistory } from "./merge-edit-history.js";

describe(MergeEditHistory, () => {
	describe("when the file mixes its line endings", () => {
		const edited = "a\r\nb!c\r\nd";

		it("brings back the endings an undo of several edits passes over", () => {
			const history = afterTwoEdits();

			const undone = history.read(
				{ previous: edited, value: "a\nb\nc\nd", ending: "\r\n" },
				"historyUndo",
			);

			expect(undone).toBe(original);
		});

		it("makes the same edits again on a redo", () => {
			const history = afterTwoEdits();
			history.read(
				{ previous: edited, value: "a\nb\nc\nd", ending: "\r\n" },
				"historyUndo",
			);

			const redone = history.read(
				{ previous: original, value: "a\nb!c\nd", ending: "\r\n" },
				"historyRedo",
			);

			expect(redone).toBe(edited);
		});
	});
});

describe(editedOutput, () => {
	it("deletes the chosen separator between visually identical blank lines", () => {
		expect(
			editedOutput({
				previous: "a\r\n\nb",
				value: "a\nb",
				ending: "\r\n",
				range: { start: 1, end: 1 },
			}),
		).toBe("a\nb");
	});

	it("preserves mixed endings on both sides of an edit", () => {
		expect(
			editedOutput({
				previous: "a\r\nb\nc\r\n",
				value: "a\nnew\nb\nc\n",
				ending: "\r\n",
			}),
		).toBe("a\r\nnew\r\nb\nc\r\n");
	});

	it("keeps an unchanged terminating newline when replacing the last line", () => {
		expect(
			editedOutput({ previous: "a\nb\r\n", value: "a\nc\n", ending: "\n" }),
		).toBe("a\nc\r\n");
	});
});
