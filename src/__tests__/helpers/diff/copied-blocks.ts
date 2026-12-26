import type { MarkdownRow } from "../../../lib/command-replies.js";
import { inlineRow, splitSegments } from "../../../lib/diff/rendered-blocks.js";
import type { ContentMode } from "../../../lib/files/diff-modes.js";

export function copiedMarkup(row: MarkdownRow, contentMode: ContentMode) {
	return inlineRow(row, contentMode).blocks.map(({ html }) => html.markup);
}

export function markupColumns(row: MarkdownRow, contentMode: ContentMode) {
	const segments = splitSegments(
		[{ kind: "row", row, change: 0 }],
		contentMode,
		undefined,
	);

	return segments.flatMap((segment) =>
		segment.kind === "rows"
			? segment.rows.map(({ before, after }) => [
					before?.html.markup,
					after?.html.markup,
				])
			: [],
	);
}
