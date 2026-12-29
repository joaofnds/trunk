import type { Attachment } from "svelte/attachments";
import { pageText } from "../page-text.svelte.js";
import { type BandBox, bandBoxes } from "./band-boxes.js";
import { SURFACE } from "./code-surface.js";
import { type Columns, SelectedCode } from "./selected-code.js";

/** What has a fill of its own in a line of code, which would cover the row's. */
const FILLED = "mark, [data-changed-word]";

let selected = $state.raw<SelectedCode>();

export function installSelectionBand(document: Document) {
	function follow() {
		const selection = document.getSelection();
		selected = selection ? SelectedCode.in(selection) : undefined;
	}

	document.addEventListener("selectionchange", follow);

	return () => {
		document.removeEventListener("selectionchange", follow);
		selected = undefined;
	};
}

/** Draws the selection behind a row of code, over the row's whole height.
 *
 *  The stylesheet turns the engine's own off, because WebKit measures it from
 *  the text, which is shorter than its row, and repaints it apart from the row.
 *  docs/decisions/2026-12-27-code-draws-its-own-selection.md */
export function selectionBand(row: number, side = ""): Attachment<HTMLElement> {
	return (cell) => {
		const surface = cell.closest<HTMLElement>(SURFACE);
		const columns =
			surface && selected?.isIn({ surface, side })
				? selected.columnsOf(row)
				: undefined;
		const text = new CellText(cell);

		clear(cell);
		if (columns === undefined) return;

		if (columns.from === 0 && columns.to > text.length) {
			cell.dataset.band = "whole";
			return;
		}

		pageText();
		const draw = () => drawPart(cell, text, columns);
		draw();
		const resized = new ResizeObserver(draw);
		resized.observe(cell);

		return () => resized.disconnect();
	};
}

function clear(cell: HTMLElement) {
	for (const element of [cell, ...cell.querySelectorAll<HTMLElement>(FILLED)]) {
		delete element.dataset.band;
		element.style.removeProperty("background-image");
		element.style.removeProperty("background-position");
		element.style.removeProperty("background-size");
	}
}

function drawPart(cell: HTMLElement, text: CellText, columns: Columns) {
	const { left, top, height } = cell.getBoundingClientRect();
	const style = getComputedStyle(cell);
	const lineHeight = Number.parseFloat(style.lineHeight);
	const textLeft = left + Number.parseFloat(style.paddingLeft);
	fill(
		cell,
		bandBoxes(
			text.boxes(columns),
			{ left: textLeft, top, height, lineHeight },
			{ runsOn: columns.to >= text.length },
		),
	);

	for (const element of cell.querySelectorAll<HTMLElement>(FILLED)) {
		const own = text.columnsOf(element);
		const from = Math.max(own.from, columns.from);
		const to = Math.min(own.to, columns.to);
		if (from >= to) continue;

		// An inline box that wraps is filled as if its lines stood side by side.
		fill(element, [
			{
				x: text.width({ from: own.from, to: from }),
				y: 0,
				width: text.width({ from, to }),
				height: "row",
			},
		]);
	}
}

function fill(element: HTMLElement, boxes: readonly BandBox[]) {
	const px = (length: number) => `${length}px`;
	const list = (each: (box: BandBox) => string) => boxes.map(each).join(", ");

	element.dataset.band = "part";
	element.style.backgroundImage = list(() => "var(--band)");
	element.style.backgroundPosition = list(({ x, y }) => `${px(x)} ${px(y)}`);
	element.style.backgroundSize = list(({ width, height }) =>
		[
			width === "edge" ? "100%" : px(width),
			height === "row" ? "100%" : px(height),
		].join(" "),
	);
}

/** The text a cell shows, by column. Its line's break mark is the last one. */
class CellText {
	readonly length: number;
	readonly #pieces: readonly { readonly node: Text; readonly from: number }[];

	constructor(private readonly cell: HTMLElement) {
		const walker = cell.ownerDocument.createTreeWalker(
			cell,
			NodeFilter.SHOW_TEXT,
		);
		const pieces: { node: Text; from: number }[] = [];
		let length = 0;
		while (walker.nextNode()) {
			const node = walker.currentNode;
			if (!(node instanceof Text)) continue;

			pieces.push({ node, from: length });
			length += node.length;
		}

		this.#pieces = pieces;
		this.length = length;
	}

	columnsOf(element: HTMLElement): Columns {
		const inside = this.#pieces.filter(({ node }) => element.contains(node));
		const last = inside.at(-1);

		return {
			from: inside[0]?.from ?? 0,
			to: last ? last.from + last.node.length : 0,
		};
	}

	boxes({ from, to }: Columns): DOMRect[] {
		return this.#pieces.flatMap((piece) => {
			const start = Math.max(from - piece.from, 0);
			const end = Math.min(to - piece.from, piece.node.length);
			if (start >= end) return [];

			const range = this.cell.ownerDocument.createRange();
			range.setStart(piece.node, start);
			range.setEnd(piece.node, end);

			return Array.from(range.getClientRects()).filter(({ width }) => width);
		});
	}

	width(columns: Columns): number {
		return this.boxes(columns).reduce((sum, { width }) => sum + width, 0);
	}
}
