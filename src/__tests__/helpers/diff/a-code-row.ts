import type { DiffOrigin } from "../../../lib/command-replies.js";
import type { DiffRow } from "../../../lib/diff/diff-rows.js";

export function aCodeRow(
	content: string,
	origin: DiffOrigin = "Context",
): Extract<DiffRow, { kind: "line" }> {
	return {
		kind: "line",
		hunkIndex: 0,
		lineIndex: 0,
		flatIndex: 0,
		line: {
			content,
			origin,
			old_lineno: 1,
			new_lineno: 1,
			spans: [],
			pairing: { kind: "unknown" },
		},
		columns: content.length,
		marker: null,
		endingNote: null,
	};
}
