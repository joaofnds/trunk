import type { HTMLButtonAttributes } from "svelte/elements";
import type { HunkLinePlace, SelectedLines } from "./line-selection.svelte.js";

export type LineGrip = Pick<
	HTMLButtonAttributes,
	"onmousedown" | "onkeydown" | "onclick"
>;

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
