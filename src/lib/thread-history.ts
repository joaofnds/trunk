import type { PressTarget } from "./file-history-visit.svelte.js";
import type { ShownFile } from "./shown-file.js";
import type { Anchor } from "./types.js";

/** Where a review thread was left: the lines its anchor names, or the whole
 *  file where the comment is about the file. */
export interface ThreadPlace {
	readonly anchor: Anchor;
	readonly wholeFile: boolean;
}

/** The history a thread opens: its lines, or its file, on the side its anchor
 *  names. That is the commit for what the commit holds, and `parent`, the
 *  commit's first parent, for what it took out, at the path the anchor names,
 *  as the review reads the anchor. Null where no parent holds that side. */
export function threadHistoryTarget(
	place: ThreadPlace,
	parent: string | null,
): PressTarget | null {
	const shown = shownSide(place.anchor, parent);
	if (shown === null) return null;
	if (place.wholeFile) return { kind: "file", shown };

	const { start_line: first, end_line: last } = place.anchor;
	return {
		kind: "lines",
		shown: {
			...shown,
			lines: { first, last },
			shownId: null,
			ignoreWhitespace: false,
		},
	};
}

function shownSide(anchor: Anchor, parent: string | null): ShownFile | null {
	const oid = anchor.side === "New" ? anchor.commit_oid : parent;
	if (oid === null) return null;

	return { side: { type: "commit", oid }, path: anchor.file_path };
}
