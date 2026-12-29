import {
	AmbiguousControl,
	landmark,
	NotYet,
	type Scope,
} from "./drive-gestures.js";

export interface TextSpan {
	readonly from: string;
	readonly to: string;
}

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
		(node) =>
			node instanceof Element && getComputedStyle(node).display === "none"
				? NodeFilter.FILTER_REJECT
				: NodeFilter.FILTER_ACCEPT,
	);

	const nodes: Text[] = [];
	while (walker.nextNode()) {
		const node = walker.currentNode;
		if (node instanceof Text) nodes.push(node);
	}

	return nodes.filter(
		({ parentElement }) =>
			parentElement && getComputedStyle(parentElement).visibility !== "hidden",
	);
}

function placeOf(nodes: readonly Text[], index: number): [Text, number] {
	let before = 0;
	for (const node of nodes) {
		if (index < before + node.length) return [node, index - before];

		before += node.length;
	}
	throw new Error(`the text is shorter than ${index} characters`);
}
