import type { DiffLoad } from "../../lib/diff/diff-load.js";

export function loadWith(overrides: Partial<DiffLoad>): DiffLoad {
	return {
		loading: false,
		error: null,
		payloadStale: false,
		superseded: false,
		retry: () => {},
		...overrides,
	};
}
