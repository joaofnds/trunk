/** Rendered HTML as the backend hands it to the window: cleaned to what Trunk
 *  renders, and cleaned again on its arrival here when another machine rendered
 *  it (src-tauri/src/markup.rs). */
export interface Markup {
	readonly markup: string;
}

/** What a `{@html}` injects: the markup `rendered` holds, or nothing when what
 *  arrived is no Markup. The window does not parse a reply, so a server on
 *  another machine can put anything where a Markup belongs. `src/html-tags.test.ts`
 *  fails on a `{@html}` that injects anything else. */
export function markup(rendered: Markup): string {
	const arrived: unknown = rendered;
	if (typeof arrived !== "object" || arrived === null) return "";
	if (!("markup" in arrived) || typeof arrived.markup !== "string") return "";

	return arrived.markup;
}
