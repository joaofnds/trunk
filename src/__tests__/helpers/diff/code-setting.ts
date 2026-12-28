import type { RowSetting } from "../../../lib/diff/diff-row-heights.js";
import { changedFile, hunkWith, unchanged } from "../changed-file.js";

export const LINE_PX = 18;

export function codeSetting(overrides: Partial<RowSetting> = {}): RowSetting {
	return {
		metrics: { charWidthPx: 8, lineHeightPx: LINE_PX, monospace: true },
		availableColumns: 10,
		wrap: true,
		composerHeight: 0,
		...overrides,
	};
}

export function oneLineDiff(content: string) {
	return changedFile([hunkWith("@@ -1 +1 @@", [unchanged(content, 1)])]);
}
