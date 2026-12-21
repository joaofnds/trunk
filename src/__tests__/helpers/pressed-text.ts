import type { PressedText } from "../../lib/character-history.js";
import type { Trail } from "../../lib/file-history.js";

/** `piece` selected where it first stands on the line the view drew: `drawn`,
 *  which is by default Git's checkout of the trail's first line where the trail
 *  names one, and that line as Git stores it otherwise. */
export function pressedText(
	piece: string,
	trail: Trail,
	drawn: string | null = trail.checkout ?? trail.lines[0].text,
): PressedText {
	if (drawn === null) throw new Error("The trail sent no text for its line");

	const from = drawn.indexOf(piece);
	if (from < 0) throw new Error(`"${piece}" is not on the line`);
	return {
		trail,
		line: trail.lines[0].line,
		text: drawn,
		from,
		to: from + piece.length,
	};
}
