/** Rendered HTML as the backend hands it to the window: cleaned to what Trunk
 *  renders, and cleaned again on its arrival here when another machine rendered
 *  it (src-tauri/src/markup.rs). */
export interface Markup {
	readonly markup: string;
}

/** What a `{@html}` injects. `src/html-tags.test.ts` fails on one that injects
 *  anything else. */
export function markup(rendered: Markup): string {
	return rendered.markup;
}
