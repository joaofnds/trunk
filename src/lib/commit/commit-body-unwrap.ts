const NARROWEST_COLUMN = 60;

/** How far short of its column a wrapped line may stop, since many authors and
 *  tools wrap a few columns early. */
const SLACK = 4;

const FENCE = /^\s*(?:```|~~~)/;
const LIST_ITEM = /^(?:[-*+•]|\d+[.)])\s+/;
const STANDS_ALONE = /^(?:$|\s|>|\||#+\s|[A-Z][\w-]*: |https?:\/\/\S+$)/;

/** The body with each paragraph and list item an editor wrapped back on one
 *  line, so the pane that shows it wraps it once. Every other break stays. */
export function unwrapped(body: string): string {
	return passagesOf(body.split("\n")).map(onOneLine).join("\n");
}

function passagesOf(lines: readonly string[]): string[][] {
	const passages: string[][] = [];
	let indent: number | undefined;
	let fenced = false;

	for (const line of lines) {
		const fence = FENCE.test(line);
		if (fenced || fence) {
			passages.push([line]);
			indent = undefined;
			fenced = fenced !== fence;
			continue;
		}

		const open = passages.at(-1);
		if (open && indent !== undefined && carriesOn(line, indent)) {
			open.push(line);
			continue;
		}

		passages.push([line]);
		indent = indentUnder(line);
	}

	return passages;
}

function carriesOn(line: string, indent: number): boolean {
	const text = line.slice(indent);

	return (
		line.slice(0, indent).trim() === "" &&
		!STANDS_ALONE.test(text) &&
		!LIST_ITEM.test(text)
	);
}

/** Where a line that carries this one on starts, if one can. */
function indentUnder(line: string): number | undefined {
	const marker = LIST_ITEM.exec(line);
	if (marker) return marker[0].length;

	return STANDS_ALONE.test(line) ? undefined : 0;
}

function onOneLine(passage: readonly string[]): string {
	if (!wrappedByAnEditor(passage)) return passage.join("\n");

	return passage
		.map((line, at) => (at === 0 ? line.trimEnd() : line.trim()))
		.join(" ");
}

/** An editor breaks a line only where the next word would pass its column. The
 *  longest line shows that column, except one an unbreakable word runs past. */
function wrappedByAnEditor(passage: readonly string[]): boolean {
	const column = Math.max(
		...passage
			.filter((line) => line.trim().includes(" "))
			.map((line) => line.trimEnd().length),
	);
	if (column < NARROWEST_COLUMN) return false;

	return passage.slice(1).every((line, at) => {
		const above = passage[at]?.trimEnd() ?? "";
		const wordLength = line.trim().search(/\s|$/);

		return above.length + 1 + wordLength > column - SLACK;
	});
}
