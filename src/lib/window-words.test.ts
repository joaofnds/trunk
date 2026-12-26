import { describe, expect, it } from "vitest";
import type { CommandReplies, ErrorCode } from "./command-replies.js";
import { inWindowWords } from "./window-words.js";

interface Failure {
	readonly command: keyof CommandReplies;
	readonly code: ErrorCode;
	readonly message: string;
	readonly shown: string;
}

const FAILURES: readonly Failure[] = [
	{
		command: "stage_file",
		code: "file_conflicted",
		message: "a.txt now has a conflict",
		shown: "a.txt now has a conflict. Resolve it from Conflicted files.",
	},
	{
		command: "get_merge_sides",
		code: "binary_conflict",
		message: "logo.png is binary",
		shown: "logo.png is binary, so resolve it outside the merge editor.",
	},
	{
		command: "get_merge_sides",
		code: "link_conflict",
		message: "logo.png is a symbolic link on one side",
		shown:
			"logo.png is a symbolic link on one side, so resolve it outside the merge editor.",
	},
	{
		command: "get_merge_sides",
		code: "unclosed_conflict",
		message: "a.txt has a conflict whose markers do not close",
		shown:
			"a.txt has a conflict whose markers do not close. Fix the markers in your editor, then open it here again.",
	},
	{
		command: "save_merge_result",
		code: "conflict_changed",
		message: "The conflict changed after it was read",
		shown:
			"This conflict changed after the editor opened. Copy your draft and reopen the file to review it before staging.",
	},
	{
		command: "mark_conflicts_resolved",
		code: "conflict_changed",
		message: "a.txt changed. Review the file before marking it resolved.",
		shown: "a.txt changed. Review the file before marking it resolved.",
	},
	{
		command: "start_interactive_rebase",
		code: "rebase_todo_stale",
		message: "The branch changed after its commits were read",
		shown:
			"The branch changed after the rebase editor opened. Open it again to see the current commits.",
	},
	{
		command: "undo_commit",
		code: "undo_stale",
		message: "HEAD is no longer the commit to undo, so nothing was undone",
		shown:
			"HEAD is no longer the commit Undo was pressed on, so nothing was undone",
	},
	{
		command: "restore_branch",
		code: "undo_stale",
		message: "HEAD is no longer where it was seen, so nothing was undone",
		shown: "HEAD has moved since Undo was pressed, so nothing was undone",
	},
	{
		command: "stage_file",
		code: "git_locked",
		message: "the index is locked",
		shown: "the index is locked",
	},
];

describe("inWindowWords", () => {
	it.each(FAILURES)("shows $code from $command as “$shown”", (failure) => {
		expect(inWindowWords(failure, failure.command)).toBe(failure.shown);
	});
});
