import type { DiffHistory } from "../../lib/history/diff-history.js";

export function diffHistory(overrides: Partial<DiffHistory> = {}): DiffHistory {
	return {
		showLastChange: () => {},
		showBeforeChange: () => {},
		toggle: () => {},
		shows: () => false,
		...overrides,
	};
}
