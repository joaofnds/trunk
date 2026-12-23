import type { FieldState, TextEdit } from "./markdown-editing.js";

export function fieldState(field: HTMLTextAreaElement): FieldState {
	return {
		value: field.value,
		selectionStart: field.selectionStart,
		selectionEnd: field.selectionEnd,
	};
}

/** Inserts through the editing command, which keeps the edit on the field's
 *  undo stack, or sets the text directly where the engine has no such command. */
export function applyEdit(field: HTMLTextAreaElement, edit: TextEdit): void {
	field.setSelectionRange(edit.start, edit.end);
	const inserted =
		edit.text === ""
			? document.execCommand?.("delete")
			: document.execCommand?.("insertText", false, edit.text);
	if (!inserted) {
		field.setRangeText(edit.text, edit.start, edit.end);
		field.dispatchEvent(new Event("input", { bubbles: true }));
	}

	field.setSelectionRange(edit.selectionStart, edit.selectionEnd);
}
