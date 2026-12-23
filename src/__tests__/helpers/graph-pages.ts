import type { GraphCommit } from "../../lib/command-replies.js";
import { makeCommit } from "./factories.js";

/** How many commits one read of the graph answers with. */
export const PAGE = 200;

/** The id of the commit on `row`. A test that lays the same rows out twice names
 *  each layout with a tag, so no row of one is taken for a row of the other. */
export function oidAt(row: number, tag = ""): string {
	return `${tag}${row}`.padStart(40, "0");
}

export function commitAt(
	row: number,
	{ tag = "", ...overrides }: Partial<GraphCommit> & { tag?: string } = {},
): GraphCommit {
	return makeCommit({
		oid: oidAt(row, tag),
		summary: `${tag} commit ${row}`.trim(),
		...overrides,
	});
}

/** The page of the history that starts at row `from`. HEAD's chain runs through
 *  the first one, since a graph that opens without it reads on until it is found. */
export function pageFrom(
	from: number,
	overrides: Partial<GraphCommit> & { tag?: string } = {},
): GraphCommit[] {
	return Array.from({ length: PAGE }, (_, i) =>
		commitAt(from + i, { in_head_chain: from === 0, ...overrides }),
	);
}

/** A whole history of `count` commits, HEAD the first of them. */
export function historyOf(count: number): GraphCommit[] {
	return Array.from({ length: count }, (_, row) =>
		commitAt(row, { in_head_chain: row === 0 }),
	);
}
