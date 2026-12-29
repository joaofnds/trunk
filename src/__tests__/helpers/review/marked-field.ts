import type { TextEdit } from "../../../lib/review/markdown-editing.js";

function markedField(marked: string) {
	const caret = marked.indexOf("|");
	if (caret >= 0) {
		const value = marked.slice(0, caret) + marked.slice(caret + 1);
		return { value, selectionStart: caret, selectionEnd: caret };
	}

	const start = marked.indexOf("[");
	const end = marked.indexOf("]") - 1;
	const value = marked.replace("[", "").replace("]", "");

	return { value, selectionStart: start, selectionEnd: end };
}

function markSelection(value: string, edit: TextEdit): string {
	const next = value.slice(0, edit.start) + edit.text + value.slice(edit.end);
	if (edit.selectionStart === edit.selectionEnd) {
		return `${next.slice(0, edit.selectionStart)}|${next.slice(edit.selectionStart)}`;
	}

	return `${next.slice(0, edit.selectionStart)}[${next.slice(edit.selectionStart, edit.selectionEnd)}]${next.slice(edit.selectionEnd)}`;
}

export function applyEdit(
	edit: (f: ReturnType<typeof markedField>) => TextEdit | null,
	before: string,
): string | null {
	const field = markedField(before);
	const result = edit(field);

	return result && markSelection(field.value, result);
}
