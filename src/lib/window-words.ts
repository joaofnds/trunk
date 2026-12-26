import type {
	CommandError,
	CommandReplies,
	ErrorCode,
} from "./command-replies.js";

type Words = (happened: string, command: keyof CommandReplies) => string;

const outsideTheMergeEditor: Words = (happened) =>
	`${happened}, so resolve it outside the merge editor.`;

/** What to do next, where that is a part of the window. The terminal app shows
 *  the same failures, so git's own message only says what happened. */
const WORDS: Partial<Record<ErrorCode, Words>> = {
	binary_conflict: outsideTheMergeEditor,
	link_conflict: outsideTheMergeEditor,
	unclosed_conflict: (happened) =>
		`${happened}. Fix the markers in your editor, then open it here again.`,
	file_conflicted: (happened) =>
		`${happened}. Resolve it from Conflicted files.`,
	conflict_changed: (happened, command) =>
		command === "save_merge_result"
			? "This conflict changed after the editor opened. Copy your draft and reopen the file to review it before staging."
			: happened,
	rebase_todo_stale: () =>
		"The branch changed after the rebase editor opened. Open it again to see the current commits.",
	undo_stale: (_, command) =>
		command === "restore_branch"
			? "HEAD has moved since Undo was pressed, so nothing was undone"
			: "HEAD is no longer the commit Undo was pressed on, so nothing was undone",
};

export function inWindowWords(
	{ code, message }: CommandError,
	command: keyof CommandReplies,
): string {
	return WORDS[code]?.(message, command) ?? message;
}
