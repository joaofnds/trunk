import type { Attachment } from "svelte/attachments";
import { inputMethodTakes } from "../keyboard.js";

/** Closes what floats over the app on Escape, wherever the focus is, and on a
 *  press outside this element. Hold the control that opens it in the element
 *  too when that control closes it again, or its press closes and reopens it.
 *  In a tab in the background it hears nothing, since both were meant for the
 *  tab in front. */
export function dismissible(close: () => void): Attachment<HTMLElement> {
	return (element) => {
		const inBackground = () => element.closest("[inert]") !== null;

		function press(event: PointerEvent) {
			const inside =
				event.target instanceof Node && element.contains(event.target);
			if (inside || inBackground()) return;

			close();
		}

		function key(event: KeyboardEvent) {
			if (event.key !== "Escape" || inputMethodTakes(event)) return;

			if (inBackground()) return;

			event.preventDefault();
			event.stopImmediatePropagation();
			close();
		}

		const listening = new AbortController();
		const signal = listening.signal;
		window.addEventListener("pointerdown", press, { capture: true, signal });
		window.addEventListener("keydown", key, { capture: true, signal });

		return () => listening.abort();
	};
}
