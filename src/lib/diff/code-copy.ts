import { SelectedCode } from "./selected-code.js";

export function copiedCode(selection: Selection): string | undefined {
	return SelectedCode.in(selection)?.text;
}

function editable(target: EventTarget | null) {
	return (
		target instanceof HTMLInputElement ||
		target instanceof HTMLTextAreaElement ||
		(target instanceof HTMLElement && target.isContentEditable)
	);
}

export function installCodeCopy(document: Document) {
	function copy(event: ClipboardEvent) {
		if (event.defaultPrevented || !event.clipboardData) return;

		if (editable(event.target)) return;

		const selection = document.getSelection();
		const text = selection ? copiedCode(selection) : undefined;
		if (text === undefined) return;

		event.preventDefault();
		event.clipboardData.setData("text/plain", text);
	}

	document.addEventListener("copy", copy);

	return () => document.removeEventListener("copy", copy);
}
