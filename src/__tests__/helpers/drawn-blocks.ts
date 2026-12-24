/** The blocks of a rendered diff down the page, each as its text behind the
 *  sign of its tint: `- ` removed, `+ ` added, `  ` neither. A word struck out
 *  inside a block reads `[-word-]`, and one put in reads `{+word+}`. */
export function drawnBlocks(within: ParentNode): string[] {
	return Array.from(within.querySelectorAll(".rendered-block")).map(drawnBlock);
}

/** The blocks whose whole background is tinted. */
export function washedBlocks(within: ParentNode): string[] {
	return Array.from(
		within.querySelectorAll(
			".rendered-block:is(.md-added, .md-removed):not(.no-wash)",
		),
	).map(drawnBlock);
}

/** Each stretch of a side-by-side diff between two folds, as its columns of
 *  cells. A cell with no block to show is null. */
export function drawnColumns(within: ParentNode): (string | null)[][][] {
	return Array.from(within.querySelectorAll(".split-columns")).map((stretch) =>
		Array.from(stretch.querySelectorAll(".split-column")).map((column) =>
			Array.from(column.querySelectorAll(".split-cell")).map(
				(cell) => drawnBlocks(cell)[0] ?? null,
			),
		),
	);
}

function drawnBlock(block: Element): string {
	return `${signOf(block)} ${markedText(block)}`;
}

function signOf({ classList }: Element): "-" | "+" | " " {
	if (classList.contains("md-removed")) return "-";
	if (classList.contains("md-added")) return "+";

	return " ";
}

function markedText(block: Element): string {
	const copy = block.cloneNode(true) as Element;
	for (const word of copy.querySelectorAll(".md-word-delete")) {
		word.replaceWith(`[-${word.textContent}-]`);
	}
	for (const word of copy.querySelectorAll(".md-word-add")) {
		word.replaceWith(`{+${word.textContent}+}`);
	}

	return copy.textContent?.trim() ?? "";
}
