import { shortcutModifier } from "../keyboard.js";
import {
	continueList,
	type FieldState,
	linkSelection,
	pasteAsLink,
	prefixLines,
	type TextEdit,
	wrapSelection,
} from "./markdown-editing.js";
import { applyEdit, fieldState } from "./text-area-edit.js";

type FieldEvent<E extends Event> = E & {
	readonly currentTarget: HTMLTextAreaElement;
};

interface CommentEditorView {
	/** Whether the comment is being sent or dropped, which holds its text still. */
	readonly underway: boolean;
	readonly submitDisabled: boolean;
	readonly submit: () => void;
	readonly togglePreview: () => void;
	readonly escape: () => void;
}

/** Reads the keys as GitHub's comment box does. Enter starts a new line, and a
 *  list goes on to its next item. Cmd+Enter submits, Cmd+B, I, E and K write
 *  bold, italic, code and a link, and Cmd+Shift+P shows the comment as it will
 *  render. */
export function onCommentKeys(view: CommentEditorView) {
	return (event: FieldEvent<KeyboardEvent>) => {
		if (event.isComposing) return;

		if (leaves(event) || submits(event)) event.preventDefault();
		if (!view.underway) takeKey(event, view);
	};
}

const leaves = (event: KeyboardEvent) => event.key === "Escape";
const submits = (event: KeyboardEvent) =>
	event.key === "Enter" && (event.metaKey || event.ctrlKey);

function takeKey(
	event: FieldEvent<KeyboardEvent>,
	view: CommentEditorView,
): void {
	if (leaves(event)) view.escape();
	else if (submits(event)) submit(view);
	else if (event.key === "Enter") startNextItem(event);
	else if (shortcutModifier(event) && !event.altKey) takeShortcut(event, view);
}

function submit(view: CommentEditorView): void {
	if (!view.submitDisabled) view.submit();
}

/** Links the selected text where the reader pastes a URL over it. */
export function onCommentPaste(view: Pick<CommentEditorView, "underway">) {
	return (event: FieldEvent<ClipboardEvent>) => {
		if (view.underway) return;

		const pasted = event.clipboardData?.getData("text/plain") ?? "";
		const edit = pasteAsLink(fieldState(event.currentTarget), pasted);
		if (!edit) return;

		event.preventDefault();
		applyEdit(event.currentTarget, edit);
	};
}

function startNextItem(event: FieldEvent<KeyboardEvent>): void {
	if (event.shiftKey || event.altKey) return;

	const edit = continueList(fieldState(event.currentTarget));
	if (!edit) return;

	event.preventDefault();
	applyEdit(event.currentTarget, edit);
}

function takeShortcut(
	event: FieldEvent<KeyboardEvent>,
	view: CommentEditorView,
): void {
	if (event.shiftKey && event.code === "KeyP") {
		event.preventDefault();
		event.stopPropagation();
		view.togglePreview();
		return;
	}

	const edit = markdownEdit(event, fieldState(event.currentTarget));
	if (!edit) return;

	event.preventDefault();
	event.stopPropagation();
	applyEdit(event.currentTarget, edit);
}

function markdownEdit(
	event: KeyboardEvent,
	state: FieldState,
): TextEdit | null {
	return event.shiftKey
		? linePrefix(event.code, state)
		: selectionMark(event.key.toLowerCase(), state);
}

function linePrefix(code: string, state: FieldState): TextEdit | null {
	switch (code) {
		case "Digit7":
			return prefixLines(state, "1. ");
		case "Digit8":
			return prefixLines(state, "- ");
		case "Period":
			return prefixLines(state, "> ");
		default:
			return null;
	}
}

function selectionMark(key: string, state: FieldState): TextEdit | null {
	switch (key) {
		case "b":
			return wrapSelection(state, "**");
		case "i":
			return wrapSelection(state, "_");
		case "e":
			return wrapSelection(state, "`");
		case "k":
			return linkSelection(state);
		default:
			return null;
	}
}
