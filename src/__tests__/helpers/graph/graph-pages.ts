import type { GraphCommit } from "../../../lib/command-replies.js";
import { makeCommit } from "../factories.js";
import { graphOf, PAGE } from "../graph-commits.js";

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

export function historyOf(count: number): GraphCommit[] {
	return Array.from({ length: count }, (_, row) =>
		commitAt(row, { in_head_chain: row === 0 }),
	);
}

export function pageAtRevision(revision: number) {
	return graphOf(
		[commitAt(0, { summary: `revision ${revision}`, in_head_chain: true })],
		{ revision },
	);
}
