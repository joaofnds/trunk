import { describe, expect, it } from "vitest";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import { indexOfCommit, WipRow, withWipRow } from "./wip-row.js";

const HEAD = makeCommit({
	oid: "a".repeat(40),
	summary: "head commit",
	column: 2,
	color_index: 5,
	in_head_chain: true,
});
const OTHER = makeCommit({
	oid: "b".repeat(40),
	summary: "someone else's branch",
	column: 7,
	color_index: 1,
});

describe("withWipRow", () => {
	it("prepends a row for the uncommitted changes", () => {
		const rows = withWipRow([HEAD]);

		expect(rows).toEqual([new WipRow(HEAD), HEAD]);
	});

	it("takes its column and colour from the head chain", () => {
		const [wip] = withWipRow([OTHER, HEAD]);

		expect(wip).toMatchObject({ column: 2, colorIndex: 5 });
	});

	describe("when HEAD is detached", () => {
		// Mid-rebase and after checking out a sha there is no is_head row, but the
		// chain is still there. Anchoring on is_head would put the WIP row in
		// lane 0, away from the commits it is about.
		const DETACHED = makeCommit({
			oid: "c".repeat(40),
			column: 4,
			color_index: 6,
			is_head: false,
			in_head_chain: true,
		});

		it("still anchors on the head chain", () => {
			const [wip] = withWipRow([DETACHED]);

			expect(wip).toMatchObject({ column: 4, colorIndex: 6 });
		});
	});

	describe("when no loaded commit is in the head chain", () => {
		it("falls back to the first lane", () => {
			const [wip] = withWipRow([OTHER]);

			expect(wip).toMatchObject({ column: 0, colorIndex: 0 });
		});
	});
});

describe("indexOfCommit", () => {
	it("counts the WIP row among the rows", () => {
		const rows = withWipRow([OTHER, HEAD]);

		expect(indexOfCommit(rows, (commit) => commit.in_head_chain)).toBe(2);
	});

	it("finds no commit in the WIP row", () => {
		expect(indexOfCommit(withWipRow([]), () => true)).toBe(-1);
	});
});
