import type { MatchRange } from "../literal-pattern.js";
import type { PlannedCommit } from "./rebase-plan.svelte.js";

/** What a search found of a commit in the plan. */
export interface PlanMatch extends MatchRange {
	readonly row: number;
	readonly field: "message" | "sha";
}

/** The commits whose message holds the text, or whose full SHA starts with
 *  it. */
export function findInPlan(
	commits: readonly PlannedCommit[],
	query: string,
): PlanMatch[] {
	const needle = query.toLowerCase();
	return commits.flatMap(({ oid, newMessage, summary }, row): PlanMatch[] => {
		const found = rangeIn(newMessage ?? summary, { needle });
		if (found) return [{ row, field: "message", ...found }];
		if (oid.startsWith(needle)) {
			return [{ row, field: "sha", start: 0, end: query.length }];
		}

		return [];
	});
}

function rangeIn(
	text: string,
	{ needle }: { readonly needle: string },
): MatchRange | undefined {
	const lower = text.toLowerCase();
	const at = lower.indexOf(needle);
	if (at < 0) return;

	const until = at + needle.length;
	if (lower.length === text.length) return { start: at, end: until };

	// Lowercasing İ produces two code points. Any hit touching either
	// belongs to the same source letter when the row paints the result.
	let lowerOffset = 0;
	let start = 0;
	let end = 0;
	for (const letter of text) {
		if (lowerOffset <= at) start = end;
		end += letter.length;
		lowerOffset += letter.toLowerCase().length;
		if (lowerOffset >= until) break;
	}
	return { start, end };
}
