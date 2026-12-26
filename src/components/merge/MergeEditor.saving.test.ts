import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import {
	conflictRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import {
	click,
	heading,
	output,
	RESET,
	SAVE,
	selectionIn,
	TAKE_ALL_CURRENT,
	typeOutput,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import {
	sidesOf,
	THREE_CURRENT,
	THREE_INCOMING,
	THREE_LINES,
} from "../../__tests__/helpers/merge/merge-sides.js";
import type { HeldReply } from "../../__tests__/helpers/next-replies.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import MergeEditor from "./MergeEditor.svelte";

const COMMAND_RETURN = { key: "Enter", metaKey: true };

let host: MergeEditorHost;

beforeEach(() => {
	host = MergeEditorHost.untilTestEnds();
	host.holds(THREE_LINES);
});

describe(MergeEditor, () => {
	it("refuses to save while a conflict has no side taken", async () => {
		await host.open();

		expect(screen.getByRole("button", { name: SAVE })).toBeDisabled();
	});

	it("saves once every conflict has a side taken", async () => {
		await host.open();
		await click(heading("current"));

		await press(SAVE);

		expect(host.sent("save_merge_result")).toEqual([
			{
				path: "/repo",
				filePath: "src/main.ts",
				expectedRevision: "snapshot",
				content: THREE_CURRENT,
			},
		]);
	});

	it("saves typed output with the file's own line endings", async () => {
		host.holds(
			sidesOf(
				mergedRegion("first\r"),
				conflictRegion(["ours\r"], ["theirs\r"]),
				mergedRegion("last\r", ""),
			),
		);
		await host.open();
		await press(TAKE_ALL_CURRENT);
		await typeOutput("first\nmine\nlast\n");

		await press(SAVE);

		expect(host.saved).toEqual(["first\r\nmine\r\nlast\r\n"]);
	});

	describe("from the keyboard", () => {
		it("saves once every conflict has a side taken", async () => {
			await host.open();
			await click(heading("incoming"));

			await fireEvent.keyDown(window, COMMAND_RETURN);

			expect(host.saved).toEqual([THREE_INCOMING]);
		});

		it("saves while the user types in the Output", async () => {
			await host.open();
			await click(heading("incoming"));

			await fireEvent.keyDown(output(), COMMAND_RETURN);

			expect(host.saved).toEqual([THREE_INCOMING]);
		});

		it("saves with Control-Return off macOS", async () => {
			runOnPlatform("Linux x86_64");
			await host.open();
			await click(heading("incoming"));

			await fireEvent.keyDown(window, { key: "Enter", ctrlKey: true });

			expect(host.saved).toEqual([THREE_INCOMING]);
		});

		it("ignores the key while a conflict has no side taken", async () => {
			await host.open();

			await fireEvent.keyDown(window, COMMAND_RETURN);

			expect(host.saved).toEqual([]);
		});

		it("ignores the repeats of a held key", async () => {
			await host.open();
			await click(heading("incoming"));

			await fireEvent.keyDown(window, { ...COMMAND_RETURN, repeat: true });

			expect(host.saved).toEqual([]);
		});

		it("leaves the key to a field outside the editor", async () => {
			await host.open();
			await click(heading("incoming"));
			const field = document.createElement("input");
			document.body.append(field);
			onTestFinished(() => field.remove());
			field.focus();

			await fireEvent.keyDown(field, COMMAND_RETURN);

			expect(host.saved).toEqual([]);
		});
	});

	describe("while a save is under way", () => {
		let save: HeldReply<"save_merge_result">;

		beforeEach(async () => {
			save = host.holdNextReply("save_merge_result");
			await host.open();
			await press(TAKE_ALL_CURRENT);
			await typeOutput("first draft");
			output().setSelectionRange(1, 4, "backward");
			await press(SAVE);
		});

		it("shows the button as busy under its own label", () => {
			const button = screen.getByRole("button", { name: SAVE });

			expect(button).toHaveAttribute("aria-busy", "true");
			expect(button).toBeEnabled();
		});

		it("freezes the output the user approved", () => {
			expect(output()).toHaveAttribute("readonly");
			expect(
				screen.getByRole("button", { name: TAKE_ALL_CURRENT }),
			).toBeDisabled();
			expect(screen.getByRole("button", { name: RESET })).toBeDisabled();
			expect(heading("current")).toBeDisabled();
		});

		it("hands the output back where the user left it once the save fails", async () => {
			const editing = output();

			save.reject({ code: "stage_failed", message: "index changed" });
			await repliesShown();

			expect(output()).toBe(editing);
			expect(editing).not.toHaveAttribute("readonly");
			expect(editing).toHaveValue("first draft");
			expect(selectionIn(editing)).toEqual([1, 4, "backward"]);
			expect(
				screen.getByRole("button", { name: TAKE_ALL_CURRENT }),
			).toBeEnabled();
			expect(screen.getByRole("button", { name: RESET })).toBeEnabled();
		});

		it("says the resolution is in the file it wrote but could not stage", async () => {
			save.reject({
				code: "git_locked",
				message: "The index is locked.",
				working_revision: "after-write",
			});
			await repliesShown();

			expect(errorsShown()).toEqual([
				"Your resolution is in src/main.ts. Use + on that file to stage it when ready. The index is locked.",
			]);
		});

		it("saves the next edit over the file it wrote but could not stage", async () => {
			host.holds({
				...sidesOf(mergedRegion("first draft")),
				revision: "after-write",
			});
			save.reject({
				code: "stage_failed",
				message: "Retry",
				working_revision: "after-write",
			});
			await repliesShown();
			await typeOutput("edited retry");
			await host.showFile("src/other.ts");
			await host.showFile("src/main.ts");

			await press(SAVE);

			expect(host.sent("save_merge_result").at(-1)).toEqual({
				path: "/repo",
				filePath: "src/main.ts",
				expectedRevision: "after-write",
				content: "edited retry",
			});
		});
	});

	describe("when a conflict is still empty in a typed Output", () => {
		const typed = "first\nlast\n// unrelated comment";

		beforeEach(async () => {
			await host.open();
			await typeOutput(typed);
		});

		it("counts it as a block to review", () => {
			expect(screen.getByText("1 block to review")).toBeVisible();
		});

		it("saves it once the user confirms it is meant to be empty", async () => {
			host.dialog.confirms();

			await press("Review and Save…");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.saved).toEqual([typed]);
		});

		it("saves nothing when the user declines", async () => {
			await press("Review and Save…");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.saved).toEqual([]);
			expect(output()).toHaveValue(typed);
		});
	});
});
