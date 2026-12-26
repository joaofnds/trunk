import type { Attachment } from "svelte/attachments";
import { focusInEditable, keyInDialog } from "./keyboard.js";

export function filterShortcut(focus: () => void): Attachment<HTMLElement> {
	function keydown(event: KeyboardEvent) {
		if (
			event.key !== "/" ||
			event.ctrlKey ||
			event.metaKey ||
			event.altKey ||
			event.defaultPrevented ||
			focusInEditable(event.target instanceof Element ? event.target : null) ||
			keyInDialog(event)
		) {
			return;
		}

		event.preventDefault();
		focus();
	}

	return (node) => {
		node.addEventListener("keydown", keydown);

		return () => node.removeEventListener("keydown", keydown);
	};
}
