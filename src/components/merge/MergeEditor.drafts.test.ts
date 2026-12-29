import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	conflictRegion,
	makeMergeSides,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import {
	click,
	keptDraft,
	line,
	output,
	SAVE,
	TAKE_ALL_CURRENT,
	typeOutput,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import {
	sidesOf,
	THREE_LINES,
} from "../../__tests__/helpers/merge/merge-sides.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { CommandError } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";
import { TakenLines } from "../../lib/merge/taken-lines.js";
import MergeEditor from "./MergeEditor.svelte";

const CHANGED = {
	...sidesOf(mergedRegion("new context"), conflictRegion(["ours"], ["theirs"])),
	revision: "changed",
};

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
	host.holds(THREE_LINES);
});

describe(MergeEditor, () => {
	describe("while another file is open", () => {
		it("keeps the lines taken in a file", async () => {
			await host.open();
			await click(line("theirs two"));
			await host.showFile("src/other.ts");
			const inOther = output().value;

			await host.showFile("src/main.ts");

			expect(inOther).toBe("first\nlast\n");
			expect(output()).toHaveValue("first\ntheirs two\nlast\n");
		});

		it("keeps the output typed in a file", async () => {
			await host.open();
			await typeOutput("typed by hand");
			await host.showFile("src/other.ts");
			const inOther = output().value;

			await host.showFile("src/main.ts");

			expect(inOther).toBe("first\nlast\n");
			expect(output()).toHaveValue("typed by hand");
		});
	});

	it("keeps the lines taken in a file after the editor closes on it", async () => {
		await host.open();
		await click(line("theirs two"));
		host.leave();

		await host.open();

		expect(output()).toHaveValue("first\ntheirs two\nlast\n");
	});

	it("forgets the lines taken in a file once it is resolved", async () => {
		await host.open();
		await click(line("theirs two"));
		await press(SAVE);
		host.leave();

		await host.open();

		expect(output()).toHaveValue("first\nlast\n");
	});

	describe("when the file moved on since the output was typed", () => {
		beforeEach(async () => {
			await host.open();
			await typeOutput("my unsaved draft");
			await host.showFile("src/other.ts");
			host.holds(CHANGED);
			await host.showFile("src/main.ts");
		});

		it("offers the draft to read and not to save", () => {
			expect(keptDraft()).toHaveValue("my unsaved draft");
			expect(keptDraft()).toHaveAttribute("readonly");
			expect(screen.queryByRole("button", { name: /Save/ })).toBeNull();
		});

		it("copies the draft", async () => {
			await press("Copy Draft");

			expect(host.clipboard.text).toBe("my unsaved draft");
		});

		it("still offers the draft after another file was open", async () => {
			await host.showFile("src/other.ts");

			await host.showFile("src/main.ts");

			expect(keptDraft()).toHaveValue("my unsaved draft");
		});

		it("opens the file as it is now once the draft is discarded", async () => {
			await press("Discard Draft and Reopen");

			expect(output()).toHaveValue("new context");
			expect(screen.getByRole("button", { name: SAVE })).toBeDisabled();
		});
	});

	describe("when the file moved on since lines were taken", () => {
		beforeEach(async () => {
			await host.open();
			await click(line("theirs two"));
			await host.showFile("src/other.ts");
			host.holds(CHANGED);
			await host.showFile("src/main.ts");
		});

		it("offers the output those lines made", () => {
			expect(keptDraft()).toHaveValue("first\ntheirs two\nlast\n");
		});

		it("takes none of them in the file as it is now", async () => {
			await press("Discard Draft and Reopen");

			expect(output()).toHaveValue("new context");
		});
	});

	it("offers the draft back at once when git refuses to save over a changed file", async () => {
		host.refuses("save_merge_result", {
			code: "conflict_changed",
			message: "The revision changed",
		});
		await host.open();
		await press(TAKE_ALL_CURRENT);
		await typeOutput("my edits");

		await press(SAVE);

		expect(keptDraft()).toHaveValue("my edits");
		expect(screen.queryByRole("button", { name: /Save/ })).toBeNull();
	});

	describe("when a save is refused while another file is open", () => {
		beforeEach(async () => {
			const save = host.holdNextReply("save_merge_result");
			await host.open();
			await press(TAKE_ALL_CURRENT);
			await typeOutput("first draft");
			await press(SAVE);
			await host.showFile("src/other.ts");
			await typeOutput("second draft");

			save.reject({ code: "conflict_changed", message: "Revision changed" });
			await repliesShown();
		});

		it("leaves the open file to its user", () => {
			expect(output()).toHaveValue("second draft");
			expect(output()).not.toHaveAttribute("readonly");
		});

		it("offers the refused draft back in its own file", async () => {
			await host.showFile("src/main.ts");

			expect(keptDraft()).toHaveValue("first draft");
		});
	});

	it("keeps a file frozen while its save runs and another file is open", async () => {
		host.holdNextReply("save_merge_result");
		await host.open();
		await press(TAKE_ALL_CURRENT);
		await typeOutput("first draft");
		await press(SAVE);

		await host.showFile("src/other.ts");
		await host.showFile("src/main.ts");

		expect(output()).toHaveValue("first draft");
		expect(output()).toHaveAttribute("readonly");
	});

	describe("when git refuses to save over a changed file with its own line endings", () => {
		beforeEach(async () => {
			host.holds(
				sidesOf(
					mergedRegion("first\r"),
					conflictRegion(["ours"], ["theirs"]),
					mergedRegion("last"),
				),
			);
			host.refuses("save_merge_result", {
				code: "conflict_changed",
				message: "The revision changed",
			});
			await host.open();
			await press(TAKE_ALL_CURRENT);
			await press(SAVE);
		});

		it("still says why after another file was open", async () => {
			await host.showFile("src/other.ts");

			await host.showFile("src/main.ts");

			expect(
				screen.getByText(/This conflict changed after the editor opened/),
			).toBeVisible();
		});

		it("copies the draft with the file's own line endings", async () => {
			await press("Copy Draft");

			expect(host.clipboard.text).toBe("first\r\nours\nlast");
		});
	});

	describe.each<CommandError["code"]>(["missing_file", "unclosed_conflict"])(
		"when the file cannot be read for a %s",
		(code) => {
			beforeEach(async () => {
				host.picks.set(
					{ repo: "/repo", path: pathKey("src/main.ts") },
					"snapshot",
					{
						taken: TakenLines.NONE,
						draft: { text: "my unsaved output", typed: true },
					},
				);
				host.refuses("get_merge_sides", {
					code,
					message: "Working file cannot be read",
				});
				await host.open();
			});

			it("offers the draft to read", () => {
				expect(keptDraft()).toHaveValue("my unsaved output");
			});

			it("opens the draft to edit once a retry reads the file", async () => {
				host.holds(makeMergeSides());

				await press("Retry");

				expect(output()).toHaveValue("my unsaved output");
			});
		},
	);
});
