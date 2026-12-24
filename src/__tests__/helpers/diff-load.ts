import type { DiffLoad } from "../../lib/diff/diff-load.js";

/** A diff whose read has ended well, save what a test names. */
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
