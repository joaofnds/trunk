import type { Attachment } from "svelte/attachments";
import { inputMethodTakes } from "../keyboard.js";

/** For a question that opens inside the card or the row it is about, below the end of
 *  a scrolled list at times. It starts on its Cancel, so Escape and Enter answer the
 *  question rather than what is behind it, and what asked has the focus back once it
 *  closes. */
export function asksInPlace(cancel: () => void): Attachment<HTMLElement> {
	return (question) => {
		const asked = document.activeElement;
		question.scrollIntoView({ block: "nearest" });
		question.querySelector("button")?.focus({ preventScroll: true });

		function key(event: KeyboardEvent) {
			if (event.key !== "Escape" || inputMethodTakes(event)) return;

			event.preventDefault();
			event.stopPropagation();
			cancel();
		}
		question.addEventListener("keydown", key);

		return () => {
			question.removeEventListener("keydown", key);
			const focused = document.activeElement;
			const holdsFocus =
				focused === document.body || question.contains(focused);
			if (holdsFocus && asked instanceof HTMLElement) {
				asked.focus({ preventScroll: true });
			}
		};
	};
}
