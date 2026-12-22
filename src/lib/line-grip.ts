import type { HTMLButtonAttributes } from "svelte/elements";
import type { HunkLinePlace, SelectedLines } from "./line-selection.svelte.js";

/** What a press on a line's number does. */
export type LineGrip = Pick<
	HTMLButtonAttributes,
	"onmousedown" | "onkeydown" | "onclick"
>;

/** The grip that selects a line of a hunk, or null where a press on its number
 *  selects nothing. */
export function hunkLineGrip(
	selection: SelectedLines,
	place: HunkLinePlace,
): LineGrip | null {
	const line = place.lines[place.lineIndex];
	if (!line || !selection.selects(line)) return null;

	return {
		onmousedown: (event) => void selection.press(place, event),
		onkeydown(event) {
			if (event.key !== "Enter" && event.key !== " ") return;

			event.preventDefault();
			void selection.toggle(
				place,
				new MouseEvent("click", { shiftKey: event.shiftKey }),
			);
		},
	};
}
