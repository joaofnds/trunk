import { onTestFinished } from "vitest";
import { proseTooltips } from "../../../lib/tooltip/prose-tooltips.js";

/** What each link and picture of the prose says under the pointer, or null for
 *  one that says nothing. */
export function tooltipsIn(html: string): (string | null)[] {
	const prose = proseOf(html);

	return Array.from(prose.querySelectorAll("a, img"), (element) =>
		element.getAttribute("data-tooltip"),
	);
}

export function proseOf(html: string): HTMLElement {
	const prose = document.createElement("div");
	prose.innerHTML = html;
	document.body.append(prose);
	onTestFinished(() => prose.remove());
	proseTooltips(html)?.(prose);

	return prose;
}
