/**
 * How the drive route (src/drive.ts) finds text a user reads on the page that no
 * control names, such as a line of code, by the words themselves.
 */

import {
	AmbiguousControl,
	landmark,
	NotYet,
	type Scope,
} from "./drive-gestures.js";

/** The first text of a stretch of the page, and the one it ends with. */
export interface TextSpan {
	readonly from: string;
	readonly to: string;
}

/** The stretch of the page from the one place that shows `from` to the end of
 *  the first `to` at or after it. The text may run over several elements, as
 *  highlighted code does. */
export function rangeOf({ from, to }: TextSpan, { within }: Scope): Range {
	const root = within ? landmark(within) : document.body;
	const nodes = root ? shownText(root) : [];
	const text = nodes.map((node) => node.data).join("");

	const start = text.indexOf(from);
	if (from === "" || start === -1) throw new NotYet(`no "${from}" shows`);
	if (text.includes(from, start + 1)) {
		throw new AmbiguousControl(`"${from}" shows more than once`);
	}
	const ending = text.indexOf(to, start);
	if (ending === -1) throw new NotYet(`no "${to}" shows after "${from}"`);

	const range = document.createRange();
	range.setStart(...placeOf(nodes, start));
	const [last, offset] = placeOf(nodes, ending + to.length - 1);
	range.setEnd(last, offset + 1);
	return range;
}

function shownText(root: Element): Text[] {
	const walker = document.createTreeWalker(
		root,
		NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
		(node) => {
			if (node instanceof Text) return NodeFilter.FILTER_ACCEPT;

			const drawn = getComputedStyle(node as Element).display !== "none";
			return drawn ? NodeFilter.FILTER_SKIP : NodeFilter.FILTER_REJECT;
		},
	);

	const nodes: Text[] = [];
	while (walker.nextNode()) nodes.push(walker.currentNode as Text);
	return nodes.filter(
		({ parentElement }) =>
			parentElement && getComputedStyle(parentElement).visibility !== "hidden",
	);
}

/** The node that holds the character at `index` of the nodes' joined text, and
 *  its offset there. */
function placeOf(nodes: readonly Text[], index: number): [Text, number] {
	let before = 0;
	for (const node of nodes) {
		if (index < before + node.length) return [node, index - before];
		before += node.length;
	}
	throw new Error(`the text is shorter than ${index} characters`);
}
