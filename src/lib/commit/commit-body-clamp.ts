export const BODY_CLAMP_LINES = 10;

/** Past the clamp by a few lines, because a button that hides two of them takes about
 *  the room it saves. */
export const LONGEST_WHOLE_BODY = BODY_CLAMP_LINES + 4;

/** Explicit newlines give the initial count before the browser measures wrapping. */
export function bodyOverflows(
	body: string | null,
	renderedLines: number | undefined,
): boolean {
	return (renderedLines ?? body?.split("\n").length ?? 0) > LONGEST_WHOLE_BODY;
}
