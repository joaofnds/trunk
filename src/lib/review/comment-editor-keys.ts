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
import type { CommentDraft } from "./review-composer.svelte.js";
import { applyEdit, fieldState } from "./text-area-edit.js";

type FieldEvent<E extends Event> = E & {
	readonly currentTarget: HTMLTextAreaElement;
};

interface CommentEditorView {
	readonly draft: CommentDraft;
	readonly submit: () => void;
	readonly togglePreview: () => void;
	readonly escape: () => void;
}

export function onCommentKeys(view: CommentEditorView) {
	return (event: FieldEvent<KeyboardEvent>) => {
		if (leaves(event) || submits(event)) event.preventDefault();
		if (view.draft.busy === null) takeKey(event, view);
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
	if (view.draft.savable) view.submit();
}

export function onCommentPaste(view: Pick<CommentEditorView, "draft">) {
	return (event: FieldEvent<ClipboardEvent>) => {
		if (view.draft.busy !== null) return;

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
