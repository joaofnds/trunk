import { pathKey } from "../../../lib/files/file-status.js";
import type { ShownFile, ShownLines } from "../../../lib/files/shown-file.js";
import { diffHistory } from "./diff-history.js";
import { showCommitDiff } from "./shown-diff.js";

export async function showCommitAsking(
	asked: ShownLines[],
	overrides: Record<string, unknown> = {},
) {
	const shown = await showCommitDiff({
		history: diffHistory({ showLines: (shown) => asked.push(shown) }),
		...overrides,
	});
	return shown;
}

export function linesOfMain(
	side: ShownFile["side"],
	first: number,
	last: number,
): ShownLines {
	return {
		side,
		path: pathKey("src/main.ts"),
		lines: { first, last },
		shownId: null,
		ignoreWhitespace: false,
	};
}
