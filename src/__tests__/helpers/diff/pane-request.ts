import type { FileDiff } from "../../../lib/command-replies.js";
import type { HeldDiff, PaneRequest } from "../../../lib/diff/diff-pane.js";
import { added, changedFile, hunkWith } from "../changed-file.js";

export const source = changedFile([
	hunkWith("@@ -1,0 +1 @@", [added("one", 1)]),
]);

export function holding(
	file: FileDiff | null,
	overrides: Partial<HeldDiff> = {},
): HeldDiff {
	return {
		file,
		named: file,
		ofCommit: true,
		selectedPath: file?.path ?? null,
		stale: false,
		...overrides,
	};
}

export function paneRequest(overrides: Partial<PaneRequest> = {}): PaneRequest {
	return {
		held: holding(source),
		kind: "commit",
		superseded: false,
		loading: false,
		failed: false,
		emptyCommit: false,
		contentMode: "hunk",
		layoutMode: "inline",
		renderMode: "source",
		...overrides,
	};
}
