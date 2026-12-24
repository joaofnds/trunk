import { availableParallelism } from "node:os";

/** Five measured fastest on a Mac with cores to spare (docs/visual-regression.md). */
const MOST_CAPTURES = 5;

/** How many tests a test file runs at once, each on a page of its own. */
export const CAPTURES_AT_ONCE = capturesAtOnce(
	process.env.TRUNK_VISUAL_PAGES,
	availableParallelism(),
);

export function capturesAtOnce(
	setting: string | undefined,
	cores: number,
): number {
	if (setting === undefined) {
		return Math.min(MOST_CAPTURES, Math.max(1, cores - 1));
	}

	const captures = Number(setting);
	if (!Number.isInteger(captures) || captures < 1) {
		throw new Error(
			`TRUNK_VISUAL_PAGES must be a whole number of at least 1, not "${setting}"`,
		);
	}
	return captures;
}
