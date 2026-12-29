/** A source character is not a display column: a tab advances to the next
 *  stop, an East Asian wide character takes two cells, a combining mark
 *  takes none, and an astral character is two UTF-16 units but one cell. */

/** Tailwind's preflight sets `tab-size: 4` on the page. */
export const TAB_SIZE = 4;

const COMBINING = /^[\p{Mn}\p{Me}]$/u;

const WIDE_RANGES: readonly (readonly [number, number])[] = [
	[0x1100, 0x115f],
	[0x2e80, 0x303e],
	[0x3041, 0x33ff],
	[0x3400, 0x4dbf],
	[0x4e00, 0x9fff],
	[0xa000, 0xa4cf],
	[0xa960, 0xa97f],
	[0xac00, 0xd7a3],
	[0xf900, 0xfaff],
	[0xfe10, 0xfe19],
	[0xfe30, 0xfe6f],
	[0xff00, 0xff60],
	[0xffe0, 0xffe6],
	[0x1f300, 0x1f64f],
	[0x1f900, 0x1f9ff],
	[0x20000, 0x2fffd],
	[0x30000, 0x3fffd],
];

const TAB = 9;
const FIRST_COMBINING = 0x300;
const LEAD_SURROGATE_START = 0xd800;
const LEAD_SURROGATE_END = 0xdbff;
const TRAIL_SURROGATE_START = 0xdc00;
const TRAIL_SURROGATE_END = 0xdfff;

export function displayColumns(
	text: string,
	{ tabSize }: { readonly tabSize: number },
): number {
	let columns = 0;

	for (let index = 0; index < text.length; index++) {
		const code = text.charCodeAt(index);

		if (code === TAB) {
			columns += tabSize - (columns % tabSize);
			continue;
		}

		if (code < FIRST_COMBINING) {
			columns++;
			continue;
		}

		columns += wideWidthAt(text, index);
		if (pairsWith(code, text.charCodeAt(index + 1))) index++;
	}

	return columns;
}

export function columnsUpTo(
	text: string,
	{ limit, tabSize }: { readonly limit: number; readonly tabSize: number },
): number {
	let columns = 0;
	let units = 0;

	for (let index = 0; index < text.length; index++) {
		const code = text.charCodeAt(index);
		const pair = pairsWith(code, text.charCodeAt(index + 1));
		const tabWidth = tabSize - (columns % tabSize);
		const width = widthOf(text, index, tabWidth);
		if (columns + width > limit) return units;

		columns += width;
		units += pair ? 2 : 1;
		if (pair) index++;
	}

	return units;
}

/** `displayColumns` inlines the fast path in its loop instead of calling
 *  this: over a 90,000-line file the extra read per character is measurable,
 *  and that pass runs on every rebuild. */
function widthOf(text: string, index: number, tabWidth: number): number {
	const code = text.charCodeAt(index);
	if (code === TAB) return tabWidth;

	if (code < FIRST_COMBINING) return 1;

	return wideWidthAt(text, index);
}

/** Only reached past `FIRST_COMBINING`, so the string allocation it costs is paid
 *  on the rare character rather than on every one. */
function wideWidthAt(text: string, index: number): number {
	const codePoint = text.codePointAt(index) ?? 0;
	if (COMBINING.test(String.fromCodePoint(codePoint))) return 0;

	return isWide(codePoint) ? 2 : 1;
}

function pairsWith(code: number, next: number): boolean {
	return (
		code >= LEAD_SURROGATE_START &&
		code <= LEAD_SURROGATE_END &&
		isTrailSurrogate(next)
	);
}

export function isTrailSurrogate(code: number): boolean {
	return code >= TRAIL_SURROGATE_START && code <= TRAIL_SURROGATE_END;
}

function isWide(codePoint: number): boolean {
	for (const [start, end] of WIDE_RANGES) {
		if (codePoint < start) return false;

		if (codePoint <= end) return true;
	}

	return false;
}
