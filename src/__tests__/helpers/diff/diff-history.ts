import type { DiffHistory } from "../../../lib/history/diff-history.js";

export function diffHistory(overrides: Partial<DiffHistory> = {}): DiffHistory {
	return {
		showLines: null,
		showLastChange: () => {},
		showBeforeChange: () => {},
		toggle: () => {},
		shows: () => false,
		...overrides,
	};
}
