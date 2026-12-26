import type { CodeSetting } from "../../../lib/diff/diff-row-heights.js";
import { changedFile, hunkWith, unchanged } from "../changed-file.js";

export const LINE_PX = 18;

export function codeSetting(overrides: Partial<CodeSetting> = {}): CodeSetting {
	return {
		metrics: { charWidthPx: 8, lineHeightPx: LINE_PX, monospace: true },
		availableColumns: 10,
		wrap: true,
		...overrides,
	};
}

export function oneLineDiff(content: string) {
	return changedFile([hunkWith("@@ -1 +1 @@", [unchanged(content, 1)])]);
}
