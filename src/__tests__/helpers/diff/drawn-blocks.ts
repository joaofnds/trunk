import { screen } from "@testing-library/svelte";
import {
	RENDERED_BLOCK,
	RENDERED_COLUMN,
	RENDERED_COLUMNS,
	SPLIT_HALF,
} from "../diff-parts.js";

export function drawnBlocks(within: ParentNode): string[] {
	return Array.from(within.querySelectorAll(RENDERED_BLOCK)).map(drawnBlock);
}

export function washedBlocks(within: ParentNode): string[] {
	return Array.from(
		within.querySelectorAll(
			`${RENDERED_BLOCK}:is(.md-added, .md-removed):not([data-wash="none"])`,
		),
	).map(drawnBlock);
}

export function drawnColumns(within: ParentNode): (string | null)[][][] {
	return Array.from(within.querySelectorAll(RENDERED_COLUMNS)).map((stretch) =>
		Array.from(stretch.querySelectorAll(RENDERED_COLUMN)).map((column) =>
			Array.from(column.querySelectorAll(SPLIT_HALF)).map(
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

export function blockOf(text: string): Element {
	const block = screen.getByText(text).closest(RENDERED_BLOCK);
	if (!block) throw new Error(`no block reads "${text}"`);

	return block;
}
